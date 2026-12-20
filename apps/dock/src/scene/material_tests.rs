use super::*;

#[test]
fn menu_strip_has_one_flat_high_contrast_tint_on_every_desktop() {
    for material in Material::ALL {
        for glass in Glass::ALL {
            for light in [false, true] {
                let bar = Theme::for_bar(Look {
                    material,
                    glass,
                    light,
                });
                assert_eq!(bar.tint.A == 255, !glass.is_translucent());
                assert_eq!(bar.glass, glass);
                assert!(!bar.lens && bar.sheen == 0);
                let channels = [bar.tint.R, bar.tint.G, bar.tint.B];
                // Bound the contrast even over a completely black/white window.
                let alpha = u32::from(bar.tint.A);
                assert!(channels.into_iter().all(|c| {
                    let base = u32::from(c) * alpha / 255;
                    if light {
                        base >= 140
                    } else {
                        base + (255 - alpha) <= 116
                    }
                }));
            }
        }
    }
}

#[test]
fn menu_strip_materials_differ_even_when_their_base_palette_matches() {
    for light in [false, true] {
        for glass in [Glass::Blurred, Glass::Translucent] {
            let opacity = |material| {
                Theme::for_bar(Look {
                    material,
                    light,
                    glass,
                })
                .tint
                .A
            };
            assert!(opacity(Material::Clear) < opacity(Material::LiquidGlass));
            assert!(opacity(Material::LiquidGlass) < opacity(Material::Standard));
            assert!(opacity(Material::Standard) < opacity(Material::Frosted));
        }
    }
}

#[test]
#[ignore = "Private compositor, no visible window or preference changes"]
fn dock_shimmer_waits_for_preferences_and_stops_when_hidden_or_disabled() -> Result<()> {
    use muelle_core::layout::{Metrics, layout};
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    // SAFETY: this test owns a private dispatcher on the current thread.
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let layout = layout(&[ItemKind::Icon], &Metrics::DEFAULT);
    let scene = Scene::build(
        &gfx,
        &SceneInput {
            layout: &layout,
            contents: &[SlotContent::default()],
            theme: Theme::new(Look {
                material: Material::LiquidGlass,
                light: false,
                glass: Glass::Translucent,
            }),
            scale: 1.0,
            frame: DockFrame::new(DockEdge::Bottom, (0.0, 0.0), layout.height),
            remove_label: None,
        },
    )?;
    let shimmer = scene
        .shimmer
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("missing shimmer"))?;
    assert!(!shimmer.enabled.get());
    assert!(!shimmer.visual.IsVisible()?);
    scene.set_shimmer_enabled(true);
    scene.set_shimmer_visible(true)?;
    assert_eq!(shimmer.running.get(), animations_enabled());
    assert_eq!(shimmer.visual.IsVisible()?, shimmer.running.get());
    scene.set_shimmer_visible(false)?;
    assert!(!shimmer.running.get());
    scene.set_shimmer_enabled(false);
    scene.set_shimmer_visible(true)?;
    assert!(!shimmer.running.get());
    assert!(!shimmer.visual.IsVisible()?);
    Ok(())
}

#[test]
fn opaque_bar_drops_the_hidden_host_sample_and_lens() {
    for material in Material::ALL {
        let bar = Theme::for_bar(Look {
            light: false,
            material,
            glass: Glass::Blurred,
        });
        let matched = bar.tinted([9, 14, 21]);
        assert_eq!(matched.tint, rgba(9, 14, 21, 255));
        assert!(!matched.lens);
        assert!(!matched.glass.has_backdrop());
        assert!(bar.glass.has_backdrop());
    }
}

