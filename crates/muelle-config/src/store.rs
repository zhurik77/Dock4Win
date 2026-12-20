//! Reading and saving `config.json` safely while Settings and the Dock share it.

use std::{
    env,
    fs::{self, File, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use thiserror::Error;

use crate::Config;

/// Error reading or saving the configuration.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not access `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("`{path}` is not a valid configuration: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("could not serialize the configuration")]
    Serialize(#[from] serde_json::Error),
}

/// Moves the settings folder from before the app was renamed to Muelle.
pub fn migrate_legacy_folder() {
    let roaming = PathBuf::from(env::var_os("APPDATA").unwrap_or_default());
    let (old, new) = (roaming.join("WinDock"), roaming.join("Muelle"));
    if old.is_dir() && !new.exists() {
        let _ = fs::rename(old, new);
    }
}

#[must_use]
pub fn default_path() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default())
        .join("Muelle")
        .join("config.json")
}

/// Reads the configuration. Returns `Ok(None)` if the file does not exist yet.
pub fn load(path: &Path) -> Result<Option<Config>, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    // Notepad on older Windows 10 and PowerShell 5.1's UTF8 encoding start the
    // file with a byte order mark, which is not JSON.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str(text)
        .map(|config: Config| Some(config.sanitized()))
        .map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
}

// The Dock can write from its UI thread. Settings saves run on a worker and
// can wait longer for short-lived readers. Share one deadline across both
// lock acquisition and publication so contention never doubles the wait.
const DOCK_WRITE_LIMIT: Duration = Duration::from_millis(80);
const SETTINGS_WRITE_LIMIT: Duration = Duration::from_millis(650);

/// Replaces the configuration under the same lock used by incremental edits.
pub fn save(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let deadline = Instant::now() + DOCK_WRITE_LIMIT;
    let _lock = lock_for_write(path, deadline)?;
    write_config(path, config, deadline)
}

/// Reads, changes and publishes one version while other writers wait. Readers
/// can still load the last complete version without acquiring the lock.
pub fn update(
    path: &Path,
    edit: impl FnOnce(Option<Config>) -> Result<Config, ConfigError>,
) -> Result<Config, ConfigError> {
    update_until(path, Instant::now() + DOCK_WRITE_LIMIT, edit)
}

fn update_until(
    path: &Path,
    deadline: Instant,
    edit: impl FnOnce(Option<Config>) -> Result<Config, ConfigError>,
) -> Result<Config, ConfigError> {
    let _lock = lock_for_write(path, deadline)?;
    let saved = match load(path) {
        Ok(saved) => saved,
        // An unreadable file made every later save fail, so no setting could
        // change again (issue #98). Keep it for repair; start from defaults.
        Err(ConfigError::Parse { .. }) => {
            fs::rename(path, path.with_extension("json.corrupt")).map_err(|source| {
                ConfigError::Io {
                    path: path.to_owned(),
                    source,
                }
            })?;
            None
        }
        Err(error) => return Err(error),
    };
    let config = edit(saved)?.sanitized();
    write_config(path, &config, deadline)?;
    Ok(config)
}

/// Updates only preferences explicitly changed in Settings. The roster and
/// schema version belong to the dock and may have changed since Settings opened.
pub fn update_preferences(
    path: &Path,
    patch: serde_json::Map<String, serde_json::Value>,
) -> Result<Config, ConfigError> {
    patch_preferences(path, patch, DOCK_WRITE_LIMIT)
}

/// For blocking workers only. The Dock UI uses the shorter default budget.
pub fn update_preferences_from_settings(
    path: &Path,
    patch: serde_json::Map<String, serde_json::Value>,
) -> Result<Config, ConfigError> {
    patch_preferences(path, patch, SETTINGS_WRITE_LIMIT)
}

fn patch_preferences(
    path: &Path,
    patch: serde_json::Map<String, serde_json::Value>,
    timeout: Duration,
) -> Result<Config, ConfigError> {
    update_until(path, Instant::now() + timeout, |saved| {
        let mut fields = serde_json::to_value(saved.unwrap_or_default())?;
        if let Some(fields) = fields.as_object_mut() {
            for (key, value) in patch {
                if fields.contains_key(&key)
                    && !matches!(
                        key.as_str(),
                        "version"
                            | "pinned"
                            | "groups"
                            | "pinnedFolders"
                            | "recent"
                            | "taskbarPins"
                    )
                {
                    fields.insert(key, value);
                }
            }
        }
        serde_json::from_value(fields).map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
    })
}

fn pause_before_retry(start: Instant, deadline: Instant) {
    let delay = (start.elapsed() / 4).clamp(Duration::from_millis(4), Duration::from_millis(32));
    thread::sleep(delay.min(deadline.saturating_duration_since(Instant::now())));
}

fn lock_for_write(path: &Path, deadline: Instant) -> Result<File, ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error)?;
    }
    // Lock a separate file so the atomic rename cannot replace the lock.
    // Closing the handle releases it, including when a process exits.
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("json.lock"))
        .map_err(io_error)?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                pause_before_retry(start, deadline);
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io_error(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Settings and the Dock are both saving the configuration",
                )));
            }
            Err(TryLockError::Error(error)) => return Err(io_error(error)),
        }
    }
}

fn write_config(path: &Path, config: &Config, deadline: Instant) -> Result<(), ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(config)?;
    // Reach the disk before the rename publishes it: after a power cut, a
    // renamed file whose data was still cached can come back empty or zeroed.
    let mut file = File::create(&temporary).map_err(io_error)?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(io_error)?;
    drop(file);
    let start = Instant::now();
    loop {
        match fs::rename(&temporary, path) {
            Ok(()) => return Ok(()),
            // Windows can report ACCESS_DENIED as well as SHARING/LOCK_VIOLATION
            // while a scanner/reader briefly omits FILE_SHARE_DELETE. Retry only
            // publication, under the writer lock; never remove the saved file.
            Err(error)
                if cfg!(windows)
                    && matches!(error.raw_os_error(), Some(5 | 32 | 33))
                    && Instant::now() < deadline =>
            {
                pause_before_retry(start, deadline);
            }
            Err(error) => return Err(io_error(error)),
        }
    }
}

#[cfg(test)]
mod tests;
