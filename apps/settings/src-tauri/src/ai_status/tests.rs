use super::*;
use muelle_shell::codex_status::Limit;

fn sample() -> Reading {
    Reading {
        observed_at: 4_000,
        session_tokens: Some(542),
        limits: vec![Limit {
            used: 0,
            minutes: 300,
            reset: Some(7_000),
        }],
    }
}

const GRANTED: Access = Access {
    plugins: true,
    consented: true,
};

#[test]
fn disabled_plugins_report_consent_without_reading_counters() {
    for consented in [true, false] {
        let response = Cache::default().get(
            Instant::now(),
            4000,
            || Access {
                plugins: false,
                consented,
            },
            || panic!("read while plugins disabled"),
        );
        assert_eq!(response.state, State::Disabled);
        assert_eq!(response.reason, Some(Reason::Plugins));
        assert_eq!(response.consented, consented);
        assert_eq!(response.session_tokens, None);
    }
}

#[test]
fn only_the_panel_can_ask_for_counters_or_change_local_permissions() {
    assert!(check_label("center").is_ok());
    for name in ["", "main", "Center", "center-2"] {
        assert!(check_label(name).is_err());
    }
}

#[test]
fn missing_permission_prevents_reads_and_revokes_a_warm_cache() {
    let mut cache = Cache::default();
    let now = Instant::now();
    for reason in [Reason::Plugins, Reason::Codex] {
        let response = cache.get(
            now,
            4000,
            || Access {
                plugins: reason != Reason::Plugins,
                consented: false,
            },
            || panic!("read while disabled"),
        );
        assert_eq!(response.state, State::Disabled);
        assert_eq!(response.reason, Some(reason));
        assert_eq!(response.session_tokens, None);
    }
    let fresh = cache.get(now, 4000, || GRANTED, || Some(sample()));
    assert_eq!(fresh.state, State::Ready);
    assert_eq!(
        cache.get(now, 4001, || GRANTED, || panic!("duplicate scan")),
        fresh
    );
    let muted = cache.get(
        now,
        4002,
        || Access {
            plugins: true,
            consented: false,
        },
        || panic!("revoked"),
    );
    assert_eq!(muted.state, State::Disabled);
    assert_eq!(muted.session_tokens, None);
    assert_eq!(muted.observed_at, None);
    assert!(muted.limits.is_empty());
    assert_eq!(
        cache.get(now, 4003, || GRANTED, || None).state,
        State::Unavailable
    );
}

#[test]
fn revoking_while_the_sample_is_pending_never_returns_counters() {
    let mut cache = Cache::default();
    let enabled = std::cell::Cell::new(true);
    let result = cache.get(
        Instant::now(),
        4_000,
        || Access {
            plugins: true,
            consented: enabled.get(),
        },
        || {
            enabled.set(false);
            Some(sample())
        },
    );
    assert_eq!(result.state, State::Disabled);
    assert!(result.limits.is_empty());
    assert_eq!(result.session_tokens, None);
}

#[test]
fn stale_and_reset_windows_do_not_turn_into_fake_zero_percent() {
    let valid = Status::from_reading(Some(sample()), 4002);
    assert_eq!(
        serde_json::to_value(&valid).ok(),
        Some(serde_json::json!({
            "state": "ready", "reason": null, "consented": true, "sessionTokens": 542, "observedAt": 4000,
            "limits": [{"usedPercent": 0, "windowMinutes": 300, "resetsAt": 7000}]
        }))
    );
    assert_eq!(
        Status::from_reading(Some(sample()), 5801).state,
        State::Stale
    );
    let reset = Status::from_reading(Some(sample()), 7000);
    assert!(reset.limits.is_empty());
    assert_eq!(reset.session_tokens, Some(542));
    let quota_only = Reading {
        session_tokens: None,
        ..sample()
    };
    assert_eq!(
        Status::from_reading(Some(quota_only), 7000).state,
        State::Unavailable
    );
    assert_eq!(
        Status::from_reading(Some(sample()), 100_000).state,
        State::Unavailable
    );
    assert_eq!(Status::from_reading(None, 4002).state, State::Unavailable);
}
