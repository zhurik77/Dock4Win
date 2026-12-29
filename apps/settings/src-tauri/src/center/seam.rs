//! Match the real, per-display native notch. The window properties only carry
//! bounded pixel offsets. The webview never accepts a foreign window handle.
use muelle_shell::system;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{WebviewWindow, WindowEvent};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, POINT, RECT, WPARAM},
        UI::WindowsAndMessaging::{
            FindWindowExW, GetCursorPos, GetForegroundWindow, GetPropW, GetWindowRect,
            IsWindowVisible, PostMessageW, RemovePropW, SetPropW, WM_APP,
        },
    },
    core::{PCWSTR, w},
};

const JOIN: u32 = WM_APP + 57;
const OWNER: PCWSTR = w!("Dock4Win.Nook");
static REVISION: AtomicU64 = AtomicU64::new(0);
type Bounds = (i32, i32, i32, i32);

pub(super) fn decode(bar: RECT, height: i32, a: isize, b: isize) -> Option<(i32, i32, i32)> {
    let a = i32::try_from(a).ok()?.checked_sub(1)?;
    let b = i32::try_from(b).ok()?.checked_sub(1)?;
    if a < 0 || b <= a || b > bar.right.checked_sub(bar.left)? {
        return None;
    }
    Some((
        bar.left.checked_add(a)?,
        bar.top.checked_add(height)?,
        b - a,
    ))
}

pub(super) fn contains((x, y, w, h): Bounds, strip: i32, (px, py): (i32, i32)) -> bool {
    (x..x + w).contains(&px) && (y - strip..y + h).contains(&py)
}

pub(super) struct Join {
    bar: isize,
    strip: i32,
    pub bounds: Bounds,
}

fn anchor(hwnd: HWND, display: &system::Monitor, h: i32) -> Option<Join> {
    let mut bar = RECT::default();
    let scale = display.scale;
    let strip = (28. * scale).round() as i32;
    // SAFETY: Read only window geometry and scalar offsets, never dereference properties.
    let (a, b) = unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        GetWindowRect(hwnd, &mut bar).ok()?;
        (
            GetPropW(hwnd, w!("Dock4Win.NookLeft")),
            GetPropW(hwnd, w!("Dock4Win.NookRight")),
        )
    };
    if bar.left != display.screen.left
        || bar.right != display.screen.right
        || (bar.top - display.screen.top).abs() > 1
    {
        return None;
    }
    let (x, y, w) = decode(bar, strip, a.0 as isize, b.0 as isize)?;
    if w < (300. * scale) as i32 || w > (1024. * scale) as i32 || y >= display.work_bottom {
        return None;
    }
    Some(Join {
        bar: hwnd.0 as isize,
        strip,
        bounds: (x, y, w, h.min(display.work_bottom - y)),
    })
}

pub(super) fn find(display: &system::Monitor, h: i32, merged: bool) -> Option<Join> {
    for class in [w!("MuelleMenuBar"), w!("MuelleMenuBarMirror")] {
        let mut last = None;
        for _ in 0..64 {
            // SAFETY: class names are static; the next HWND is validated in anchor.
            let Ok(hwnd) = (unsafe { FindWindowExW(None, last, class, PCWSTR::null()) }) else {
                break;
            };
            if let Some(join) = anchor(hwnd, display, h) {
                if !merged {
                    let (x, y, w, height) = join.bounds;
                    let gap = (7. * display.scale).round() as i32;
                    return Some(Join {
                        strip: join.strip + gap,
                        bounds: (
                            x,
                            y + gap,
                            w,
                            height.min(display.work_bottom - y - gap).max(1),
                        ),
                        ..join
                    });
                }
                return Some(join);
            }
            last = Some(hwnd);
        }
    }
    None
}

fn notify(bar: isize, panel: usize) {
    // SAFETY: value-only notification. If the bar exited there is nothing to attach.
    unsafe {
        let _ = PostMessageW(Some(HWND(bar as _)), JOIN, WPARAM(panel), LPARAM(0));
    }
}

pub(super) fn disconnect(window: &WebviewWindow) {
    REVISION.fetch_add(1, Ordering::AcqRel);
    if let Ok(handle) = window.hwnd() {
        let hwnd = HWND(handle.0);
        // SAFETY: this property belongs only to our own Center HWND.
        if let Ok(bar) = unsafe { RemovePropW(hwnd, OWNER) } {
            notify(bar.0 as isize, 0);
        }
    }
}

pub(super) fn connect(window: &WebviewWindow, join: Join, hover: bool) -> Result<(), String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let revision = REVISION.fetch_add(1, Ordering::AcqRel) + 1;
    let bar = join.bar;
    // SAFETY: OWNER stores the numeric identity of the attached menu, no pointers to data.
    unsafe { SetPropW(HWND(handle as _), OWNER, Some(HANDLE(bar as _))) }
        .map_err(|e| e.to_string())?;
    notify(bar, handle as usize);
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed)
            && REVISION
                .compare_exchange(revision, revision + 1, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
        {
            notify(bar, 0);
        }
    });
    if hover {
        let window = window.clone();
        std::thread::Builder::new()
            .name("nook-hover".into())
            .spawn(move || watch(window, handle, join, revision))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Stop polling on interaction. A clicked panel is pinned until blur/Escape.
// Recheck identity on the UI thread after the grace period so a quick click
// or a navigation request always wins over a delayed leave.
fn watch(window: WebviewWindow, handle: isize, join: Join, revision: u64) {
    let mut outside = 0;
    while REVISION.load(Ordering::Acquire) == revision {
        std::thread::sleep(Duration::from_millis(85));
        let mut point = POINT::default();
        // SAFETY: only reading focus and pointer location.
        unsafe {
            if GetForegroundWindow().0 as isize == handle {
                return;
            }
            if GetCursorPos(&mut point).is_err() {
                continue;
            }
        }
        if contains(join.bounds, join.strip, (point.x, point.y)) {
            outside = 0;
            continue;
        }
        outside += 1;
        if outside < 3 {
            continue;
        }
        let current = window.clone();
        let _ = window.run_on_main_thread(move || {
            // SAFETY: user focus wins over a background dismiss.
            if REVISION.load(Ordering::Acquire) == revision
                && unsafe { GetForegroundWindow().0 as isize } != handle
            {
                let _ = current.close();
            }
        });
        return;
    }
}
