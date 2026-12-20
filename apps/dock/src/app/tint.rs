//! An always visible menu bar takes the colour of the maximized window under
//! it. The screen is read once things settle, only on window events.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use muelle_shell::{sample, system::primary_monitor, tracker};
use windows::Win32::UI::WindowsAndMessaging::SetTimer;

use super::App;

pub(super) const TIMER: usize = super::TINT_TIMER;
/// Long enough for a window to finish maximizing and paint.
const DELAY_MS: u32 = 250;
/// A read is on its way. Postponing it on every event would starve it while
/// a window keeps reporting changes.
static PENDING: AtomicBool = AtomicBool::new(false);

fn needs_sample(config: &muelle_config::Config) -> bool {
    config.menu_bar
        && config.menu_bar_window_tint
        && !config.menu_bar_auto_hide
        && !config.menu_bar_smart_hide
}

fn needs_update(config: &muelle_config::Config, source: isize) -> bool {
    source != 0 || needs_sample(config)
}

impl App {
    pub(super) fn schedule_bar_tint(&self) {
        if self
            .menubar
            .as_ref()
            .is_some_and(|bar| needs_update(&self.config, bar.window_source()))
            && !PENDING.swap(true, Ordering::Relaxed)
        {
            // SAFETY: A timer on our own window.
            if unsafe { SetTimer(Some(self.input), TIMER, DELAY_MS, None) } == 0 {
                PENDING.store(false, Ordering::Relaxed);
                muelle_shell::log::line("menu bar: failed to schedule window colour sampling");
            }
        }
    }

    pub(super) fn update_bar_tint(&mut self) -> Result<()> {
        PENDING.store(false, Ordering::Relaxed);
        let Some(bar) = &mut self.menubar else {
            return Ok(());
        };
        if !needs_sample(&self.config) {
            return bar.set_window_color(&self.gfx, 0, None);
        }
        let Some(monitor) = primary_monitor() else {
            return Ok(());
        };
        let listed = |hwnd: isize| self.windows.iter().any(|window| window.hwnd == hwnd);
        // Menus and the shell's own windows take the focus without covering
        // the window: keep reading the last one then.
        let front = tracker::foreground_window();
        let source = if listed(front) {
            front
        } else {
            bar.window_source()
        };
        let area = listed(source)
            .then(|| tracker::screen_rect(source))
            .flatten()
            .filter(|(_, maximized)| *maximized)
            .and_then(|_| tracker::visible_rect(source))
            .filter(|rect| {
                let middle = rect.left + (rect.right - rect.left) / 2;
                middle >= monitor.screen.left && middle < monitor.screen.right
            });
        let Some(area) = area else {
            return bar.set_window_color(&self.gfx, 0, None);
        };
        let Some(row) = bar.tint_row(monitor.screen, monitor.scale) else {
            return Ok(());
        };
        let left = area.left.max(monitor.screen.left) + 8;
        let right = area.right.min(monitor.screen.right) - 8;
        match sample::row_color(left, row, right - left) {
            Some(color) => bar.set_window_color(&self.gfx, source, Some(color)),
            None => bar.set_window_color(&self.gfx, 0, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_reserved_strip_samples_windows_and_stale_tints_clear_once() {
        let visible = muelle_config::Config {
            menu_bar: true,
            menu_bar_window_tint: true,
            ..Default::default()
        };
        assert!(needs_sample(&visible));
        for inactive in [
            muelle_config::Config {
                menu_bar_auto_hide: true,
                ..visible.clone()
            },
            muelle_config::Config {
                menu_bar_smart_hide: true,
                ..visible.clone()
            },
            muelle_config::Config {
                menu_bar_window_tint: false,
                ..visible.clone()
            },
            muelle_config::Config {
                menu_bar: false,
                ..visible
            },
        ] {
            assert!(!needs_sample(&inactive));
            assert!(needs_update(&inactive, 123));
            assert!(!needs_update(&inactive, 0));
        }
    }
}
