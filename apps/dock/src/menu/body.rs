//! Lay out once in physical pixels, then reuse the menu's text and icon brushes.
use super::{
    CHECK_MARK, DARK_GLYPH, FONT, Gfx, HEADER, HEADER_FONT, HEADER_OPACITY, INSET, Ink, LabelBrush,
    MenuIcon, MenuItem, PAD_Y, ROW, Row, SELECTION_RADIUS, SEPARATOR, accent, add_sprite,
    interaction::Columns, is_white_glyph, rgba, strip_mnemonic, tinted,
};
use anyhow::Result;
use windows::{
    UI::Composition::{ShapeVisual, Visual, VisualCollection},
    core::Interface,
};
use windows_numerics::Vector2;

struct Label {
    normal: LabelBrush,
    selected: Option<LabelBrush>,
    search: String,
    mnemonic: Option<char>,
}

pub(super) struct Body {
    columns: Columns,
    labels: Vec<Option<Label>>,
    scale: f32,
    ink: Ink,
    pub width: f32,
    pub height: f32,
}

impl Body {
    pub fn measure(
        gfx: &Gfx,
        items: &[MenuItem],
        scale: f32,
        ink: Ink,
        room: Vector2,
    ) -> Result<Self> {
        let px = |dip: f32| (dip * scale).round();
        let checked = items
            .iter()
            .any(|item| matches!(item, MenuItem::Action { checked: true, .. }));
        let icons = items
            .iter()
            .any(|item| matches!(item, MenuItem::Action { icon: Some(_), .. }));
        let columns = Columns::new(scale, checked, icons);
        let height = 2. * px(PAD_Y) + items.iter().map(|item| px(row_height(item))).sum::<f32>();
        // Fall back to the scrolling system menu before building any surfaces.
        let max_width = room.X.min(columns.max);
        anyhow::ensure!(
            height <= room.Y && max_width >= columns.min,
            "menu exceeds work area"
        );
        let text_room = max_width - columns.text - columns.right;
        let mut width = columns.min;
        let mut labels = Vec::with_capacity(items.len());
        for item in items {
            let Some(label) = measure_label(gfx, item, scale, ink, text_room)? else {
                labels.push(None);
                continue;
            };
            width = width.max(columns.text + label.normal.width + columns.right);
            labels.push(Some(label));
        }
        Ok(Self {
            columns,
            labels,
            scale,
            ink,
            width,
            height,
        })
    }

    pub fn draw(
        self,
        gfx: &Gfx,
        items: &[MenuItem],
        layers: &VisualCollection,
    ) -> Result<(ShapeVisual, Vec<Row>)> {
        let scale = self.scale;
        let px = |dip: f32| (dip * scale).round();
        let selection = selection(gfx, self.width, scale)?;
        layers.InsertAtTop(&selection)?;
        let mut rows = Vec::with_capacity(items.len());
        let mut top = px(PAD_Y);
        for (item, label) in items.iter().zip(&self.labels) {
            let height = px(row_height(item));
            let (mut command, mut enabled) = (None, false);
            let (mut normal, mut selected) = (None, None);
            if let Some(label) = label {
                if let MenuItem::Action {
                    command: id,
                    enabled: active,
                    ..
                } = item
                {
                    command = Some(*id);
                    enabled = *active;
                    normal = Some(self.action(gfx, layers, top, item, &label.normal, self.ink)?);
                    if let Some(brush) = &label.selected {
                        let visual = self.action(gfx, layers, top, item, brush, Ink::Light)?;
                        visual.SetIsVisible(false)?;
                        selected = Some(visual);
                    }
                } else {
                    self.header(gfx, layers, top, &label.normal)?;
                }
            } else {
                self.divider(gfx, layers, top)?;
            }
            rows.push(Row {
                command,
                enabled,
                top,
                height,
                normal,
                selected,
                mnemonic: label.as_ref().and_then(|l| l.mnemonic),
                search: label
                    .as_ref()
                    .map_or_else(String::new, |l| l.search.clone()),
            });
            top += height;
        }
        Ok((selection, rows))
    }

    fn header(
        &self,
        gfx: &Gfx,
        layers: &VisualCollection,
        top: f32,
        label: &LabelBrush,
    ) -> Result<()> {
        let group = gfx.compositor.CreateContainerVisual()?;
        add_sprite(
            &group.Children()?,
            label.brush.cast()?,
            self.columns.right,
            top + ((HEADER - 2.) * self.scale - label.height).round(),
            label.width,
            label.height,
        )?;
        group.SetOpacity(HEADER_OPACITY)?;
        layers.InsertAtTop(&group)?;
        Ok(())
    }

