//! A single mask, hit area and exclusion zone for the interactive notch.
//! Music and provider hit targets stay inside the row and take priority.
mod fit;

use super::{
    Action, HEIGHT, Island, IslandAction, IslandHit, Look, MONITOR_FONT, MONITOR_TUCK, MenuBar,
    Provider, Span,
    codex_usage::Usage,
    island::move_triggers,
    paint::{add_rounded_box, add_visual},
    rgba,
};
use crate::gfx::{Gfx, Ink, LabelBrush};
use anyhow::Result;
use fit::{Fit, METER, PAD, fit, music_budget};
use muelle_config::{IslandPosition, NookStyle};
use windows::{UI::Composition::VisualCollection, core::Interface};

type Triggers = [(Island, Option<Span>); 2];

pub(super) fn active(look: &Look) -> bool {
    look.widgets.nook_active()
}

pub(super) fn meter_hit(span: Span, height: f32) -> IslandHit {
    IslandHit {
        bounds: (span.left, 0., span.right, height),
        action: IslandAction::Open("nook-ai"),
    }
}

fn columns(look: &Look) -> usize {
    look.monitor
        .as_ref()
        .map_or(0, |_| look.widgets.monitor_columns())
}

fn usage(look: &Look) -> Option<&Usage> {
    if !look.widgets.plugins
        || look.widgets.nook_style == NookStyle::Minimal
        || look.active_providers.has(Provider::Codex)
    {
        return None;
    }
    look.codex.as_ref()
}

pub(super) fn reserve(look: &Look, logical: f32) -> f32 {
    // Let essential system icons fit first on narrow screens.
    let budget = (logical - 540.).clamp(98., 680.);
    let music = if look.track.is_some() { 214. } else { 0. };
    // Reserve room for the visible providers too. Without it optional tray
    // icons take the space of the CPU and network columns as an AI starts.
    let providers = if look.widgets.usage_separate {
        0
    } else {
        look.active_providers.count()
    };
    let usage_width = match providers {
        0 => 0.,
        1 => super::ISLAND_SINGLE_WIDTH,
        count => 134. * count as f32,
    };
    let gap = if music > 0. && providers > 0 { 8. } else { 0. };
    let music = music_budget(
        budget - usage_width - gap,
        music,
        columns(look),
        usage(look).is_some(),
        1.,
    );
    let player = (music + usage_width + gap).min(budget);
    fit(budget, player, columns(look), usage(look).is_some(), 1.)
        .width
        .max(98.)
}

#[derive(Default)]
pub(super) struct Strip {
    span: Span,
    player: f32,
    layout: Fit,
}

impl Strip {
    pub(super) fn arrange(
        look: &Look,
        room: Span,
        width: f32,
        triggers: Triggers,
    ) -> (Self, Triggers) {
        let [(_, music), (_, ai)] = triggers;
        let left = music.or(ai).map_or(0., |s| s.left);
        let right = ai.or(music).map_or(0., |s| s.right);
        let base = Span { left, right };
        if !active(look) {
            return (
                Self {
                    span: base,
                    ..Default::default()
                },
                triggers,
            );
        }
        let edge = room.right - (8. * look.scale).round();
        let player = base.width();
        let available = (edge - room.left).max(0.);
        if available < (42. * look.scale).round() && player == 0. {
            return (Self::default(), triggers);
        }
        // Contract only the title. Keep the provider's width and the gap
        // intact, then move both hit targets with the visible artwork.
        let music = music.map(|span| {
            let fixed = player - span.width();
            let width = music_budget(
                available - fixed,
                span.width(),
                columns(look),
                usage(look).is_some(),
                look.scale,
            );
            Span {
                left: span.right - width,
                right: span.right,
            }
        });
        let triggers = [(Island::Music, music), (Island::Usage, ai)];
        let player = music.or(ai).map_or(0., |s| right - s.left);
        let layout = fit(
            available,
            player,
            columns(look),
            usage(look).is_some(),
            look.scale,
        );
        let last = (edge - layout.width).max(room.left);
        let x = match look.widgets.island_position {
            IslandPosition::Left => room.left,
            IslandPosition::Right => last,
            _ => ((width - layout.width) / 2.).round().clamp(room.left, last),
        };
        let span = Span {
            left: x,
            right: x + layout.width,
        };
        let moved = move_triggers(triggers, x, x + player, x + player / 2.);
        (
            Self {
                span,
                player,
                layout,
            },
            moved,
        )
    }

    pub(super) fn span(&self) -> Span {
        self.span
    }

