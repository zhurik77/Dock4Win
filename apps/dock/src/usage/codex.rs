//! API quotas only. Local counters require separate opt-in in the notch.
//! Every failure here must remain independent of the local reader.

use chrono::DateTime;
use reqwest::blocking::Client;
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

use super::{ProviderUsage, Window, home, percent, ready, sign_in, unavailable};

pub(super) fn fetch_codex(client: &Client) -> ProviderUsage {
    let Some(root) = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|path| path.join(".codex")))
    else {
        return sign_in();
    };
    fetch_codex_at(client, &root)
}

pub(super) fn fetch_codex_at(client: &Client, root: &Path) -> ProviderUsage {
    let Ok(contents) = fs::read(root.join("auth.json")) else {
        return sign_in();
    };
    let Ok(credentials) = serde_json::from_slice::<Value>(&contents) else {
        return unavailable();
    };
    let Some(token) = credentials
        .pointer("/tokens/access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    else {
        return sign_in();
    };
    let mut request = client
        .get("https://chatgpt.com/backend-api/wham/usage")
        .bearer_auth(token);
    if let Some(account) = credentials
        .pointer("/tokens/account_id")
        .and_then(Value::as_str)
        .filter(|account| !account.is_empty())
    {
        request = request.header("ChatGPT-Account-ID", account);
    }
    let Ok(response) = request.send() else {
        return unavailable();
    };
    if response.status().as_u16() == 401 || response.status().as_u16() == 403 {
        return sign_in();
    }
    let Ok(body) = response.error_for_status().and_then(|value| value.text()) else {
        return unavailable();
    };
    let Ok(value) = serde_json::from_str::<Value>(&body) else {
        return unavailable();
    };
    let windows = parse_codex(&value);
    if windows.is_empty() {
        unavailable()
    } else {
        ready(windows)
    }
}

pub(super) fn parse_codex(value: &Value) -> Vec<Window> {
    ["primary_window", "secondary_window"]
        .into_iter()
        .filter_map(|key| {
            let entry = value.get("rate_limit")?.get(key)?;
            let used_percent = percent(entry.get("used_percent")?)?;
            let minutes = entry.get("limit_window_seconds")?.as_i64()? / 60;
            let resets_at = entry
                .get("reset_at")
                .and_then(Value::as_i64)
                .and_then(|seconds| DateTime::from_timestamp(seconds, 0));
            Some(Window {
                label: None,
                minutes,
                used_percent,
                resets_at,
            })
        })
        .collect()
}
