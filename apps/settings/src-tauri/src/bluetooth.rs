//! Bluetooth inventory and user-initiated actions. The WebView receives only
//! random aliases for the latest list. Never accept native IDs or PINs from it.
use serde::Serialize;
use std::{
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::WebviewWindow;
use windows::{
    Devices::{
        Bluetooth::{
            BluetoothDevice, BluetoothDeviceId, BluetoothLEDevice,
            GenericAttributeProfile::{GattSession, GattSessionStatus},
        },
        Enumeration::{
            DeviceInformation as Info, DeviceInformationKind as Kind, DeviceInformationPairing,
            DevicePairingResultStatus as PairStatus,
        },
    },
    Foundation::IPropertyValue,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{GUID, HSTRING, Interface, RuntimeType},
};
use windows_collections::IIterable;
use windows_future::{AsyncStatus, IAsyncOperation};

const UNAVAILABLE: &str = "Bluetooth unavailable";
const EXPIRED: &str = "Refresh Bluetooth devices";
const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const PRESENT: &str = "System.Devices.Aep.IsPresent";
const AGE: Duration = Duration::from_secs(120);
const MAX_ITEMS: usize = 96;
static INVENTORY: Mutex<Vec<Row>> = Mutex::new(Vec::new());

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    id: String,
    name: String,
    paired: bool,
    connected: bool,
    can_pair: bool,
    can_connect: bool,
}

struct Row {
    key: HSTRING,
    public: Device,
    seen: Instant,
}

struct Runtime;
impl Runtime {
    fn enter() -> Result<Self, String> {
        // SAFETY: Scoped to a synchronous worker with a matching RoUninitialize.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| UNAVAILABLE)?;
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: The guard is local to the initializing thread.
        unsafe { RoUninitialize() };
    }
}

fn wait<T: RuntimeType + 'static>(op: IAsyncOperation<T>, timeout: Duration) -> Result<T, String> {
    let start = Instant::now();
    while op.Status().map_err(|_| UNAVAILABLE)? == AsyncStatus::Started {
        if start.elapsed() >= timeout {
            let _ = op.Cancel();
            return Err("Bluetooth timed out".into());
        }
        thread::sleep(Duration::from_millis(40));
    }
    op.GetResults().map_err(|_| UNAVAILABLE.into())
}

fn check(label: &str) -> Result<(), String> {
    (label == "center")
        .then_some(())
        .ok_or_else(|| "Panel only".into())
}

fn safe_name(value: &str) -> Option<String> {
    if value.contains(['\\', '/']) {
        return None;
    }
    let text: String = value
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(80)
        .collect();
    (!text.trim().is_empty()).then(|| text.trim().to_owned())
}

fn device(
    id: String,
    name: String,
    paired: bool,
    pairable: bool,
    connected: Option<bool>,
    le: bool,
) -> Device {
    Device {
        id,
        name,
        paired,
        connected: connected == Some(true),
        can_pair: !paired && pairable,
        can_connect: paired && connected == Some(false) && le,
    }
}

fn public_id(previous: &[Row], key: &HSTRING) -> Result<String, String> {
    if let Some(item) = previous.iter().find(|row| row.key == *key) {
        return Ok(item.public.id.clone());
    }
    GUID::new()
        .map(|value| format!("{value:?}"))
        .map_err(|_| UNAVAILABLE.into())
}

fn properties() -> IIterable<HSTRING> {
    vec![HSTRING::from(CONNECTED), HSTRING::from(PRESENT)].into()
}

fn flag(info: &Info, key: &str) -> Option<bool> {
    info.Properties()
        .ok()?
        .Lookup(&HSTRING::from(key))
        .ok()?
        .cast::<IPropertyValue>()
        .ok()?
        .GetBoolean()
        .ok()
}