    fn divider(&self, gfx: &Gfx, layers: &VisualCollection, top: f32) -> Result<()> {
        let line = if self.ink == Ink::Light {
            rgba(255, 255, 255, 38)
        } else {
            rgba(0, 0, 0, 32)
        };
        let inset = self.columns.right;
        // A single physical hairline stays crisp at fractional scaling.
        add_sprite(
            layers,
            gfx.compositor.CreateColorBrushWithColor(line)?.cast()?,
            inset,
            top + (SEPARATOR * self.scale / 2.).floor(),
            self.width - inset * 2.,
            1.,
        )
    }

    fn action(
        &self,
        gfx: &Gfx,
        layers: &VisualCollection,
        top: f32,
        item: &MenuItem,
        label: &LabelBrush,
        ink: Ink,
    ) -> Result<Visual> {
        let MenuItem::Action {
            checked,
            enabled,
            icon,
            ..
        } = item
        else {
            unreachable!()
        };
        let group = gfx.compositor.CreateContainerVisual()?;
        let children = group.Children()?;
        let row_height = (ROW * self.scale).round();
        let y = |height: f32| top + ((row_height - height) / 2.).round();
        add_sprite(
            &children,
            label.brush.cast()?,
            self.columns.text,
            y(label.height),
            label.width,
            label.height,
        )?;
        if let Some(icon) = icon {
            match icon {
                MenuIcon::Symbol(symbol) => {
                    let picture = gfx.glyph_brush(&[(*symbol, 1.)], self.scale * 0.94, ink)?;
                    add_sprite(
                        &children,
                        picture.brush.cast()?,
                        self.columns.icon,
                        y(picture.height),
                        picture.width,
                        picture.height,
                    )?;
                }
                MenuIcon::Image(image) => {
                    let dark = (ink == Ink::Dark && is_white_glyph(image))
                        .then(|| tinted(image, DARK_GLYPH));
                    let size = self.columns.icon_size;
                    if let Ok(brush) = gfx.icon_brush(dark.as_ref().unwrap_or(image), size as u32) {
                        add_sprite(
                            &children,
                            brush.cast()?,
                            self.columns.icon,
                            y(size),
                            size,
                            size,
                        )?;
                    }
                }
            }
        }
        if *checked {
            let mark = gfx.glyph_brush(&[(CHECK_MARK, 1.)], self.scale * 0.75, ink)?;
            add_sprite(
                &children,
                mark.brush.cast()?,
                self.columns.mark,
                y(mark.height),
                mark.width,
                mark.height,
            )?;
        }
        if !*enabled {
            group.SetOpacity(0.52)?;
        }
        layers.InsertAtTop(&group)?;
        Ok(group.cast()?)
    }
}

fn row_height(item: &MenuItem) -> f32 {
    match item {
        MenuItem::Action { .. } => ROW,
        MenuItem::Header(_) => HEADER,
        MenuItem::Separator => SEPARATOR,
    }
}

fn measure_label(
    gfx: &Gfx,
    item: &MenuItem,
    scale: f32,
    ink: Ink,
    available: f32,
) -> Result<Option<Label>> {
    let (text, mnemonic, header, enabled) = match item {
        MenuItem::Action { label, enabled, .. } => {
            let (text, key) = strip_mnemonic(label);
            (text, key, false, *enabled)
        }
        MenuItem::Header(text) => (text.clone(), None, true, false),
        MenuItem::Separator => return Ok(None),
    };
    let font = if header { HEADER_FONT } else { FONT };
    let draw = |ink| gfx.text_brush_fitted(&text, scale, font, header, ink, available);
    let normal = draw(ink)?;
    // On dark menus the foreground is already white. Reuse the whole row.
    let selected = if enabled && ink != Ink::Light {
        Some(draw(Ink::Light)?)
    } else {
        None
    };
    let search = if enabled {
        text.trim_start().to_lowercase()
    } else {
        String::new()
    };
    Ok(Some(Label {
        normal,
        selected,
        search,
        mnemonic,
    }))
}

fn selection(gfx: &Gfx, width: f32, scale: f32) -> Result<ShapeVisual> {
    let c = &gfx.compositor;
    let px = |dip: f32| (dip * scale).round();
    let size = Vector2::new(width - px(INSET) * 2., px(ROW) - 2.);
    let shape = c.CreateRoundedRectangleGeometry()?;
    shape.SetSize(size)?;
    shape.SetCornerRadius(Vector2::new(px(SELECTION_RADIUS), px(SELECTION_RADIUS)))?;
    let fill = c.CreateSpriteShapeWithGeometry(&shape)?;
    fill.SetFillBrush(&c.CreateColorBrushWithColor(accent())?)?;
    let visual = c.CreateShapeVisual()?;
    visual.Shapes()?.Append(&fill)?;
    visual.SetSize(size)?;
    visual.SetIsVisible(false)?;
    Ok(visual)
}
