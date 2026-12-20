//! Full-screen application grid. The same geometry drives drawing, keyboard
//! navigation, pointer targeting and drag previews at any monitor scale.

use std::path::{Path, PathBuf};

use crate::search::{Entry, Kind};
use crate::uninstall::Removal;

/// The key under which the large icon of `target` is asked for and kept.
pub fn large(target: &str) -> String {
    format!("{LARGE}{target}")
}

pub const LARGE: &str = "large|";

pub const MAX_CELLS: usize = 7 * 5;

const POPUP_WIDTH: f32 = 300.0;
const POPUP_ROW: f32 = 36.0;
pub const POPUP_PADDING: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Search,
    Pinned(usize),
    App(usize),
    Page(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.left + self.width && y >= self.top && y < self.top + self.height
    }
}

impl Area {
    pub fn icon(&self) -> Area {
        let side = ((self.height - 30.) * 0.88)
            .min(self.width * 0.63)
            .clamp(1., 108.)
            .round();
        Area {
            left: self.left + (self.width - side) * 0.5,
            top: self.top + ((self.height - side - 26.) * 0.5).max(0.),
            width: side,
            height: side,
        }
    }
}

#[derive(Default)]
pub struct Screen {
    pub cells: Vec<(Slot, Area)>,
    pub pages: usize,
}

impl Screen {
    pub fn at(&self, x: f32, y: f32) -> Option<Slot> {
        self.cells
            .iter()
            .find(|(_, area)| area.contains(x, y))
            .map(|&(slot, _)| slot)
    }

    pub fn area(&self, slot: Slot) -> Option<Area> {
        self.cells
            .iter()
            .find(|&&(s, _)| s == slot)
            .map(|&(_, area)| area)
    }

    /// Where the arrow keys go from `from`: the nearest thing that can be
    /// opened in the direction `(dx, dy)`.
    pub fn neighbour(&self, from: Option<Slot>, dx: i32, dy: i32) -> Option<Slot> {
        let openable = |slot: &Slot| matches!(slot, Slot::Pinned(_) | Slot::App(_));
        let Some(area) = from.and_then(|slot| self.area(slot)) else {
            return self.cells.iter().map(|&(s, _)| s).find(openable);
        };
        let middle = |a: Area| (a.left + a.width / 2.0, a.top + a.height / 2.0);
        let (x, y) = middle(area);
        self.cells
            .iter()
            .filter(|(slot, _)| openable(slot))
            .filter_map(|&(slot, other)| {
                let (ox, oy) = middle(other);
                let along = (ox - x) * dx as f32 + (oy - y) * dy as f32;
                let across = ((ox - x) * dy as f32).abs() + ((oy - y) * dx as f32).abs();
                // Left and right stay in their row.
                let allowed = along > 1.0 && (dx == 0 || across < 1.0);
                allowed.then_some((slot, along + across / 4.0))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(slot, _)| slot)
            .or(from)
    }
}

pub struct Frame {
    pub search: Area,
    grid: Area,
    dots_top: f32,
    columns: usize,
    rows: usize,
}

impl Frame {
    pub fn results_top(&self) -> f32 {
        self.search.top - 8.
    }

