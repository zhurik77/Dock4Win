use super::*;
use anyhow::Context;
use muelle_config::NookStyle;

fn unified() -> MenuBarWidgets {
    MenuBarWidgets {
        ultimate: true,
        nook: true,
        island: true,
        system_monitor: true,
        island_hover_expand: true,
        ..Default::default()
    }
}

#[test]
#[ignore = "Hidden native compositor with synthetic monitor samples"]
fn native_notch_updates_readings_without_rebuilding_the_menu() -> Result<()> {
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
    struct Ole;
    impl Drop for Ole {
        fn drop(&mut self) {
            // SAFETY: Balanced below on this same test thread.
            unsafe { OleUninitialize() };
        }
    }
    // SAFETY: This fixture owns all the drag targets on the thread.
    unsafe { OleInitialize(None)? };
    let _ole = Ole;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    // SAFETY: All composition objects are dropped before this thread's queue.
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let mut bar = MenuBar::create(&gfx, false, false, true, unified())?;
    bar.set_visible(false)?;
    let mut look = bar.look.clone().context("initial look")?;
    look.track = Some(crate::media::Track::test_fixture());
    look.tray = Default::default();
    look.active_providers = Default::default();
    look.screen.left = 0;
    let sample = |n: u32| {
        [
            format!("CPU {n}%"),
            "RAM 58%".into(),
            "↑ 0 KB/s".into(),
            format!("↓ {} MB/s", n * 3),
        ]
    };
    for (width, scale, style) in [
        (2240., 1.25, NookStyle::Full),
        (1240., 1.5, NookStyle::Compact),
        (980., 1., NookStyle::Full),
    ] {
        look.widgets.nook_style = style;
        look.scale = scale;
        look.screen.right = (width * scale) as i32;
        look.monitor = Some(sample(0));
        bar.apply_look(&gfx, look.clone())?;
        if width == 2240. {
            assert_eq!(bar.metrics.len(), 4);
            let cpu = bar.metrics[0].brush()?;
            let memory = bar.metrics[1].brush()?;
            bar.present_monitor(&gfx, Some(sample(99)))?;
            assert_ne!(cpu, bar.metrics[0].brush()?, "new CPU artwork");
            assert_eq!(memory, bar.metrics[1].brush()?, "unchanged RAM artwork");
        }
        let start = std::time::Instant::now();
        let mut builds = 0;
        let original = bar.triggers_span;
        for n in 1..=30 {
            let before = bar.layers.foreground()?;
            bar.present_monitor(&gfx, Some(sample(n)))?;
            builds += usize::from(before != bar.layers.foreground()?);
            assert_eq!(
                bar.look.as_ref().and_then(|l| l.monitor.as_ref()),
                Some(&sample(n))
            );
            assert!(bar.triggers_span == original);
        }
        eprintln!(
            "{width} @ {scale}: 30 monitor ticks, {builds} rebuilds, {:?}",
            start.elapsed()
        );
        assert_eq!(builds, 0);
        let root = bar.layers.foreground()?;
        bar.present_monitor(&gfx, None)?;
        assert_ne!(root, bar.layers.foreground()?, "layout changed");
    }
    look.screen = muelle_shell::system::primary_monitor()
        .context("display")?
        .screen;
    look.monitor = Some(sample(1));
    let mut copy = MenuBar::create_mirror(&gfx, look.screen, true, look.widgets)?;
    copy.set_visible(false)?;
    bar.mirrors.push(copy);
    bar.apply_look(&gfx, look)?;
    let previous = bar.mirrors[0].layers.foreground()?;
    bar.present_monitor(&gfx, Some(sample(2)))?;
    assert_eq!(previous, bar.mirrors[0].layers.foreground()?);
    bar.mirrors[0].refresh(&gfx)?;
    assert_eq!(
        bar.mirrors[0]
            .look
            .as_ref()
            .and_then(|l| l.monitor.as_ref()),
        Some(&sample(2))
    );
    // Simulate revealing the copy without actually showing the test window.
    bar.mirrors[0].visible = true;
    bar.mirrors[0].revealed = true;
    bar.sync_monitor();
    assert!(bar.monitor.is_some() && bar.mirrors[0].monitor.is_none());
    bar.mirrors[0].visible = false;
    bar.sync_monitor();
    assert!(bar.monitor.is_none());
    Ok(())
}

