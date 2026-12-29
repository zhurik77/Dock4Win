use super::*;

#[test]
fn placement_respects_negative_origins_and_flips_before_clipping() {
    let area = RECT {
        left: -1800,
        top: -40,
        right: -4,
        bottom: 950,
    };
    let anchor = POINT { x: -13, y: 920 };
    assert_eq!(Placement::Below.corner(anchor, 250, 300, area), (-254, 620));
    assert_eq!(Placement::Right.corner(anchor, 250, 300, area), (-263, 650));
}

#[test]
#[ignore = "Requires Windows compositor; no visible windows"]
fn native_menu_rows_keep_checks_symbols_and_text_separate() -> Result<()> {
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
    let items = [
        MenuItem::Action {
            command: 1,
            label: "Очень длинное имя && title ".repeat(100),
            checked: true,
            enabled: true,
            icon: Some(MenuIcon::Image(icon(&[[255, 255, 255, 255]]))),
        },
        MenuItem::Separator,
        MenuItem::symbol(2, "Настройки", glyph::SETTINGS),
    ];
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for ink in [Ink::Dark, Ink::Light] {
            let root = gfx.compositor.CreateContainerVisual()?;
            let room = Vector2::new(700. * scale, 500. * scale);
            let body = body::Body::measure(&gfx, &items, scale, ink, room)?;
            assert!(body.width <= 420. * scale);
            let (_, rows) = body.draw(&gfx, &items, &root.Children()?)?;
            assert_eq!(rows.len(), 3);
            for i in [0, 2] {
                assert!(rows[i].normal.is_some());
                assert_eq!(rows[i].selected.is_some(), ink == Ink::Dark);
            }
            assert!(rows[0].top + rows[0].height < rows[2].top);
            assert!(!rows[1].enabled);
        }
    }
    Ok(())
}

#[test]
fn oversized_menus_delegate_to_windows_instead_of_hiding_actions() {
    let screen = RECT {
        left: -1920,
        top: -50,
        right: 0,
        bottom: 1030,
    };
    assert!(popup_fits(screen, 1900, 1060, 10));
    assert!(!popup_fits(screen, 300, 1061, 10));
    assert!(!popup_fits(screen, 1901, 100, 10));
}

#[test]
fn white_selection_text_stays_legible_over_every_accent() {
    for accent in [
        [255, 255, 255],
        [255, 238, 0],
        [20, 200, 190],
        [10, 132, 255],
        [25, 30, 48],
    ] {
        let fill = selection_color(accent);
        assert!(1.05 / (luminance([fill.R, fill.G, fill.B]) + 0.05) >= 4.5);
    }
}

#[test]
#[ignore = "Private compositor surfaces only; no visible menu, focus or settings changes"]
fn native_context_menu_materials_keep_one_backdrop_and_honor_solid_fallbacks() -> Result<()> {
    use crate::appearance::Material;
    use windows::{
        UI::Composition::{
            CompositionBackdropBrush, CompositionColorBrush, CompositionLinearGradientBrush,
            SpriteVisual,
        },
        Win32::System::WinRT::{
            CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
        },
    };
    fn inspect(root: &ContainerVisual) -> Result<(usize, usize, Vec<Color>)> {
        let (mut backdrop, mut gradients, mut colors) = (0, 0, Vec::new());
        if let Ok(sprite) = root.cast::<SpriteVisual>()
            && let Ok(brush) = sprite.Brush()
        {
            backdrop += usize::from(brush.cast::<CompositionBackdropBrush>().is_ok());
            gradients += usize::from(brush.cast::<CompositionLinearGradientBrush>().is_ok());
            if let Ok(color) = brush.cast::<CompositionColorBrush>() {
                colors.push(color.Color()?);
            }
        }
        for child in root.Children()? {
            if let Ok(container) = child.cast::<ContainerVisual>() {
                let (b, g, c) = inspect(&container)?;
                backdrop += b;
                gradients += g;
                colors.extend(c);
            }
        }
        Ok((backdrop, gradients, colors))
    }
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    for material in Material::ALL {
        for light in [false, true] {
            for glass in crate::appearance::Glass::ALL {
                for scale in [1.0, 1.5, 2.0] {
                    let root = gfx.compositor.CreateContainerVisual()?;
                    let look = Look {
                        material,
                        light,
                        glass,
                    };
                    draw_popup_background(
                        &gfx,
                        &root.Children()?,
                        look,
                        280.0 * scale,
                        300.0 * scale,
                        scale,
                    )?;
                    assert_eq!(root.Children()?.Count()?, 1);
                    let (backdrops, gradients, colors) = inspect(&root)?;
                    assert_eq!(backdrops, usize::from(glass.has_backdrop()));
                    // Text menus have one tinted surface, without the Dock's lens.
                    assert_eq!(gradients, 0);
                    assert_eq!(colors.len(), 1);
                    assert_eq!(colors[0].A == 255, !glass.is_translucent());
                    assert!(colors[0].A >= 210);
                    assert_eq!(colors[0].R > 128, light);
                    let expected = Theme::for_context_menu(look)
                        .fills(&gfx)?
                        .into_iter()
                        .find_map(|brush| brush.cast::<CompositionColorBrush>().ok())
                        .ok_or_else(|| anyhow::anyhow!("missing shared panel tint"))?
                        .Color()?;
                    assert_eq!(colors[0], expected);
                }
            }
        }
    }
    Ok(())
}

