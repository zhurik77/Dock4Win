//! A live Nook uses two windows. Publish the exact physical edges on the
//! bar and continue its silhouette only while the matching panel is visible.
use super::{MenuBar, Span};
use crate::gfx::Gfx;
use anyhow::Result;
use muelle_config::IslandPosition;
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, RECT},
        UI::WindowsAndMessaging::{
            GetPropW, GetWindowRect, IsWindowVisible, RemovePropW, SetPropW, WM_APP,
        },
    },
    core::{PCWSTR, w},
};

pub(super) const CHANGED: u32 = WM_APP + 57;
const LEFT: PCWSTR = w!("Dock4Win.NookLeft");
const RIGHT: PCWSTR = w!("Dock4Win.NookRight");

#[derive(Default)]
pub(super) struct Join {
    published: Option<(i32, i32)>,
    panel: HWND,
    requested: bool,
}

fn body(strip: Span, room: Span, position: IslandPosition, scale: f32) -> (i32, i32) {
    // Same shoulder radius as Gfx::island_mask. Tauri owns the straight
    // portion only. Use integral physical edges even on fractional displays.
    let shoulder = (12. * scale).round();
    let width = strip
        .width()
        .max((440. * scale).round() + 2. * shoulder)
        .min(room.width().floor());
    let left = match position {
        IslandPosition::Left => strip.left,
        IslandPosition::Right => strip.right - width,
        _ => ((strip.left + strip.right - width) / 2.).round(),
    }
    .clamp(room.left, (room.right - width).max(room.left));
    (
        (left + shoulder).round() as i32,
        (left + width - shoulder).round() as i32,
    )
}

fn rect(panel: HWND, bar: HWND) -> Option<RECT> {
    let mut bounds = RECT::default();
    // SAFETY: HWND is an opaque window identifier. Never dereference the
    // message argument. Vanished windows and unrelated windows are ignored.
    unsafe {
        if panel.0.is_null()
            || GetPropW(panel, w!("Dock4Win.Nook")).0 != bar.0
            || !IsWindowVisible(panel).as_bool()
        {
            return None;
        }
        GetWindowRect(panel, &mut bounds).ok()?;
    }
    Some(bounds)
}

impl Join {
    pub(super) fn fits(&self, scale: f32) -> bool {
        self.published
            .is_some_and(|(a, b)| b - a >= (300. * scale) as i32)
    }

    pub(super) fn leave(&mut self) {
        self.requested = false;
    }

    pub(super) fn begin_hover(&mut self) -> bool {
        if self.requested || !self.panel.0.is_null() {
            return false;
        }
        self.requested = true;
        true
    }

    pub(super) fn waiting(&mut self, bar: HWND) -> bool {
        if self.requested || self.open(bar) {
            return true;
        }
        // A killed WebView cannot post a disconnect notification.
        self.panel = HWND::default();
        false
    }

    pub(super) fn open(&self, bar: HWND) -> bool {
        rect(self.panel, bar).is_some()
    }

    pub(super) fn clear(&mut self, bar: HWND) {
        if self.published.take().is_some() {
            // SAFETY: Only our own named numeric properties are removed.
            unsafe {
                let _ = RemovePropW(bar, LEFT);
                let _ = RemovePropW(bar, RIGHT);
            }
        }
        self.panel = HWND::default();
        self.leave();
    }

    fn publish(&mut self, bar: HWND, edges: (i32, i32)) -> Result<()> {
        if self.published == Some(edges) {
            return Ok(());
        }
        let value = |x: i32| Some(HANDLE((x as usize + 1) as _));
        // SAFETY: The values are physical pixels + 1, never pointers.
        unsafe {
            SetPropW(bar, LEFT, value(edges.0))?;
            if let Err(e) = SetPropW(bar, RIGHT, value(edges.1)) {
                let _ = RemovePropW(bar, LEFT);
                return Err(e.into());
            }
        }
        self.published = Some(edges);
        Ok(())
    }
}

impl MenuBar {
    pub fn nook_panel_changed(&mut self, gfx: &Gfx, panel: HWND) -> Result<()> {
        if !panel.0.is_null()
            && (self.nook_join.published.is_none() || rect(panel, self.hwnd).is_none())
        {
            return Ok(());
        }
        if panel == self.nook_join.panel && panel.0.is_null() {
            return Ok(());
        }
        self.nook_join.panel = panel;
        self.cancel_island_hover();
        if let Some(look) = self.look.clone() {
            self.build(gfx, &look)?;
        }
        if panel.0.is_null() && self.auto_hide {
            self.check_pointer(gfx)?;
        }
        Ok(())
    }

    pub(super) fn joined_span(
        &mut self,
        look: &super::Look,
        room: Span,
        height: f32,
    ) -> Result<Option<Span>> {
        let position = look.widgets.island_position;
        let edges = body(self.triggers_span, room, position, look.scale);
        self.nook_join.publish(self.hwnd, edges)?;
        if !look.widgets.island_merged {
            return Ok(None);
        }
        let Some(panel) = rect(self.nook_join.panel, self.hwnd) else {
            self.nook_join.panel = HWND::default();
            return Ok(None);
        };
        let shoulder = (12. * look.scale).round();
        let left = panel.left.saturating_sub(look.screen.left) as f32 - shoulder;
        let right = panel.right.saturating_sub(look.screen.left) as f32 + shoulder;
        if panel.top.abs_diff(look.screen.top + height as i32) > 1
            || left < room.left - 1.
            || right > room.right + 1.
            || left >= right - shoulder * 2.
        {
            return Ok(None);
        }
        Ok(Some(Span { left, right }))
    }
}

#[cfg(test)]
mod tests;
