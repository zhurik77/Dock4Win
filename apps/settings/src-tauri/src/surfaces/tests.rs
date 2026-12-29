use super::*;
use windows::Win32::{
    Graphics::Gdi::PtInRegion,
    UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
};
use windows::core::w;

#[test]
fn disjoint_islands_preserve_gaps_and_round_corners() -> Result<(), &'static str> {
    let tiles = [
        [10, 10, 80, 60, 16],
        [100, 10, 35, 60, 8],
        [132, 20, 40, 30, 0],
    ];
    let r = build(&tiles, 160, 80)?.ok_or("missing tiles")?;
    let inside = |x, y| unsafe { PtInRegion(r.0, x, y).as_bool() };
    assert!(inside(45, 37) && inside(116, 35) && inside(134, 30));
    assert!(inside(89, 37) && inside(45, 69));
    assert!(!inside(90, 37) && !inside(45, 70));
    assert!(!inside(10, 10) && !inside(95, 30));
    assert!(inside(159, 30) && !inside(160, 30));
    Ok(())
}

#[test]
fn scrolled_tiles_are_cut_after_rounding_the_original_shape() -> Result<(), &'static str> {
    let r = build(&[[-15, -20, 70, 60, 20], [350, 16, 20, 20, 2]], 40, 35)?
        .ok_or("top edge clipped")?;
    let inside = |x, y| unsafe { PtInRegion(r.0, x, y).as_bool() };
    assert!(inside(0, 0) && inside(39, 34));
    assert!(!inside(-1, 0) && !inside(40, 20) && !inside(10, 35));
    Ok(())
}

#[test]
fn empty_or_invisible_shapes_never_create_an_empty_input_region() -> Result<(), &'static str> {
    assert!(build(&[], 300, 180)?.is_none());
    assert!(build(&[[0, -40, 40, 40, 8]], 300, 180)?.is_none());
    assert!(build(&[[-39, -39, 40, 40, 20]], 300, 180)?.is_none());
    assert!(build(&[[0, 0, 50, 50, 5]], 0, 180)?.is_none());
    assert!(build(&[[0, 0, 20, 20, 3]; 33], 220, 180).is_err());
    for bad in [
        [i32::MIN, 0, 20, 20, 0],
        [1, 1, i32::MAX, 20, 2],
        [0, 1, 10, 20, -1],
    ] {
        assert!(build(&[bad], 220, 180).is_err());
    }
    Ok(())
}

#[test]
fn hidden_window_applies_once_and_recovers_after_invalid_input() -> Result<(), &'static str> {
    // SAFETY: An invisible built-in window, created and destroyed on this thread.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!(""),
            WS_POPUP,
            0,
            0,
            360,
            240,
            None,
            None,
            None,
            None,
        )
    }
    .map_err(|_| "test window")?;
    struct TestWindow(HWND);
    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: The guard is the only owner of the test window.
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
    let _window = TestWindow(hwnd);
    let tiles = [[0, 0, 125, 70, 10], [140, 0, 125, 70, 10]];
    assert!(apply(hwnd, &tiles)?);
    assert!(!apply(hwnd, &tiles)?);
    assert!(apply(hwnd, &[[0, 0, i32::MAX, 70, 0]]).is_err());
    assert!(!apply(hwnd, &[])?);
    assert!(apply(hwnd, &tiles)?);
    assert!(apply(hwnd, &[[0, -240, 40, 50, 0]])?);
    assert!(apply(hwnd, &tiles)?);
    assert!(apply(hwnd, &[])?);
    Ok(())
}