    fn cell(&self, index: usize) -> Area {
        let pitch_x = self.grid.width / self.columns as f32;
        let pitch_y = self.grid.height / self.rows as f32;
        let width = (pitch_x - 4.).clamp(1., 195.);
        let height = (pitch_y - 2.).clamp(1., 154.);
        Area {
            left: self.grid.left
                + (index % self.columns) as f32 * pitch_x
                + (pitch_x - width) * 0.5,
            top: self.grid.top + (index / self.columns) as f32 * pitch_y + (pitch_y - height) * 0.5,
            width,
            height,
        }
    }
}

/// Keep every page anchored, including the last one. Reserve the menu bar
/// and dock in logical units, then adapt only when cells would overlap.
pub fn frame(width: f32, height: f32) -> Frame {
    let (cols, rows) = if width < height { (5, 7) } else { (7, 5) };
    let search_width = (width - 32.).clamp(1., 236.);
    let search = Area {
        left: (width - search_width) * 0.5,
        top: (height * 0.055).clamp(36., 106.),
        width: search_width,
        height: 30.,
    };
    let gap = (height * 0.026).clamp(8., 56.);
    let dock = (height * 0.103).clamp(54., 116.);
    let dots_top = height - dock - 24.;
    let top = search.top + search.height + gap;
    let wide = (width * 0.84).min(cols as f32 * 314.);
    let grid = Area {
        left: (width - wide) * 0.5,
        top,
        width: wide,
        height: (dots_top - gap - top).max(1.),
    };
    Frame {
        search,
        grid,
        dots_top,
        columns: ((wide / 106.) as usize).clamp(1, cols),
        rows: ((grid.height / 88.) as usize).clamp(1, rows),
    }
}

/// Pins and the alphabetic catalogue share a single sequence. Extra pins
/// flow onto later pages without making any other application unreachable.
pub fn screen(width: f32, height: f32, pinned: usize, apps: usize, page: usize) -> Screen {
    let frame = frame(width, height);
    let capacity = frame.columns * frame.rows;
    let total = pinned + apps;
    let pages = total.div_ceil(capacity).max(1);
    let page = page.min(pages - 1);
    let first = page * capacity;
    let mut cells = Vec::with_capacity(capacity + 10);
    cells.push((Slot::Search, frame.search));
    for i in first..(first + capacity).min(total) {
        let slot = if i < pinned {
            Slot::Pinned(i)
        } else {
            Slot::App(i - pinned)
        };
        cells.push((slot, frame.cell(i - first)));
    }
    if pages > 1 {
        let count = pages.min(9);
        let start = page.saturating_sub(count / 2).min(pages - count);
        let pitch = (width / count as f32).min(20.);
        let left = (width - count as f32 * pitch) * 0.5;
        for i in 0..count {
            let area = Area {
                left: left + i as f32 * pitch,
                top: frame.dots_top,
                width: pitch,
                height: 24.,
            };
            cells.push((Slot::Page(start + i), area));
        }
    }
    Screen { cells, pages }
}

/// A small menu: the power choices, or what can be done with an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub items: Vec<Choice>,
    /// Where it was asked for; the menu opens above or below, inside the
    /// screen.
    pub at: (f32, f32),
    pub hovered: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
    Pin(String),
    Unpin(String),
    Open(String),
    /// Holds the program's own path.
    RunAsAdmin(String),
    /// Holds the path to show in its folder.
    Reveal(String),
    CopyPath(String),
    Uninstall(Removal),
    Hide(String),
    Unhide(String),
    /// Whether hidden apps are listed for the time being.
    ShowHidden(bool),
    AccountSettings,
}

/// Whether `path` is something Windows can run with more rights.
pub fn is_runnable(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            ["exe", "bat", "cmd", "msi", "lnk"]
                .iter()
                .any(|known| e.eq_ignore_ascii_case(known))
        })
}

impl Choice {
    /// Whether unsaved work could be lost, so it takes a second click.
    pub fn confirms(&self) -> bool {
        matches!(
            self,
            Self::SignOut
                | Self::Restart
                | Self::ShutDown
                | Self::Uninstall(Removal::Package { .. } | Removal::Program { .. })
        )
    }
}

impl Popup {
    pub fn area(&self, width: f32, height: f32) -> Area {
        let tall = self.items.len() as f32 * POPUP_ROW + 2.0 * POPUP_PADDING;
        let (x, y) = self.at;
        let top = if y + tall > height - 8.0 { y - tall } else { y };
        Area {
            left: x.min(width - POPUP_WIDTH - 24.0).max(8.0),
            top: top.max(8.0),
            width: POPUP_WIDTH,
            height: tall,
        }
    }

    pub fn row(&self, index: usize, width: f32, height: f32) -> Area {
        let area = self.area(width, height);
        Area {
            left: area.left + POPUP_PADDING,
            top: area.top + POPUP_PADDING + index as f32 * POPUP_ROW,
            width: area.width - 2.0 * POPUP_PADDING,
            height: POPUP_ROW,
        }
    }

    pub fn item_at(&self, x: f32, y: f32, width: f32, height: f32) -> Option<usize> {
        (0..self.items.len()).find(|&i| self.row(i, width, height).contains(x, y))
    }
}

