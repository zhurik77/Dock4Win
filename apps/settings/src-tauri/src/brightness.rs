//! User-initiated DDC/CI controls for the single display under the Center.
//! No fallback to a primary screen, gamma ramp or system power policy.
use std::sync::Mutex;
use windows::Win32::{
    Devices::Display::{
        DestroyPhysicalMonitor, GetMonitorBrightness, GetMonitorCapabilities,
        GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
        MC_CAPS_BRIGHTNESS, PHYSICAL_MONITOR, SetMonitorBrightness,
    },
    Foundation::HWND,
    Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONULL, MonitorFromWindow},
    UI::WindowsAndMessaging::{IsIconic, IsWindow, IsWindowVisible},
};

type Outcome = Result<Option<u8>, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    owner: isize,
    monitor: isize,
    description: [u16; 128],
}

#[derive(Clone, Copy)]
struct Level {
    min: u32,
    value: u32,
    max: u32,
}

impl Level {
    fn valid(self) -> bool {
        self.min < self.max && (self.min..=self.max).contains(&self.value)
    }

    fn percent(self) -> u8 {
        let span = u64::from(self.max - self.min);
        ((u64::from(self.value - self.min) * 100 + span / 2) / span) as u8
    }

    fn native(self, percent: u8) -> u32 {
        self.min + ((u64::from(self.max - self.min) * u64::from(percent) + 50) / 100) as u32
    }
}

fn validate(label: &str, percent: Option<u8>) -> Result<(), String> {
    if label != "center" || percent.is_some_and(|p| p > 100) {
        return Err("Invalid brightness command".into());
    }
    Ok(())
}

fn apply(
    prior: Option<Target>,
    target: Target,
    percent: Option<u8>,
    level: Level,
    connected: impl Fn() -> bool,
    write: impl FnOnce(u32) -> Result<Option<Level>, String>,
) -> Outcome {
    if !level.valid() || !connected() {
        return Ok(None);
    }
    let Some(percent) = percent else {
        return Ok(Some(level.percent()));
    };
    if prior != Some(target) {
        return Ok(None);
    }
    if level.percent() == percent {
        return Ok(Some(percent));
    }
    let Some(actual) = write(level.native(percent))? else {
        return Ok(None);
    };
    if !actual.valid() || !connected() {
        return Ok(None);
    }
    Ok(Some(actual.percent()))
}

fn monitor_for(window: HWND) -> Option<HMONITOR> {
    // SAFETY: HWND is a borrowed identifier. Require intersection with the
    // window so a disconnected screen cannot silently select another monitor.
    unsafe {
        if !IsWindow(Some(window)).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        (!monitor.0.is_null()).then_some(monitor)
    }
}

fn unambiguous(monitor: HMONITOR) -> bool {
    let mut count = 0;
    // SAFETY: count is a valid out parameter; stale monitor IDs fail closed.
    unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_ok() && count == 1 }
}

struct Physical(PHYSICAL_MONITOR);

impl Drop for Physical {
    fn drop(&mut self) {
        // SAFETY: This handle came from a successful enumeration and is owned once.
        let _ = unsafe { DestroyPhysicalMonitor(self.0.hPhysicalMonitor) };
    }
}

impl Physical {
    fn open(monitor: HMONITOR) -> Option<Self> {
        if !unambiguous(monitor) {
            return None;
        }
        let mut displays = [PHYSICAL_MONITOR::default()];
        // SAFETY: The slice has exactly one slot. Ownership transfers to Physical.
        unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut displays) }.ok()?;
        let physical = Self(displays[0]);
        let (mut caps, mut temperatures) = (0, 0);
        // SAFETY: Physical owns the handle and both output pointers are writable.
        let ok = unsafe {
            GetMonitorCapabilities(physical.0.hPhysicalMonitor, &mut caps, &mut temperatures)
        };
        (ok != 0 && caps & MC_CAPS_BRIGHTNESS != 0).then_some(physical)
    }

    fn read(&self) -> Option<Level> {
        let (mut min, mut value, mut max) = (0, 0, 0);
        // SAFETY: All outputs are writable and the handle remains owned.
        let ok = unsafe {
            GetMonitorBrightness(self.0.hPhysicalMonitor, &mut min, &mut value, &mut max)
        };
        let level = Level { min, value, max };
        (ok != 0 && level.valid()).then_some(level)
    }

    fn commit(&self, value: u32) -> Result<Option<Level>, String> {
        // SAFETY: The device and validated range are from this same live handle.
        if unsafe { SetMonitorBrightness(self.0.hPhysicalMonitor, value) } == 0 {
            return Err("Display rejected brightness change".into());
        }
        Ok(self.read())
    }
}

fn control(owner: isize, expected: isize, percent: Option<u8>) -> Outcome {
    static LAST: Mutex<Option<Target>> = Mutex::new(None);
    let mut session = LAST.try_lock().map_err(|_| "Display busy")?;
    let prior = session.take();
    let window = HWND(owner as *mut _);
    let Some(monitor) = monitor_for(window).filter(|m| m.0 as isize == expected) else {
        return Ok(None);
    };
    let Some(display) = Physical::open(monitor) else {
        return Ok(None);
    };
    let Some(level) = display.read() else {
        return Ok(None);
    };
    let target = Target {
        owner,
        monitor: expected,
        description: display.0.szPhysicalMonitorDescription,
    };
    let connected = || {
        // SAFETY: Visibility is checked again on the worker before a committed edit.
        let visible = percent.is_none() || unsafe { IsWindowVisible(window).as_bool() };
        visible && monitor_for(window) == Some(monitor) && unambiguous(monitor)
    };
    let result = apply(prior, target, percent, level, connected, |value| {
        display.commit(value)
    })?;
    if result.is_some() {
        *session = Some(target);
    }
    Ok(result)
}

#[tauri::command]
pub async fn center_brightness(window: tauri::WebviewWindow, percent: Option<u8>) -> Outcome {
    validate(window.label(), percent)?;
    let owner = window.hwnd().map_err(|_| "Window unavailable")?.0 as isize;
    let Some(monitor) = monitor_for(HWND(owner as *mut _)) else {
        return Ok(None);
    };
    let expected = monitor.0 as isize;
    tauri::async_runtime::spawn_blocking(move || control(owner, expected, percent))
        .await
        .map_err(|_| "Display unavailable".to_string())?
}

#[cfg(test)]
mod tests;
