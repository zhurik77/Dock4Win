//! Numeric Codex counters for the Center panel. Local consent is independent
//! of the opt-in network usage monitor. Never read credentials or call a CLI.
use muelle_config::plugins;
use muelle_shell::codex_status::{self, Limit, Reading};
use serde::Serialize;
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::WebviewWindow;

const REFRESH: Duration = Duration::from_secs(30);
const STALE: u64 = 30 * 60;
const EXPIRED: u64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Disabled,
    Unavailable,
    Stale,
    Ready,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Reason {
    Plugins,
    Codex,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    state: State,
    reason: Option<Reason>,
    consented: bool,
    observed_at: Option<u64>,
    limits: Vec<Limit>,
    session_tokens: Option<u64>,
}

#[derive(Clone, Copy)]
struct Access {
    plugins: bool,
    consented: bool,
}

impl Access {
    fn disabled(self) -> Option<Status> {
        let reason = if !self.plugins {
            Reason::Plugins
        } else if !self.consented {
            Reason::Codex
        } else {
            return None;
        };
        Some(Status::empty(Some(reason), self.consented))
    }
}

impl Status {
    fn empty(reason: Option<Reason>, consented: bool) -> Self {
        Self {
            state: if reason.is_some() {
                State::Disabled
            } else {
                State::Unavailable
            },
            reason,
            consented,
            observed_at: None,
            limits: Vec::new(),
            session_tokens: None,
        }
    }

    fn from_reading(value: Option<Reading>, now: u64) -> Self {
        let Some(value) = value else {
            return Self::empty(None, true);
        };
        let age = now.saturating_sub(value.observed_at);
        let limits = value
            .limits
            .into_iter()
            .filter(|l| l.reset.is_none_or(|t| t > now))
            .collect::<Vec<_>>();
        if age > EXPIRED || (limits.is_empty() && value.session_tokens.is_none()) {
            return Self::empty(None, true);
        }
        Self {
            state: if age > STALE {
                State::Stale
            } else {
                State::Ready
            },
            reason: None,
            consented: true,
            observed_at: Some(value.observed_at),
            limits,
            session_tokens: value.session_tokens,
        }
    }
}

#[derive(Default)]
struct Cache {
    last: Option<(Instant, Option<Reading>)>,
}

impl Cache {
    fn get(
        &mut self,
        instant: Instant,
        now: u64,
        access: impl Fn() -> Access,
        read: impl FnOnce() -> Option<Reading>,
    ) -> Status {
        if let Some(disabled) = access().disabled() {
            self.last = None;
            return disabled;
        }
        if let Some((at, reading)) = &self.last
            && instant.saturating_duration_since(*at) < REFRESH
        {
            return Status::from_reading(reading.clone(), now);
        }
        let reading = read();
        // An external change or the Dock settings may have revoked permission
        // while the worker was reading. Do not retain or publish that sample.
        if let Some(disabled) = access().disabled() {
            self.last = None;
            return disabled;
        }
        self.last = Some((instant, reading.clone()));
        Status::from_reading(reading, now)
    }
}

fn check_label(label: &str) -> Result<(), String> {
    (label == "center")
        .then_some(())
        .ok_or_else(|| "Panel only".into())
}

fn plugins_enabled() -> bool {
    muelle_config::load(&muelle_config::default_path())
        .ok()
        .flatten()
        .is_some_and(|config| config.menu_bar_plugins)
}

fn access() -> Access {
    Access {
        plugins: plugins_enabled(),
        // The user can revoke this marker even if all plugins are disabled.
        consented: plugins::local_codex_enabled(),
    }
}

fn sample(change: Option<bool>) -> Result<Status, String> {
    // Limit reads even when the panel is rapidly reopened. The lock is only
    // held on a blocking worker, never on a WebView or compositor thread.
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "Local usage unavailable")?;
    if let Some(enabled) = change {
        if enabled && !plugins_enabled() {
            return Ok(Status::empty(
                Some(Reason::Plugins),
                plugins::local_codex_enabled(),
            ));
        }
        plugins::set_local_codex(enabled).map_err(|_| "Could not change local meter")?;
        if !enabled {
            cache.last = None;
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Clock unavailable")?
        .as_secs();
    Ok(cache.get(Instant::now(), now, access, codex_status::read))
}

async fn request(window: WebviewWindow, change: Option<bool>) -> Result<Status, String> {
    check_label(window.label())?;
    tauri::async_runtime::spawn_blocking(move || sample(change))
        .await
        .map_err(|_| "Local usage unavailable")?
}

#[tauri::command]
pub async fn ai_status(window: WebviewWindow) -> Result<Status, String> {
    request(window, None).await
}

#[tauri::command]
pub async fn set_local_codex(window: WebviewWindow, enabled: bool) -> Result<Status, String> {
    request(window, Some(enabled)).await
}

#[cfg(test)]
mod tests;
