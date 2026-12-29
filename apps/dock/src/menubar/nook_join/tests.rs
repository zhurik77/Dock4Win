use super::*;
use muelle_config::IslandPosition::{Center, Left, Right};

fn bounds(left: f32, right: f32) -> Span {
    Span { left, right }
}

#[test]
fn expanded_edges_follow_the_shoulders_and_available_space() {
    let room = bounds(100., 1600.);
    let strip = bounds(561., 1139.);
    assert_eq!(body(strip, room, Center, 1.25), (575, 1125));
    assert_eq!(body(bounds(440., 1260.), room, Center, 1.25), (455, 1245));
    assert_eq!(body(bounds(100., 280.), room, Left, 1.), (112, 552));
    assert_eq!(body(bounds(1500., 1600.), room, Right, 1.), (1148, 1588));
    assert_eq!(
        body(bounds(100., 180.), bounds(100., 500.), Center, 1.),
        (112, 488)
    );
}

#[test]
fn narrow_bars_retain_the_native_preview() {
    let mut join = Join::default();
    assert!(!join.fits(1.25));
    join.published = Some((50, 424));
    assert!(!join.fits(1.25));
    join.published = Some((50, 425));
    assert!(join.fits(1.25));
}

#[test]
fn dwell_triggers_once_per_visit_and_does_not_replace_an_open_panel() {
    let mut join = Join::default();
    assert!(join.begin_hover());
    assert!(!join.begin_hover());
    join.leave();
    assert!(join.begin_hover());
    join.leave();
    join.panel = HWND(4usize as _);
    assert!(!join.begin_hover());
}

#[test]
fn live_window_properties_are_scoped_to_one_bar_and_removed_on_clear() -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SW_SHOWNOACTIVATE, ShowWindow, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_POPUP,
    };
    // SAFETY: Own two non-activating offscreen test windows and release both.
    unsafe {
        let create = || {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!(""),
                WS_POPUP,
                -32000,
                -32000,
                25,
                30,
                None,
                None,
                None,
                None,
            )
        };
        let bar = create()?;
        let panel = create()?;
        let mut state = Join::default();
        state.publish(bar, (0, 575))?;
        assert_eq!(GetPropW(bar, LEFT).0 as usize, 1);
        assert_eq!(GetPropW(bar, RIGHT).0 as usize, 576);
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
        assert!(rect(panel, bar).is_none());
        SetPropW(panel, w!("Dock4Win.Nook"), Some(HANDLE(bar.0)))?;
        assert!(rect(panel, panel).is_none());
        assert!(rect(panel, bar).is_some());
        state.clear(bar);
        assert!(GetPropW(bar, LEFT).0.is_null());
        assert!(GetPropW(bar, RIGHT).0.is_null());
        RemovePropW(panel, w!("Dock4Win.Nook"))?;
        DestroyWindow(panel)?;
        DestroyWindow(bar)?;
    }
    Ok(())
}
