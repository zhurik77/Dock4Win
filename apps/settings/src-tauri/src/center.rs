//! The panel shares Settings' single-instance process, never a polling daemon.
mod requests;
mod seam;
use muelle_shell::{launcher, monitor, status, system};
use std::sync::{Mutex, OnceLock};
use tauri::utils::config::WindowConfig;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::POINT;

type Destination = (String, Option<(i32, i32)>);

#[derive(Default)]
pub struct Panel(Mutex<String>, requests::Requests<Destination>);

fn nook_page(page: &str) -> bool {
    matches!(
        page,
        "nook" | "nook-hover" | "nook-files" | "nook-media" | "nook-ai"
    )
}

fn valid(page: &str) -> bool {
    nook_page(page)
        || matches!(
            page,
            "control"
                | "notifications"
                | "windows"
                | "spaces"
                | "plugins"
                | "settings"
                | "bluetooth"
                | "wifi"
        )
}

pub fn route(app: &AppHandle, args: &[String]) -> bool {
    let Some(page) = args
        .iter()
        .find_map(|s| s.strip_prefix("--center="))
        .filter(|s| valid(s))
    else {
        return false;
    };
    if let Err(error) = show(app, page, super::navigation::display_point(args)) {
        muelle_shell::log::line(&format!("Ultimate: {error}"));
        return false;
    }
    true
}

#[tauri::command]
pub fn center_page(state: tauri::State<'_, Panel>) -> Result<String, String> {
    state
        .0
        .lock()
        .map(|value| value.clone())
        .map_err(|_| "Panel unavailable".to_owned())
}

#[tauri::command]
pub async fn open_center(app: AppHandle, page: String) -> Result<(), String> {
    if !valid(&page) {
        return Err("Unknown panel".into());
    }
    let point = app.cursor_position().ok().map(|p| (p.x as i32, p.y as i32));
    show(&app, &page, point)
}

fn show(app: &AppHandle, page: &str, point: Option<(i32, i32)>) -> Result<(), String> {
    app.state::<Panel>()
        .1
        .run((page.to_owned(), point), |(page, point)| {
            show_once(app, page, *point)
        })
}

fn panel_config(settings: &WindowConfig, page: &str) -> WindowConfig {
    let nook = nook_page(page);
    WindowConfig {
        label: "center".into(),
        title: "Dock4Win".into(),
        center: false,
        width: if nook { 570. } else { 420. },
        height: if nook { 334. } else { 630. },
        focus: !matches!(page, "nook-files" | "nook-hover"),
        min_width: None,
        min_height: None,
        resizable: false,
        always_on_top: true,
        // A shared HWND backdrop paints the entire WebView rectangle. Let the
        // WebView composite its own rounded surfaces and scroll them together.
        transparent: true,
        window_effects: None,
        shadow: false,
        skip_taskbar: true,
        visible: false,
        ..settings.clone()
    }
}

fn show_once(app: &AppHandle, page: &str, point: Option<(i32, i32)>) -> Result<(), String> {
    if page == "settings" {
        super::show_window(app, point);
        return Ok(());
    }
    let hover = page == "nook-hover";
    if hover && app.get_webview_window("center").is_some() {
        return Ok(());
    }
    *app.state::<Panel>()
        .0
        .lock()
        .map_err(|_| "Panel unavailable")? = page.to_owned();
    let panel = if let Some(window) = app.get_webview_window("center") {
        seam::disconnect(&window);
        window
            .emit("center-page", page)
            .map_err(|e| e.to_string())?;
        window
    } else {
        let settings = app.config().app.windows.first().ok_or("Missing Settings")?;
        let config = panel_config(settings, page);
        WebviewWindowBuilder::from_config(app, &config)
            .and_then(|b| b.build())
            .map_err(|e| e.to_string())?
    };
    let mut join = None;
    if let Some(screen) = point
        .and_then(|(x, y)| system::monitor_at(POINT { x, y }))
        .or_else(system::primary_monitor)
    {
        let (x, y, w, h) = if nook_page(page) {
            let config = super::get_config();
            let fallback = nook_bounds(&screen, config.menu_bar_island_position, point);
            join = seam::find(&screen, fallback.3, config.menu_bar_island_merged);
            join.as_ref().map_or(fallback, |j| j.bounds)
        } else {
            bounds(&screen)
        };
        panel
            .set_position(tauri::PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        panel
            .set_size(tauri::PhysicalSize::new(w as u32, h as u32))
            .map_err(|e| e.to_string())?;
    }
    if hover {
        if join.is_none() {
            return panel.close().map_err(|e| e.to_string());
        }
        use windows::Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow},
        };
        let hwnd = panel.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: reveal our own hover window without interrupting keyboard input.
        unsafe {
            let _ = ShowWindow(HWND(hwnd.0), SW_SHOWNOACTIVATE);
        }
    } else {
        panel.show().map_err(|e| e.to_string())?;
        if page != "nook-files" {
            panel.set_focus().map_err(|e| e.to_string())?;
        }
    }
    if let Some(join) = join {
        seam::connect(&panel, join, hover)?;
    }
    Ok(())
}

