//! Background snapshot shared between Start's reader and the launcher.

use std::sync::mpsc::{Receiver, Sender, channel};

use muelle_shell::start_pins;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Default, PartialEq, Eq)]
pub(super) struct StartView {
    pub(super) pins: Option<Vec<String>>,
}

/// Reads what Start shows on a thread of its own, as asked, and tells
/// `window` with `message` once it is there: Start's pins take tens of
/// milliseconds, which the launcher's opening does not wait for.
pub(super) fn spawn_start_reader(window: HWND, message: u32) -> (Sender<()>, Receiver<StartView>) {
    let (requests, incoming) = channel::<()>();
    let (outgoing, views) = channel();
    let window = window.0 as isize;
    std::thread::spawn(move || {
        // SAFETY: COM for this thread, which lives as long as the process.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        while incoming.recv().is_ok() {
            while incoming.try_recv().is_ok() {}
            let view = StartView {
                pins: start_pins::pinned(),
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