/// Build once per index update, off the window thread. Two aliases can be
/// far apart alphabetically, while two installs can share a display name.
pub fn all_apps<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<Entry> = entries
        .into_iter()
        .filter(|e| e.kind == Kind::App && !e.name.to_lowercase().contains("uninstall"))
        .filter(|e| seen.insert(e.target.to_lowercase()))
        .cloned()
        .collect();
    apps.sort_by_cached_key(|e| e.name.to_lowercase());
    for copies in apps.chunk_by_mut(|a, b| a.name.eq_ignore_ascii_case(&b.name)) {
        if copies.len() > 1 {
            for app in copies {
                if app.target.to_ascii_lowercase().contains(r"\scoop\apps\") {
                    *app = Entry::new(Kind::App, format!("Scoop · {}", app.name), &app.target);
                }
            }
        }
    }
    apps
}

/// The pinned apps, kept as one target per line.
pub struct Pins {
    path: PathBuf,
    /// `None` until the user pins or unpins something.
    chosen: Option<Vec<String>>,
}

impl Pins {
    pub fn load(path: PathBuf) -> Self {
        let chosen = std::fs::read_to_string(&path)
            .ok()
            .map(|text| text.lines().map(str::to_string).collect());
        Self { path, chosen }
    }

    /// The pinned apps among `apps`. Before the user has chosen any, they are
    /// those named by `suggested`, which holds app ids or paths, or the names
    /// Start shows for shortcuts without an id.
    pub fn entries(&self, apps: &[Entry], suggested: &[String]) -> Vec<Entry> {
        let wanted = self.chosen.as_deref().unwrap_or(suggested);
        let mut found: Vec<Entry> = wanted
            .iter()
            .filter_map(|pin| {
                let by = |same: &dyn Fn(&Entry) -> bool| apps.iter().find(|app| same(app));
                by(&|app| {
                    let id = app.target.strip_prefix("shell:AppsFolder\\");
                    app.target.eq_ignore_ascii_case(pin)
                        || id.is_some_and(|id| id.eq_ignore_ascii_case(pin))
                })
                .or_else(|| by(&|app| app.name.to_lowercase() == pin.to_lowercase()))
            })
            .cloned()
            .collect();
        let mut seen = std::collections::HashSet::new();
        found.retain(|app| seen.insert(app.target.to_lowercase()));
        found
    }

    /// Pins or unpins `target`, starting from what is on screen.
    pub fn set(&mut self, shown: &[Entry], target: &str, pinned: bool) {
        let mut chosen = self
            .chosen
            .take()
            .unwrap_or_else(|| shown.iter().map(|e| e.target.clone()).collect());
        chosen.retain(|t| !t.eq_ignore_ascii_case(target));
        if pinned {
            // First, so that a newly pinned app is always in view.
            chosen.insert(0, target.to_string());
        }
        // Losing the pins is harmless, so a failed write is ignored.
        let _ = std::fs::write(&self.path, chosen.join("\n"));
        self.chosen = Some(chosen);
    }
}

/// The apps left out of the launcher, kept as one target per line.
pub struct Hidden {
    path: PathBuf,
    targets: Vec<String>,
}

impl Hidden {
    pub fn load(path: PathBuf) -> Self {
        let targets = std::fs::read_to_string(&path)
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default();
        Self { path, targets }
    }

    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    pub fn contains(&self, target: &str) -> bool {
        self.targets.iter().any(|t| t.eq_ignore_ascii_case(target))
    }