#[test]
fn popup_panels_keep_one_translucent_tint_in_each_palette() {
    for light in [false, true] {
        let standard = Theme::for_popup_look(Look {
            material: Material::Standard,
            light,
            glass: Glass::Blurred,
        });
        // Settings uses rgba(246,246,248,.55) / rgba(40,40,44,.5).
        let sidebar = if light {
            rgba(246, 246, 248, 140)
        } else {
            rgba(40, 40, 44, 128)
        };
        assert_eq!(standard.panel_tint, sidebar);
        for material in Material::ALL {
            for glass in [Glass::Blurred, Glass::Translucent] {
                let look = Look {
                    material,
                    light,
                    glass,
                };
                let owner = Theme::new(look);
                let popup = Theme::for_popup_look(look);
                assert_eq!(popup.panel_tint, owner.panel_tint);
                assert_eq!(popup.tint, owner.panel_tint);
                // The foreground coating leaves the backdrop or wallpaper visible.
                assert!((112..=160).contains(&popup.panel_tint.A));
            }
        }
    }
}

#[test]
fn bar_popups_preserve_explicit_materials_and_readable_solid_fallbacks() {
    for material in Material::ALL {
        for light in [false, true] {
            for glass in Glass::ALL {
                let look = Look {
                    material,
                    light,
                    glass,
                };
                let popup = Theme::for_popup_look(look);
                let expected = Theme::new(look);
                assert_eq!(popup.light, light);
                assert_eq!(popup.glass, glass);
                assert_eq!(popup.panel_tint, expected.panel_tint);
                assert_eq!(popup.rim, expected.rim);
                assert_eq!(popup.sheen, expected.sheen);
                assert_eq!(
                    popup.lens,
                    material == Material::LiquidGlass && glass.is_translucent()
                );
                assert_eq!(popup.panel_tint.A == 255, !glass.is_translucent());
            }
        }
    }
}

#[test]
fn group_tiles_use_the_dock_material_and_stay_opaque_only_in_solid_fallback() {
    for material in Material::ALL {
        for light in [false, true] {
            for glass in Glass::ALL {
                let theme = Theme::new(Look {
                    material,
                    light,
                    glass,
                });
                let group = theme.group_style();
                assert_eq!(group.fill, theme.tint);
                assert_eq!(group.sheen.A, theme.sheen);
                assert_eq!(group.rim_top.A, theme.rim[0]);
                assert_eq!(group.fill.A == 255, !glass.is_translucent());
                assert_eq!(group.ink.R < 100, light);
            }
        }
    }
    let palette = |material| {
        Theme::new(Look {
            material,
            light: false,
            glass: Glass::Blurred,
        })
        .group_style()
    };
    assert_ne!(palette(Material::Frosted), palette(Material::Clear));
    assert_ne!(palette(Material::Frosted), palette(Material::LiquidGlass));
}

