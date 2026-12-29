use super::*;

#[test]
fn hover_opens_without_activation_and_keeps_the_native_row_at_all_scales() {
    let app: tauri::utils::config::Config =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    assert!(valid("nook-hover"));
    assert!(!panel_config(&app.app.windows[0], "nook-hover").focus);
    assert!(!valid("nook-hover--extra"));
    for (width, height) in [(1920, 28), (3072, 35), (3840, 42)] {
        let left = -width;
        let bar = windows::Win32::Foundation::RECT {
            left,
            top: -900,
            right: 0,
            bottom: -900 + height,
        };
        let y = bar.top + height;
        let rect = seam::decode(bar, height, 401, 1031).unwrap();
        assert_eq!(rect, (left + 400, y, 630));
        assert!(seam::decode(bar, height, 0, 1000).is_none());
        assert!(seam::decode(bar, height, 450, 450).is_none());
        assert!(seam::decode(bar, height, 10, isize::MAX).is_none());
        assert!(seam::decode(bar, height, 10, width as isize + 10).is_none());
    }
}

#[test]
fn hover_stays_open_across_the_join_and_closes_after_leaving() {
    let panel = (120, 35, 550, 418);
    assert!(seam::contains(panel, 35, (125, 0)));
    assert!(seam::contains(panel, 35, (300, 34)));
    assert!(seam::contains(panel, 35, (300, 35)));
    assert!(seam::contains(panel, 35, (669, 452)));
    assert!(!seam::contains(panel, 35, (670, 452)));
    assert!(!seam::contains(panel, 35, (119, 3)));
    assert!(!seam::contains(panel, 35, (120, 453)));
}

#[test]
fn center_has_no_window_wide_material_even_with_acrylic_settings() {
    let app: tauri::utils::config::Config =
        serde_json::from_str(include_str!("../../tauri.conf.json")).expect("application config");
    let main = &app.app.windows[0];
    assert!(main.window_effects.is_some());
    for page in ["control", "notifications", "nook", "wifi", "nook-files"] {
        let panel = panel_config(main, page);
        assert!(panel.transparent && !panel.shadow);
        assert!(panel.window_effects.is_none());
        assert_eq!(panel.label, "center");
        assert_eq!(panel.focus, page != "nook-files");
    }
    assert!(main.window_effects.is_some() && main.shadow);
}

#[test]
fn nook_is_centered_on_the_selected_monitor() {
    let m = system::Monitor {
        screen: windows::Win32::Foundation::RECT {
            left: -1600,
            top: -900,
            right: 0,
            bottom: 0,
        },
        work_left: -1600,
        work_top: -864,
        work_right: 0,
        work_bottom: -60,
        scale: 1.25,
    };
    use muelle_config::IslandPosition::*;
    let (x, y, w, h) = nook_bounds(&m, Center, None);
    assert!((2 * x + w + 1600).abs() <= 1);
    assert!(y >= -870 && y + h <= -60);
    assert!(valid("nook"));
    assert!(valid("nook-media"));
    assert!(valid("nook-ai"));
    assert!(!valid("nook-ai?cmd=unsafe"));
    assert_eq!(nook_bounds(&m, Auto, None), (x, y, w, h));
    let left = nook_bounds(&m, Left, Some((-1590, -891)));
    let right = nook_bounds(&m, Right, Some((-10, -891)));
    assert!(left.0 >= m.work_left && left.0 < x && right.0 > x && right.0 + w <= m.work_right);
    assert_eq!(
        nook_bounds(&m, Right, Some((-1500, -350))),
        nook_bounds(&m, Right, None)
    );
    let narrow = system::Monitor {
        work_left: -320,
        ..m
    };
    assert_eq!(nook_bounds(&narrow, Left, None).2, 320);
    assert!(!valid("nook-media?file=unsafe"));
}

#[test]
fn page_requests_are_allowlisted() {
    for name in [
        "control",
        "bluetooth",
        "wifi",
        "windows",
        "notifications",
        "plugins",
        "spaces",
        "settings",
    ] {
        assert!(valid(name));
    }
    for name in [
        "",
        "file://secret",
        "windows?x",
        "../",
        "control\n",
        "wifi?join=1",
        "bluetooth?pair=1",
    ] {
        assert!(!valid(name));
    }
}

#[test]
fn sidebar_tracks_the_work_area_below_the_bar_at_every_scale() {
    for (scale, gap) in [(1.0, 8), (1.25, 10), (1.5, 12), (2.0, 16)] {
        let m = system::Monitor {
            screen: windows::Win32::Foundation::RECT {
                left: -1536,
                top: -2160,
                right: 0,
                bottom: 0,
            },
            work_left: -1536,
            work_top: -2040,
            work_right: -40,
            work_bottom: -80,
            scale,
        };
        let (x, y, w, h) = bounds(&m);
        assert_eq!(y, m.work_top + gap);
        assert_eq!(y + h, m.work_bottom - gap);
        assert_eq!(x + w, m.work_right - gap);
        assert_eq!(w, (420.0 * scale).round() as i32);
        let (_, _, _, nook_h) = nook_bounds(&m, muelle_config::IslandPosition::Center, None);
        assert_eq!(nook_h, (334.0 * scale).round() as i32);
    }
}

#[test]
fn placement_fits_small_and_negative_coordinate_displays() {
    let m = system::Monitor {
        screen: Default::default(),
        work_left: -900,
        work_top: 45,
        work_right: 0,
        work_bottom: 624,
        scale: 1.5,
    };
    let (x, y, w, h) = bounds(&m);
    assert!(x >= -900 && x + w <= 0);
    assert!(y >= 45 && y + h <= 624);
    assert_eq!(w, 630);
    assert!(h > 510);
}

#[test]
fn reject_invalid_audio_and_non_system_actions() {
    assert!(!valid_audio(Some(101), false));
    assert!(!valid_audio(Some(0), true));
    assert!(valid_audio(Some(100), false));
    assert!(valid_audio(None, true));
    assert!(action("https://example.com").is_err());
    assert!(action("ms-settings:anything").is_err());
}
