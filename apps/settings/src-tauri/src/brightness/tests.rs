use super::*;

const TARGET: Target = Target {
    owner: 1,
    monitor: 2,
    description: [0; 128],
};
const LEVEL: Level = Level {
    min: 10,
    value: 60,
    max: 210,
};

#[test]
fn commands_are_scoped_to_center_and_valid_percentages() {
    for percent in [None, Some(0), Some(100)] {
        assert!(validate("center", percent).is_ok());
    }
    for label in ["", "main", "center-2", "Center"] {
        assert!(validate(label, None).is_err());
    }
    assert!(validate("center", Some(101)).is_err());
}

#[test]
fn read_only_queries_do_not_write_and_round_to_native_steps() {
    let report = apply(
        None,
        TARGET,
        None,
        LEVEL,
        || true,
        |_| panic!("unexpected write"),
    );
    assert_eq!(report, Ok(Some(25)));
    assert_eq!(LEVEL.native(0), 10);
    assert_eq!(LEVEL.native(100), 210);
    assert_eq!(LEVEL.native(25), 60);
    assert_eq!(
        Level {
            min: 0,
            value: 1,
            max: 3
        }
        .percent(),
        33
    );
    assert_eq!(
        Level {
            min: 0,
            value: 1,
            max: 3
        }
        .native(50),
        2
    );
}

#[test]
fn conflicting_targets_disconnects_and_invalid_ranges_never_write() {
    for prior in [
        None,
        Some(Target {
            monitor: 17,
            ..TARGET
        }),
        Some(Target {
            owner: 90,
            ..TARGET
        }),
        Some(Target {
            description: [1; 128],
            ..TARGET
        }),
    ] {
        assert_eq!(
            apply(
                prior,
                TARGET,
                Some(90),
                LEVEL,
                || true,
                |_| panic!("wrong display")
            ),
            Ok(None)
        );
    }
    for invalid in [
        Level {
            min: 0,
            max: 0,
            value: 0,
        },
        Level {
            min: 20,
            max: 10,
            value: 15,
        },
        Level { value: 9, ..LEVEL },
        Level {
            value: 211,
            ..LEVEL
        },
    ] {
        assert_eq!(
            apply(
                Some(TARGET),
                TARGET,
                Some(20),
                invalid,
                || true,
                |_| panic!("invalid range")
            ),
            Ok(None)
        );
    }
    assert_eq!(
        apply(
            Some(TARGET),
            TARGET,
            Some(73),
            LEVEL,
            || false,
            |_| panic!("disconnected")
        ),
        Ok(None)
    );
}

#[test]
fn commit_reports_the_value_read_back_from_the_display() {
    let actual = apply(
        Some(TARGET),
        TARGET,
        Some(73),
        LEVEL,
        || true,
        |value| {
            assert_eq!(value, 156);
            Ok(Some(Level {
                value: 154,
                ..LEVEL
            }))
        },
    );
    assert_eq!(actual, Ok(Some(72)));
    assert_eq!(
        apply(
            Some(TARGET),
            TARGET,
            Some(25),
            LEVEL,
            || true,
            |_| panic!("no change")
        ),
        Ok(Some(25))
    );
    assert_eq!(
        apply(Some(TARGET), TARGET, Some(54), LEVEL, || true, |_| Ok(None)),
        Ok(None)
    );
}

#[test]
#[ignore = "Reads brightness from the foreground monitor. No write operation."]
fn native_read_only_check() {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: Borrow the foreground HWND for monitor selection only.
    let window = unsafe { GetForegroundWindow() };
    let Some(monitor) = monitor_for(window) else {
        return;
    };
    let Some(display) = Physical::open(monitor) else {
        return;
    };
    if let Some(level) = display.read() {
        assert!(level.valid());
        assert!(level.percent() <= 100);
        eprintln!("DDC/CI brightness supported");
    } else {
        eprintln!("DDC/CI brightness unavailable");
    }
}
