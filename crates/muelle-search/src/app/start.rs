//! Background snapshot shared between Start's reader and the launcher.

use std::sync::mpsc::{Receiver, Sender, channel};

use muelle_shell::start_pins;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::PWSTR;

use crate::search::Entry;
use crate::strings::Strings;
use crate::{dates, launchpad};

/// Recent files the launcher recommends, as Start does.
const RECOMMENDED: usize = 6;

/// What Start shows, read again each time the launcher opens.
#[derive(Default)]
pub(super) struct StartView {
    /// The apps pinned to Start, as `start_pins::pinned` gives them; `None`
    /// where Windows gives no list.
    pub(super) pins: Option<Vec<String>>,
    pub(super) recent: Vec<(Entry, String)>,
    pub(super) user: String,
}

impl StartView {
    pub(super) fn unchanged(&self, other: &Self) -> bool {
        self.user == other.user
            && self.pins == other.pins
            && self.recent.len() == other.recent.len()
            && self
                .recent
                .iter()
                .zip(&other.recent)
                .all(|((a, when), (b, next))| {
                    a.name == b.name && a.target == b.target && when == next
                })
    }
}

/// Reads what Start shows on a thread of its own, as asked, and tells
/// `window` with `message` once it is there: Start's pins take tens of
/// milliseconds, which the launcher's opening does not wait for.
pub(super) fn spawn_start_reader(
    window: HWND,
    message: u32,
) -> (Sender<&'static Strings>, Receiver<StartView>) {
    let (requests, incoming) = channel::<&'static Strings>();
    let (outgoing, views) = channel();
    let window = window.0 as isize;
    std::thread::spawn(move || {
        // SAFETY: COM for this thread, which lives as long as the process.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        while let Ok(mut strings) = incoming.recv() {
            // Asked again meanwhile: one reading answers all.
            while let Ok(latest) = incoming.try_recv() {
                strings = latest;
            }
            let view = StartView {
                pins: start_pins::pinned(),
                recent: launchpad::recent_files(RECOMMENDED)
                    .into_iter()
                    .map(|file| {
                        let when = dates::when(&file.target, strings).unwrap_or_default();
                        (file, when)
                    })
                    .collect(),
                user: user_name(),
            };
            if outgoing.send(view).is_err() {
                break;
            }
            // SAFETY: Posting to the search window, which may be gone.
            unsafe {
                let _ = PostMessageW(Some(HWND(window as *mut _)), message, WPARAM(0), LPARAM(0));
            }
        }
    });
    (requests, views)
}

/// The name Windows shows for the signed-in user.
fn user_name() -> String {
    let mut name = [0u16; 256];
    let mut length = name.len() as u32;
    // SAFETY: The buffer and its length are passed together.
    let known = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(name.as_mut_ptr())), &mut length) };
    if known && length > 0 {
        String::from_utf16_lossy(&name[..length as usize])
    } else {
        std::env::var("USERNAME").unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::Kind;

    #[test]
    fn only_a_changed_start_view_needs_a_redraw() {
        let current = || StartView {
            pins: Some(vec!["first".into()]),
            recent: vec![(Entry::new(Kind::File, "Doc", r"doc.lnk"), "Mon".into())],
            user: "User".into(),
        };
        assert!(current().unchanged(&current()));
        for change in [
            StartView {
                user: "New".into(),
                ..current()
            },
            StartView {
                pins: None,
                ..current()
            },
            StartView {
                recent: vec![],
                ..current()
            },
            StartView {
                recent: vec![(Entry::new(Kind::File, "Doc", r"doc.lnk"), "Tue".into())],
                ..current()
            },
        ] {
            assert!(!current().unchanged(&change));
        }
    }
}
