//! Read-only Codex usage for the menu bar and the Center panel. Run on a background worker.
//! Only numeric counters leave the reader. Never log JSON or session paths.
use chrono::{DateTime, Utc};
use muelle_config::plugins::codex_directory;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

mod cache;
use cache::Cache;

const DAY: u64 = 86400;
const TAIL_BYTES: usize = 192 * 1024;
const MAX_FILES: usize = 16;
const MAX_ENTRIES: usize = 512;
const MAX_LINE: usize = 8192;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Limit {
    #[serde(rename = "usedPercent")]
    pub used: u8,
    #[serde(rename = "windowMinutes")]
    pub minutes: u64,
    #[serde(rename = "resetsAt")]
    pub reset: Option<u64>,
}

impl Limit {
    fn parse(value: &Value) -> Option<Self> {
        let percent = value.get("used_percent")?.as_f64()?;
        if !(0.0..=100.0).contains(&percent) {
            return None;
        }
        let minutes = value.get("window_minutes")?.as_u64()?;
        if !(1..=90 * 1440).contains(&minutes) {
            return None;
        }
        let reset = match value.get("resets_at") {
            None | Some(Value::Null) => None,
            Some(r) => Some(r.as_u64()?),
        };
        Some(Self {
            used: percent.round() as u8,
            minutes,
            reset,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reading {
    pub observed_at: u64,
    pub limits: Vec<Limit>,
    pub session_tokens: Option<u64>,
}

// Borrow the type tags and timestamp. Serde skips conversation fields instead
// of retaining the entire event object. Unrelated records never leave the tail.
#[derive(Deserialize)]
struct Message<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    timestamp: &'a str,
    #[serde(borrow)]
    payload: Event<'a>,
}

#[derive(Deserialize)]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(borrow)]
    rate_limits: Option<Quotas<'a>>,
    info: Option<Info>,
}

#[derive(Deserialize)]
struct Quotas<'a> {
    #[serde(borrow)]
    limit_id: Option<&'a str>,
    primary: Option<Value>,
    secondary: Option<Value>,
}

#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<Totals>,
}

#[derive(Deserialize)]
struct Totals {
    total_tokens: Option<u64>,
}

#[derive(Default)]
struct Latest {
    quota: Option<(u64, Vec<Limit>)>,
    tokens: Option<(u64, u64)>,
    recheck: Option<u64>,
}

impl Latest {
    // Reread this one tail when time alone can change the winning counters.
    // A lower-priority event may become relevant after a quota resets.
    fn recheck_at(&mut self, second: u64) {
        self.recheck = Some(self.recheck.map_or(second, |old| old.min(second)));
    }

    fn current_limit(&mut self, value: &Value, now: u64) -> Option<Limit> {
        let limit = Limit::parse(value)?;
        if let Some(reset) = limit.reset {
            if reset <= now {
                return None;
            }
            let earliest = reset.saturating_sub(limit.minutes * 60 + 300);
            if earliest > now {
                self.recheck_at(earliest);
                return None;
            }
            self.recheck_at(reset);
        }
        Some(limit)
    }

    fn merge(&mut self, other: &Self) {
        if let Some((at, limits)) = &other.quota
            && self.quota.as_ref().is_none_or(|(t, _)| at > t)
        {
            self.quota = Some((*at, limits.clone()));
        }
        if let Some((at, total)) = other.tokens
            && self.tokens.is_none_or(|(t, _)| at > t)
        {
            self.tokens = Some((at, total));
        }
    }

    fn ingest_tail(&mut self, tail: &[u8], now: u64, truncated: bool) {
        // A truncated prefix might contain an embedded valid-looking event.
        // Never treat it as a complete record.
        let mut lines = tail.split(|c| *c == b'\n');
        if truncated {
            lines.next();
        }
        for line in lines.rev() {
            self.ingest(line, now);
        }
    }