fn nook_bounds(
    m: &system::Monitor,
    position: muelle_config::IslandPosition,
    point: Option<(i32, i32)>,
) -> (i32, i32, i32, i32) {
    use muelle_config::IslandPosition;
    let px = |n: f32| (n * m.scale).round() as i32;
    let w = px(570.).min(m.work_right - m.work_left).max(1);
    let mid = m.screen.left + (m.screen.right - m.screen.left) / 2;
    // Clicks in the strip or in its preview anchor the expanded panel.
    // Opening from Settings instead uses the configured side of this display.
    let from_bar = point.filter(|(_, y)| (m.screen.top..=m.screen.top + px(170.)).contains(y));
    let anchor = match position {
        IslandPosition::Left => from_bar
            .filter(|(x, _)| *x < mid)
            .map_or(m.work_left + w / 2, |(x, _)| x),
        IslandPosition::Right => from_bar
            .filter(|(x, _)| *x > mid)
            .map_or(m.work_right - w / 2, |(x, _)| x),
        _ => mid,
    };
    let x = (anchor - w / 2).clamp(m.work_left, (m.work_right - w).max(m.work_left));
    let y = (m.screen.top + px(28.))
        .max(m.work_top)
        .min(m.work_bottom - 1);
    (x, y, w, px(334.).min(m.work_bottom - y).max(1))
}

fn bounds(m: &system::Monitor) -> (i32, i32, i32, i32) {
    let px = |n: f32| (n * m.scale).round() as i32;
    let gap = px(8.);
    let top = m.work_top.max(m.screen.top + px(26.)) + gap;
    let w = px(420.).min(m.work_right - m.work_left - 2 * gap).max(1);
    let h = (m.work_bottom - top - gap).max(1);
    (m.work_right - w - gap, top, w, h)
}

#[derive(serde::Serialize)]
pub struct Snapshot {
    cpu: Option<u8>,
    ram: Option<u8>,
    up: String,
    down: String,
    battery: Option<u8>,
    network: &'static str,
    plugins: Vec<String>,
}

fn read_snapshot() -> Result<Snapshot, String> {
    static SAMPLER: OnceLock<Mutex<monitor::Sampler>> = OnceLock::new();
    let reading = SAMPLER
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "Unavailable")?
        .sample();
    let rate = |value: Option<u64>| {
        value
            .map(|v| monitor::format_rate(v, false))
            .unwrap_or_else(|| "—".into())
    };
    let network = match status::network() {
        status::Network::Offline => "offline",
        status::Network::Airplane => "airplane",
        status::Network::Ethernet => "Ethernet",
        status::Network::Wifi {
            has_internet: true, ..
        } => "Wi-Fi",
        status::Network::Wifi { .. } => "local",
    };
    Ok(Snapshot {
        cpu: reading.cpu,
        ram: reading.memory,
        up: rate(reading.up),
        down: rate(reading.down),
        battery: system::battery().map(|b| b.percent),
        network,
        plugins: if super::get_config().menu_bar_plugins {
            muelle_config::plugins::read()
        } else {
            Vec::new()
        },
    })
}

#[tauri::command]
pub async fn center_snapshot() -> Result<Snapshot, String> {
    tauri::async_runtime::spawn_blocking(read_snapshot)
        .await
        .map_err(|_| "Sample failed")?
}

fn action(action: &str) -> Result<(), String> {
    match action {
        "notifications" => launcher::open_notifications(),
        "task-view" => launcher::open_task_view(),
        "quick" => launcher::open_quick_settings(),
        "network" => launcher::open_network_list(),
        "sound" => launcher::open_sound(),
        "power" => launcher::open_power_settings(),
        "bluetooth" => launcher::open_bluetooth(),
        "display" => return launcher::open("ms-settings:display").map_err(|e| e.to_string()),
        "focus" => return launcher::open("ms-settings:quiethours").map_err(|e| e.to_string()),
        _ => return Err("Unknown system action".into()),
    }
    Ok(())
}

#[tauri::command]
pub async fn center_action(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || self::action(&action))
        .await
        .map_err(|_| "Action failed")?
}

#[derive(serde::Serialize)]
pub struct Audio {
    percent: u8,
    muted: bool,
}

fn valid_audio(percent: Option<u8>, toggle: bool) -> bool {
    percent.is_none_or(|n| n <= 100) && !(toggle && percent.is_some())
}

// Synchronous Tauri commands run on the COM-initialized WebView UI thread.
// Follow the current output only for the duration of a read or a committed edit.
#[tauri::command]
pub fn center_audio(
    window: WebviewWindow,
    percent: Option<u8>,
    toggle: bool,
) -> Result<Audio, String> {
    if window.label() != "center" || !valid_audio(percent, toggle) {
        return Err("Invalid audio command".into());
    }
    let handle = window.hwnd().map_err(|e| e.to_string())?;
    let mut watch = status::AudioWatch::new(handle.0 as isize, 0).ok_or("No output device")?;
    if let Some(p) = percent {
        watch.set_percent(p).map_err(|e| e.to_string())?;
    } else if toggle {
        watch.toggle_mute().map_err(|e| e.to_string())?;
    }
    let volume = watch.volume().ok_or("No output device")?;
    Ok(Audio {
        percent: volume.percent,
        muted: volume.muted,
    })
}

#[cfg(test)]
mod tests;
