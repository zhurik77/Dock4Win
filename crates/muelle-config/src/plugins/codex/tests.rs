use super::*;
use std::io;

#[test]
fn legacy_consent_is_revocable_and_unknown_files_are_never_overwritten() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("dock4win-local-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let file = dir.join(".catalog/codex-local.on");
    assert!(!enabled(&dir));
    assert!(!file.exists());
    change(&dir, true)?;
    assert!(enabled(&dir));
    fs::write(&file, " enabled\r\n")?;
    assert!(enabled(&dir));
    change(&dir, false)?;
    assert!(!enabled(&dir));
    assert!(!file.exists());
    fs::write(&file, "disabled\r\n")?;
    assert!(!enabled(&dir));
    change(&dir, true)?;
    assert!(enabled(&dir));
    change(&dir, true)?;
    for invalid in [
        "",
        "false",
        "ENABLED",
        "enabled\0",
        "enabled\nextra",
        &"enabled ".repeat(9),
        &format!("enabled{}", " ".repeat(33)),
    ] {
        fs::write(&file, invalid)?;
        assert!(!enabled(&dir));
        assert!(change(&dir, true).is_err());
        assert_eq!(fs::read_to_string(&file)?, invalid);
    }
    fs::remove_file(file)?;
    fs::remove_dir(dir.join(".catalog"))?;
    fs::remove_dir(dir)
}

#[test]
fn missing_or_disallowed_paths_never_grant_access() {
    assert!(!enabled(Path::new("relative")));
    assert!(!enabled(Path::new(r"\\server\share\plugins")));
    assert!(change(Path::new("relative"), true).is_err());
}
