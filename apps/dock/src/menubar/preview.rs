//! Hover-only actions live in the existing non-activating bar HWND. Rendering
//! reads its latest snapshot; WebView and Mission Control start only on click.
use super::{
    Action, Island, IslandAction, IslandHit, Language, Look, MenuBar, PANEL_GAP, Span,
    paint::{add_rounded_box, add_visual, retained_rounded_box},
    rgba,
    ultimate::menu_titles,
};
use crate::gfx::{Gfx, Ink};
use anyhow::Result;
use windows::{
    UI::Composition::{ShapeVisual, VisualCollection},
    core::Interface,
};

type Zone = (f32, f32, Action);
type Command = (&'static str, &'static str);
type Rect = (f32, f32, f32, f32);

pub(super) fn attaches(target: &str, widgets: super::MenuBarWidgets) -> bool {
    target == "nook" && widgets.nook_active() && widgets.island_merged
}

const PAD: f32 = 6.;
const ROW: f32 = 33.;

pub(super) fn height(target: &str) -> f32 {
    if target == "nook" {
        86.
    } else {
        PAD * 2. + ROW * 3.
    }
}

pub(super) fn target_at(zones: &[Zone], x: f32, y: f32, height: f32) -> Option<&'static str> {
    if !(0.0..height).contains(&y) {
        return None;
    }
    zones
        .iter()
        .find_map(|&(left, right, action)| match action {
            Action::Ultimate(target @ ("nook" | "windows" | "mission" | "spaces" | "settings"))
                if x >= left && x < right =>
            {
                Some(target)
            }
            _ => None,
        })
}

fn labels(language: Language) -> [&'static str; 5] {
    match language {
        Language::Ru => ["Сегодня", "Музыка", "Файлы", "Управление", "Плагины"],
        Language::Es => ["Hoy", "Música", "Archivos", "Control", "Complementos"],
        Language::Fr => [
            "Aujourd’hui",
            "Musique",
            "Fichiers",
            "Contrôle",
            "Extensions",
        ],
        Language::Pt => ["Hoje", "Música", "Ficheiros", "Controlo", "Extensões"],
        _ => ["Today", "Music", "Files", "Controls", "Plugins"],
    }
}

fn menu(target: &str, language: Language) -> [Command; 3] {
    let [windows, mission, spaces, settings] = menu_titles(language);
    let [_, _, _, control, plugins] = labels(language);
    let windows = ("windows", windows);
    let mission = ("mission", mission);
    let spaces = ("spaces", spaces);
    match target {
        "settings" => [
            ("settings", settings),
            ("control", control),
            ("plugins", plugins),
        ],
        "mission" => [mission, windows, spaces],
        "spaces" => [spaces, mission, windows],
        _ => [windows, mission, spaces],
    }
}

/// Keep the pointer across monitor updates, but release all visuals on close.
#[derive(Default)]
pub(super) struct Highlight {
    buttons: Vec<(Rect, ShapeVisual)>,
    pointer: Option<(f32, f32)>,
    active: Option<usize>,
}

impl Highlight {
    pub(super) fn update(&mut self, x: f32, y: f32) -> Result<()> {
        if self.buttons.is_empty() {
            return Ok(());
        }
        self.pointer = Some((x, y));
        let next = self
            .buttons
            .iter()
            .position(|&((l, t, r, b), _)| x >= l && x < r && y >= t && y < b);
        if self.active != next {
            if let Some(previous) = self.active {
                self.buttons[previous].1.SetOpacity(0.)?;
            }
            if let Some(index) = next {
                self.buttons[index].1.SetOpacity(1.)?;
            }
            self.active = next;
        }
        Ok(())
    }
}

struct Canvas<'a> {
    gfx: &'a Gfx,
    layers: &'a VisualCollection,
    scale: f32,
    light: bool,
    nook: bool,
}

