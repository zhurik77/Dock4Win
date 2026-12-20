//! Which launcher entries are on screen, for paging and icon loading.
use crate::launchpad::{self, Slot};
use crate::state::Launch;

/// Remove only pins with actual cells on the first page. Other pins are
/// retained in the list so a smaller screen cannot hide apps completely.
pub(super) fn partition_pins(launch: &mut Launch) {
    let first = launchpad::screen(
        launch.width,
        launch.height,
        launch.pinned.len(),
        launch.recommended.len(),
        launch.apps.len(),
        0,
    );
    let pinned: std::collections::HashSet<_> = first
        .cells
        .iter()
        .filter_map(|(slot, _)| match slot {
            Slot::Pinned(i) => launch.pinned.get(*i).map(|app| app.target.as_str()),
            _ => None,
        })
        .collect();
    launch
        .apps
        .retain(|app| !pinned.contains(app.target.as_str()));
    launch.page = launch.page.min(launch.screen().pages.saturating_sub(1));
}

pub(super) fn visible_icons(launch: &Launch) -> Vec<String> {
    launch
        .screen()
        .cells
        .into_iter()
        .filter_map(|(slot, _)| launch.entry(slot))
        .map(|entry| launchpad::large(&entry.target))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{Entry, Kind};
    use std::collections::HashSet;

    fn grid() -> Launch {
        let apps: Vec<_> = (0..400)
            .map(|i| Entry::new(Kind::App, format!("App {i}"), format!("id{i}")))
            .collect();
        Launch {
            width: 1280.0,
            height: 720.0,
            pinned: apps[..30].to_vec(),
            recommended: vec![(Entry::new(Kind::File, "Doc", r"doc.lnk"), String::new())],
            apps,
            page: 0,
            selected: None,
            popup: None,
            confirming: None,
            user: String::new(),
            show_hidden: false,
            hold: None,
        }
    }

    #[test]
    fn pinned_overflow_remains_reachable_with_no_apps_repeated() {
        let mut launch = grid();
        launch.page = 2;
        partition_pins(&mut launch);
        assert_eq!(launch.page, 2);
        let mut shown = HashSet::new();
        for page in 0..launch.screen().pages {
            launch.page = page;
            for key in visible_icons(&launch) {
                assert!(shown.insert(key), "duplicate launcher item");
            }
        }
        for index in 0..400 {
            assert!(shown.contains(&launchpad::large(&format!("id{index}"))));
        }
    }

    #[test]
    fn launcher_only_requests_current_page_and_clamps_stale_page() {
        let mut launch = grid();
        partition_pins(&mut launch);
        let first = visible_icons(&launch);
        assert!(first.contains(&launchpad::large("id0")));
        assert!(!first.contains(&launchpad::large("id399")));
        assert!(first.len() < 60);
        launch.turn(100);
        let last = visible_icons(&launch);
        assert!(last.contains(&launchpad::large("id399")));
        assert!(first.iter().all(|key| !last.contains(key)));
        launch.apps.clear();
        partition_pins(&mut launch);
        assert_eq!(launch.page, 0);
    }
}
