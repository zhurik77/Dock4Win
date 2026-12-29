//! On-demand Center Wi-Fi. Enumeration uses Windows' existing list. The
//! connection request references a current saved profile, never credentials.
use sha2::{Digest, Sha256};
use std::{cmp::Reverse, collections::HashSet, ptr};
use windows::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HANDLE},
        NetworkManagement::WiFi::{
            DOT11_BSS_TYPE, DOT11_SSID, WLAN_API_VERSION_2_0, WLAN_AVAILABLE_NETWORK,
            WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE,
            WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO,
            WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanEnumInterfaces,
            WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle,
            wlan_connection_mode_profile,
        },
    },
    core::{GUID, PCWSTR},
};

const MAX_ADAPTERS: usize = 16;
const MAX_NETWORKS: usize = 256;
const MAX_ROWS: usize = 64;
type Outcome<T> = Result<T, &'static str>;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    id: String,
    name: String,
    connected: bool,
    quality: u32,
    saved: bool,
}

struct Candidate {
    network: Network,
    adapter: GUID,
    bss: DOT11_BSS_TYPE,
    ssid: DOT11_SSID,
    profile: Vec<u16>,
    connectable: bool,
}

fn check(label: &str, id: Option<&str>) -> Outcome<()> {
    if label != "center"
        || id.is_some_and(|s| {
            s.len() != 64
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
    {
        return Err("wifi-invalid");
    }
    Ok(())
}

fn status(code: u32, fallback: &'static str) -> Outcome<()> {
    if code == ERROR_ACCESS_DENIED.0 {
        return Err("wifi-permission");
    }
    (code == 0).then_some(()).ok_or(fallback)
}

fn candidate(adapter: GUID, raw: &WLAN_AVAILABLE_NETWORK) -> Option<Candidate> {
    let ssid = raw
        .dot11Ssid
        .ucSSID
        .get(..raw.dot11Ssid.uSSIDLength as usize)?;
    let name: String = String::from_utf8_lossy(ssid)
        .chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(*ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    if name.trim().is_empty() {
        return None;
    }
    let profile = raw
        .strProfileName
        .iter()
        .position(|&n| n == 0)
        .filter(|&n| n > 0 && raw.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0)
        .map(|n| raw.strProfileName[..=n].to_vec())
        .unwrap_or_default();
    // Match the exact radio, raw name, security type and profile. Quality
    // or connection state can change between listing and clicking.
    let mut digest = Sha256::new();
    digest.update(adapter.to_u128().to_le_bytes());
    digest.update(raw.dot11BssType.0.to_le_bytes());
    digest.update(raw.dot11DefaultAuthAlgorithm.0.to_le_bytes());
    digest.update(raw.dot11DefaultCipherAlgorithm.0.to_le_bytes());
    digest.update(raw.dot11Ssid.uSSIDLength.to_le_bytes());
    digest.update(ssid);
    for unit in &profile {
        digest.update(unit.to_le_bytes());
    }
    Some(Candidate {
        network: Network {
            id: format!("{:x}", digest.finalize()),
            name,
            connected: raw.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
            quality: raw.wlanSignalQuality.min(100),
            saved: !profile.is_empty(),
        },
        adapter,
        bss: raw.dot11BssType,
        ssid: raw.dot11Ssid,
        profile,
        connectable: raw.bNetworkConnectable.as_bool(),
    })
}

fn ordered(mut rows: Vec<Candidate>) -> Vec<Candidate> {
    rows.sort_unstable_by_key(|row| {
        let n = &row.network;
        Reverse((n.connected, n.saved, n.quality))
    });
    let mut seen = HashSet::with_capacity(MAX_ROWS);
    let mut out = Vec::new();
    for row in rows {
        if seen.insert(row.network.id.clone()) {
            out.push(row);
            if out.len() == MAX_ROWS {
                break;
            }
        }
    }
    out
}

fn select<'a>(rows: &'a [Candidate], id: &str) -> Outcome<&'a Candidate> {
    let selected = rows
        .iter()
        .find(|row| row.network.id == id && row.network.saved && row.connectable)
        .ok_or("wifi-disconnected")?;
    // Compare the entire bounded enumeration, including rows beyond the UI
    // limit. Sanitized labels can collide across profiles and adapters.
    if rows
        .iter()
        .any(|row| row.network.id != id && row.network.name.trim() == selected.network.name.trim())
    {
        return Err("wifi-ambiguous");
    }
    Ok(selected)
}

struct Client(HANDLE);
struct Buffer<T>(*mut T);

impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: Only a successful WlanOpenHandle constructs this owner.
        unsafe {
            let _ = WlanCloseHandle(self.0, None);
        }
    }
}

