//! On-demand memory accounting for the Center. Private commit is not a
//! working set. Physical availability comes directly from Windows.
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    Win32::System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    core::Owned,
};

const MIB: u64 = 1024 * 1024;
const MAX_PROCESSES: usize = 4096;
const UNAVAILABLE: &str = "Memory counters unavailable";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    total_mib: u64,
    available_mib: u64,
    dock_private_mib: u64,
    winrust_installed: bool,
    top: Vec<Group>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    name: String,
    private_mib: u64,
}

struct Process {
    pid: u32,
    parent: u32,
    name: String,
    bytes: u64,
}

fn image_name(raw: &[u16]) -> String {
    let end = raw.iter().position(|&n| n == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end])
        .rsplit(['\\', '/', ':'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

fn belongs_to_dock<'a>(
    mut process: &'a Process,
    own: u32,
    parents: &HashMap<u32, &'a Process>,
) -> bool {
    // The launcher starts arbitrary programs. Count only the Dock binaries
    // and their WebView2 subtree. Bound traversal in case of recycled PIDs.
    for _ in 0..16 {
        if process.pid == own
            || process.name.eq_ignore_ascii_case("muelle.exe")
            || process.name.eq_ignore_ascii_case("muelle-settings.exe")
        {
            return true;
        }
        if !process.name.eq_ignore_ascii_case("msedgewebview2.exe") {
            return false;
        }
        let Some(parent) = parents.get(&process.parent) else {
            return false;
        };
        process = parent;
    }
    false
}

fn summarize(total: u64, available: u64, own: u32, processes: &[Process]) -> Snapshot {
    let parents = processes.iter().map(|p| (p.pid, p)).collect();
    let mut groups = HashMap::new();
    let mut dock = 0u64;
    for item in processes
        .iter()
        .filter(|p| p.bytes > 0 && !p.name.is_empty())
    {
        if belongs_to_dock(item, own, &parents) {
            dock = dock.saturating_add(item.bytes);
        }
        let (_, bytes) = groups
            .entry(item.name.to_lowercase())
            .or_insert((&item.name, 0u64));
        *bytes = bytes.saturating_add(item.bytes);
    }
    let mut entries: Vec<_> = groups.into_values().collect();
    entries.sort_unstable_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.cmp(b)));
    let top = entries
        .into_iter()
        .take(5)
        .map(|(name, bytes)| Group {
            name: name.clone(),
            private_mib: bytes / MIB,
        })
        .collect();
    Snapshot {
        total_mib: total / MIB,
        available_mib: available.min(total) / MIB,
        dock_private_mib: dock / MIB,
        winrust_installed: false,
        top,
    }
}

fn private_bytes(pid: u32) -> Option<u64> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: Owned closes the query-only handle. The extended counters
    // start with PROCESS_MEMORY_COUNTERS and cb covers the entire allocation.
    unsafe {
        let handle = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        GetProcessMemoryInfo(*handle, (&raw mut counters).cast(), counters.cb).ok()?;
    }
    Some(counters.PrivateUsage as u64)
}

fn snapshot() -> Result<Snapshot, &'static str> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut rows = Vec::new();
    // SAFETY: Both sized structures are live throughout enumeration and the
    // snapshot handle is owned until the last Process32NextW call.
    unsafe {
        GlobalMemoryStatusEx(&mut memory).map_err(|_| UNAVAILABLE)?;
        let list =
            Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|_| UNAVAILABLE)?);
        Process32FirstW(*list, &mut entry).map_err(|_| UNAVAILABLE)?;
        loop {
            if rows.len() == MAX_PROCESSES {
                return Err(UNAVAILABLE);
            }
            rows.push(Process {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: image_name(&entry.szExeFile),
                // Protected or exited processes cannot contribute a counter.
                // Keep their parent link for accessible WebView descendants.
                bytes: private_bytes(entry.th32ProcessID).unwrap_or_default(),
            });
            if Process32NextW(*list, &mut entry).is_err() {
                break;
            }
        }
    }
    let result = summarize(
        memory.ullTotalPhys,
        memory.ullAvailPhys,
        std::process::id(),
        &rows,
    );
    if result.top.is_empty() || result.total_mib == 0 {
        return Err(UNAVAILABLE);
    }
    Ok(result)
}

fn check_label(label: &str) -> Result<(), &'static str> {
    (label == "center").then_some(()).ok_or("Panel only")
}

#[tauri::command]
pub async fn memory_snapshot(window: tauri::WebviewWindow) -> Result<Snapshot, &'static str> {
    check_label(window.label())?;
    // One background scan at a time. Never retain a list of the user's apps.
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    tauri::async_runtime::spawn_blocking(|| {
        let mut last = LAST.try_lock().map_err(|_| UNAVAILABLE)?;
        if last.is_some_and(|time| time.elapsed() < Duration::from_millis(500)) {
            return Err(UNAVAILABLE);
        }
        *last = Some(Instant::now());
        Ok(Snapshot {
            winrust_installed: crate::winrust::installed(),
            ..snapshot()?
        })
    })
    .await
    .map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests;
