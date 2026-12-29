use super::*;

#[test]
fn scoped_toggle_never_targets_unknown_radios() {
    assert_eq!(parse("center", "wifi").unwrap(), RadioKind::WiFi);
    assert_eq!(parse("center", "bluetooth").unwrap(), RadioKind::Bluetooth);
    assert!(parse("main", "wifi").is_err());
    assert!(parse("center", "mobile").is_err());
    assert!(parse("center", "wifi?enabled=true").is_err());
}

#[test]
fn disabled_and_unknown_radios_do_not_offer_toggles() {
    assert_eq!(state(RadioState::On), Some(true));
    assert_eq!(state(RadioState::Off), Some(false));
    assert_eq!(state(RadioState::Disabled), None);
    assert_eq!(state(RadioState::Unknown), None);
}

#[test]
#[ignore = "Reads Bluetooth and Wi-Fi states only, never asks for permission or changes a device"]
fn native_radios_read_only() {
    let runtime = Runtime::default();
    for kind in [RadioKind::WiFi, RadioKind::Bluetooth]
        .into_iter()
        .cycle()
        .take(6)
    {
        runtime.acquire().unwrap();
        let v = query(kind, None).unwrap();
        println!("Available radio with known state {}", v.is_some());
    }
}
