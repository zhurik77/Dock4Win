//! Menu-bar text for the same numeric counters used by the Center panel.
use muelle_shell::codex_status::{self, Limit, Reading};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_secs() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}

pub fn read() -> Option<Usage> {
    Usage::from_reading(codex_status::read()?)
}

fn label(limit: Limit, ru: bool, now: u64) -> String {
    let (days, hours, mins) = if ru {
        ("д", "ч", "мин")
    } else {
        ("d", "h", "min")
    };
    let window = if limit.minutes.is_multiple_of(1440) {
        format!("{} {days}", limit.minutes / 1440)
    } else if limit.minutes.is_multiple_of(60) {
        format!("{} {hours}", limit.minutes / 60)
    } else {
        format!("{} {mins}", limit.minutes)
    };
    let used = if ru {
        "использовано"
    } else {
        "used"
    };
    let summary = format!("{window} · {used} {}%", limit.used);
    let Some(reset) = limit.reset else {
        return summary;
    };
    let remaining = reset.saturating_sub(now).div_ceil(60);
    let until = if ru {
        "сброс через"
    } else {
        "resets in"
    };
    let duration = if remaining >= 1440 {
        format!(
            "{} {days} {} {hours}",
            remaining / 1440,
            remaining % 1440 / 60
        )
    } else if remaining >= 60 {
        format!("{} {hours} {} {mins}", remaining / 60, remaining % 60)
    } else {
        format!("{remaining} {mins}")
    };
    format!("{summary} · {until} {duration}")
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Source {
    Limits(Limit, Option<Limit>),
    Session(u64),
}

/// Last observed rate limits, or the latest session's total token count when
/// the client does not report quotas. A session count is never a spend figure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Usage(Source);

impl Usage {
    pub(super) fn from_reading(reading: Reading) -> Option<Self> {
        let mut limits = reading.limits.into_iter();
        match limits.next() {
            Some(primary) => Some(Self(Source::Limits(primary, limits.next()))),
            None => reading
                .session_tokens
                .map(|count| Self(Source::Session(count))),
        }
    }

    pub fn percent(&self) -> Option<u8> {
        match self.0 {
            Source::Limits(first, _) => Some(first.used),
            Source::Session(_) => None,
        }
    }

    pub fn compact(&self) -> String {
        match self.0 {
            Source::Limits(first, _) => format!("Codex {}%", first.used),
            Source::Session(n) => format!("Codex {} tok", format_tokens(n)),
        }
    }

    pub fn tooltip(&self, ru: bool) -> String {
        self.describe(ru, now_secs().unwrap_or_default())
    }

    fn describe(&self, ru: bool, now: u64) -> String {
        match self.0 {
            Source::Limits(a, b) => {
                let first = label(a, ru, now);
                match b {
                    Some(b) => format!("Codex · {first}\n{}", label(b, ru, now)),
                    None => format!("Codex · {first}"),
                }
            }
            Source::Session(n) if ru => format!("Codex · последняя сессия · {n} токенов"),
            Source::Session(n) => format!("Codex · latest session · {n} tokens"),
        }
    }
}

fn format_tokens(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => format!("{}k", n / 1000),
        1_000_000..1_000_000_000 => format!("{}.{:01}M", n / 1_000_000, n / 100_000 % 10),
        _ => format!("{}B", n / 1_000_000_000),
    }
}

#[cfg(test)]
#[path = "codex_usage/tests.rs"]
mod tests;