fn describe(info: &Info, previous: &[Row]) -> Option<Row> {
    let key = info.Id().ok()?;
    if key.is_empty() || key.len() > 1024 {
        return None;
    }
    let name = safe_name(&info.Name().ok()?.to_string_lossy())?;
    if name == key.to_string_lossy() {
        return None;
    }
    let pairing = info.Pairing().ok()?;
    let paired = pairing.IsPaired().ok()?;
    if !paired && flag(info, PRESENT) == Some(false) {
        return None;
    }
    let le = BluetoothDeviceId::FromId(&key)
        .and_then(|id| id.IsLowEnergyDevice())
        .unwrap_or(false);
    let public = device(
        public_id(previous, &key).ok()?,
        name,
        paired,
        pairing.CanPair().unwrap_or(false),
        flag(info, CONNECTED),
        le,
    );
    Some(Row {
        key,
        public,
        seen: Instant::now(),
    })
}

fn enumerate(discover: bool, previous: &[Row]) -> Result<Vec<Row>, String> {
    let props = properties();
    let mut scans = Vec::new();
    for paired in [true, false]
        .into_iter()
        .filter(|paired| *paired || discover)
    {
        let selectors = [
            BluetoothDevice::GetDeviceSelectorFromPairingState(paired),
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired),
        ];
        for selector in selectors.into_iter().flatten() {
            if let Ok(op) = Info::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
                &selector,
                &props,
                Kind::AssociationEndpoint,
            ) {
                scans.push(op);
            }
        }
    }
    let start = Instant::now();
    let budget = Duration::from_secs(if discover { 15 } else { 6 });
    let mut complete = false;
    let mut rows: Vec<Row> = Vec::new();
    for op in scans {
        let Ok(found) = wait(op, budget.saturating_sub(start.elapsed())) else {
            continue;
        };
        let Ok(count) = found.Size() else {
            continue;
        };
        complete = true;
        for i in 0..count.min(MAX_ITEMS as u32) {
            let Some(row) = found
                .GetAt(i)
                .ok()
                .and_then(|item| describe(&item, previous))
            else {
                continue;
            };
            if (row.public.paired || (discover && row.public.can_pair))
                && !rows.iter().any(|old| old.key == row.key)
            {
                rows.push(row);
            }
        }
    }
    if !complete {
        return Err(UNAVAILABLE.into());
    }
    Ok(visible_devices(rows))
}

fn visible_devices(mut rows: Vec<Row>) -> Vec<Row> {
    // Account for collisions in the sanitized names even if one of the
    // devices will be outside the visible list. IDs stay private to Windows.
    let mut names = std::collections::HashMap::new();
    for row in &rows {
        *names
            .entry(row.public.name.to_lowercase())
            .or_insert(0usize) += 1;
    }
    rows.sort_by_key(|r| {
        (
            !r.public.connected,
            !r.public.paired,
            r.public.name.to_lowercase(),
        )
    });
    rows.into_iter()
        .take(MAX_ITEMS)
        .map(|row| {
            if names.get(&row.public.name.to_lowercase()) == Some(&1) {
                return row;
            }
            Row {
                public: Device {
                    can_pair: false,
                    can_connect: false,
                    ..row.public
                },
                ..row
            }
        })
        .collect()
}

fn allowed(item: &Device, action: &str) -> bool {
    match action {
        "pair" => item.can_pair,
        "connect" => item.can_connect,
        _ => false,
    }
}

fn selected<'a>(rows: &'a [Row], id: &str, action: &str, now: Instant) -> Result<&'a Row, String> {
    rows.iter()
        .find(|r| {
            r.public.id == id
                && allowed(&r.public, action)
                && now.saturating_duration_since(r.seen) < AGE
        })
        .ok_or_else(|| EXPIRED.into())
}

fn paired(status: PairStatus) -> bool {
    matches!(status, PairStatus::Paired | PairStatus::AlreadyPaired)
}

fn pair(window: &WebviewWindow, pairing: DeviceInformationPairing) -> Result<(), String> {
    // Start the Windows consent ceremony on the UI thread, but await it off-thread.
    let (send, receive) = mpsc::sync_channel(1);
    let panel = window.clone();
    let start = Instant::now();
    window
        .run_on_main_thread(move || {
            if start.elapsed() < Duration::from_secs(3) && panel.is_visible().unwrap_or(false) {
                let _ = send.send(pairing.PairAsync());
            }
        })
        .map_err(|_| UNAVAILABLE)?;
    let op = receive
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| EXPIRED)?
        .map_err(|_| UNAVAILABLE)?;
    let status = wait(op, Duration::from_secs(75))?
        .Status()
        .map_err(|_| UNAVAILABLE)?;
    if paired(status) {
        Ok(())
    } else {
        Err("Pairing not completed".into())
    }
}

