//! Draws the full-screen launcher.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::core::Result;
use windows_numerics::Matrix3x2;

use super::{Layout, Painter, View, color, glyph, rect};
use crate::launchpad::{self, Area, Choice, Slot};
use crate::search::{Entry, Kind};
use crate::state::Launch;
use crate::strings::Strings;

/// Radius of the results panel and the menus.
const PANEL_CORNER: f32 = 22.0;
/// Space around a held icon on its own layer.
pub(super) const LIFT_ROOM: f32 = 8.0;

fn of(area: Area) -> D2D_RECT_F {
    rect(
        area.left,
        area.top,
        area.left + area.width,
        area.top + area.height,
    )
}

fn label(choice: &Choice, strings: &Strings) -> &'static str {
    match choice {
        Choice::Lock => strings.lock,
        Choice::Sleep => strings.sleep,
        Choice::SignOut => strings.sign_out,
        Choice::Restart => strings.restart,
        Choice::ShutDown => strings.shut_down,
        Choice::Pin(_) => strings.pin,
        Choice::Unpin(_) => strings.unpin,
        Choice::Open(_) => strings.open,
        Choice::RunAsAdmin(_) => strings.run_as_admin,
        Choice::Reveal(_) => strings.open_location,
        Choice::CopyPath(_) => strings.copy_path,
        Choice::Uninstall(_) => strings.uninstall,
        Choice::Hide(_) => strings.hide_app,
        Choice::Unhide(_) => strings.unhide_app,
        Choice::ShowHidden(true) => strings.show_hidden,
        Choice::ShowHidden(false) => strings.hide_hidden,
        Choice::AccountSettings => strings.account_settings,
    }
}