fn icon(pixels: &[[u8; 4]]) -> IconImage {
    IconImage {
        width: pixels.len() as u32,
        height: 1,
        bgra: pixels.concat(),
    }
}

#[test]
fn only_white_glyphs_are_tinted_and_keep_their_shape() {
    // Premultiplied: half-transparent white is 128 in every channel.
    let glyph = icon(&[[255, 255, 255, 255], [128, 128, 128, 128], [0, 0, 0, 0]]);
    assert!(is_white_glyph(&glyph));
    assert!(!is_white_glyph(&icon(&[
        [255, 255, 255, 255],
        [200, 40, 0, 255]
    ])));
    assert!(!is_white_glyph(&icon(&[[0, 0, 0, 0]])));
    let dark = tinted(&glyph, 0x1F);
    assert_eq!(dark.bgra[..4], [0x1F, 0x1F, 0x1F, 255]);
    assert_eq!(dark.bgra[7], 128);
    assert_eq!(dark.bgra[8..], [0, 0, 0, 0]);
}

#[test]
#[ignore = "Requires an interactive Windows desktop; briefly opens a menu"]
fn keyboard_menu_opens_below_its_anchor_and_returns_the_selected_layout() -> Result<()> {
    use windows::Win32::{
        System::WinRT::{
            CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
        },
        UI::WindowsAndMessaging::GetWindowRect,
    };
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let owner = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Muelle menu test"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )?
    };
    let result = (|| -> Result<()> {
        let anchor = POINT { x: 600, y: 60 };
        let previous = unsafe { GetForegroundWindow() };
        let mut popup = Popup::open(
            &gfx,
            owner,
            &[
                MenuItem::action(1, "Español"),
                MenuItem::action(2, "English"),
            ],
            anchor,
            Look {
                material: crate::appearance::Material::Standard,
                light: true,
                glass: crate::appearance::Glass::Blurred,
            },
            Placement::Below,
            None,
        )?;
        // Moving straight to the first/last item must restore the previous
        // row's normal foreground, including when a light theme is active.
        popup.key(VK_HOME.0);
        assert_eq!(popup.hot, Some(0));
        popup.key(VK_END.0);
        assert_eq!(popup.hot, Some(1));
        assert!(popup.rows[0].normal.as_ref().unwrap().IsVisible()?);
        assert!(!popup.rows[0].selected.as_ref().unwrap().IsVisible()?);
        let mut bounds = RECT::default();
        unsafe {
            GetWindowRect(popup.hwnd, &mut bounds)?;
            // Exercise the popup's real modal path without injecting any
            // keyboard input into the user's application.
            PostMessageW(
                Some(popup.hwnd),
                WM_KEYDOWN,
                WPARAM(VK_DOWN.0 as usize),
                LPARAM(0),
            )?;
            PostMessageW(
                Some(popup.hwnd),
                WM_KEYDOWN,
                WPARAM(VK_RETURN.0 as usize),
                LPARAM(0),
            )?;
        }
        let chosen = popup.run();
        assert_eq!(bounds.top, anchor.y);
        assert_eq!(chosen, Some(1));
        assert_eq!(unsafe { GetForegroundWindow() }, previous);
        Ok(())
    })();
    unsafe {
        let _ = DestroyWindow(owner);
    }
    result
}

#[test]
fn strip_mnemonic_should_drop_the_marker_and_keep_its_letter() {
    assert_eq!(
        strip_mnemonic("Mostrar &escritorio"),
        ("Mostrar escritorio".to_owned(), Some('e'))
    );
    assert_eq!(
        strip_mnemonic("Show &Desktop"),
        ("Show Desktop".to_owned(), Some('d'))
    );
    assert_eq!(strip_mnemonic("A && B"), ("A & B".to_owned(), None));
}
