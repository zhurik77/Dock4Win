//! Separate the persistent full-width material from the menu's changing content.

use super::{ContainerVisual, Gfx, Result, Theme, Vector2};

struct Base {
    theme: Theme,
    size: Vector2,
    visual: ContainerVisual,
}

impl Base {
    fn new(gfx: &Gfx, theme: Theme, size: Vector2) -> Result<Self> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        visual.SetSize(size)?;
        let layers = visual.Children()?;
        for brush in theme.fills(gfx)? {
            let fill = gfx.compositor.CreateSpriteVisual()?;
            fill.SetSize(size)?;
            fill.SetBrush(&brush)?;
            layers.InsertAtTop(&fill)?;
        }
        Ok(Self {
            theme,
            size,
            visual,
        })
    }
}

#[derive(Default)]
pub(crate) struct BarLayers {
    base: Option<Base>,
    foreground: Option<ContainerVisual>,
}

impl BarLayers {
    /// Keep the strip attached across clock, meter and popup updates.
    /// Only the strip's own size is relevant. The expanded popup may extend
    /// below it and the compositor animates both through the same parent.
    pub(crate) fn present(
        &mut self,
        gfx: &Gfx,
        surface: &ContainerVisual,
        theme: Theme,
        size: Vector2,
        content: &ContainerVisual,
    ) -> Result<()> {
        let children = surface.Children()?;
        if self
            .base
            .as_ref()
            .is_none_or(|old| old.theme != theme || old.size != size)
        {
            let next = Base::new(gfx, theme, size)?;
            children.InsertAtBottom(&next.visual)?;
            if let Some(old) = &self.base {
                children.Remove(&old.visual)?;
            }
            self.base = Some(next);
        }
        children.InsertAtTop(content)?;
        if let Some(old) = &self.foreground {
            children.Remove(old)?;
        }
        self.foreground = Some(content.clone());
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn foreground(&self) -> Result<ContainerVisual> {
        self.foreground
            .clone()
            .ok_or_else(|| anyhow::anyhow!("menu content missing"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::v2;
    use super::*;
    use crate::appearance::{Glass, Look, Material};
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };

    #[test]
    #[ignore = "Native composition regression; private dispatcher, no visible windows"]
    fn bar_content_updates_keep_one_flat_fill_until_geometry_or_material_changes() -> Result<()> {
        // SAFETY: a private compositor and dispatcher are created on this test thread.
        let _queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?
        };
        let gfx = Gfx::new()?;
        let surface = gfx.compositor.CreateContainerVisual()?;
        let theme = Theme::for_bar(Look {
            light: false,
            material: Material::LiquidGlass,
            glass: Glass::Blurred,
        });
        let mut layers = BarLayers::default();
        let draw = |layers: &mut BarLayers, theme: Theme, width: f32| -> Result<_> {
            let content = gfx.compositor.CreateContainerVisual()?;
            layers.present(&gfx, &surface, theme, v2(width, 35.), &content)?;
            assert_eq!(surface.Children()?.Count()?, 2);
            assert_eq!(layers.foreground()?, content);
            let base = layers
                .base
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("menu background missing"))?;
            assert_eq!(
                base.visual.Children()?.Count()?,
                if theme.has_backdrop() { 2 } else { 1 }
            );
            Ok(base.visual.clone())
        };
        let first = draw(&mut layers, theme, 3840.)?;
        for _ in 0..32 {
            assert_eq!(draw(&mut layers, theme, 3840.)?, first);
        }
        assert_eq!(gfx.refresh_backdrops(&surface)?, 1);
        assert_eq!(draw(&mut layers, theme, 3840.)?, first);
        let resized = draw(&mut layers, theme, 1920.)?;
        assert_ne!(resized, first);
        assert_ne!(
            draw(&mut layers, theme.tinted([15, 20, 32]), 1920.)?,
            resized
        );
        assert_eq!(gfx.refresh_backdrops(&surface)?, 0);
        let clear = Theme::for_bar(Look {
            light: false,
            material: Material::Clear,
            glass: Glass::Translucent,
        });
        assert_ne!(draw(&mut layers, clear, 1920.)?, resized);
        assert_eq!(gfx.refresh_backdrops(&surface)?, 0);
        assert_ne!(draw(&mut layers, theme, 1920.)?, resized);
        assert_eq!(gfx.refresh_backdrops(&surface)?, 1);
        Ok(())
    }
}
