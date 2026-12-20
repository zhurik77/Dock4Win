//! Search-specific presentation, independent of the launcher's grid.

use super::*;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

/// The selected row must read as a single solid shape even over a bright
/// wallpaper, with a white label regardless of the user's Windows accent.
fn selection_blue(dark: bool) -> D2D1_COLOR_F {
    if dark {
        color(18, 94, 201, 1.0)
    } else {
        color(0, 98, 212, 1.0)
    }
}

/// Keep each category and its shortcut reachable on narrow displays. Distribute
/// any shortage over the labels' spare width, keeping a minimum hit target.
pub(super) fn chip_rects(widths: &[f32], panel: f32) -> Vec<D2D_RECT_F> {
    if widths.is_empty() {
        return Vec::new();
    }
    let count = widths.len() as f32;
    let room = (panel - 2.0 * CHIP_LEFT - (count - 1.0) * CHIP_GAP).max(0.0);
    let minimum = (room / count).min(54.0);
    let spare: f32 = widths.iter().map(|w| (w - minimum).max(0.0)).sum();
    let ratio = ((room - minimum * count) / spare.max(1.0)).clamp(0.0, 1.0);
    let top = BAR_HEIGHT + ((CHIPS_HEIGHT - CHIP_HEIGHT) / 2.0).ceil();
    let mut left = CHIP_LEFT;
    widths
        .iter()
        .map(|w| {
            let right = left + minimum + (w - minimum).max(0.0) * ratio;
            let area = rect(left, top, right, top + CHIP_HEIGHT);
            left = right + CHIP_GAP;
            area
        })
        .collect()
}

fn action_hint(kind: Kind, control: bool) -> Option<&'static str> {
    match (kind, control) {
        (Kind::Notice, _) => None,
        (Kind::File | Kind::Folder, true) => Some("Ctrl + Enter"),
        (_, true) => None,
        (_, false) => Some("Enter"),
    }
}

fn completion<'a>(typed: &str, row: &'a Row) -> Option<&'a str> {
    if row.entry.kind == Kind::Calculator {
        Some(&row.entry.name)
    } else {
        row.entry.name_suffix(typed)
    }
}

