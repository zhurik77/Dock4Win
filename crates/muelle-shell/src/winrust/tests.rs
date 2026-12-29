use super::*;

#[test]
fn selection_is_limited_to_local_existing_files() {
    assert!(selectable(
        &std::env::current_exe().unwrap().to_string_lossy()
    ));
    for path in [
        "--select",
        r"\\host\share\file.txt",
        r"C:\..\x",
        "shell:AppsFolder",
        "C:\\bad:stream",
    ] {
        assert!(!selectable(path));
    }
}

#[test]
#[ignore = "requires the pinned, optional per-user WinRust components"]
fn installed_portable_tools_pass_integrity_checks_without_launching() {
    for tool in [Tool::Manager, Tool::Explorer, Tool::Search] {
        assert!(tool.available(), "{tool:?}");
    }
}

#[test]
fn ordinary_programs_and_shortcuts_do_not_touch_the_filesystem() {
    for name in [
        "C:\\Games\\game.EXE",
        "D:\\New folder\\file.lnk",
        "D:\\New.url",
    ] {
        assert!(!directory_candidate(name));
    }
    assert!(directory_candidate("C:\\Work.v2"));
    assert!(directory_candidate("C:\\Work.exe\\"));
}

#[test]
fn files_and_search_use_the_same_pinned_binary() {
    assert_eq!(Tool::Search.binary().name, Tool::Explorer.binary().name);
    assert_ne!(Tool::Manager.binary().name, Tool::Explorer.binary().name);
    for tool in [Tool::Search, Tool::Manager] {
        let binary = tool.binary();
        assert_eq!(binary.sha256.len(), 64);
        assert!(binary.sha256.bytes().all(|c| c.is_ascii_hexdigit()));
    }
}

#[test]
fn redirects_only_real_local_folders_and_explicit_system_tools() {
    assert_eq!(target("TaskMgr.Exe", false), Some(Tool::Manager));
    assert_eq!(target("explorer.exe", true), Some(Tool::Explorer));
    let temp = std::env::temp_dir();
    assert_eq!(target(&temp.to_string_lossy(), false), Some(Tool::Explorer));
    for id in [
        "",
        "shell:AppsFolder",
        "https://example.com",
        "--new-window",
        "taskmgr.exe --flag",
        r"C:\other\taskmgr.exe",
        r"\\server\share",
        r"\\?\C:\",
        r".\assets",
        r"C:\Windows\..\Windows",
        r"C:\Windows\system.ini",
        r"\\.\pipe\test",
        r"C:\Windows\notepad.exe:stream",
        "C:\\nul\0",
    ] {
        assert_eq!(target(id, false), None, "{id}");
    }
}

#[test]
fn pin_requires_exact_bytes_and_holds_a_read_lock_until_launch() -> std::io::Result<()> {
    let dir = std::env::temp_dir().join(format!("dock4win-wr-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let spec = Binary {
        name: "fixture.bin",
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };
    let path = dir.join(spec.name);
    assert!(verified_file(&path, spec).is_none());
    std::fs::write(&path, b"abcd")?;
    assert!(verified_file(&path, spec).is_none());
    std::fs::write(&path, b"xyz")?;
    assert!(verified_file(&path, spec).is_none());
    std::fs::write(&path, b"abc")?;
    let locked = verified_file(&path, spec);
    assert!(locked.is_some());
    assert!(std::fs::write(&path, b"xyz").is_err());
    drop(locked);
    std::fs::remove_file(&path)?;
    assert!(verified_file(&dir, spec).is_none());
    std::fs::remove_dir(&dir)
}
