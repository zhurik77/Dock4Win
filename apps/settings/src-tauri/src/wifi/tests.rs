use super::*;
use windows::Win32::NetworkManagement::WiFi::dot11_BSS_type_infrastructure;

fn sample(name: &[u8], profile: &str, quality: u32) -> WLAN_AVAILABLE_NETWORK {
    let mut raw = WLAN_AVAILABLE_NETWORK {
        bNetworkConnectable: true.into(),
        wlanSignalQuality: quality,
        dot11BssType: dot11_BSS_type_infrastructure,
        ..Default::default()
    };
    raw.dot11Ssid.uSSIDLength = name.len() as u32;
    raw.dot11Ssid.ucSSID[..name.len()].copy_from_slice(name);
    if !profile.is_empty() {
        raw.dwFlags |= WLAN_AVAILABLE_NETWORK_HAS_PROFILE;
        let wide: Vec<_> = profile.encode_utf16().collect();
        raw.strProfileName[..wide.len()].copy_from_slice(&wide);
    }
    raw
}

fn row(raw: &WLAN_AVAILABLE_NETWORK) -> Candidate {
    candidate(GUID::zeroed(), raw).expect("fixture with visible SSID")
}

#[test]
fn labels_and_opaque_ids_are_validated_before_wlan_access() {
    let id = row(&sample(b"Lobby", "Office", 80)).network.id;
    assert!(check("center", None).is_ok());
    assert!(check("center", Some(&id)).is_ok());
    assert!(check("main", Some(&id)).is_err());
    for bad in ["", "Office", "netsh wlan", &"f".repeat(65), &"x".repeat(64)] {
        assert!(check("center", Some(bad)).is_err());
    }
    assert_eq!(
        status(ERROR_ACCESS_DENIED.0, "offline"),
        Err("wifi-permission")
    );
    assert_eq!(status(0, "offline"), Ok(()));
    assert_eq!(status(1, "offline"), Err("offline"));
}

#[test]
fn only_visible_network_data_is_returned() {
    let mut raw = sample("Дом\n\u{202e}5G".as_bytes(), "PRIVATE PROFILE", 200);
    let item = row(&raw).network;
    assert_eq!(item.name, "Дом5G");
    assert_eq!(item.quality, 100);
    let json = serde_json::to_string(&item).expect("serialize tile");
    assert!(!json.contains("PRIVATE PROFILE"));
    assert_eq!(json.matches("\":").count(), 5);
    raw.dot11Ssid.uSSIDLength = 33;
    assert!(candidate(GUID::zeroed(), &raw).is_none());
    raw.dot11Ssid.uSSIDLength = 0;
    assert!(candidate(GUID::zeroed(), &raw).is_none());
    assert!(candidate(GUID::zeroed(), &sample(b"\0\n", "", 0)).is_none());
}

#[test]
fn join_rechecks_adapter_ssid_profile_and_connectability() {
    let mut raw = sample(b"Office", "Office 2", 90);
    let id = row(&raw).network.id;
    assert_eq!(row(&raw).ssid, raw.dot11Ssid);
    raw.wlanSignalQuality = 14;
    assert!(select(&[row(&raw)], &id).is_ok());
    assert!(select(&[], &id).is_err());
    let other = candidate(GUID::from_u128(17), &raw).expect("other adapter");
    assert!(select(&[other], &id).is_err());
    assert!(select(&[row(&sample(b"Office", "Other", 90))], &id).is_err());
    assert!(select(&[row(&sample(b"Office2", "Office 2", 90))], &id).is_err());
    raw.bNetworkConnectable = false.into();
    assert!(select(&[row(&raw)], &id).is_err());
    raw.bNetworkConnectable = true.into();
    raw.dwFlags = 0;
    let unsaved = row(&raw);
    assert!(!unsaved.network.saved);
    assert!(select(&[row(&raw)], &unsaved.network.id).is_err());
    raw.dwFlags = WLAN_AVAILABLE_NETWORK_HAS_PROFILE;
    raw.strProfileName.fill(65);
    assert!(!row(&raw).network.saved);
}

#[test]
fn matching_display_names_must_not_select_a_different_profile() {
    let raw = sample(b"Office", "Office", 90);
    let id = row(&raw).network.id;
    assert!(select(&[row(&raw), row(&raw)], &id).is_ok());
    let other_adapter = candidate(GUID::from_u128(123), &raw).expect("other radio");
    let mut other_security = raw;
    other_security.dot11DefaultAuthAlgorithm.0 += 1;
    for duplicate in [
        row(&sample(b"Office", "Office 2", 30)),
        row(&sample(b"Office\n", "Office", 10)),
        other_adapter,
        row(&other_security),
    ] {
        let mut rows = (0..MAX_ROWS + 1).map(|_| row(&raw)).collect::<Vec<_>>();
        rows.push(duplicate);
        assert!(matches!(select(&rows, &id), Err("wifi-ambiguous")));
    }
}

#[test]
fn connected_and_saved_rows_survive_the_limit_and_duplicates() {
    let mut rows = (0..MAX_ROWS + 8)
        .map(|n| row(&sample(n.to_string().as_bytes(), "", 93)))
        .collect::<Vec<_>>();
    let mut raw = sample(b"Connected", "Saved", 50);
    rows.push(row(&sample(b"Saved", "Private", 40)));
    rows.push(row(&sample(b"Saved", "Private", 80)));
    raw.dwFlags |= WLAN_AVAILABLE_NETWORK_CONNECTED;
    rows.push(row(&raw));
    let ordered = ordered(rows);
    assert_eq!(ordered.len(), MAX_ROWS);
    assert!(ordered[0].network.connected);
    assert_eq!(ordered[1].network.quality, 80);
    assert_eq!(ordered[1].network.name, "Saved");
    assert!(!ordered[2].network.saved);
}
