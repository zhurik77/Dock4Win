//! A metric owns a fixed slot for the lifetime of this notch layout. Keep the
//! actual composition visual so a counter change only replaces its text.
use super::{Gfx, HEIGHT, Ink, LabelBrush, MONITOR_FONT, MONITOR_TUCK, Result, Row, add_visual};
use windows::{UI::Composition::SpriteVisual, core::Interface};
use windows_numerics::{Vector2, Vector3};

#[derive(Clone, Copy)]
struct Slot {
    x: f32,
    width: f32,
    scale: f32,
    stack: Option<usize>,
}

impl Slot {
    fn px(self, n: f32) -> f32 {
        (n * self.scale).round()
    }

    fn text(self, gfx: &Gfx, line: &str) -> Result<(LabelBrush, Vector3)> {
        let (size, padding) = if self.stack.is_some() {
            (MONITOR_FONT, 8.)
        } else {
            (11.5, 3.)
        };
        let item = gfx.text_brush_fitted(
            line,
            self.scale,
            size,
            false,
            Ink::Light,
            self.width - self.px(padding),
        )?;
        let half = self.px(HEIGHT) / 2.;
        let y = match self.stack {
            Some(0) => half - item.height + self.px(MONITOR_TUCK),
            Some(_) => half - self.px(MONITOR_TUCK),
            None => half - item.height / 2. - self.px(0.6),
        };
        let x = self.x + (self.width - item.width) / 2.;
        Ok((item, Vector3::new(x.round(), y.round(), 0.)))
    }
}

pub(in crate::menubar) struct Metric {
    slot: Slot,
    visual: SpriteVisual,
}

impl Metric {
    #[cfg(test)]
    pub(in crate::menubar) fn brush(&self) -> Result<windows::UI::Composition::CompositionBrush> {
        Ok(self.visual.Brush()?)
    }

    pub(in crate::menubar) fn update(&self, gfx: &Gfx, text: &str) -> Result<()> {
        let (label, point) = self.slot.text(gfx, text)?;
        self.visual.SetBrush(&label.brush)?;
        self.visual.SetSize(Vector2 {
            X: label.width,
            Y: label.height,
        })?;
        self.visual.SetOffset(point)?;
        Ok(())
    }
}

impl Row<'_> {
    pub(super) fn metric_pair(
        &self,
        lines: &[String],
        x: f32,
        width: f32,
        stacked: bool,
    ) -> Result<[Metric; 2]> {
        let cell = if stacked { width } else { width / 2. };
        let draw = |i: usize| -> Result<Metric> {
            let slot = Slot {
                x: if stacked || i == 0 { x } else { x + cell },
                width: cell,
                scale: self.scale,
                stack: stacked.then_some(i),
            };
            let (item, point) = slot.text(self.gfx, &lines[i])?;
            let visual = add_visual(
                &self.gfx.compositor,
                self.layers,
                &item.brush.cast()?,
                point.X,
                point.Y,
                item.width,
                item.height,
            )?;
            Ok(Metric { slot, visual })
        };
        Ok([draw(0)?, draw(1)?])
    }
}