    fn ingest(&mut self, line: &[u8], now: u64) {
        if line.len() > MAX_LINE || !line.windows(13).any(|s| s == br#""token_count""#) {
            return;
        }
        let Ok(raw) = serde_json::from_slice::<Message<'_>>(line) else {
            return;
        };
        let event = raw.payload;
        if raw.kind != "event_msg" || event.kind != "token_count" {
            return;
        }
        let Some(at) = timestamp_ms(raw.timestamp) else {
            return;
        };
        let second = at / 1000;
        if second > now + 120 {
            self.recheck_at(second - 120);
            return;
        }
        if now.saturating_sub(second) > DAY {
            return;
        }
        if event
            .rate_limits
            .as_ref()
            .and_then(|r| r.limit_id)
            .is_some_and(|id| id != "codex")
        {
            return;
        }
        self.recheck_at(second + DAY + 1);
        if let Some(total) = event
            .info
            .and_then(|i| i.total_token_usage)
            .and_then(|sum| sum.total_tokens)
            && total < (1_u64 << 53)
            && self.tokens.is_none_or(|(t, _)| at > t)
        {
            self.tokens = Some((at, total));
        }
        if let Some(q) = event.rate_limits
            && self.quota.as_ref().is_none_or(|(t, _)| at > *t)
        {
            let limits: Vec<_> = [q.primary, q.secondary]
                .iter()
                .filter_map(|value| self.current_limit(value.as_ref()?, now))
                .collect();
            if !limits.is_empty() {
                self.quota = Some((at, limits));
            }
        }
    }

    fn reading(self) -> Option<Reading> {
        // Prefer the quota timestamp when present. A token-only sample must
        // never make yesterday's quota look current.
        let (at, limits) = self
            .quota
            .or_else(|| self.tokens.map(|(at, _)| (at, Vec::new())))?;
        Some(Reading {
            observed_at: at / 1000,
            limits,
            // A new quota-only sample may come from a different session.
            session_tokens: self
                .tokens
                .filter(|(time, _)| *time >= at)
                .map(|(_, total)| total),
        })
    }
}
fn now_secs() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}

fn timestamp_ms(s: &str) -> Option<u64> {
    let date = DateTime::parse_from_rfc3339(s).ok()?;
    if date.timestamp_subsec_nanos() >= 1_000_000_000 {
        return None;
    }
    date.timestamp_millis().try_into().ok()
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject junctions and all other reparse points, not just symlinks.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

fn candidate(entry: fs::DirEntry) -> Option<(SystemTime, PathBuf)> {
    let name = entry.file_name();
    let name = name.to_str()?;
    if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
        return None;
    }
    let meta = entry.metadata().ok()?;
    if !meta.is_file() || linked(&meta) {
        return None;
    }
    Some((meta.modified().ok()?, entry.path()))
}

/// Fixed-depth, bounded scan. Windows may defer last-write metadata until the
/// writer closes, so rely on event timestamps, not the file age, for freshness.
fn candidates(
    home: &Path,
    now: u64,
    guards: &mut Vec<fs::File>,
) -> Option<Vec<(SystemTime, PathBuf)>> {
    let root = home.join("sessions");
    let mut files = Vec::new();
    let mut budget = MAX_ENTRIES;
    // Allow local date rollover plus conversations started in the past week.
    for offset in (-7..=1).rev() {
        let date = DateTime::<Utc>::from_timestamp(i64::try_from(now).ok()? + offset * 86400, 0)?;
        let day = root.join(date.format("%Y/%m/%d").to_string());
        let Some(handles) = codex_directory(&day) else {
            continue;
        };
        guards.extend(handles);
        let Ok(entries) = fs::read_dir(day) else {
            continue;
        };
        for entry in entries.take(budget) {
            budget -= 1;
            if let Some(file) = entry.ok().and_then(candidate) {
                files.push(file)
            }
        }
        if budget == 0 {
            break;
        }
    }
    files.sort_unstable_by_key(|(time, _)| std::cmp::Reverse(*time));
    files.truncate(MAX_FILES);
    Some(files)
}

pub fn read() -> Option<Reading> {
    static CACHE: Mutex<Cache> = Mutex::new(Cache::new());
    let home = match env::var_os("CODEX_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env::var_os("USERPROFILE")?).join(".codex"),
    };
    CACHE.lock().ok()?.read_home(&home, now_secs()?)
}

#[cfg(test)]
mod tests;
