//! Loads icons on a background thread, as the dock loads its own.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use muelle_shell::icons::load_icon;
use muelle_shell::tiles;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::launchpad;

/// Icons are requested at this size and scaled down when drawn, which stays
/// sharp up to 200% display scaling.
const ICON_PIXELS: u32 = 64;
/// What Windows gives without a frame for an app that has only a small icon.
const SMALL_PIXELS: u32 = 48;

pub struct Icon {
    pub width: u32,
    pub height: u32,
    /// Top-down, premultiplied BGRA.
    pub pixels: Vec<u8>,
}

/// Whether this is a small icon set in the thin square Windows draws for apps
/// that have no larger one.
fn framed(width: u32, height: u32, pixels: &[u8]) -> bool {
    if width < 64 || width != height {
        return false;
    }
    let drawn = |x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize] > 8;
    // Nothing between the frame and the middle.
    let ring = width / 6;
    let empty = (ring..width - ring).all(|i| {
        !drawn(i, ring)
            && !drawn(i, width - 1 - ring)
            && !drawn(ring, i)
            && !drawn(width - 1 - ring, i)
    });
    // Something along all four sides.
    let edge = |side: u32| {
        let hits = (width / 4..width * 3 / 4)
            .filter(|&i| {
                (0..4).any(|d| match side {
                    0 => drawn(i, d),
                    1 => drawn(i, width - 1 - d),
                    2 => drawn(d, i),
                    _ => drawn(width - 1 - d, i),
                })
            })
            .count();
        hits as u32 * 10 >= width / 2 * 9
    };
    empty && (0..4).all(edge)
}

pub struct Request {
    pub target: String,
    pub tile: Option<tiles::Style>,
}

impl Request {
    pub fn new(target: String, style: Option<tiles::Style>) -> Self {
        let tile = Self::tile_for(&target, style);
        Self { target, tile }
    }

    fn tile_for(target: &str, style: Option<tiles::Style>) -> Option<tiles::Style> {
        style.filter(|_| {
            target
                .strip_prefix(launchpad::LARGE)
                .is_some_and(|id| id.starts_with(r"shell:AppsFolder\"))
        })
    }

    /// Settings may have changed while our request was running.
    pub fn matches_style(&self, style: Option<tiles::Style>) -> bool {
        self.tile == Self::tile_for(&self.target, style)
    }
}

pub struct Loaded {
    pub request: Request,
    pub icon: Option<Icon>,
}

/// Wake the UI once per short burst, always flushing the end of the queue.
/// A separate notification for each tile forces repeated full-screen paints.
pub fn spawn(window: HWND, message: u32) -> (Sender<Request>, Receiver<Loaded>) {
    let (requests, incoming) = channel::<Request>();
    let (outgoing, results) = channel();
    let window = window.0 as isize;
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        while let Ok(mut request) = incoming.recv() {
            let mut last = Instant::now();
            loop {
                let icon = load(&request);
                if outgoing.send(Loaded { request, icon }).is_err() {
                    return;
                }
                let next = incoming.try_recv().ok();
                if next.is_none() || last.elapsed() >= Duration::from_millis(32) {
                    // SAFETY: Posting to the search window, which may be gone.
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(window as *mut _)),
                            message,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                    last = Instant::now();
                }
                let Some(next) = next else { break };
                request = next;
            }
        }
    });
    (requests, results)
}

fn load(request: &Request) -> Option<Icon> {
    // The launcher draws its icons larger.
    let (target, pixels) = match request.target.strip_prefix(launchpad::LARGE) {
        Some(target) => (target, 2 * ICON_PIXELS),
        None => (request.target.as_str(), ICON_PIXELS),
    };
    let mut image = load_icon(target, pixels).ok()?;
    if framed(image.width, image.height, &image.bgra) {
        image = load_icon(target, SMALL_PIXELS).ok()?;
    }
    // Keep the finished pixels when the hidden window releases its D2D
    // surface. Reopening then only needs the GPU upload, even on a new DPI.
    if let Some(style) = request.tile
        && let Some(glyph) = tiles::Glyph::measure(&image)
    {
        image = tiles::compose(&image, &glyph, pixels, None, style);
    }
    Some(Icon {
        width: image.width,
        height: image.height,
        pixels: image.bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_large_apps_use_the_launchers_tile_style() {
        let style = Some(tiles::Style::Dark);
        let app = r"shell:AppsFolder\app";
        assert_eq!(Request::new(launchpad::large(app), style).tile, style);
        assert_eq!(Request::new(launchpad::large(app), None).tile, None);
        assert_eq!(Request::new(app.into(), style).tile, None);
        assert_eq!(Request::new(launchpad::large("doc.lnk"), style).tile, None);
        let tile = Request::new(launchpad::large(app), style);
        assert!(tile.matches_style(style));
        assert!(!tile.matches_style(None));
        assert!(!tile.matches_style(Some(tiles::Style::Light)));
        assert!(Request::new(app.into(), None).matches_style(style));
    }
}