impl Painter<'_> {
    fn draw_chips(&self, view: &View, areas: &[D2D_RECT_F]) {
        for (index, (&(kind, label), &area)) in view.chips.iter().zip(areas).enumerate() {
            let (back, front) = if view.only == Some(kind) {
                (selection_blue(self.look.dark), self.palette.on_accent)
            } else {
                (self.palette.chip, self.palette.text)
            };
            self.fill(area, 7.0, back);
            if view.hints {
                let key = format!("Ctrl {}", index + 1);
                self.text(&key, &self.formats.chip, area, front);
            } else {
                self.text(label, &self.formats.chip, area, front);
            }
        }
    }

    pub(super) fn draw_contents(&mut self, view: &View, chip_areas: &[D2D_RECT_F]) -> Result<()> {
        self.draw_search_bar(view)?;
        if view.rows.is_empty() {
            return Ok(());
        }
        self.fill(
            rect(0.0, BAR_HEIGHT - 1.0, self.look.width, BAR_HEIGHT),
            0.0,
            self.palette.line,
        );
        self.draw_chips(view, chip_areas);
        let layout = Layout::new(
            view.rows,
            view.panel_height,
            !view.chips.is_empty(),
            &self.look,
        );
        for &(top, title) in &layout.headers {
            let area = rect(18.0, top, self.look.text_right(), top + HEADER_HEIGHT);
            self.text(title, &self.formats.header, area, self.palette.muted);
        }
        for (index, (row, &(top, height))) in view.rows.iter().zip(&layout.rows).enumerate() {
            let selected = index == view.selected && row.entry.kind != Kind::Notice;
            if row.entry.kind == Kind::FullDefinition {
                self.draw_definition(top, height, view.panel_scroll, selected);
            } else {
                self.draw_result(view, row, top, height, selected)?;
            }
        }
        Ok(())
    }

    fn draw_result(
        &mut self,
        view: &View,
        row: &Row,
        top: f32,
        height: f32,
        selected: bool,
    ) -> Result<()> {
        let middle = top + height * 0.5;
        let (main, secondary) = if selected {
            self.fill(
                rect(8.0, top, self.look.width - 8.0, top + height),
                9.0,
                selection_blue(self.look.dark),
            );
            (self.palette.on_accent, color(242, 248, 255, 1.0))
        } else {
            (self.palette.text, self.palette.muted)
        };
        let r = if self.look.compact { 12.0 } else { 16.0 };
        let icon = rect(33.0 - r, middle - r, 33.0 + r, middle + r);
        if !self.draw_icon(&row.entry.target, icon)? {
            self.text(glyph(row.entry.kind), &self.formats.glyph, icon, main);
        }
        let mut right = self.look.text_right();
        if selected
            && right > TEXT_LEFT + 200.0
            && let Some(hint) = action_hint(row.entry.kind, view.hints)
        {
            let w = if view.hints { 86.0 } else { 48.0 };
            let area = rect(right - w, middle - 10.0, right, middle + 10.0);
            self.fill(area, 5.0, color(0, 21, 64, 0.21));
            self.text(hint, &self.formats.chip, area, main);
            right -= w + 10.0;
        }
        if let Some(badge) = &row.badge {
            let width = self.text_width(badge, &self.formats.chip)? + 12.0;
            let area = rect(right - width, middle - 9.0, right, middle + 9.0);
            let back = if selected {
                color(0, 21, 64, 0.16)
            } else {
                self.palette.chip
            };
            self.fill(area, 5.0, back);
            self.text(badge, &self.formats.chip, area, secondary);
            right -= width + 10.0;
        }
        let name = &row.entry.name;
        let detail = row.entry.detail(view.strings);
        if detail.is_empty() {
            self.text(
                name,
                &self.formats.name,
                rect(TEXT_LEFT, top, right, top + height),
                main,
            );
        } else if self.look.compact {
            let used = self.text_width(name, &self.formats.name)?;
            let split = TEXT_LEFT + used.min((right - TEXT_LEFT) * 0.62);
            self.text(
                name,
                &self.formats.name,
                rect(TEXT_LEFT, top, split + 1.0, top + height),
                main,
            );
            self.text(
                &detail,
                &self.formats.aside,
                rect(split + 16.0, top + 1.0, right, top + height),
                secondary,
            );
        } else {
            self.text(
                name,
                &self.formats.name,
                rect(TEXT_LEFT, top + 3.0, right, top + 26.0),
                main,
            );
            self.text(
                &detail,
                &self.formats.detail,
                rect(TEXT_LEFT, top + 24.0, right, top + 43.0),
                secondary,
            );
        }
        Ok(())
    }

    /// Build the lens and rounded handle out of geometry so the search mark
    /// stays the same on systems with different versions of the icon font.
    fn draw_magnifier(&self) {
        let center = Vector2 {
            X: 29.5,
            Y: BAR_HEIGHT / 2.0 - 2.0,
        };
        let lens = D2D1_ELLIPSE {
            point: center,
            radiusX: 9.0,
            radiusY: 9.0,
        };
        let from = Vector2 {
            X: center.X + 6.5,
            Y: center.Y + 6.5,
        };
        let end = Vector2 {
            X: center.X + 13.0,
            Y: center.Y + 13.0,
        };
        let cap = D2D1_ELLIPSE {
            point: end,
            radiusX: 1.35,
            radiusY: 1.35,
        };
        // SAFETY: All shapes and the brush belong to this paint call.
        unsafe {
            let brush = &self.target.brush;
            brush.SetColor(&self.palette.muted);
            self.target.surface.DrawEllipse(&lens, brush, 2.35, None);
            self.target.surface.DrawLine(from, end, brush, 2.7, None);
            self.target.surface.FillEllipse(&cap, brush);
        }
    }

    fn draw_search_bar(&mut self, view: &View) -> Result<()> {
        self.draw_magnifier();
        let mut right = self.look.text_right();
        if view.indexing {
            let width = self
                .text_width(view.strings.indexing, &self.formats.status)?
                .min(self.look.width * 0.26);
            self.text(
                view.strings.indexing,
                &self.formats.status,
                rect(right - width, 0.0, right, BAR_HEIGHT),
                self.palette.muted,
            );
            right -= width + 12.0;
        } else if let Some(row) = view.rows.get(view.selected)
            && matches!(
                row.entry.kind,
                Kind::App | Kind::File | Kind::Folder | Kind::Setting
            )
            && self.draw_icon(&row.entry.target, rect(right - 36.0, 13.0, right, 49.0))?
        {
            right -= 50.0;
        }
        let typed = view.field.text();
        let text: Vec<u16> = typed.encode_utf16().collect();
        unsafe {
            // Wide enough that the query is never trimmed; it scrolls instead.
            let layout =
                self.dwrite
                    .CreateTextLayout(&text, &self.formats.query, 100_000.0, BAR_HEIGHT)?;
            let x_of = |position: u32| -> Result<f32> {
                let (mut x, mut y) = (0.0, 0.0);
                let mut metrics = DWRITE_HIT_TEST_METRICS::default();
                layout.HitTestTextPosition(position, false, &mut x, &mut y, &mut metrics)?;
                Ok(x)
            };
            let caret = x_of(view.field.caret_utf16())?;
            let scroll = (caret - (right - TEXT_LEFT - 2.0)).max(0.0);
            let origin = TEXT_LEFT - scroll;

            self.target.surface.PushAxisAlignedClip(
                &rect(TEXT_LEFT - 1.0, 0.0, right, BAR_HEIGHT),
                Default::default(),
            );
            let selection = match view.field.selection_utf16() {
                Some((start, end)) => x_of(start).and_then(|a| Ok((a, x_of(end)?))).map(Some),
                None => Ok(None),
            };
            if let Ok(Some((start, end))) = selection {
                self.fill(
                    rect(
                        origin + start.min(end),
                        13.0,
                        origin + start.max(end),
                        BAR_HEIGHT - 13.0,
                    ),
                    3.0,
                    self.palette.selection,
                );
            }
            if view.field.is_empty() {
                self.text(
                    view.strings.placeholder,
                    &self.formats.query,
                    rect(TEXT_LEFT + 4.0, 0.0, right, BAR_HEIGHT),
                    self.palette.muted,
                );
            } else {
                // The completion only makes sense after the last character.
                let at_end = scroll == 0.0 && view.field.can_complete();
                let selected = view.rows.get(view.selected).filter(|_| at_end);
                if let Some(rest) = selected.and_then(|row| completion(&typed, row)) {
                    let after = origin
                        + caret
                        + if selected.is_some_and(|r| r.entry.kind == Kind::Calculator) {
                            14.0
                        } else {
                            0.0
                        };
                    if after < right {
                        let area = rect(after, 0.0, right, BAR_HEIGHT);
                        self.text(rest, &self.formats.query, area, self.palette.faint);
                    }
                }
                self.target.brush.SetColor(&self.palette.text);
                self.target.surface.DrawTextLayout(
                    Vector2 { X: origin, Y: 0.0 },
                    &layout,
                    &self.target.brush,
                    Default::default(),
                );
            }
            if view.caret_visible {
                self.fill(
                    rect(
                        origin + caret,
                        15.0,
                        origin + caret + 2.0,
                        BAR_HEIGHT - 15.0,
                    ),
                    1.0,
                    if self.look.dark {
                        color(85, 167, 255, 1.0)
                    } else {
                        selection_blue(false)
                    },
                );
            }
            self.target.surface.PopAxisAlignedClip();
            selection.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::Entry;

    #[test]
    fn selected_rows_are_blue_and_keep_white_text_legible() {
        for dark in [false, true] {
            let fill = selection_blue(dark);
            assert_eq!(fill.a, 1.0);
            assert!(fill.b > fill.g && fill.g > fill.r);
            let linear = |c: f32| ((c + 0.055) / 1.055).powf(2.4);
            let luminance =
                0.2126 * linear(fill.r) + 0.7152 * linear(fill.g) + 0.0722 * linear(fill.b);
            assert!(1.05 / (luminance + 0.05) >= 4.5);
        }
    }

    #[test]
    fn category_hit_targets_fit_long_translations_and_small_monitors() {
        for width in [320.0, 520.0, 680.0, 960.0] {
            let areas = chip_rects(&[168.0, 140.0, 72.0, 250.0], width);
            assert_eq!(areas.len(), 4);
            assert!(areas.iter().all(|rect| rect.left >= CHIP_LEFT
                && rect.right <= width - CHIP_LEFT + 0.01
                && rect.right - rect.left >= 48.0));
            assert!(areas.windows(2).all(|pair| pair[0].right < pair[1].left));
        }
        assert!(chip_rects(&[], 520.0).is_empty());
    }

    #[test]
    fn hints_only_offer_supported_actions() {
        assert_eq!(action_hint(Kind::App, false), Some("Enter"));
        assert_eq!(action_hint(Kind::File, true), Some("Ctrl + Enter"));
        assert_eq!(action_hint(Kind::Folder, true), Some("Ctrl + Enter"));
        assert_eq!(action_hint(Kind::Calculator, true), None);
        assert_eq!(action_hint(Kind::Notice, false), None);
    }

    #[test]
    fn a_preview_never_inserts_an_unrelated_path_into_the_query() {
        let row = Row {
            section: "Applications",
            entry: Entry::new(Kind::App, "Paint", "private target"),
            badge: None,
        };
        assert_eq!(completion("pa", &row), Some("int"));
        assert_eq!(completion("pt", &row), None);
    }
}
