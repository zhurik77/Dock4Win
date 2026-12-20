use super::{ConfigRequest, RETRY_DELAYS, read_changed_config, try_reload_config};

#[test]
fn retry_expires_and_old_timer_events_do_nothing() {
    let mut next = ConfigRequest::next(None, Some(true));
    for delay in RETRY_DELAYS {
        let Some((request, ms)) = next.and_then(ConfigRequest::retry) else {
            panic!("retry budget was cut short");
        };
        assert_eq!(ms, delay);
        assert!(request.preview);
        next = ConfigRequest::next(Some(request), None);
    }
    assert!(next.and_then(ConfigRequest::retry).is_none());
    assert!(ConfigRequest::next(None, None).is_none());
}

#[test]
fn a_new_save_preserves_the_pending_preview_and_renews_the_budget() {
    let mut pending = ConfigRequest::next(None, Some(false));
    pending = ConfigRequest::next(pending, Some(true));
    let retry = pending.and_then(ConfigRequest::retry).map(|pair| pair.0);
    assert_eq!(
        ConfigRequest::next(retry, Some(false)),
        ConfigRequest::next(None, Some(true))
    );
}

#[test]
fn a_nested_notification_is_retryable_without_reading_live_settings() {
    super::super::APP.with(|slot| {
        let _busy = slot.borrow_mut();
        assert_eq!(try_reload_config(false), Err("UI busy"));
    });
}

#[test]
fn failed_read_never_replaces_preferences_with_defaults() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!(
        "dock-config-retry-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    assert!(matches!(
        read_changed_config(&path),
        Err("missing settings file")
    ));
    std::fs::write(&path, "{")?;
    assert!(matches!(
        read_changed_config(&path),
        Err("invalid settings file")
    ));
    let config = muelle_config::Config {
        menu_bar_island_hover_expand: true,
        ..Default::default()
    };
    std::fs::write(&path, serde_json::to_vec(&config)?)?;
    let saved = read_changed_config(&path);
    std::fs::remove_file(path)?;
    assert!(saved.is_ok_and(|value| value.menu_bar_island_hover_expand));
    Ok(())
}