#[test]
fn inactive_nook_does_not_override_music_or_monitor_settings() {
    let active = MenuBarWidgets {
        nook_style: NookStyle::Minimal,
        ..unified()
    };
    assert!(active.nook_active());
    assert_eq!(active.monitor_columns(), 0);
    for widgets in [
        MenuBarWidgets {
            ultimate: false,
            ..active
        },
        MenuBarWidgets {
            island: false,
            ..active
        },
        MenuBarWidgets {
            nook: false,
            ..active
        },
        MenuBarWidgets {
            island_style: IslandStyle::Bubble,
            ..active
        },
    ] {
        assert!(!widgets.nook_active());
        assert_eq!(widgets.monitor_columns(), 4);
    }
    assert_eq!(unified().monitor_columns(), 4);
    assert_eq!(
        MenuBarWidgets {
            nook_style: NookStyle::Compact,
            ..unified()
        }
        .monitor_columns(),
        2
    );
}

#[test]
fn merging_affects_only_the_notch_flyout() {
    let merged = MenuBarWidgets {
        island_merged: true,
        ..unified()
    };
    assert!(preview::attaches("nook", merged));
    assert!(!preview::attaches("windows", merged));
    assert!(!preview::attaches("nook", unified()));
    let panel = Some(Island::Preview("nook"));
    for scale in [1., 1.25, 1.5, 2.] {
        let height = (HEIGHT * scale).round();
        assert_eq!(preview::mask_height(None, merged, height, scale), height);
        assert_eq!(
            preview::mask_height(panel, unified(), height, scale),
            height
        );
        assert_eq!(
            preview::mask_height(Some(Island::Music), merged, height, scale),
            height
        );
        let joined = preview::mask_height(panel, merged, height, scale);
        assert!(
            joined >= height + 22. * scale && joined < height + preview::height("nook") * scale
        );
    }
}

#[test]
fn ai_meter_click_stays_within_its_own_segment() {
    let span = Span {
        left: 158.,
        right: 303.,
    };
    let hit = notch::meter_hit(span, 35.);
    assert!(matches!(hit.action, IslandAction::Open("nook-ai")));
    assert!(hit.at(158., 0.) && hit.at(302., 34.));
    assert!(!hit.at(157., 1.) && !hit.at(303., 12.) && !hit.at(200., 35.));
}

#[test]
fn ai_border_is_only_effective_on_separate_capsules() {
    let saved = MenuBarWidgets {
        usage_separate: true,
        usage_grouping: UsageGrouping::Capsules,
        usage_gauge: UsageGauge::Border,
        ..unified()
    };
    assert_eq!(saved.effective_gauge(), UsageGauge::Border);
    for widgets in [
        MenuBarWidgets {
            usage_separate: false,
            ..saved
        },
        MenuBarWidgets {
            usage_grouping: UsageGrouping::Together,
            ..saved
        },
    ] {
        assert_eq!(widgets.effective_gauge(), UsageGauge::Classic);
        assert_eq!(widgets.usage_gauge, UsageGauge::Border);
    }
}

