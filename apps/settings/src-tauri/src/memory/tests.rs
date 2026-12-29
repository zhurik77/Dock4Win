use super::*;

fn entry(pid: u32, parent: u32, name: &str, mib: u64) -> Process {
    Process {
        pid,
        parent,
        name: name.into(),
        bytes: mib * MIB,
    }
}

#[test]
fn dock_includes_its_own_nested_webviews_but_not_launched_apps_or_other_runtimes() {
    let processes = [
        entry(1, 0, "MUELLE.EXE", 14),
        entry(2, 1, "muelle.exe", 6),
        entry(3, 0, "renamed-settings.exe", 20),
        entry(4, 3, "msedgewebview2.exe", 100),
        entry(5, 4, "MSEdgeWebView2.exe", 25),
        entry(6, 1, "browser.exe", 700),
        entry(7, 6, "msedgewebview2.exe", 75),
        entry(8, 8, "msedgewebview2.exe", 10),
        entry(9, 999, "msedgewebview2.exe", 12),
    ];
    let report = summarize(4096 * MIB, 402 * MIB, 3, &processes);
    assert_eq!(report.dock_private_mib, 165);
    assert_eq!(report.top[0].name, "browser.exe");
    assert_eq!(report.top[1].private_mib, 222);
    assert_eq!(report.top.len(), 4);
}

#[test]
fn top_five_group_before_rounding_and_use_stable_tiebreaks() {
    let mut processes = vec![
        entry(1, 0, "b.exe", 8),
        entry(2, 0, "a.exe", 8),
        entry(3, 0, "c.exe", 7),
        entry(4, 0, "d.exe", 6),
        entry(5, 0, "e.exe", 5),
        entry(6, 0, "f.exe", 5),
        entry(7, 0, "F.exe", 5),
    ];
    processes[5].bytes += MIB / 2;
    processes[6].bytes += MIB / 2;
    let report = summarize(4096 * MIB, 1, 99, &processes);
    assert_eq!(report.top.len(), 5);
    assert_eq!(report.top[0].private_mib, 11);
    assert_eq!(report.top[1].name, "a.exe");
    assert_eq!(report.top[2].name, "b.exe");
    assert_eq!(report.top[4].name, "d.exe");
}

#[test]
fn only_center_can_request_a_snapshot_and_the_dto_never_exposes_paths_or_pids() {
    assert!(check_label("center").is_ok());
    for name in ["", "main", "center-2", "Center"] {
        assert!(check_label(name).is_err());
    }
    let exe = image_name(
        &"C:\\secret\\ap\u{202e}p.exe\0ignored"
            .encode_utf16()
            .collect::<Vec<_>>(),
    );
    let report = summarize(
        16 * MIB,
        4 * MIB,
        88,
        &[entry(88, 12, &exe, 3), entry(90, 0, "", 3)],
    );
    assert_eq!(
        serde_json::to_value(report).ok(),
        Some(serde_json::json!({
            "totalMib":16, "availableMib":4, "dockPrivateMib":3, "winrustInstalled":false,
            "top":[{"name":"app.exe","privateMib":3}]
        }))
    );
}

#[test]
#[ignore = "Reads live Windows counters on request without printing process details"]
fn native_counters_are_consistent() -> Result<(), &'static str> {
    let report = snapshot()?;
    assert!(report.total_mib > 0 && report.available_mib <= report.total_mib);
    assert!(report.dock_private_mib > 0);
    assert!((1..=5).contains(&report.top.len()));
    assert!(
        report
            .top
            .windows(2)
            .all(|pair| pair[0].private_mib >= pair[1].private_mib)
    );
    Ok(())
}