    pub fn set(&mut self, target: &str, hidden: bool) {
        self.targets.retain(|t| !t.eq_ignore_ascii_case(target));
        if hidden {
            self.targets.push(target.to_string());
        }
        // Losing this only brings the app back.
        let _ = std::fs::write(&self.path, self.targets.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_grid_uses_uniform_rows_across_pin_boundary() {
        for (w, h, cols) in [
            (1280., 720., 7),
            (1920., 1080., 7),
            (3072., 1728., 7),
            (1728., 3072., 5),
            (720., 1280., 5),
        ] {
            let grid = screen(w, h, 3, 68, 0);
            assert_eq!(grid.pages, 3);
            assert_eq!(grid.neighbour(None, 1, 0), Some(Slot::Pinned(0)));
            assert_eq!(
                grid.neighbour(Some(Slot::Pinned(2)), 1, 0),
                Some(Slot::App(0))
            );
            assert_eq!(
                grid.neighbour(Some(Slot::Pinned(0)), 0, 1),
                Some(Slot::App(cols - 3))
            );
            let first = grid.area(Slot::Pinned(0)).unwrap();
            let next = screen(w, h, 3, 68, 1);
            assert_eq!(next.area(Slot::App(32)), Some(first));
            assert_eq!(next.area(Slot::Search), grid.area(Slot::Search));
            let stale = screen(w, h, 3, 68, 999);
            assert_eq!(stale.area(Slot::App(67)), Some(first));
            assert_eq!(stale.at(2., h / 2.), None);
        }
    }

    #[test]
    fn empty_catalog_keeps_just_the_search_field() {
        let grid = screen(1200., 900., 0, 0, 42);
        assert_eq!(grid.pages, 1);
        assert_eq!(grid.cells.len(), 1);
        assert_eq!(grid.neighbour(None, 1, 0), None);
        let search = grid.area(Slot::Search).unwrap();
        assert_eq!(search.top - 8., frame(1200., 900.).results_top());
        assert_eq!(search.left * 2. + search.width, 1200.);
    }

    #[test]
    fn all_applications_are_clickable_exactly_once_even_when_pins_overflow() {
        for (w, h) in [
            (320., 360.),
            (683., 384.),
            (800., 600.),
            (1366., 768.),
            (1728., 3072.),
            (3840., 2160.),
        ] {
            let mut shown = Vec::new();
            for page in 0..screen(w, h, 44, 934, 0).pages {
                let grid = screen(w, h, 44, 934, page);
                assert!(grid.area(Slot::Page(page)).is_some());
                for &(slot, a) in &grid.cells {
                    assert!(
                        a.top >= 0.
                            && a.left >= 0.
                            && a.left + a.width <= w
                            && a.top + a.height <= h
                    );
                    assert_eq!(
                        grid.at(a.left + a.width * 0.5, a.top + a.height * 0.5),
                        Some(slot)
                    );
                    match slot {
                        Slot::App(i) => shown.push(i + 44),
                        Slot::Pinned(i) => shown.push(i),
                        _ => continue,
                    }
                    let icon = a.icon();
                    assert!(icon.width > 0. && icon.top + icon.height + 22. <= a.top + a.height);
                    assert_eq!(grid.at(icon.left, icon.top), Some(slot));
                }
            }
            assert_eq!(shown, (0..978).collect::<Vec<_>>());
        }
    }

    #[test]
    fn pins_follow_the_suggestions_until_chosen() {
        let apps = [
            Entry::new(Kind::App, "A", "shell:AppsFolder\\a"),
            Entry::new(Kind::App, "B", "shell:AppsFolder\\b"),
        ];
        let path = std::env::temp_dir().join(format!("muelle-pins-{}", std::process::id()));
        let mut pins = Pins::load(path.clone());
        let shown = pins.entries(&apps, &["B".into(), "missing".into()]);
        assert_eq!(shown.len(), 1);
        pins.set(&shown, &apps[0].target, true);
        let names: Vec<String> = Pins::load(path.clone())
            .entries(&apps, &[])
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["A", "B"]);
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn launcher_collapses_aliases_but_distinguishes_installed_copies() {
        let apps = [
            Entry::new(Kind::App, "ZIP", r"shell:AppsFolder\C:\Tools\zip.exe"),
            Entry::new(
                Kind::App,
                "Archive",
                r"shell:AppsFolder\C:\Tools\archive.exe",
            ),
            Entry::new(Kind::App, "Zip alias", r"shell:AppsFolder\c:\tools\ZIP.exe"),
            Entry::new(
                Kind::App,
                "ZIP",
                r"shell:AppsFolder\C:\Scoop\apps\zip\zip.exe",
            ),
            Entry::new(Kind::App, "Uninstall ZIP", r"shell:AppsFolder\uninstall"),
            Entry::new(Kind::File, "Readme", "readme.txt"),
        ];
        let listed = all_apps(&apps);
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].name, "Archive");
        assert_eq!(listed[1].target, apps[0].target);
        assert_eq!(listed[1].name, "ZIP");
        assert_eq!(listed[2].name, "Scoop · ZIP");
        assert_eq!(listed[2].target, apps[3].target);
    }

    #[test]
    fn launcher_keeps_names_of_unique_apps_and_distinct_shell_actions() {
        let apps = [
            Entry::new(
                Kind::App,
                "ZIP",
                r"shell:AppsFolder\C:\Scoop\apps\zip\zip.exe",
            ),
            Entry::new(Kind::App, "Run", r"shell:AppsFolder\one"),
            Entry::new(Kind::App, "Run", r"shell:AppsFolder\two"),
        ];
        let listed = all_apps(&apps);
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[2].name, "ZIP");
    }
}
