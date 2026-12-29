//! Explicit consent for reading local Codex counters. The fixed, existing
//! PowerShell marker remains the single source of truth for both processes.
use super::{File, Path, Write, directory, fs, io, local_directory, prepare, read_text};

const MARKER: &str = "codex-local.on";
const LIMIT: usize = 32;

fn fixed(path: &Path) -> bool {
    #[cfg(windows)]
    {
        super::local_drive(path, |root| match super::drive_type(root) {
            3 => 3, // DRIVE_FIXED. Do not follow a redirected profile.
            _ => 0,
        })
    }
    #[cfg(not(windows))]
    path.is_absolute()
}

/// Reject redirects and retain directory handles throughout a local usage scan.
#[must_use]
pub fn codex_directory(path: &Path) -> Option<Vec<File>> {
    if !fixed(path)
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return None;
    }
    local_directory(path)
}

fn marker(path: &Path) -> Option<bool> {
    let text = read_text(path)?;
    if text.len() > LIMIT {
        return None;
    }
    match text.trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

fn enabled(dir: &Path) -> bool {
    let state = dir.join(".catalog");
    codex_directory(&state).is_some_and(|_guard| marker(&state.join(MARKER)) == Some(true))
}

fn change(dir: &Path, enable: bool) -> io::Result<()> {
    let refused = || io::Error::other("Cannot change local Codex permissions");
    if !fixed(dir) {
        return Err(refused());
    }
    let _parent = prepare(dir)?;
    let state = dir.join(".catalog");
    let _state = prepare(&state)?;
    let path = state.join(MARKER);
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            if marker(&path).ok_or_else(refused)? == enable {
                return Ok(());
            }
            // Never open an existing file for writing (it may be a hard link).
            // Traversed directories are pinned until the operation completes.
            fs::remove_file(&path)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    if enable {
        File::create_new(path)?.write_all(b"enabled\n")?;
    }
    Ok(())
}

#[must_use]
pub fn local_codex_enabled() -> bool {
    enabled(&directory())
}

/// Called only in response to a user action inside the Center panel.
pub fn set_local_codex(enabled: bool) -> io::Result<()> {
    change(&directory(), enabled)
}

#[cfg(test)]
mod tests;