#[test]
#[ignore = "Hidden native bar with synthetic settings and media, no provider or audio reader"]
fn native_nook_live_settings_keep_menus_and_refresh_hit_targets() -> Result<()> {
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    // SAFETY: Own the queue for the life of this test's compositor.
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let mut bar = MenuBar::create(&gfx, false, false, true, unified())?;
    bar.set_visible(false)?;
    let mut look = bar.look.clone().context("initial look")?;
    look.track = None;
    look.monitor = Some(["CPU 42%", "RAM 73%", "↑ 2 MB/s", "↓ 3 MB/s"].map(str::to_owned));
    look.active_providers = Default::default();
    look.tray = Default::default();
    look.accessories = [None; 3];
    look.screen.left = 0;
    look.app_name = "Explorer".into();
    look.language = Language::En;
    for scale in [1., 1.25, 1.5, 2.] {
        look.scale = scale;
        look.screen.right = (2240. * scale) as i32;
        let mid = look.screen.right as f32 / 2.;
        for position in [
            IslandPosition::Left,
            IslandPosition::Center,
            IslandPosition::Right,
        ] {
            look.widgets.island_position = position;
            let mut last = 0.;
            for style in [NookStyle::Minimal, NookStyle::Compact, NookStyle::Full] {
                look.widgets.nook_style = style;
                bar.apply_look(&gfx, look.clone())?;
                let span = bar.triggers_span;
                assert!(span.width() > last);
                last = span.width();
                match position {
                    IslandPosition::Left => assert!(span.right < mid),
                    IslandPosition::Right => assert!(span.left > mid),
                    _ => assert!(((span.left + span.right) / 2. - mid).abs() <= 1.),
                }
                for target in ["windows", "mission", "spaces", "settings"] {
                    let zone = bar
                        .zones
                        .iter()
                        .find(|zone| zone.2 == Action::Ultimate(target))
                        .context("missing title")?;
                    assert!(zone.1 <= span.left || zone.0 >= span.right);
                }
            }
        }
    }
    look.widgets.island_position = IslandPosition::Center;
    look.track = Some(Track::test_fixture());
    look.widgets.music_visualizer = true;
    look.widgets.audio_spectrum = true;
    bar.apply_look(&gfx, look.clone())?;
    assert_eq!(bar.music_bars.len(), 12);
    let active = bar
        .island_hits
        .iter()
        .find(|hit| matches!(hit.action, IslandAction::Toggle(Island::Music)))
        .context("music target")?;
    let point = POINT {
        x: ((active.bounds.0 + active.bounds.2) / 2.) as i32,
        y: bar.bounds.top + 10,
    };
    bar.island_hover_expand_at(&gfx, Island::Music, point)?;
    assert_eq!(bar.panel, Some(Island::Music));
    let mut disabled = bar.look.clone().context("open player")?;
    disabled.widgets.island_hover_expand = false;
    bar.apply_look(&gfx, disabled.clone())?;
    assert_eq!(bar.panel, None, "hovered player closed");
    disabled.panel = Some(Island::Music);
    bar.apply_look(&gfx, disabled)?;
    assert_eq!(bar.panel, Some(Island::Music), "click remains available");
    let mut mirror = MenuBar::create_mirror(&gfx, look.screen, true, look.widgets)?;
    mirror.set_visible(false)?;
    mirror.mirror.as_mut().context("copy")?.source = Some(look.clone());
    mirror.panel = Some(Island::Music);
    mirror.library_open = true;
    mirror.refresh(&gfx)?;
    assert!(
        mirror
            .look
            .as_ref()
            .is_some_and(|rendered| rendered.library_open)
    );
    bar.usage_anchors.push((Provider::Codex, 1));
    look.widgets.music_visualizer = false;
    look.widgets.island_style = IslandStyle::Bubble;
    bar.apply_look(&gfx, look.clone())?;
    assert!(bar.music_bars.is_empty());
    assert!(bar.usage_anchors.is_empty());
    assert!(
        !bar.zones
            .iter()
            .any(|zone| zone.2 == Action::Ultimate("nook"))
    );
    look.track = None;
    bar.apply_look(&gfx, look)?;
    assert!(
        !bar.zones
            .iter()
            .any(|zone| zone.2 == Action::Ultimate("nook"))
    );
    Ok(())
}
