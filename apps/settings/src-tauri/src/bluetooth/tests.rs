use super::*;

fn fixture(paired: bool) -> Row {
    Row {
        key: HSTRING::from(r"\\?\Bluetooth#private"),
        public: device(
            "opaque".into(),
            "Headset".into(),
            paired,
            true,
            Some(false),
            true,
        ),
        seen: Instant::now(),
    }
}

#[test]
fn webview_gets_no_native_ids_and_opaque_keys_survive_refresh() {
    let row = fixture(false);
    let known = vec![row];
    let id = public_id(&known, &known[0].key);
    assert_eq!(id.ok().as_deref(), Some("opaque"));
    assert_eq!(
        serde_json::to_value(&known[0].public).ok(),
        Some(serde_json::json!({
            "id":"opaque", "name":"Headset","connected":false,"paired":false,"canPair":true,"canConnect":false
        }))
    );
}

#[test]
fn actions_require_recent_displayed_devices_and_the_correct_window() {
    let known = [fixture(false)];
    let time = known[0].seen;
    assert!(check("center").is_ok());
    assert!(check("main").is_err());
    assert!(selected(&known, "opaque", "pair", time).is_ok());
    for (id, action) in [
        ("opaque", "connect"),
        ("opaque", "unpair"),
        ("other", "pair"),
        (r"\\?\Bluetooth#private", "pair"),
    ] {
        assert!(selected(&known, id, action, time).is_err());
    }
    assert!(selected(&known, "opaque", "pair", time + Duration::from_secs(121)).is_err());
}

#[test]
fn only_disconnected_paired_le_devices_offer_connection() {
    for linked in [Some(false), Some(true), None] {
        for low_energy in [false, true] {
            let item = device(String::new(), "A".into(), true, true, linked, low_energy);
            assert!(!item.can_pair);
            assert_eq!(item.can_connect, linked == Some(false) && low_energy);
        }
    }
    let paired = fixture(true);
    assert!(selected(&[paired], "opaque", "connect", Instant::now()).is_ok());
    assert!(safe_name(" \u{202e}\r\n").is_none());
    assert!(safe_name(r"\\?\Bluetooth#private").is_none());
    assert_eq!(safe_name("  Наушники\t ").as_deref(), Some("Наушники"));
}

#[test]
fn matching_display_names_are_not_actionable_even_beyond_the_list_limit() {
    let other = Row {
        key: HSTRING::from("another"),
        public: device(
            "other".into(),
            "HEADSET".into(),
            false,
            true,
            Some(false),
            true,
        ),
        ..fixture(false)
    };
    let mut list = vec![fixture(true), other];
    list.extend((2..=MAX_ITEMS).map(|i| Row {
        public: device(
            i.to_string(),
            format!("A{i}"),
            false,
            true,
            Some(false),
            true,
        ),
        ..fixture(false)
    }));
    let visible = visible_devices(list);
    assert_eq!(visible.len(), MAX_ITEMS);
    assert!(!visible[0].public.can_connect);
    assert!(selected(&visible, "opaque", "connect", Instant::now()).is_err());
    assert!(visible[1].public.can_pair);
    let duplicate = visible_devices(vec![fixture(false), fixture(true)]);
    assert!(
        duplicate
            .iter()
            .all(|r| !r.public.can_pair && !r.public.can_connect)
    );
}

#[test]
fn only_successful_system_pairing_counts() {
    assert!(paired(PairStatus::Paired));
    assert!(paired(PairStatus::AlreadyPaired));
    assert!(!paired(PairStatus::PairingCanceled));
    assert!(!paired(PairStatus::NotPaired));
}

#[test]
#[ignore = "Read-only paired inventory without starting pairing or GATT connections"]
fn native_read_only() -> Result<(), String> {
    let _runtime = Runtime::enter()?;
    let items = enumerate(false, &[])?;
    assert!(
        items
            .iter()
            .all(|row| row.public.paired && row.public.id != row.key.to_string_lossy())
    );
    Ok(())
}
