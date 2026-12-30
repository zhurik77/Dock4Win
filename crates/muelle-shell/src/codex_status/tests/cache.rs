use super::*;
use std::{
    cell::{Cell, RefCell},
    io::Write,
};

thread_local! {
    static READ_BYTES: Cell<usize> = const { Cell::new(0) };
}

pub(in crate::codex_status) fn record_read(bytes: usize) {
    READ_BYTES.set(READ_BYTES.get() + bytes);
}

struct Sessions(PathBuf, RefCell<Cache>);

impl Sessions {
    fn new(name: &str) -> io::Result<Self> {
        let path = env::temp_dir().join(format!("muelle-codex-{name}-{}", std::process::id()));
        fs::create_dir(&path)?;
        let fixture = Self(path, RefCell::new(Cache::new()));
        fs::create_dir_all(fixture.file(0).parent().unwrap())?;
        Ok(fixture)
    }

    fn file(&self, n: usize) -> PathBuf {
        self.0
            .join(format!("sessions/2026/12/23/rollout-{n}.jsonl"))
    }

    fn sample(&self, now: u64) -> (Option<Reading>, usize) {
        READ_BYTES.set(0);
        (
            self.1.borrow_mut().read_home(&self.0, now),
            READ_BYTES.get(),
        )
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn only_changed_files_need_another_bounded_read() -> io::Result<()> {
    let fixture = Sessions::new("bytes")?;
    let padding = "x".repeat(TAIL_BYTES);
    let old = event(
        "2026-12-23T12:26:37Z",
        json!({"primary":quota(12.,300)}),
        42,
    );
    for n in 0..MAX_FILES {
        fs::write(fixture.file(n), format!("{padding}\n{old}\n"))?;
    }
    let (first, cold) = fixture.sample(NOW);
    assert_eq!(cold, TAIL_BYTES * MAX_FILES);
    assert_eq!(first.as_ref().unwrap().limits[0].used, 12);
    assert_eq!(fixture.sample(NOW + 30), (first, 0));
    let changed = recent(json!({"primary":quota(78.,300)}));
    fs::OpenOptions::new()
        .append(true)
        .open(fixture.file(4))?
        .write_all(changed.as_bytes())?;
    let (updated, bytes) = fixture.sample(NOW + 60);
    assert_eq!(bytes, TAIL_BYTES);
    assert_eq!(updated.as_ref().unwrap().limits[0].used, 78);
    assert_eq!(fixture.sample(NOW + 90), (updated, 0));
    fs::remove_file(fixture.file(4))?;
    let (older, bytes) = fixture.sample(NOW + 120);
    assert_eq!(bytes, 0);
    assert_eq!(older.unwrap().limits[0].used, 12);
    Ok(())
}

#[test]
fn cached_samples_follow_reset_expiry_and_clock_changes() -> io::Result<()> {
    let fixture = Sessions::new("time")?;
    let old = event(
        "2026-12-23T12:26:37Z",
        json!({"primary":quota(12.,300)}),
        42,
    );
    let expiring = recent(json!({
        "primary":{"used_percent":59,"window_minutes":300,"resets_at":NOW+40}
    }));
    fs::write(fixture.file(0), format!("{old}\n{expiring}\n"))?;
    let (first, _) = fixture.sample(NOW);
    assert_eq!(first.as_ref().unwrap().limits[0].used, 59);
    assert_eq!(fixture.sample(NOW + 30), (first, 0));
    assert_eq!(fixture.sample(NOW + 40).0.unwrap().limits[0].used, 12);
    assert!(fixture.sample(NOW + 3601).0.unwrap().limits.is_empty());
    assert_eq!(fixture.sample(NOW + DAY).0, None);
    assert_eq!(fixture.sample(NOW).0.unwrap().limits[0].used, 59);
    Ok(())
}

#[test]
fn future_records_and_out_of_range_reset_can_become_current() -> io::Result<()> {
    let fixture = Sessions::new("future")?;
    let future = event(
        "2026-12-23T12:29:40Z",
        json!({"primary":{"used_percent":9,"window_minutes":5,"resets_at":NOW+690}}),
        40,
    );
    fs::write(fixture.file(0), future)?;
    assert_eq!(fixture.sample(NOW).0, None);
    assert_eq!(fixture.sample(NOW + 30), (None, 0));
    let active = fixture.sample(NOW + 60).0.unwrap();
    assert_eq!(active.session_tokens, Some(40));
    assert!(active.limits.is_empty());
    assert_eq!(fixture.sample(NOW + 90).0.unwrap().limits[0].used, 9);
    Ok(())
}

#[test]
fn cache_hit_never_extends_revalidation_or_survives_clock_rollback() -> io::Result<()> {
    let fixture = Sessions::new("max-age")?;
    fs::write(fixture.file(0), recent(Value::Null))?;
    let first = fixture.sample(NOW);
    assert!(first.0.is_some() && first.1 > 0);
    assert_eq!(fixture.sample(NOW + 299), (first.0.clone(), 0));
    assert_eq!(fixture.sample(NOW + 300), first);
    assert_eq!(fixture.sample(NOW + 290), first);
    Ok(())
}

#[test]
fn warm_results_match_fresh_reads_during_independent_counter_transitions() -> io::Result<()> {
    let fixture = Sessions::new("transitions")?;
    let limit =
        |used: u32, reset: u64| json!({"used_percent":used,"window_minutes":5,"resets_at":reset});
    let older = event(
        "2026-12-23T12:26:37Z",
        json!({"primary":limit(52, NOW + 187)}),
        5,
    );
    let current = recent(json!({
        "primary":limit(80, NOW+61), "secondary":limit(77, NOW+130)
    }));
    let tokens = event("2026-12-23T12:26:39.999Z", Value::Null, 50);
    let future = event(
        "2026-12-23T12:32:00Z",
        json!({"primary":limit(65, NOW+830)}),
        280,
    );
    for (n, line) in [older, current, tokens, future].iter().enumerate() {
        fs::write(fixture.file(n), line)?;
    }
    for delta in [0, 60, 61, 62, 129, 130, 185, 187, 200, 201, 230, 279, 127] {
        let now = NOW + delta;
        let warm = fixture.sample(now).0;
        let cold = Cache::new().read_home(&fixture.0, now);
        assert_eq!(warm, cold, "recheck at +{delta}s");
    }
    Ok(())
}

#[test]
fn file_replacement_with_matching_size_and_write_time_invalidates_usage() -> io::Result<()> {
    let fixture = Sessions::new("replace")?;
    let path = fixture.file(0);
    fs::write(&path, recent(json!({"primary":quota(21.,300)})))?;
    let meta = fs::metadata(&path)?;
    assert_eq!(fixture.sample(NOW).0.unwrap().limits[0].used, 21);
    let replacement = fixture.file(1);
    fs::write(&replacement, recent(json!({"primary":quota(98.,300)})))?;
    fs::OpenOptions::new()
        .write(true)
        .open(&replacement)?
        .set_modified(meta.modified()?)?;
    fs::rename(replacement, &path)?;
    assert_eq!(fs::metadata(&path)?.len(), meta.len());
    assert_eq!(fixture.sample(NOW + 30).0.unwrap().limits[0].used, 98);
    Ok(())
}

#[cfg(windows)]
#[test]
fn locked_log_is_never_served_or_kept_after_an_open_error() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Sessions::new("locked")?;
    let path = fixture.file(0);
    fs::write(&path, recent(Value::Null))?;
    let original = fixture.sample(NOW);
    assert!(original.0.is_some());
    let lock = fs::OpenOptions::new().read(true).share_mode(0).open(path)?;
    assert_eq!(fixture.sample(NOW + 30), (None, 0));
    drop(lock);
    assert_eq!(fixture.sample(NOW + 60), original);
    Ok(())
}
