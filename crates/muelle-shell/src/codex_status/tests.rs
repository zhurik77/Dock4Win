#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::{Value, json};
use std::io;

mod cache;
pub(super) use cache::record_read;

const NOW: u64 = 1_798_028_800;

fn event(at: &str, limits: Value, tokens: u64) -> String {
    json!({
        "timestamp":at,"type":"event_msg","payload":{
            "type":"token_count","rate_limits":limits,
            "info":{"total_token_usage":{"total_tokens":tokens}}
        }
    })
    .to_string()
}

fn quota(percent: f64, minutes: u64) -> Value {
    json!({"used_percent":percent,"window_minutes":minutes,"resets_at":NOW+3601})
}

fn recent(limits: Value) -> String {
    event("2026-12-23T12:26:39.123Z", limits, 121_567)
}

fn parse(line: &str) -> Option<Reading> {
    let mut latest = Latest::default();
    latest.ingest(line.as_bytes(), NOW);
    latest.reading()
}

#[test]
fn summary_includes_both_limits_and_tokens_without_session_content() {
    let line = recent(json!({"primary":quota(21.3,300),"secondary":quota(54.5,10080)}));
    let reading = parse(&line).unwrap();
    assert_eq!(reading.observed_at, NOW - 1);
    assert_eq!(reading.session_tokens, Some(121_567));
    assert_eq!(reading.limits.len(), 2);
    assert_eq!(reading.limits[0].used, 21);
    assert_eq!(reading.limits[1].used, 55);
    assert_eq!(reading.limits[1].minutes, 10080);
    let expired = recent(
        json!({"primary":{"used_percent":10,"window_minutes":300,"resets_at":NOW},
            "secondary":quota(7.,10080)}),
    );
    assert_eq!(parse(&expired).unwrap().limits[0].used, 7);
    let tokens = parse(&recent(Value::Null)).unwrap();
    assert_eq!(tokens.session_tokens, Some(121_567));
    assert!(tokens.limits.is_empty());
    assert!(parse(&event("2026-12-23T12:26:38Z", Value::Null, u64::MAX)).is_none());
}

#[test]
fn a_fresh_quota_never_displays_tokens_from_an_older_session() {
    let mut latest = Latest::default();
    latest.ingest(
        event("2026-12-22T21:26:39Z", Value::Null, 420).as_bytes(),
        NOW,
    );
    let mut quota_only: Value =
        serde_json::from_str(&recent(json!({"primary":quota(63.,300)}))).unwrap();
    quota_only["payload"]["info"] = Value::Null;
    latest.ingest(quota_only.to_string().as_bytes(), NOW);
    let result = latest.reading().unwrap();
    assert_eq!(result.session_tokens, None);
    assert_eq!(result.observed_at, NOW - 1);
    assert_eq!(result.limits[0].used, 63);
}

#[test]
fn a_newer_token_only_event_cannot_make_old_quotas_look_fresh() {
    let mut latest = Latest::default();
    let older = event(
        "2026-12-23T10:26:39Z",
        json!({"primary":quota(63.,300)}),
        420,
    );
    latest.ingest(recent(Value::Null).as_bytes(), NOW);
    latest.ingest(older.as_bytes(), NOW);
    let reading = latest.reading().unwrap();
    assert_eq!(reading.observed_at, NOW - 7201);
    assert_eq!(reading.session_tokens, Some(121_567));
    assert_eq!(reading.limits[0].used, 63);
}

#[test]
fn skip_partial_lines_and_records_older_than_a_day() {
    let mut latest = Latest::default();
    let line = recent(Value::Null);
    latest.ingest_tail(format!("{line}\n").as_bytes(), NOW, true);
    assert!(latest.reading().is_none());
    assert!(parse(&event("2026-12-22T12:26:39Z", Value::Null, 7)).is_none());
}

#[test]
fn ignore_bad_data_and_unrelated_telemetry() {
    let mut raw: Value = serde_json::from_str(&recent(json!({"primary":quota(20.0,300)}))).unwrap();
    for (field, val) in [
        ("/type", json!("response_item")),
        ("/payload/type", json!("agent_message")),
        ("/timestamp", json!("2026-01-01T00:00:00Z")),
        ("/timestamp", json!("2036-01-01T00:00:00Z")),
        ("/timestamp", json!("2026-02-29T00:00:00Z")),
        ("/timestamp", json!("é👩‍🚀")),
    ] {
        let mut bad = raw.clone();
        *bad.pointer_mut(field).unwrap() = val;
        assert!(parse(&bad.to_string()).is_none());
    }
    raw["payload"]["info"] = Value::Null;
    for n in [-1., 101.] {
        raw["payload"]["rate_limits"]["primary"] = quota(n, 300);
        assert!(parse(&raw.to_string()).is_none());
    }
    raw["payload"]["rate_limits"] = json!({"limit_id":"other","primary":quota(15.,300)});
    assert!(parse(&raw.to_string()).is_none());
    assert!(parse("{").is_none());
}

#[test]
fn timestamps_and_date_segments() {
    assert_eq!(timestamp_ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(
        timestamp_ms("2026-12-23T12:26:40.153Z"),
        Some(NOW * 1000 + 153)
    );
    assert_eq!(timestamp_ms("2024-02-29T00:00:00Z"), Some(1709164800000));
    assert_eq!(timestamp_ms("2024-02-29T01:02:60Z"), None);
    assert!(timestamp_ms("2024-02-29T01:02:03.abcZ").is_none());
}

#[test]
fn read_only_local_absolute_paths() {
    assert!(codex_directory(Path::new(r"\\server\share\sessions")).is_none());
    assert!(codex_directory(Path::new(r"\\?\UNC\server\share\sessions")).is_none());
    assert!(codex_directory(&std::env::temp_dir().join("../outside")).is_none());
    assert!(codex_directory(&std::env::temp_dir()).is_some());
}

#[test]
fn newer_quota_wins_inside_the_same_second() {
    let older = recent(json!({"primary":quota(10.,300)}));
    let newer = recent(json!({"primary":quota(50.,300)})).replace(".123Z", ".777Z");
    let mut latest = Latest::default();
    latest.ingest(older.as_bytes(), NOW);
    latest.ingest(newer.as_bytes(), NOW);
    assert_eq!(latest.reading().unwrap().limits[0].used, 50);
}

#[test]
fn bounded_tails_use_the_latest_event_across_sessions() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("muelle-codex-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let day = dir.join("sessions/2026/12/23");
    fs::create_dir_all(&day)?;
    let old = event("2026-12-23T12:26:37Z", json!({"primary":quota(35.,300)}), 0);
    let new = recent(json!({"primary":quota(89.,300)}));
    let padding = "x".repeat(TAIL_BYTES * 2);
    fs::write(day.join("rollout-1.jsonl"), format!("{padding}\n{new}\n{{"))?;
    fs::write(day.join("rollout-2.jsonl"), format!("{old}\n"))?;
    fs::write(
        day.join("other.jsonl"),
        recent(json!({"primary":quota(1.,300)})),
    )?;
    fs::write(day.join("rollout-3.jsonl"), recent(Value::Null))?;
    let mut cache = Cache::new();
    let result = cache.read_home(&dir, NOW);
    fs::remove_dir_all(&dir)?;
    assert_eq!(result.unwrap().limits[0].used, 89);
    assert!(cache.read_home(Path::new("relative"), NOW).is_none());
    Ok(())
}