    pub(super) fn draw(
        &self,
        bar: &mut MenuBar,
        gfx: &Gfx,
        look: &Look,
        layers: &VisualCollection,
    ) -> Result<()> {
        if !active(look) {
            return Ok(());
        }
        bar.zones
            .push((self.span.left, self.span.right, Action::Ultimate("nook")));
        let row = Row {
            gfx,
            layers,
            scale: look.scale,
        };
        if self.player == 0. && self.layout.count == 0 && !self.layout.codex {
            return row.handle(
                self.span.width(),
                look.panel == Some(Island::Preview("nook")),
            );
        }
        let mut x = if self.player > 0. {
            self.player
        } else {
            row.px(PAD)
        };
        let mut split = self.player > 0.;
        if let Some(lines) = &look.monitor {
            let [system, network] = self.layout.pair_widths();
            for (index, width) in [(0, system), (2, network)] {
                if self.layout.count <= index {
                    break;
                }
                if split {
                    row.rule(x)?;
                }
                if self.layout.stacked {
                    row.stacked(&lines[index..index + 2], x, row.px(width))?;
                } else {
                    let slot = row.px(width) / 2.;
                    row.label(&lines[index], x, slot, false)?;
                    row.label(&lines[index + 1], x + slot, slot, false)?;
                }
                x += row.px(width);
                split = true;
            }
        }
        if self.layout.codex
            && let Some(data) = usage(look)
        {
            if split {
                row.rule(x)?;
            }
            row.meter(x, data)?;
            bar.codex_span = Span {
                left: self.span.left + x,
                right: self.span.left + x + row.px(METER),
            };
            if look.panel != Some(Island::Notice) {
                bar.island_hits
                    .push(meter_hit(bar.codex_span, row.px(HEIGHT)));
            }
        }
        Ok(())
    }
}

struct Row<'a> {
    gfx: &'a Gfx,
    layers: &'a VisualCollection,
    scale: f32,
}

impl Row<'_> {
    fn px(&self, n: f32) -> f32 {
        (n * self.scale).round()
    }

    fn handle(&self, width: f32, expanded: bool) -> Result<()> {
        let w = self.px(24.).min(width / 2.);
        let h = self.px(3.).max(1.);
        add_rounded_box(
            &self.gfx.compositor,
            self.layers,
            ((width - w) / 2.).round(),
            ((self.px(HEIGHT) - h) / 2.).round(),
            w,
            h,
            h / 2.,
            rgba(255, 255, 255, if expanded { 148 } else { 96 }),
            None,
        )
    }

    fn stacked(&self, lines: &[String], x: f32, width: f32) -> Result<()> {
        let half = self.px(HEIGHT) / 2.;
        let tuck = self.px(MONITOR_TUCK);
        for (i, line) in lines.iter().enumerate() {
            let item = self.gfx.text_brush_fitted(
                line,
                self.scale,
                MONITOR_FONT,
                false,
                Ink::Light,
                width - self.px(8.),
            )?;
            let y = if i == 0 {
                half - item.height + tuck
            } else {
                half - tuck
            };
            add_visual(
                &self.gfx.compositor,
                self.layers,
                &item.brush.cast()?,
                (x + (width - item.width) / 2.).round(),
                y.round(),
                item.width,
                item.height,
            )?;
        }
        Ok(())
    }

    fn rule(&self, x: f32) -> Result<()> {
        let c = &self.gfx.compositor;
        let h = self.px(12.);
        add_visual(
            c,
            self.layers,
            &c.CreateColorBrushWithColor(rgba(255, 255, 255, 58))?
                .cast()?,
            x.round(),
            ((self.px(HEIGHT) - h) / 2.).round(),
            self.px(0.75).max(1.),
            h,
        )?;
        Ok(())
    }

    fn image(&self, item: &LabelBrush, x: f32, lift: f32) -> Result<()> {
        let y = ((self.px(HEIGHT) - item.height) / 2. - lift).round();
        add_visual(
            &self.gfx.compositor,
            self.layers,
            &item.brush.cast()?,
            x.round(),
            y,
            item.width,
            item.height,
        )?;
        Ok(())
    }

    fn label(&self, text: &str, x: f32, width: f32, bold: bool) -> Result<()> {
        let item = self.gfx.text_brush_fitted(
            text,
            self.scale,
            11.5,
            bold,
            Ink::Light,
            width - self.px(3.),
        )?;
        self.image(&item, x + (width - item.width) / 2., self.px(0.6))
    }

    fn meter(&self, x: f32, data: &Usage) -> Result<()> {
        let percent = data.percent();
        let accent = match percent {
            Some(95..) => rgba(255, 112, 100, 255),
            Some(80..) => rgba(255, 191, 85, 255),
            _ => rgba(97, 230, 202, 255),
        };
        let gap = self.px(5.);
        let ring = self.gfx.usage_ring(percent, self.scale, accent)?;
        let width = self.px(METER);
        let label = self.gfx.text_brush_fitted(
            &data.compact(),
            self.scale,
            11.5,
            true,
            Ink::Light,
            width - ring.width - gap - self.px(8.),
        )?;
        let start = x + (width - ring.width - gap - label.width) / 2.;
        self.image(&ring, start, 0.)?;
        self.image(&label, start + ring.width + gap, self.px(0.6))
    }
}