struct Link(GattSession);
impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.0.SetMaintainConnection(false);
        let _ = self.0.Close();
    }
}

fn connect(key: &HSTRING) -> Result<(), String> {
    let id = BluetoothDeviceId::FromId(key).map_err(|_| EXPIRED)?;
    if !id.IsLowEnergyDevice().unwrap_or(false) {
        return Err(EXPIRED.into());
    }
    let op = GattSession::FromDeviceIdAsync(&id).map_err(|_| UNAVAILABLE)?;
    let session = wait(op, Duration::from_secs(6))?;
    if !session.CanMaintainConnection().unwrap_or(false) {
        let _ = session.Close();
        return Err("Connection unsupported".into());
    }
    let held = Link(session);
    held.0
        .SetMaintainConnection(true)
        .map_err(|_| UNAVAILABLE)?;
    let start = Instant::now();
    while held.0.SessionStatus().map_err(|_| UNAVAILABLE)? != GattSessionStatus::Active {
        if start.elapsed() >= Duration::from_secs(10) {
            return Err("Device did not connect".into());
        }
        thread::sleep(Duration::from_millis(100));
    }
    // A temporary GATT lease belongs to this process, never a radio setting.
    thread::Builder::new()
        .name("bluetooth-gatt".into())
        .spawn(move || {
            let Ok(_runtime) = Runtime::enter() else {
                return;
            };
            let link = held;
            thread::sleep(Duration::from_secs(60));
            drop(link);
        })
        .map_err(|_| UNAVAILABLE)?;
    Ok(())
}

fn execute(window: &WebviewWindow, row: &Row, action: &str) -> Result<(), String> {
    let op = Info::CreateFromIdAsyncWithKindAndAdditionalProperties(
        &row.key,
        &properties(),
        Kind::AssociationEndpoint,
    )
    .map_err(|_| EXPIRED)?;
    let info = wait(op, Duration::from_secs(5))?;
    let current = describe(&info, std::slice::from_ref(row)).ok_or(EXPIRED)?;
    if current.key != row.key
        || current.public.name != row.public.name
        || !allowed(&current.public, action)
        || !window.is_visible().unwrap_or(false)
    {
        return Err(EXPIRED.into());
    }
    match action {
        "pair" => pair(window, info.Pairing().map_err(|_| EXPIRED)?),
        "connect" => connect(&current.key),
        _ => Err(EXPIRED.into()),
    }
}

#[tauri::command]
pub async fn bluetooth_devices(
    window: WebviewWindow,
    discover: bool,
) -> Result<Vec<Device>, String> {
    check(window.label())?;
    crate::radios::keep_alive(&window)?;
    if discover && !window.is_visible().unwrap_or(false) {
        return Err(EXPIRED.into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let _runtime = Runtime::enter()?;
        let mut inventory = INVENTORY.try_lock().map_err(|_| "Bluetooth busy")?;
        let rows = enumerate(discover, &inventory)?;
        let result = rows.iter().map(|r| r.public.clone()).collect();
        *inventory = rows;
        Ok(result)
    })
    .await
    .map_err(|_| UNAVAILABLE)?
}

#[tauri::command]
pub async fn bluetooth_action(
    window: WebviewWindow,
    id: String,
    action: String,
) -> Result<(), String> {
    check(window.label())?;
    crate::radios::keep_alive(&window)?;
    if id.len() > 64 || !window.is_visible().unwrap_or(false) {
        return Err(EXPIRED.into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let _runtime = Runtime::enter()?;
        let mut inventory = INVENTORY.try_lock().map_err(|_| "Bluetooth busy")?;
        let item = selected(&inventory, &id, &action, Instant::now())?;
        let result = execute(&window, item, &action);
        inventory.retain(|row| row.public.id != id);
        result
    })
    .await
    .map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests;