impl Painter<'_> {
    pub(super) fn draw_launchpad(
        &mut self,
        view: &View,
        launch: &Launch,
        chip_areas: &[D2D_RECT_F],
    ) -> Result<()> {
        let alpha = if self.look.glass.is_translucent() {
            0.72
        } else {
            1.0
        };
        // Launcher blur is independent of the smaller search panel's glass
        // preference. Only the wallpaper is filtered, never the glyphs.
        let wallpaper = if self.look.blur {
            self.bitmap(crate::wallpaper::KEY)?
        } else {
            None
        };
        let shade = match (wallpaper.is_some() || self.look.mirrored, self.look.dark) {
            (true, true) => color(0, 0, 0, self.look.dim),
            (true, false) => color(24, 30, 42, self.look.dim),
            (false, true) => color(16, 18, 24, alpha),
            (false, false) => color(86, 102, 124, alpha),
        };
        // SAFETY: Drawing on the surface of the frame in progress.
        unsafe { self.target.surface.Clear(Some(&shade)) };
        if let Some(image) = wallpaper {
            let bounds = rect(0., 0., launch.width, launch.height);
            self.draw_bitmap(&image, bounds, None)?;
            self.fill(bounds, 0., shade);
        }
        if !view.field.is_empty() {
            self.draw_results(view, launch, chip_areas)?;
            self.draw_popup(view, launch);
            return Ok(());
        }

        // A single backdrop. The field and page indicator stay put during
        // a turn and are independent of selection and icon updates.
        for &(slot, area) in &launch.screen().cells {
            match slot {
                Slot::Search => self.draw_pill(view, area)?,
                Slot::Page(index) => {
                    let x = area.left + area.width * 0.5;
                    let y = area.top + area.height * 0.5;
                    let alpha = if index == launch.page { 1. } else { 0.42 };
                    self.fill(
                        rect(x - 3.5, y - 2.5, x + 3.5, y + 4.5),
                        3.5,
                        color(0, 0, 0, 0.22),
                    );
                    self.fill(
                        rect(x - 3.5, y - 3.5, x + 3.5, y + 3.5),
                        3.5,
                        color(255, 255, 255, alpha),
                    );
                }
                Slot::Pinned(_) | Slot::App(_) => {}
            }
        }
        Ok(())
    }

    pub(super) fn draw_page(&mut self, view: &View, launch: &Launch) -> Result<()> {
        // SAFETY: Drawing on the surface of the frame in progress.
        unsafe { self.target.surface.Clear(Some(&color(0, 0, 0, 0.0))) };
        let lifted = launch.hold.map(|(slot, _)| slot);
        for &(slot, area) in &launch.screen().cells {
            if let Some(app) = launch.entry(slot) {
                let faded = launch.show_hidden && view.hidden.contains(&app.target);
                self.draw_app(
                    app,
                    area,
                    launch.selected == Some(slot),
                    lifted == Some(slot),
                    faded,
                )?;
            }
        }
        self.draw_popup(view, launch);
        Ok(())
    }

    fn draw_pill(&self, view: &View, area: Area) -> Result<()> {
        let field = of(area);
        self.fill(field, 8., color(0, 0, 0, 0.19));
        self.outline(field, 8.);
        let hint = view.strings.search_apps;
        let width = self
            .text_width(hint, &self.formats.label)?
            .min(area.width - 44.);
        let left = area.left + (area.width - width - 21.) * 0.5;
        let ink = color(255, 255, 255, 0.86);
        self.text(
            "\u{E721}",
            &self.formats.launch_glyph,
            rect(left, field.top, left + 16., field.bottom),
            ink,
        );
        self.text(
            hint,
            &self.formats.label,
            rect(left + 20., field.top, left + 22. + width, field.bottom),
            ink,
        );
        Ok(())
    }

    /// The icon of an app being held.
    pub(super) fn draw_held(&mut self, app: &Entry, (x, y): (f32, f32), side: f32) -> Result<()> {
        // SAFETY: Drawing on the surface of the frame in progress.
        unsafe { self.target.surface.Clear(Some(&color(0, 0, 0, 0.0))) };
        let (left, top) = (LIFT_ROOM + x, LIFT_ROOM + y);
        let icon = rect(left, top, left + side, top + side);
        self.draw_icon(&launchpad::large(&app.target), icon)?;
        Ok(())
    }

    fn draw_app(
        &mut self,
        app: &Entry,
        area: Area,
        selected: bool,
        held: bool,
        faded: bool,
    ) -> Result<()> {
        let icon = of(area.icon());
        if selected && !held {
            let focus = rect(
                icon.left - 6.,
                icon.top - 6.,
                icon.right + 6.,
                icon.bottom + 6.,
            );
            self.fill(
                focus,
                (icon.right - icon.left) * 0.27,
                color(255, 255, 255, 0.21),
            );
        }
        if !held && !self.draw_icon(&launchpad::large(&app.target), icon)? {
            self.fill(icon, 14., color(255, 255, 255, 0.18));
            self.text(
                glyph(Kind::App),
                &self.formats.glyph,
                icon,
                color(255, 255, 255, 0.92),
            );
        }
        let name = rect(
            area.left + 3.,
            icon.bottom + 4.,
            area.left + area.width - 3.,
            icon.bottom + 24.,
        );
        let shadow = rect(name.left, name.top + 1., name.right, name.bottom + 1.);
        let alpha = if faded { 0.46 } else { 1. };
        self.text(
            &app.name,
            &self.formats.label,
            shadow,
            color(0, 0, 0, 0.68 * alpha),
        );
        self.text(
            &app.name,
            &self.formats.label,
            name,
            color(255, 255, 255, alpha),
        );
        Ok(())
    }

    fn outline(&self, area: D2D_RECT_F, radius: f32) {
        // SAFETY: As in `draw_launchpad`.
        unsafe {
            self.target.brush.SetColor(&self.palette.line);
            let rounded = D2D1_ROUNDED_RECT {
                rect: area,
                radiusX: radius,
                radiusY: radius,
            };
            self.target
                .surface
                .DrawRoundedRectangle(&rounded, &self.target.brush, 1.0, None);
        }
    }

    /// The results of a search, in the shape of the search window.
    fn draw_results(
        &mut self,
        view: &View,
        launch: &Launch,
        chip_areas: &[D2D_RECT_F],
    ) -> Result<()> {
        let layout = Layout::new(
            view.rows,
            view.panel_height,
            !view.chips.is_empty(),
            &self.look,
        );
        let (x, y) = launch.panel_origin(self.look.width);
        let mut before = Matrix3x2::default();
        // SAFETY: As in `draw_launchpad`; the transform is put back after.
        unsafe {
            self.target.surface.GetTransform(&mut before);
            let mut moved = before;
            moved.M31 += x;
            moved.M32 += y;
            self.target.surface.SetTransform(&moved);
        }
        let panel = rect(0.0, 0.0, self.look.width, layout.height);
        let mut behind = self.palette.background;
        behind.a = behind.a.max(0.9);
        self.fill(panel, PANEL_CORNER, behind);
        self.outline(panel, PANEL_CORNER);
        let drawn = self.draw_contents(view, chip_areas);
        // SAFETY: As above.
        unsafe { self.target.surface.SetTransform(&before) };
        drawn
    }

    fn draw_popup(&self, view: &View, launch: &Launch) {
        let Some(popup) = &launch.popup else {
            return;
        };
        let (width, height) = (launch.width, launch.height);
        let area = of(popup.area(width, height));
        let mut behind = self.palette.background;
        behind.a = 0.97;
        self.fill(area, 14.0, behind);
        self.outline(area, 14.0);
        for (index, choice) in popup.items.iter().enumerate() {
            let row = popup.row(index, width, height);
            let hovered = popup.hovered == Some(index);
            if hovered {
                self.fill(of(row), 9.0, self.palette.accent);
            }
            let ink = if hovered {
                self.palette.on_accent
            } else {
                self.palette.text
            };
            let text = match choice {
                // Asked by name, so the wrong thing is not removed.
                Choice::Uninstall(removal) if launch.confirming == Some(index) => {
                    let verb = view.strings.uninstall.trim_end_matches('…');
                    format!("{verb} {}?", removal.name().unwrap_or_default())
                }
                _ if launch.confirming == Some(index) => view.strings.confirm.to_string(),
                _ => label(choice, view.strings).to_string(),
            };
            let inside = rect(
                row.left + 12.0,
                row.top,
                row.left + row.width,
                row.top + row.height,
            );
            self.text(&text, &self.formats.name, inside, ink);
        }
    }
}
