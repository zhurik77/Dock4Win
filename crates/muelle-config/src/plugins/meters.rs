//! Built-in read-only indicators. Calls run on the existing plugin workers,
//! never on the compositor or the Settings event loop.

pub(super) const METERS: [(&str, &str); 3] = [
    ("disk", "Free disk space"),
    ("uptime", "Uptime"),
    ("iso-week", "ISO week"),
];

pub(super) fn find(id: &str) -> Option<(&'static str, &'static str)> {
    METERS.iter().copied().find(|&(key, _)| key == id)
}

#[cfg(windows)]
pub(super) fn sample(id: &str) -> Option<String> {
    match id {
        "disk" => system::disk(),
        "uptime" => Some(uptime_text(system::uptime())),
        "iso-week" => iso_week(system::date()),
        _ => None,
    }
}

#[cfg(not(windows))]
pub(super) fn sample(_: &str) -> Option<String> {
    None
}

#[cfg(any(windows, test))]
fn uptime_text(milliseconds: u64) -> String {
    let minutes = milliseconds / 60_000;
    let hours = minutes / 60;
    let clock = format!("{:02}:{:02}", hours % 24, minutes % 60);
    match hours / 24 {
        0 => format!("Up {clock}"),
        days => format!("Up {days}d {clock}"),
    }
}

#[cfg(any(windows, test))]
fn disk_text(letter: char, available: u64) -> String {
    if available < 1 << 30 {
        return format!("{letter}: {} MiB", available >> 20);
    }
    let (shift, unit) = if available >= 1 << 40 {
        (40, "TiB")
    } else {
        (30, "GiB")
    };
    format!(
        "{letter}: {:.1} {unit}",
        available as f64 / (1_u64 << shift) as f64
    )
}

/// SYSTEMTIME gives Sunday = 0. ISO weeks belong to the calendar year of
/// their Thursday, including the weeks that straddle New Year's Day.
#[cfg(any(windows, test))]
fn iso_week([year, month, weekday, day]: [u16; 4]) -> Option<String> {
    fn leap(year: u16) -> bool {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    }
    if !(1601..=30827).contains(&year) || weekday > 6 {
        return None;
    }
    let months = [
        31,
        28 + u16::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let index = usize::from(month.checked_sub(1)?);
    if day == 0 || day > *months.get(index)? {
        return None;
    }
    let ordinal = months[..index].iter().sum::<u16>() + day;
    let monday_based = (weekday + 6) % 7;
    let thursday = i32::from(ordinal) + 3 - i32::from(monday_based);
    let year_days = 365 + i32::from(leap(year));
    let (iso_year, date) = if thursday < 1 {
        (year - 1, thursday + 365 + i32::from(leap(year - 1)))
    } else if thursday > year_days {
        (year + 1, thursday - year_days)
    } else {
        (year, thursday)
    };
    Some(format!("{iso_year}-W{:02}", (date - 1) / 7 + 1))
}

#[cfg(windows)]
mod system {
    use std::ptr::null_mut;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemWindowsDirectoryW(buf: *mut u16, len: u32) -> u32;
        fn GetDiskFreeSpaceExW(
            path: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
        fn GetTickCount64() -> u64;
        fn GetLocalTime(time: *mut [u16; 8]);
    }

    pub(super) fn disk() -> Option<String> {
        let mut path = [0_u16; 260];
        // SAFETY: the length is in UTF-16 code units, including space for NUL.
        let count = unsafe { GetSystemWindowsDirectoryW(path.as_mut_ptr(), path.len() as u32) };
        if !(3..path.len()).contains(&(count as usize)) || path[1..3] != [58, 92] {
            return None;
        }
        let drive = char::from_u32(u32::from(path[0]))?;
        let root = [path[0], path[1], path[2], 0];
        if !drive.is_ascii_alphabetic() || super::super::drive_type(root) != 3 {
            return None;
        }
        let mut bytes = 0;
        // SAFETY: fixed, NUL-terminated drive root, one writable ULARGE_INTEGER.
        // Ask for space usable by this account, respecting per-user quotas.
        let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut bytes, null_mut(), null_mut()) };
        (ok != 0).then(|| super::disk_text(drive, bytes))
    }

    pub(super) fn uptime() -> u64 {
        // SAFETY: no parameters or pointer arguments.
        unsafe { GetTickCount64() }
    }

    pub(super) fn date() -> [u16; 4] {
        let mut local = [0_u16; 8];
        // SAFETY: SYSTEMTIME consists of eight consecutive WORD fields.
        unsafe { GetLocalTime(&mut local) };
        [local[0], local[1], local[2], local[3]]
    }
}

#[cfg(test)]
mod tests;
