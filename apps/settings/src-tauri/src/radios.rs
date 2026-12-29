//! Access is requested on a user toggle, never during discovery or startup.
use std::{
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow};
use windows::Win32::System::Com::{CO_MTA_USAGE_COOKIE, CoDecrementMTAUsage, CoIncrementMTAUsage};
use windows::{
    Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::RuntimeType,
};
use windows_future::{AsyncStatus, IAsyncOperation};

type Outcome<T> = Result<T, &'static str>;

// WinRT radio factories can outlive an individual Tauri pool worker. Keep the
// MTA available between requests without keeping a background thread running.
#[derive(Default)]
pub struct Runtime(Mutex<Option<Lease>>);
struct Lease(usize);

impl Drop for Lease {
    fn drop(&mut self) {
        // SAFETY: this is the unique cookie acquired below. Windows permits
        // releasing it from a different thread when the app state is dropped.
        unsafe {
            let _ = CoDecrementMTAUsage(CO_MTA_USAGE_COOKIE(self.0 as *mut _));
        }
    }
}

impl Runtime {
    fn acquire(&self) -> Outcome<()> {
        let mut lease = self.0.lock().map_err(|_| "unavailable")?;
        if lease.is_none() {
            // SAFETY: called during a user request, never inside DLL teardown.
            let cookie = unsafe { CoIncrementMTAUsage() }.map_err(|_| "unavailable")?;
            *lease = Some(Lease(cookie.0 as usize));
        }
        Ok(())
    }
}

pub fn keep_alive(window: &WebviewWindow) -> Outcome<()> {
    window.state::<Runtime>().acquire()
}

fn parse(window: &str, kind: &str) -> Outcome<RadioKind> {
    match (window, kind) {
        ("center", "bluetooth") => Ok(RadioKind::Bluetooth),
        ("center", "wifi") => Ok(RadioKind::WiFi),
        _ => Err("invalid-radio"),
    }
}

fn state(state: RadioState) -> Option<bool> {
    match state {
        RadioState::On => Some(true),
        RadioState::Off => Some(false),
        _ => None,
    }
}

fn wait<T: RuntimeType + 'static>(
    op: windows::core::Result<IAsyncOperation<T>>,
    seconds: u64,
) -> Outcome<T> {
    let op = op.map_err(|_| "unavailable")?;
    // Keep ownership on this worker until WinRT has actually completed.
    // A callback that wakes us can still be active while the apartment exits.
    let start = Instant::now();
    while op.Status().map_err(|_| "unavailable")? == AsyncStatus::Started {
        if start.elapsed() >= Duration::from_secs(seconds) {
            let _ = op.Cancel();
            return Err("timeout");
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    op.GetResults().map_err(|_| "unavailable")
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances successful initialization on this worker.
        unsafe { RoUninitialize() };
    }
}

fn query(kind: RadioKind, change: Option<(&WebviewWindow, bool)>) -> Outcome<Option<bool>> {
    // SAFETY: this worker owns the apartment and releases all WinRT objects first.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| "unavailable")?;
    let _apartment = Apartment;
    let radios = wait(Radio::GetRadiosAsync(), 5)?;
    let mut found = None;
    for i in 0..radios.Size().map_err(|_| "unavailable")? {
        let r = radios.GetAt(i).map_err(|_| "unavailable")?;
        if r.Kind().ok() == Some(kind) && found.replace(r).is_some() {
            return Ok(None); // No guessing which adapter to change.
        }
    }
    let Some(radio) = found else { return Ok(None) };
    let read = || radio.State().ok().and_then(state);
    let Some((window, enabled)) = change else {
        return Ok(read());
    };
    let Some(previous) = read() else {
        return Err("unavailable");
    };
    if previous == enabled {
        return Ok(Some(enabled));
    }
    let (tx, rx) = mpsc::channel();
    window
        .run_on_main_thread(move || {
            let _ = tx.send(Radio::RequestAccessAsync());
        })
        .map_err(|_| "unavailable")?;
    let request = rx
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| "timeout")?;
    if wait(request, 45)? != RadioAccessStatus::Allowed || !window.is_visible().unwrap_or(false) {
        return Err("permission");
    }
    let target = if enabled {
        RadioState::On
    } else {
        RadioState::Off
    };
    if wait(radio.SetStateAsync(target), 10)? != RadioAccessStatus::Allowed {
        return Err("permission");
    }
    for _ in 0..20 {
        if read() == Some(enabled) {
            return Ok(Some(enabled));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("unconfirmed")
}

#[tauri::command]
pub async fn radio_state(
    window: WebviewWindow,
    kind: String,
    enabled: Option<bool>,
) -> Outcome<Option<bool>> {
    static TOGGLE: Mutex<()> = Mutex::new(());
    let kind = parse(window.label(), &kind)?;
    keep_alive(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = TOGGLE.try_lock().map_err(|_| "busy")?;
        query(kind, enabled.map(|v| (&window, v)))
    })
    .await
    .map_err(|_| "unavailable")?
}

#[cfg(test)]
mod tests;
