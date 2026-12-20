//! A single worker for the most recently requested monitor. The renderer keeps
//! the result across page turns, searches, mouse moves and later openings.
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::icons::Icon;
use crate::render::Renderer;

pub const KEY: &str = "\0launch-wallpaper";
const MAX_AGE: Duration = Duration::from_secs(60);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_recent_preview_on_the_same_display_can_be_reused() {
        let now = Instant::now();
        let a = RECT {
            left: 0,
            top: 1,
            right: 2160,
            bottom: 3840,
        };
        let b = RECT {
            left: -2160,
            right: 0,
            ..a
        };
        assert!(!reusable(None, a, now));
        assert!(reusable(Some((a, now)), a, now));
        assert!(!reusable(Some((a, now)), b, now));
        assert!(!reusable(Some((a, now)), a, now + MAX_AGE));
    }
}

fn reusable(cached: Option<(RECT, Instant)>, area: RECT, now: Instant) -> bool {
    cached.is_some_and(|(previous, at)| previous == area && now.duration_since(at) < MAX_AGE)
}

pub struct Wallpaper {
    requests: Sender<(u64, RECT)>,
    images: Receiver<(u64, RECT, Option<Icon>)>,
    generation: u64,
    current: Option<(RECT, Instant)>,
}

impl Wallpaper {
    pub fn new(window: HWND, message: u32) -> Self {
        let (requests, incoming) = channel::<(u64, RECT)>();
        let (results, images) = channel();
        let handle = window.0 as isize;
        std::thread::spawn(move || {
            while let Ok(mut job) = incoming.recv() {
                while let Ok(newer) = incoming.try_recv() {
                    job = newer;
                }
                let (generation, area) = job;
                let image = muelle_shell::imagery::wallpaper_preview(handle)
                    .and_then(|image| {
                        crate::frost::soften(
                            image,
                            (area.right - area.left).max(1) as u32,
                            (area.bottom - area.top).max(1) as u32,
                        )
                    })
                    .map(|image| Icon {
                        width: image.width,
                        height: image.height,
                        pixels: image.bgra,
                    });
                if results.send((generation, area, image)).is_err() {
                    break;
                }
                // SAFETY: Notify our search window, passing no borrowed data.
                unsafe {
                    if PostMessageW(Some(HWND(handle as *mut _)), message, WPARAM(0), LPARAM(0))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
        Self {
            requests,
            images,
            generation: 0,
            current: None,
        }
    }

    pub fn on_open(&mut self, area: RECT, enabled: bool, renderer: &mut Renderer) -> bool {
        // Even a regular search can move this same HWND to another display.
        self.generation = self.generation.wrapping_add(1);
        if !enabled {
            return false;
        }
        let now = Instant::now();
        if !reusable(self.current, area, now) {
            if self.current.is_none_or(|(old, _)| old != area) {
                renderer.set_wallpaper(None);
                self.current = None;
            }
            if self.requests.send((self.generation, area)).is_err() {
                return renderer.has_wallpaper();
            }
        }
        renderer.has_wallpaper()
    }

    pub fn receive(&mut self, renderer: &mut Renderer) -> bool {
        let mut changed = false;
        while let Ok((generation, area, image)) = self.images.try_recv() {
            if self.generation != generation {
                continue;
            }
            if let Some(image) = image {
                renderer.set_wallpaper(Some(image));
                self.current = Some((area, Instant::now()));
                changed = true;
            } else if !renderer.has_wallpaper() {
                // Retry a failed initial decode on the next opening. A failed
                // refresh keeps the previous image from this same monitor.
                self.current = None;
            }
        }
        changed
    }
}