#[test]
#[ignore = "Offscreen compositor surfaces only; no desktop, input or settings changes"]
fn native_group_tiles_draw_themed_icons_loading_cells_and_overflow_at_each_scale() -> Result<()> {
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let icon = IconImage {
        width: 2,
        height: 2,
        bgra: [80, 130, 190, 255].repeat(4),
    };
    for material in Material::ALL {
        for light in [false, true] {
            for glass in Glass::ALL {
                let style = Theme::new(Look {
                    material,
                    light,
                    glass,
                })
                .group_style();
                for side in [32, 48, 96, 144] {
                    for (icons, count) in [
                        ([None; 4], 1),
                        ([Some(&icon); 4], 4),
                        ([Some(&icon); 4], 12),
                    ] {
                        let brush = gfx.group_brush(side, &icons, count, style)?;
                        assert!(brush.Surface().is_ok());
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn frosted_keeps_the_backdrop_visible_and_its_text_panels_denser() {
    for light in [false, true] {
        let look = Look {
            material: Material::Frosted,
            light,
            glass: Glass::Blurred,
        };
        let dock = Theme::new(look);
        let bar = Theme::for_bar(look);
        // The icon surface retains at least 40% of its backdrop. The narrow
        // text strip keeps a uniform base for contrast.
        assert!(255 - u16::from(dock.tint.A) >= 102);
        assert!(bar.tint.A < 255 && bar.tint.A > dock.tint.A);
        assert!(dock.panel_tint.A > dock.tint.A);
        assert_eq!(dock.light, light);
    }
    let light = Theme::new(Look {
        material: Material::Frosted,
        light: true,
        glass: Glass::Blurred,
    });
    let dark = Theme::new(Look {
        material: Material::Frosted,
        light: false,
        glass: Glass::Blurred,
    });
    assert!(light.tint.R > dark.tint.R && light.tint.G > dark.tint.G && light.tint.B > dark.tint.B);
}

#[test]
fn solid_fallback_is_opaque_while_translucent_preserves_explicit_themes_without_backdrop() {
    for material in Material::ALL {
        for light in [false, true] {
            let solid = Look {
                material,
                light,
                glass: Glass::Solid,
            };
            let dock = Theme::new(solid);
            let bar = Theme::for_bar(solid);
            assert!(!dock.glass.has_backdrop() && !dock.glass.is_translucent());
            assert!(!bar.glass.has_backdrop() && !bar.glass.is_translucent());
            assert_eq!(dock.tint.A, 255);
            assert_eq!(dock.panel_tint.A, 255);
            assert_eq!(bar.tint.A, 255);
            assert!(!dock.lens && !bar.lens);

            let blurred = Look {
                glass: Glass::Blurred,
                ..solid
            };
            let translucent = Look {
                glass: Glass::Translucent,
                ..solid
            };
            let dock_blur = Theme::new(blurred);
            let dock_alpha = Theme::new(translucent);
            let bar_blur = Theme::for_bar(blurred);
            let bar_alpha = Theme::for_bar(translucent);
            assert!(!dock_alpha.glass.has_backdrop() && dock_alpha.glass.is_translucent());
            assert_eq!(dock_alpha.tint, dock_blur.tint);
            assert_eq!(dock_alpha.panel_tint, dock_blur.panel_tint);
            assert_eq!(dock_alpha.sheen, dock_blur.sheen);
            assert_eq!(dock_alpha.rim, dock_blur.rim);
            assert_eq!(dock_alpha.lens, dock_blur.lens);
            assert_eq!(bar_alpha.tint, bar_blur.tint);
            assert!(dock_alpha.tint.A < 255);
            assert!(dock_alpha.panel_tint.A < 255);
            assert!(bar_alpha.tint.A < 255);
        }
    }
}

#[test]
#[ignore = "Native composition regression; no windows, wallpaper or system preference changes"]
fn glass_materials_build_bounded_backdrop_layers_only_when_windows_allows_them() -> Result<()> {
    use windows::{
        UI::Composition::{
            CompositionBackdropBrush, CompositionColorBrush, CompositionLinearGradientBrush,
        },
        Win32::System::WinRT::{
            CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
        },
    };
    // SAFETY: Only this thread's private dispatcher/compositor is created.
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    fn panel_brushes(root: &ContainerVisual, brushes: &mut Vec<CompositionBrush>) -> Result<()> {
        if let Ok(sprite) = root.cast::<SpriteVisual>() {
            brushes.push(sprite.Brush()?);
        }
        for child in root.Children()? {
            if let Ok(container) = child.cast::<ContainerVisual>() {
                panel_brushes(&container, brushes)?;
            }
        }
        Ok(())
    }
    for material in Material::ALL {
        for light in [false, true] {
            for glass in Glass::ALL {
                let look = Look {
                    material,
                    light,
                    glass,
                };
                let backdrop = glass.has_backdrop();
                let translucent = glass.is_translucent();
                for theme in [Theme::new(look), Theme::for_popup_look(look)] {
                    let fills = theme.fills(&gfx)?;
                    let backdrops = fills
                        .iter()
                        .filter(|brush| brush.cast::<CompositionBackdropBrush>().is_ok())
                        .count();
                    assert_eq!(backdrops, usize::from(backdrop));
                    let tint = fills[usize::from(backdrop)]
                        .cast::<CompositionColorBrush>()?
                        .Color()?;
                    assert_eq!(tint, theme.tint);
                    assert_eq!(tint.A == 255, !translucent);
                    let lens = material == Material::LiquidGlass && translucent;
                    assert_eq!(fills.len(), 1 + usize::from(backdrop) + usize::from(lens));
                    if lens {
                        let coating_index = 1 + usize::from(backdrop);
                        let coating =
                            fills[coating_index].cast::<CompositionLinearGradientBrush>()?;
                        assert_eq!(
                            coating.ColorStops()?.Size()? as usize,
                            lens_coating_stops(light).len()
                        );
                        assert_eq!(coating.EndPoint()?, v2(0.0, 1.0));
                        for (edge, start, end) in [
                            (DockEdge::Left, v2(1.0, 0.0), v2(0.0, 0.0)),
                            (DockEdge::Right, v2(0.0, 0.0), v2(1.0, 0.0)),
                        ] {
                            let fills = theme.fills_on(&gfx, edge)?;
                            let coating =
                                fills[coating_index].cast::<CompositionLinearGradientBrush>()?;
                            assert_eq!((coating.StartPoint()?, coating.EndPoint()?), (start, end));
                        }
                    }
                    // Build the real clipped surface as well as its brushes. This
                    // catches unsupported compositor calls without touching the desktop.
                    let panel = theme.panel(&gfx, v2(320.0, 160.0), 20.0, 1.0)?;
                    assert_eq!(panel.Children()?.Count()?, 2);
                    let rim_visual = panel
                        .Children()?
                        .into_iter()
                        .last()
                        .ok_or_else(|| anyhow::anyhow!("missing rim visual"))?
                        .cast::<ShapeVisual>()?;
                    assert_eq!(
                        rim_visual.Shapes()?.Size()? as usize,
                        1 + usize::from(lens),
                        "Liquid Glass adds an inner refractive bevel inside the existing rim visual"
                    );
                    let mut brushes = Vec::new();
                    panel_brushes(&panel, &mut brushes)?;
                    assert_eq!(
                        brushes
                            .iter()
                            .filter(|b| b.cast::<CompositionBackdropBrush>().is_ok())
                            .count(),
                        usize::from(backdrop),
                        "real panels must use the native backdrop only when Windows allows it"
                    );
                    let tints: Vec<_> = brushes
                        .iter()
                        .filter_map(|b| b.cast::<CompositionColorBrush>().ok())
                        .collect();
                    assert_eq!(tints.len(), 1, "do not compound translucent tints");
                    assert_eq!(tints[0].Color()?, theme.panel_tint);
                    assert_eq!(
                        brushes.len(),
                        usize::from(backdrop) + 1 + 2 * usize::from(lens)
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn liquid_glass_has_a_quieter_centre_and_readable_panels_in_both_palettes() {
    for light in [false, true] {
        let look = Look {
            material: Material::LiquidGlass,
            light,
            glass: Glass::Blurred,
        };
        let liquid = Theme::new(look);
        let standard = Theme::new(Look {
            material: Material::Standard,
            ..look
        });
        let frosted = Theme::new(Look {
            material: Material::Frosted,
            ..look
        });
        assert!(liquid.tint.A < standard.tint.A);
        assert!(liquid.tint.A < frosted.tint.A);
        assert!(liquid.rim[0] > frosted.rim[0]);
        assert!(liquid.rim[3] > frosted.rim[3]);
        assert!(liquid.panel_tint.A < frosted.panel_tint.A);
        assert_eq!(liquid.shadow, standard.shadow);
        assert!(liquid.lens && !Theme::for_bar(look).lens);
        assert!(!frosted.lens);

        let coating = lens_coating_stops(light);
        assert!(coating.iter().any(|(_, c)| c.A == 0));
        assert!(coating[0].1.A > 0 && coating[coating.len() - 1].1.A > 0);
        let bevel = lens_bevel_stops(light);
        assert!(bevel.iter().any(|(_, c)| c.A == 0));
        assert!(bevel[0].1.A > 0 && bevel[bevel.len() - 1].1.A > 0);
    }
    assert_ne!(lens_coating_stops(true), lens_coating_stops(false));
    assert_ne!(lens_bevel_stops(true), lens_bevel_stops(false));
}
