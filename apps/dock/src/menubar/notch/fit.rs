//! Widths in physical pixels. Preserve whole pairs when the notch contracts.

pub const SYSTEM: f32 = 144.;
pub const NETWORK: f32 = 160.;
const STACK_SYSTEM: f32 = 82.;
const STACK_NETWORK: f32 = 92.;
pub const METER: f32 = 116.;
pub const PAD: f32 = 13.;

#[derive(Clone, Copy, Default)]
pub struct Fit {
    pub width: f32,
    pub count: usize,
    pub codex: bool,
    pub stacked: bool,
}

impl Fit {
    pub fn pair_widths(self) -> [f32; 2] {
        if self.stacked {
            [STACK_SYSTEM, STACK_NETWORK]
        } else {
            [SYSTEM, NETWORK]
        }
    }
}

// Keep the artwork and a usable player target. Trade title space only when
// the saved pixels actually buy a quota or a complete system/network pair.
pub fn music_budget(room: f32, music: f32, max_count: usize, codex: bool, scale: f32) -> f32 {
    let px = |n: f32| (n * scale).round();
    let meter = if codex { px(METER) } else { 0. };
    let floor = px(100.);
    for (count, slots) in [
        (4, px(STACK_SYSTEM) + px(STACK_NETWORK)),
        (2, px(STACK_SYSTEM)),
        (0, 0.),
    ] {
        if max_count < count || (count == 0 && !codex) {
            continue;
        }
        let remaining = (room - px(PAD) - meter - slots).floor();
        if remaining >= floor {
            return music.min(remaining);
        }
    }
    music
}

pub fn fit(room: f32, player: f32, max_count: usize, codex: bool, scale: f32) -> Fit {
    let px = |n: f32| (n * scale).round();
    let pad = px(PAD) * if player > 0. { 1. } else { 2. };
    let extra = room - player - pad;
    let show = codex && extra >= px(METER);
    let meter = if show { px(METER) } else { 0. };
    let remaining = if codex && !show { 0. } else { extra - meter };
    let (count, monitor, stacked) = if max_count >= 4 && remaining >= px(SYSTEM) + px(NETWORK) {
        (4, px(SYSTEM) + px(NETWORK), false)
    } else if max_count >= 4 && remaining >= px(STACK_SYSTEM) + px(STACK_NETWORK) {
        (4, px(STACK_SYSTEM) + px(STACK_NETWORK), true)
    } else if max_count >= 2 && remaining >= px(SYSTEM) {
        (2, px(SYSTEM), false)
    } else if max_count >= 2 && remaining >= px(STACK_SYSTEM) {
        (2, px(STACK_SYSTEM), true)
    } else {
        (0, 0., false)
    };
    let width = if show || count > 0 {
        player + pad + meter + monitor
    } else if player > 0. {
        player
    } else {
        px(98.).min(room.max(0.))
    };
    Fit {
        width,
        count,
        codex: show,
        stacked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medium_notches_fold_stacked_pairs_before_dropping_readings() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let normal = fit(700. * scale, 172. * scale, 4, true, scale);
            assert!(!normal.stacked);
            let full = fit(490. * scale, 172. * scale, 4, true, scale);
            assert!(full.stacked);
            assert_ne!(normal.pair_widths(), full.pair_widths());
            assert_eq!((full.count, full.codex), (4, true));
            let compact = fit(400. * scale, 172. * scale, 2, true, scale);
            assert!(compact.stacked);
            assert_eq!((compact.count, compact.codex), (2, true));
            let idle = fit(230. * scale, 0., 4, false, scale);
            assert!(idle.stacked && idle.count == 4);
        }
    }

    #[test]
    fn music_yields_its_long_title_only_if_that_recovers_a_complete_slot() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let music = 214. * scale;
            let adjust =
                |w: f32, columns, codex| music_budget(w * scale, music, columns, codex, scale);
            assert_eq!(adjust(800., 4, true), music);
            assert_eq!(adjust(224., 4, true), music);
            assert_eq!(adjust(260., 0, false), music);
            for (room, count) in [(260., 0), (330., 2), (430., 4)] {
                let player = adjust(room, 4, true);
                assert!(player >= (100. * scale).round() && player < music);
                let layout = fit(room * scale, player, 4, true, scale);
                assert_eq!((layout.count, layout.codex), (count, true));
                assert!(layout.width <= room * scale);
            }
        }
    }

    #[test]
    fn no_layout_crosses_the_status_area_at_fractional_scaling() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            for width in 0..1600 {
                let room = width as f32;
                let offered = room.min((214_f32 * scale).round());
                for columns in [0, 2, 4] {
                    for codex in [false, true] {
                        let player = music_budget(room, offered, columns, codex, scale);
                        let plan = fit(room, player, columns, codex, scale);
                        assert!(player <= offered && plan.width >= player && plan.width <= room);
                        assert!(plan.count <= columns && plan.count % 2 == 0);
                        if codex && plan.count > 0 {
                            assert!(plan.codex);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn song_and_idle_share_the_same_metrics() {
        for scale in [1., 1.25, 1.5, 2.] {
            for song in [0., 148., 214.] {
                let plan = fit(800. * scale, song * scale, 4, true, scale);
                assert_eq!((plan.count, plan.codex), (4, true));
                assert!(plan.width <= 800. * scale);
                assert!(plan.width >= (song + 390.) * scale);
            }
        }
    }

    #[test]
    fn narrow_displays_keep_music_then_codex_and_whole_pairs() {
        for budget in 0..750 {
            let width = budget as f32;
            let player = width.min(180.);
            let plan = fit(width, player, 4, true, 1.);
            assert!(plan.width <= width && plan.width >= player);
            assert!([0, 2, 4].contains(&plan.count));
            if plan.count > 0 {
                assert!(plan.codex);
            }
        }
        let small = fit(320., 180., 4, true, 1.);
        assert_eq!((small.count, small.codex), (0, true));
        assert_eq!(fit(480., 180., 4, true, 1.).count, 2);
    }

    #[test]
    fn no_data_does_not_invent_readings_or_duplicate_other_usage() {
        assert_eq!(fit(700., 0., 0, false, 1.).width, 98.);
        let minimal = fit(900., 157., 0, false, 1.);
        assert_eq!(
            (minimal.count, minimal.width, minimal.codex),
            (0, 157., false)
        );
        let compact = fit(900., 157., 2, false, 1.);
        assert_eq!((compact.count, compact.codex), (2, false));
        assert_eq!(fit(64., 0., 4, true, 1.).width, 64.);
    }
}
