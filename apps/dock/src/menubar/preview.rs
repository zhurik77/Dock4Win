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

// Push the whole lower curve of Gfx::island_mask under the flyout. The
// compact row keeps its own height and hit area, with no second rectangle
// overlapping its curved corners or obscuring the cover art.
pub(super) fn mask_height(
    panel: Option<Island>,
    widgets: super::MenuBarWidgets,
    height: f32,
    scale: f32,
) -> f32 {
    if matches!(panel, Some(Island::Preview(target)) if attaches(target, widgets)) {
        height + (22. * scale).ceil()
    } else {
        height
    }
}

const PAD: f32 = 6.;
const ROW: f32 = 33.;

pub(super) fn height(target: &str) -> f32 {
    if target == "nook" {
        118.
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

fn ai_label(language: Language) -> &'static str {
    match language {
        Language::Ru => "ИИ",
        Language::Es | Language::Fr | Language::Pt => "IA",
        _ => "AI",
    }
}

// Keep short and weekly quotas on separate lines, even during playback.
// The bar's last snapshot is sufficient. Hover never reads a file or account.
fn summary(look: &Look) -> (String, String) {
    let track = look.track.as_ref().filter(|t| !t.title.trim().is_empty());
    let columns = look.widgets.monitor_columns();
    let stats = look
        .monitor
        .as_ref()
        .filter(|_| columns > 0)
        .map(|lines| lines[..columns].join("     "));
    let quota = look
        .codex
        .as_ref()
        .filter(|_| look.widgets.plugins)
        .map(|data| data.tooltip(look.language == Language::Ru));
    if let Some(track) = track {
        let title = if track.artist.trim().is_empty() {
            track.title.clone()
        } else {
            format!("{}   ·   {}", track.title, track.artist)
        };
        (
            title,
            quota.or(stats).unwrap_or_else(super::clock::long_date),
        )
    } else {
        (
            stats.unwrap_or_else(super::clock::long_date),
            quota.unwrap_or_default(),
        )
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

enum Label {
    Title,
    Detail,
    Command { primary: bool },
}

impl Canvas<'_> {
    fn px(&self, n: f32) -> f32 {
        (n * self.scale).round()
    }

    fn label(&self, text: &str, bounds: Rect, style: Label) -> Result<()> {
        let (left, top, right, bottom) = bounds;
        let (size, bold, centered, opacity) = match style {
            Label::Title => (13., true, true, 1.),
            Label::Detail => (11.5, false, true, 0.8),
            Label::Command { primary } => (13., primary, self.nook, 1.),
        };
        let ink = if self.light { Ink::Dark } else { Ink::Light };
        let available = (right - left - self.px(18.)).max(1.);
        let label = self
            .gfx
            .text_brush_fitted(text, self.scale, size, bold, ink, available)?;
        let x = if centered {
            (left + right - label.width) / 2.
        } else {
            left + self.px(10.)
        };
        add_visual(
            &self.gfx.compositor,
            self.layers,
            &label.brush.cast()?,
            x.round(),
            ((top + bottom - label.height) / 2.).round(),
            label.width,
            label.height,
        )?
        .SetOpacity(opacity)?;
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
                if cmd.0 == "nook-ai" {
                    rgba(19, 50, 88, 255)
                } else {
                    rgba(36, 36, 39, 255)
                },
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
        self.label(cmd.1, bounds, Label::Command { primary })?;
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
        let (title, detail) = summary(look);
        let count = detail.lines().take(2).count();
        let h = self.px(19.);
        let first = ((top + buttons - h * (1 + count) as f32) / 2.).round();
        let row = |index: usize| {
            let y = first + h * index as f32;
            (left + inset, y, right - inset, y + h)
        };
        self.label(&title, row(0), Label::Title)?;
        for (i, line) in detail.lines().take(2).enumerate() {
            self.label(line, row(i + 1), Label::Detail)?;
        }
        let [today, music, files, control, _] = labels(look.language);
        let commands = [
            ("nook", today),
            ("nook-media", music),
            ("nook-files", files),
            ("nook-ai", ai_label(look.language)),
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
            px(510.).max(right - left)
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