impl Canvas<'_> {
    fn px(&self, n: f32) -> f32 {
        (n * self.scale).round()
    }

    fn label(&self, text: &str, bounds: Rect, bold: bool, centered: bool) -> Result<()> {
        let (left, top, right, bottom) = bounds;
        let ink = if self.light { Ink::Dark } else { Ink::Light };
        let available = (right - left - self.px(18.)).max(1.);
        let label = self
            .gfx
            .text_brush_fitted(text, self.scale, 13., bold, ink, available)?;
        let x = if centered {
            (left + right - label.width) / 2.
        } else {
            left + self.px(10.)
        };
        add_visual(
            &self.gfx.compositor,
            self.layers,
            &label.brush.cast()?,
            x,
            (top + bottom - label.height) / 2.,
            label.width,
            label.height,
        )?;
        Ok(())
    }

    fn button(&self, bar: &mut MenuBar, cmd: Command, bounds: Rect, primary: bool) -> Result<()> {
        let (left, top, right, bottom) = bounds;
        let c = &self.gfx.compositor;
        let width = right - left;
        let height = bottom - top;
        let radius = self.px(if self.nook { 10. } else { 6. });
        if self.nook {
            add_rounded_box(
                c,
                self.layers,
                left,
                top,
                width,
                height,
                radius,
                rgba(36, 36, 39, 255),
                None,
            )?;
        }
        let fill = if self.light {
            rgba(15, 74, 160, 30)
        } else {
            rgba(255, 255, 255, 39)
        };
        let (shape, _) =
            retained_rounded_box(c, self.layers, left, top, width, height, radius, fill, None)?;
        shape.SetOpacity(0.)?;
        bar.menu_hover.preview.buttons.push((bounds, shape));
        self.label(cmd.1, bounds, primary, self.nook)?;
        bar.island_hits.push(IslandHit {
            bounds,
            action: IslandAction::Open(cmd.0),
        });
        Ok(())
    }

    fn nook(&self, bar: &mut MenuBar, look: &Look, bounds: Rect) -> Result<()> {
        let (left, top, right, bottom) = bounds;
        let inset = self.px(12.);
        let buttons = bottom - inset - self.px(ROW);
        let title = if let Some(codex) = look.codex.as_ref().filter(|_| look.widgets.plugins) {
            codex
                .tooltip(look.language == Language::Ru)
                .replace('\n', "   ·   ")
        } else if let Some(track) = look.track.as_ref().filter(|track| !track.title.is_empty()) {
            [track.title.as_str(), track.artist.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("   ·   ")
        } else if let Some(lines) = &look.monitor
            && look.widgets.monitor_columns() > 0
        {
            lines[..look.widgets.monitor_columns()].join("     ")
        } else {
            super::clock::long_date()
        };
        self.label(
            &title,
            (left + inset, top, right - inset, buttons),
            true,
            true,
        )?;
        let [today, music, files, control, _] = labels(look.language);
        let commands = [
            ("nook", today),
            ("nook-media", music),
            ("nook-files", files),
            ("control", control),
        ];
        let gap = self.px(PAD);
        let step = (right - left - 2. * inset + gap) / commands.len() as f32;
        for (i, cmd) in commands.into_iter().enumerate() {
            let x = left + inset + step * i as f32;
            self.button(
                bar,
                cmd,
                (x.round(), buttons, (x + step - gap).round(), bottom - inset),
                false,
            )?;
        }
        Ok(())
    }
}

impl MenuBar {
    pub(super) fn draw_preview(
        &mut self,
        gfx: &Gfx,
        look: &Look,
        layers: &VisualCollection,
        width: f32,
        height: f32,
    ) -> Result<Option<(f32, f32)>> {
        let pointer = self.menu_hover.preview.pointer;
        self.menu_hover.preview = Highlight::default();
        let Some(Island::Preview(target)) = look.panel else {
            return Ok(None);
        };
        let Some(&(left, right, _)) = self
            .zones
            .iter()
            .find(|zone| zone.2 == Action::Ultimate(target))
        else {
            return Ok(None);
        };
        let nook = target == "nook";
        let canvas = Canvas {
            gfx,
            layers,
            scale: look.scale,
            light: !nook && look.light,
            nook,
        };
        let px = |n| canvas.px(n);
        let desired = if nook {
            px(458.).max(right - left)
        } else {
            px(216.)
        };
        let size = desired.min(width);
        let x = ((left + right - size) / 2.).round().clamp(0., width - size);
        let attached = attaches(target, look.widgets);
        let y = if attached {
            height
        } else {
            height + px(PANEL_GAP)
        };
        let bottom = height + px(PANEL_GAP) + px(look.panel_height());
        let background = match (nook, canvas.light) {
            (true, _) => rgba(0, 0, 0, 255),
            (_, true) => rgba(248, 248, 250, 255),
            _ => rgba(35, 35, 38, 255),
        };
        add_rounded_box(
            &gfx.compositor,
            layers,
            x,
            y,
            size,
            bottom - y,
            px(if nook { 18. } else { 11. }),
            background,
            None,
        )?;
        if attached {
            // Join the mask to the expansion without covering the artwork.
            let inset = px(15.).min((right - left) / 3.);
            add_rounded_box(
                &gfx.compositor,
                layers,
                left + inset,
                y,
                right - left - 2. * inset,
                px(16.),
                0.,
                background,
                None,
            )?;
        }
        if nook {
            canvas.nook(self, look, (x, y, x + size, bottom))?;
        } else {
            for (i, cmd) in menu(target, look.language).into_iter().enumerate() {
                let top = y + px(PAD + ROW * i as f32);
                canvas.button(
                    self,
                    cmd,
                    (x + px(PAD), top, x + size - px(PAD), top + px(ROW)),
                    i == 0,
                )?;
            }
        }
        if let Some((x, y)) = pointer {
            self.menu_hover.preview.update(x, y)?;
        }
        self.panel_span = Span {
            left: x,
            right: x + size,
        };
        self.icon_row_span = Span { left, right };
        Ok(Some((left, right)))
    }
}
