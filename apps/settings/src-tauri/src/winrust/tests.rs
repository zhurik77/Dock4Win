use super::*;

#[test]
fn memory_tools_require_center_and_accept_no_paths_or_switches() {
    for s in [
        "winrust", "manager", "about", "startup", "explorer", "search",
    ] {
        assert!(allowed("center", s));
        assert!(!allowed("main", s));
    }
    for s in [
        "",
        "http://example.com",
        "rtaskmgr.exe",
        "manager --all",
        "search --install",
        "explorer C:\\secret",
        "purge",
    ] {
        assert!(!allowed("center", s));
    }
}

#[test]
fn winrust_must_be_a_regular_file_in_the_installed_folder() {
    let dir = std::env::temp_dir().join(format!("dock4win-check-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let folder = dir.join("rtaskmgr");
    std::fs::create_dir(&folder).unwrap();
    assert!(at(&dir).is_none());
    let file = folder.join("rtaskmgr-win32.exe");
    std::fs::write(&file, b"fixture, never executed").unwrap();
    assert_eq!(at(&dir), Some(file.clone()));
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(folder).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
