#![allow(clippy::unwrap_used)]
use super::*;
const NOW: u64 = 1_798_028_800;

fn quota(used: u8, minutes: u64) -> Limit {
    Limit {
        used,
        minutes,
        reset: Some(NOW + 3601),
    }
}

fn reading(limits: Vec<Limit>) -> Usage {
    Usage::from_reading(Reading {
        observed_at: NOW,
        limits,
        session_tokens: Some(121_567),
    })
    .unwrap()
}

#[test]
fn actual_weekly_primary_does_not_assume_a_five_hour_limit() {
    let usage = reading(vec![quota(91, 10080)]);
    assert_eq!(usage.compact(), "Codex 91%");
    assert_eq!(usage.percent(), Some(91));
    assert!(usage.describe(true, NOW).contains("7 д"));
    assert!(usage.describe(false, NOW).contains("7 d"));
    assert!(usage.describe(false, NOW).contains("1 h 1 min"));
}

#[test]
fn both_windows_keep_their_own_percent_and_duration() {
    let usage = reading(vec![quota(21, 300), quota(55, 10080)]);
    assert_eq!(usage.compact(), "Codex 21%");
    assert!(usage.describe(false, NOW).contains("5 h"));
    assert!(usage.describe(true, NOW).contains("55%"));
}

#[test]
fn no_rate_limit_uses_explicit_session_units() {
    let usage = reading(Vec::new());
    assert_eq!(usage.compact(), "Codex 121k tok");
    assert_eq!(usage.percent(), None);
    assert!(usage.tooltip(true).contains("121567"));
    assert!(usage.tooltip(false).contains("session"));
    for (n, expected) in [(0, "0"), (999, "999"), (1000, "1k"), (1_234_567, "1.2M")] {
        assert_eq!(format_tokens(n), expected);
    }
}

#[test]
#[ignore = "Creates a hidden DirectComposition bar with synthetic usage"]
fn native_notch_owns_one_opaque_row_with_or_without_music() -> anyhow::Result<()> {
    use crate::{
        gfx::Gfx,
        media::Track,
        menubar::{Action, MenuBar, MenuBarWidgets, island::IslandGeometry},
    };
    use anyhow::Context;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    // SAFETY: The dispatcher remains on its owning test thread until the bar drops.
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let mut bar = MenuBar::create(&gfx, false, false, true, MenuBarWidgets::default())?;
    bar.set_visible(false)?;
    let mut look = bar.look.clone().context("initial look")?;
    look.widgets.ultimate = true;
    look.widgets.island = true;
    look.widgets.nook = true;
    look.widgets.plugins = true;
    look.widgets.system_monitor = true;
    look.screen.left = 0;
    look.active_providers = Default::default();
    look.monitor = Some(["CPU 100%", "RAM 96%", "↑ 123 MB/s", "↓ 999 KB/s"].map(str::to_owned));
    look.codex = Some(reading(vec![quota(91, 10080)]));
    for scale in [1., 1.25, 1.5, 2.] {
        look.scale = scale;
        look.screen.right = (1920. * scale) as i32;
        for music in [false, true] {
            look.track = music.then(Track::test_fixture);
            for light in [false, true] {
                look.light = light;
                bar.apply_look(&gfx, look.clone())?;
                let area = bar.triggers_span;
                assert!(area.width() > 420. * scale);
                assert!(!IslandGeometry::compact(area, &look).light);
                let mut standalone = look.clone();
                standalone.widgets.nook = false;
                standalone.widgets.island_style = muelle_config::IslandStyle::Notch;
                assert!(!IslandGeometry::compact(area, &standalone).light);
                standalone.widgets.island_style = muelle_config::IslandStyle::Bubble;
                assert_eq!(IslandGeometry::compact(area, &standalone).light, light);
                assert!(bar.codex_span.width() > 0. && bar.codex_span.right <= area.right);
                let mut zones = bar.zones.iter().filter(|z| z.2 == Action::Ultimate("nook"));
                let zone = zones.next().context("one shared hit area")?;
                assert!(zones.next().is_none());
                assert_eq!((zone.0, zone.1), (area.left, area.right));
                assert!(!bar.zones.iter().any(|z| z.2 == Action::Ultimate("control")));
            }
        }
    }
    Ok(())
}
