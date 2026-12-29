//! Optional, per-user WinRust 0.9.0 tools. Never run the system installer,
//! accept executable paths from IPC or alter Windows file associations.
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, LPARAM, WPARAM},
        Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
        },
        System::{Com::CoTaskMemFree, Threading::WaitForInputIdle},
        UI::{
            Shell::{
                FOLDERID_LocalAppData, FOLDERID_Profile, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
            },
            WindowsAndMessaging::{
                FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_APP,
            },
        },
    },
    core::{GUID, HSTRING, w},
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Tool {
    Explorer,
    Search,
    Manager,
}

#[derive(Copy, Clone)]
struct Binary {
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

impl Tool {
    fn binary(self) -> Binary {
        match self {
            Self::Explorer | Self::Search => Binary {
                name: "rs-files.exe",
                size: 4_445_696,
                sha256: "073054eaecc4f1ba30c75ef42ff36abaaefd74726250fa39139102a665f89940",
            },
            Self::Manager => Binary {
                name: "rtaskmgr-win32.exe",
                size: 2_074_624,
                sha256: "8689187b076dd480bc3f4c5661bc5b7f8cc978feb8cb42f7fa979c424faec16a",
            },
        }
    }

    #[must_use]
    pub fn available(self) -> bool {
        verified(self).is_some()
    }

    /// Launch the selected tool on a worker. Search waits for its own new
    /// Explorer window, even if a separate WinRust instance is already open.
    pub fn launch(self) -> io::Result<()> {
        launch(self, None)
    }
}

fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the OS allocates the path with CoTaskMem. Copy before freeing.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let copied = path.to_string().ok();
        CoTaskMemFree(Some(path.as_ptr().cast()));
        copied.map(PathBuf::from).filter(|p| p.is_absolute())
    }
}

fn verified_file(path: &Path, binary: Binary) -> Option<File> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.len() != binary.size
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    {
        return None;
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).ok()?;
    (format!("{:x}", hash.finalize()) == binary.sha256).then_some(file)
}

struct Verified {
    path: PathBuf,
    // Prevent ordinary rename / overwrite between verification and CreateProcess.
    _locks: Vec<File>,
}

fn verified(tool: Tool) -> Option<Verified> {
    if crate::launcher::process_is_elevated(std::process::id()) {
        return None;
    }
    let base = known(&FOLDERID_LocalAppData)?;
    let mut path = PathBuf::new();
    let mut locks = Vec::new();
    for dir in [
        base.as_path(),
        Path::new("Dock4Win"),
        Path::new("WinRust"),
        Path::new("v0.9.0"),
        Path::new("tools"),
    ] {
        path.push(dir);
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&path)
            .ok()?;
        let meta = handle.metadata().ok()?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return None;
        }
        locks.push(handle);
    }
    let binary = tool.binary();
    path.push(binary.name);
    locks.push(verified_file(&path, binary)?);
    Some(Verified {
        path,
        _locks: locks,
    })
}

enum Location<'a> {
    Folder(&'a Path),
    Select(&'a Path),
}

fn launch(tool: Tool, folder: Option<Location<'_>>) -> io::Result<()> {
    let executable = verified(tool).ok_or(io::ErrorKind::NotFound)?;
    let mut command = Command::new(&executable.path);
    command.current_dir(
        executable
            .path
            .parent()
            .ok_or(io::ErrorKind::InvalidInput)?,
    );
    if let Some(target) = folder {
        match target {
            Location::Folder(dir) => command.arg(dir),
            Location::Select(file) => command.arg("--select").arg(file),
        };
    } else if tool == Tool::Search {
        command
            .arg(known(&FOLDERID_Profile).ok_or(io::ErrorKind::NotFound)?)
            .arg("--new-window");
    }
    let child = command.spawn()?;
    drop(executable);
    if tool == Tool::Search {
        open_search(child)?;
    }
    Ok(())
}

fn open_search(mut child: Child) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    // SAFETY: Child owns the process handle throughout this bounded wait.
    unsafe { WaitForInputIdle(HANDLE(child.as_raw_handle()), 1500) };
    while Instant::now() < deadline {
        if child.try_wait()?.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let mut after = None;
        // SAFETY: only use the v0.9.0 toolbar message with this verified
        // child's own visible RustExplorer window. No pointers cross processes.
        unsafe {
            while Instant::now() < deadline
                && let Ok(hwnd) = FindWindowExW(None, after, w!("RustExplorer"), None)
            {
                after = Some(hwnd);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == child.id() && IsWindowVisible(hwnd).as_bool() {
                    // rust-explorer/src/{wm.rs,ui/chrome.rs}: WM_UI, SEARCH.
                    return PostMessageW(Some(hwnd), WM_APP + 4, WPARAM(9), LPARAM(0))
                        .map_err(io::Error::other);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn directory_candidate(id: &str) -> bool {
    // Most Dock launches are executables or shortcuts. Keep those on the
    // ordinary path without a drive query or any file opens.
    !id.get(id.len().saturating_sub(4)..).is_some_and(|suffix| {
        [".exe", ".lnk", ".url"]
            .iter()
            .any(|ext| suffix.eq_ignore_ascii_case(ext))
    })
}

fn local_directory(id: &str) -> bool {
    let [drive, b':', b'\\' | b'/', ..] = id.as_bytes() else {
        return false;
    };
    if !directory_candidate(id)
        || !drive.is_ascii_alphabetic()
        || id[2..].contains([':', '\0', '"'])
    {
        return false;
    }
    let path = Path::new(id);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: only a local drive-letter root, never an arbitrary network path.
    if unsafe { GetDriveTypeW(&HSTRING::from(&id[..3])) } != DRIVE_FIXED {
        return false;
    }
    // Stop before crossing a junction or a cloud placeholder.
    path.ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .all(|dir| {
            dir.symlink_metadata().is_ok_and(|m| {
                m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            })
        })
}

fn target(id: &str, explorer: bool) -> Option<Tool> {
    if id.eq_ignore_ascii_case("taskmgr.exe") {
        Some(Tool::Manager)
    } else if explorer || local_directory(id) {
        Some(Tool::Explorer)
    } else {
        None
    }
}

pub(crate) fn redirect(id: &str, explorer: bool) -> bool {
    let Some(tool) = target(id, explorer) else {
        return false;
    };
    let folder = (tool == Tool::Explorer && !explorer).then(|| Location::Folder(Path::new(id)));
    launch(tool, folder).is_ok()
}

fn selectable(id: &str) -> bool {
    let path = Path::new(id);
    path.file_name().is_some()
        && !id.contains(['\0', '"'])
        && !id.get(2..).is_some_and(|s| s.contains(':'))
        && path
            .parent()
            .and_then(Path::to_str)
            .is_some_and(local_directory)
        && path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0)
}

pub(crate) fn reveal(id: &str) -> bool {
    selectable(id) && launch(Tool::Explorer, Some(Location::Select(Path::new(id)))).is_ok()
}

#[cfg(test)]
mod tests;
