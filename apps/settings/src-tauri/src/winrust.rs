//! Explicit commands for the portable WinRust tools or installed Task Manager.
//! No shell replacement, installation, IFEO changes, or arbitrary CLI arguments.
use muelle_shell::{launcher, winrust::Tool};
use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_ProgramFiles, FOLDERID_System, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
        },
    },
    core::GUID,
};

fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the OS allocates the path with CoTaskMem. Copy it before freeing it.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let copied = path.to_string().ok();
        CoTaskMemFree(Some(path.as_ptr().cast()));
        copied.map(PathBuf::from).filter(|p| p.is_absolute())
    }
}

fn at(base: &Path) -> Option<PathBuf> {
    let dir = base.join("rtaskmgr");
    let file = dir.join("rtaskmgr-win32.exe");
    for (path, directory) in [(dir.as_path(), true), (file.as_path(), false)] {
        let meta = path.symlink_metadata().ok()?;
        if meta.file_attributes() & 0x400 != 0
            || meta.is_dir() != directory
            || (!directory && !meta.is_file())
        {
            return None;
        }
    }
    Some(file)
}

fn manager() -> Option<PathBuf> {
    at(&known(&FOLDERID_ProgramFiles)?)
}

pub fn installed() -> bool {
    manager().is_some() || Tool::Manager.available()
}

#[derive(serde::Serialize)]
pub struct Status {
    explorer: bool,
    search: bool,
    manager: bool,
}

#[tauri::command]
pub async fn winrust_status(window: tauri::WebviewWindow) -> Result<Status, String> {
    if window.label() != "center" {
        return Err("Unknown panel".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let explorer = Tool::Explorer.available();
        Status {
            explorer,
            search: explorer,
            manager: installed(),
        }
    })
    .await
    .map_err(|_| "WinRust status unavailable".into())
}

fn allowed(window: &str, tool: &str) -> bool {
    window == "center"
        && matches!(
            tool,
            "startup" | "manager" | "about" | "winrust" | "explorer" | "search"
        )
}

fn open(tool: &str) -> Result<(), &'static str> {
    let unavailable = "Memory tool unavailable";
    let executable = match tool {
        // Prefer the maintained system install over a pinned portable copy.
        "winrust" => match manager() {
            Some(path) => path,
            None => return Tool::Manager.launch().map_err(|_| unavailable),
        },
        "explorer" => return Tool::Explorer.launch().map_err(|_| unavailable),
        "search" => return Tool::Search.launch().map_err(|_| unavailable),
        "manager" => known(&FOLDERID_System)
            .ok_or(unavailable)?
            .join("Taskmgr.exe"),
        "startup" => return launcher::open("ms-settings:startupapps").map_err(|_| unavailable),
        "about" => {
            return launcher::open("https://github.com/HuhDept/WinRust").map_err(|_| unavailable);
        }
        _ => return Err(unavailable),
    };
    let folder = executable.parent().ok_or(unavailable)?;
    std::process::Command::new(&executable)
        .current_dir(folder)
        .spawn()
        .map(|_| ())
        .map_err(|_| unavailable)
}

#[tauri::command]
pub async fn memory_tool(window: tauri::WebviewWindow, tool: String) -> Result<(), String> {
    if !allowed(window.label(), &tool) {
        return Err("Unknown memory tool".into());
    }
    tauri::async_runtime::spawn_blocking(move || open(&tool))
        .await
        .map_err(|_| "Memory tool unavailable".to_string())?
        .map_err(str::to_owned)
}

#[cfg(test)]
mod tests;
