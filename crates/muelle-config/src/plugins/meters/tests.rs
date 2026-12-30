use super::*;

#[test]
fn local_week_uses_iso_week_year_even_across_new_year_and_leap_day() {
    for (date, label) in [
        ([2018, 12, 1, 31], "2019-W01"),
        ([2021, 1, 5, 1], "2020-W53"),
        ([2021, 1, 0, 3], "2020-W53"),
        ([2021, 1, 1, 4], "2021-W01"),
        ([2023, 1, 0, 1], "2022-W52"),
        ([2024, 2, 4, 29], "2024-W09"),
        ([2024, 12, 2, 31], "2025-W01"),
        ([2026, 12, 4, 31], "2026-W53"),
        ([2100, 3, 1, 1], "2100-W09"),
    ] {
        assert_eq!(iso_week(date).as_deref(), Some(label), "{date:?}");
    }
    for date in [
        [0, 1, 1, 1],
        [2026, 0, 1, 1],
        [2026, 13, 1, 1],
        [2023, 2, 3, 29],
        [2026, 7, 7, 1],
    ] {
        assert_eq!(iso_week(date), None);
    }
}

#[test]
fn indicators_keep_their_units_and_avoid_changing_every_second() {
    assert_eq!(uptime_text(59_999), "Up 00:00");
    assert_eq!(uptime_text(60_000), "Up 00:01");
    assert_eq!(uptime_text(86_399_999), "Up 23:59");
    assert_eq!(uptime_text(86_400_000), "Up 1d 00:00");
    assert_eq!(uptime_text(3 * 86_400_000 + 272 * 60_000), "Up 3d 04:32");
    assert_eq!(disk_text('C', 0), "C: 0 MiB");
    assert_eq!(disk_text('D', 512 << 20), "D: 512 MiB");
    assert_eq!(disk_text('C', 1 << 30), "C: 1.0 GiB");
    assert_eq!(disk_text('C', 3 << 39), "C: 1.5 TiB");
}