impl<T> Drop for Buffer<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: The allocation was returned by WLAN on this worker.
            unsafe {
                WlanFreeMemory(self.0.cast());
            }
        }
    }
}

impl Client {
    fn open() -> Outcome<Self> {
        let mut handle = HANDLE::default();
        let mut version = 0;
        // SAFETY: Writable local output values, reserved argument null.
        status(
            unsafe { WlanOpenHandle(WLAN_API_VERSION_2_0, None, &mut version, &mut handle) },
            "wifi-unavailable",
        )?;
        Ok(Self(handle))
    }

    fn networks(&self) -> Outcome<Vec<Candidate>> {
        let mut list = Buffer::<WLAN_INTERFACE_INFO_LIST>(ptr::null_mut());
        // SAFETY: WLAN owns the layout of its counted trailing array. The
        // guard keeps the allocation live while we read the bounded prefix.
        let adapters = unsafe {
            status(
                WlanEnumInterfaces(self.0, None, &mut list.0),
                "wifi-unavailable",
            )?;
            if list.0.is_null() {
                return Err("wifi-unavailable");
            }
            let count = ((*list.0).dwNumberOfItems as usize).min(MAX_ADAPTERS);
            std::slice::from_raw_parts(
                (&raw const (*list.0).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
                count,
            )
        };
        let mut found = Vec::new();
        let mut available = adapters.is_empty();
        for interface in adapters {
            match self.read_adapter(interface.InterfaceGuid, &mut found) {
                Ok(()) => available = true,
                Err("wifi-unavailable") => continue,
                Err(error) => return Err(error),
            }
        }
        if !available {
            return Err("wifi-unavailable");
        }
        Ok(found)
    }

    fn read_adapter(&self, adapter: GUID, out: &mut Vec<Candidate>) -> Outcome<()> {
        let mut list = Buffer::<WLAN_AVAILABLE_NETWORK_LIST>(ptr::null_mut());
        // SAFETY: No scan or hidden profiles requested. WLAN supplies the
        // item count and array together. All retained fields are copied.
        let networks = unsafe {
            status(
                WlanGetAvailableNetworkList(self.0, &adapter, 0, None, &mut list.0),
                "wifi-unavailable",
            )?;
            if list.0.is_null() {
                return Err("wifi-unavailable");
            }
            let count = ((*list.0).dwNumberOfItems as usize).min(MAX_NETWORKS);
            std::slice::from_raw_parts(
                (&raw const (*list.0).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                count,
            )
        };
        out.extend(networks.iter().filter_map(|raw| candidate(adapter, raw)));
        Ok(())
    }

    fn join(&self, id: &str) -> Outcome<()> {
        let current = self.networks()?;
        let row = select(&current, id)?;
        if row.network.connected {
            return Ok(());
        }
        // A saved Windows profile may cover multiple SSIDs. Constrain the
        // request to the exact raw SSID that matched the user's selection.
        let mut ssid = row.ssid;
        let parameters = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(row.profile.as_ptr()),
            pDot11Ssid: &raw mut ssid,
            dot11BssType: row.bss,
            ..Default::default()
        };
        // SAFETY: The NUL-terminated profile and adapter belong to the
        // current list and live through the call. Success means queued.
        status(
            unsafe { WlanConnect(self.0, &row.adapter, &parameters, None) },
            "wifi-connect",
        )
    }
}

#[tauri::command]
pub async fn wifi_networks(window: tauri::WebviewWindow) -> Result<Vec<Network>, String> {
    check(window.label(), None)?;
    tauri::async_runtime::spawn_blocking(|| {
        Client::open()?
            .networks()
            .map(|rows| ordered(rows).into_iter().map(|row| row.network).collect())
    })
    .await
    .map_err(|_| "wifi-unavailable")?
    .map_err(str::to_owned)
}

#[tauri::command]
pub async fn wifi_join(window: tauri::WebviewWindow, id: String) -> Result<(), String> {
    check(window.label(), Some(&id))?;
    tauri::async_runtime::spawn_blocking(move || Client::open()?.join(&id))
        .await
        .map_err(|_| "wifi-unavailable")?
        .map_err(str::to_owned)
}

#[cfg(test)]
mod tests;
