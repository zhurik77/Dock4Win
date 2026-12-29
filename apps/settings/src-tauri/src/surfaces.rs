//! Give Center's acrylic the same footprint and hit area as its visible tiles.
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        ClientToScreen, CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, EqualRgn,
        GetWindowRgn, HRGN, NULLREGION, OffsetRgn, RGN_AND, RGN_ERROR, RGN_OR, SetWindowRgn,
    },
    UI::WindowsAndMessaging::{GetClientRect, GetWindowRect},
};

const MAX_TILES: usize = 32;
const LIMIT: i32 = 32_768;
type Tile = [i32; 5];

/// Owned until a successful SetWindowRgn transfers the handle to Windows.
struct Region(HRGN);

impl Region {
    fn new(handle: HRGN) -> Result<Self, &'static str> {
        if handle.is_invalid() {
            return Err("Cannot allocate a tile region");
        }
        Ok(Self(handle))
    }

    fn rect(width: i32, height: i32) -> Result<Self, &'static str> {
        // SAFETY: An independent GDI region, including the empty accumulator.
        Self::new(unsafe { CreateRectRgn(0, 0, width, height) })
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: Only owned regions reach Drop.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

fn build(rects: &[Tile], width: i32, height: i32) -> Result<Option<Region>, &'static str> {
    if rects.is_empty() || width <= 0 || height <= 0 {
        return Ok(None);
    }
    if rects.len() > MAX_TILES || width > LIMIT || height > LIMIT {
        return Err("Invalid panel bounds or tile count");
    }
    let union = Region::rect(0, 0)?;
    for &[x, y, w, h, radius] in rects {
        if !(-LIMIT..=LIMIT).contains(&x)
            || !(-LIMIT..=LIMIT).contains(&y)
            || !(1..=LIMIT).contains(&w)
            || !(1..=LIMIT).contains(&h)
            || !(0..=LIMIT).contains(&radius)
        {
            return Err("Invalid tile geometry");
        }
        if x >= width || y >= height || x + w <= 0 || y + h <= 0 {
            continue;
        }
        let d = (radius * 2).min(w).min(h);
        // SAFETY: All coordinates are bounded before addition. GDI allows
        // the destination of CombineRgn to be one of its sources.
        unsafe {
            let tile = Region::new(if d == 0 {
                CreateRectRgn(x, y, x + w, y + h)
            } else {
                // Unlike CreateRectRgn, GDI rounds inside the last pixel.
                // Advance both edges to preserve the measured CSS footprint.
                CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, d, d)
            })?;
            if CombineRgn(Some(union.0), Some(union.0), Some(tile.0), RGN_OR) == RGN_ERROR {
                return Err("Cannot merge panel tiles");
            }
        }
    }
    // Clip once after rounding so scrolling never invents rounded corners.
    let clip = Region::rect(width, height)?;
    // SAFETY: Both regions are owned until this operation completes.
    match unsafe { CombineRgn(Some(union.0), Some(union.0), Some(clip.0), RGN_AND) } {
        RGN_ERROR => Err("Cannot clip panel tiles"),
        NULLREGION => Ok(None),
        _ => Ok(Some(union)),
    }
}

fn layout(hwnd: HWND, rects: &[Tile]) -> Result<Option<Region>, &'static str> {
    if rects.is_empty() {
        return Ok(None);
    }
    let mut client = RECT::default();
    let mut outer = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: The caller owns a live window. These are stack output buffers.
    unsafe {
        GetClientRect(hwnd, &mut client).map_err(|_| "Cannot read panel bounds")?;
        let Some(region) = build(rects, client.right, client.bottom)? else {
            return Ok(None);
        };
        // SetWindowRgn uses the outer window origin. A borderless HWND may
        // still have a non-client inset at certain DPI or shadow settings.
        GetWindowRect(hwnd, &mut outer).map_err(|_| "Cannot read window bounds")?;
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return Err("Cannot locate panel origin");
        }
        let (dx, dy) = (origin.x - outer.left, origin.y - outer.top);
        if (dx != 0 || dy != 0) && OffsetRgn(region.0, dx, dy) == RGN_ERROR {
            return Err("Cannot position tile region");
        }
        Ok(Some(region))
    }
}

fn apply(hwnd: HWND, rects: &[Tile]) -> Result<bool, &'static str> {
    let previous = Region::rect(0, 0)?;
    // SAFETY: GetWindowRgn fills an independent copy. No prior region is
    // reported as RGN_ERROR when switching from an ordinary panel.
    let shaped = unsafe { GetWindowRgn(hwnd, previous.0) != RGN_ERROR };
    let next = layout(hwnd, rects);
    // SAFETY: Center owns hwnd. On success Windows owns the new region,
    // otherwise every temporary handle is released by its guard.
    unsafe {
        match next {
            Ok(Some(region)) => {
                if shaped && EqualRgn(previous.0, region.0).as_bool() {
                    return Ok(false);
                }
                if SetWindowRgn(hwnd, Some(region.0), true) == 0 {
                    return Err("Cannot apply panel tiles");
                }
                std::mem::forget(region);
                Ok(true)
            }
            other => {
                // Never leave stale input holes when switching pages or
                // when a malformed layout or a scroll has no usable tiles.
                if shaped && SetWindowRgn(hwnd, None, true) == 0 {
                    return Err("Cannot clear panel tiles");
                }
                other.map(|_| shaped)
            }
        }
    }
}

#[tauri::command]
pub fn center_surfaces(window: tauri::WebviewWindow, rects: Vec<[i32; 5]>) -> Result<(), String> {
    if window.label() != "center" {
        return Err("Invalid panel".into());
    }
    let handle = window.hwnd().map_err(|error| error.to_string())?;
    apply(HWND(handle.0), &rects)
        .map(|_| ())
        .map_err(str::to_owned)
}

#[cfg(test)]
mod tests;
