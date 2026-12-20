//! The full-screen launcher: what it lists and where everything goes. The
//! sections are those of the Start menu (Pinned, Recommended, All apps, the
//! user and the power button) in the shape of macOS's Launchpad.

use std::path::{Path, PathBuf};

use crate::search::{Entry, Kind};
use crate::uninstall::Removal;

/// The key under which the large icon of `target` is asked for and kept.
pub fn large(target: &str) -> String {
    format!("{LARGE}{target}")
}

pub const LARGE: &str = "large|";

pub const ICON: f32 = 52.0;
const CELL_WIDTH: f32 = 140.0;
const CELL_HEIGHT: f32 = 96.0;
const MAX_COLUMNS: usize = 8;
const MAX_ROWS: usize = 6;
pub const INSET: f32 = 16.0;
const SEARCH_WIDTH: f32 = 400.0;
const SEARCH_HEIGHT: f32 = 40.0;
const HEADER: f32 = 26.0;
const RECOMMENDED_HEIGHT: f32 = 52.0;
/// Reserve space for the menu bar and the dock, also on short displays.
const TOP: f32 = 40.0;
const DOCK: f32 = 106.0;
const FOOTER: f32 = 44.0;
const ABOVE_GRID: f32 = INSET + SEARCH_HEIGHT + 12.0;
const BELOW_GRID: f32 = 8.0 + FOOTER + 12.0;
/// The most the user's name takes, its picture included.
const USER_WIDTH: f32 = 320.0;
const POPUP_WIDTH: f32 = 300.0;
const POPUP_ROW: f32 = 36.0;
pub const POPUP_PADDING: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Search,
    Pinned(usize),
    Recommended(usize),
    App(usize),
    Page(usize),
    User,
    Power,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    Pinned,
    Recommended,
    AllApps,
}

/// One page of the launcher.
#[derive(Default)]
pub struct Screen {
    pub cells: Vec<(Slot, Area)>,
    pub headings: Vec<(Heading, Area)>,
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
        let openable =
            |slot: &Slot| matches!(slot, Slot::Pinned(_) | Slot::Recommended(_) | Slot::App(_));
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
    pub panel: Area,
    pub search: Area,
    pub divider: Area,
    columns: usize,
}

impl Frame {
    /// The results painter reserves eight DIPs above its search field.
    pub fn results_top(&self) -> f32 {
        self.search.top - 8.0
    }
}

/// Keep the same frame on every page, including a mostly empty last page.
/// All coordinates are in DIPs, so portrait and high-DPI screens share a limit.
pub fn frame(width: f32, height: f32) -> Frame {
    let columns = (((width - 2.0 * INSET) / CELL_WIDTH) as usize).clamp(1, MAX_COLUMNS);
    let wide = columns as f32 * CELL_WIDTH + 2.0 * INSET;
    // At very high scaling, give up some outer margin before clipping a row.
    let available = height - TOP - DOCK;
    let chrome = ABOVE_GRID + HEADER + BELOW_GRID;
    let tall = available.clamp(chrome + CELL_HEIGHT, chrome + MAX_ROWS as f32 * CELL_HEIGHT);
    let panel = Area {
        left: (width - wide) / 2.0,
        top: (TOP + (available - tall) / 2.0).max(0.0),
        width: wide,
        height: tall,
    };
    let search_width = SEARCH_WIDTH.min(wide - 2.0 * INSET);
    Frame {
        panel,
        columns,
        search: Area {
            left: (width - search_width) / 2.0,
            top: panel.top + INSET,
            width: search_width,
            height: SEARCH_HEIGHT,
        },
        divider: Area {
            left: panel.left + 2.0 * INSET,
            top: panel.top + tall - BELOW_GRID,
            width: wide - 4.0 * INSET,
            height: 1.0,
        },
    }
}

struct Section {
    top: f32,
    columns: usize,
    row_height: f32,
    count: usize,
}

impl Section {
    fn fit(top: f32, bottom: f32, columns: usize, row_height: f32, items: usize) -> Self {
        let rows = ((bottom - top - HEADER) / row_height).max(0.0) as usize;
        Self {
            top,
            columns,
            row_height,
            count: items.min(rows * columns),
        }
    }

    fn end(&self) -> f32 {
        if self.count == 0 {
            return self.top;
        }
        self.top + HEADER + self.count.div_ceil(self.columns) as f32 * self.row_height
    }

    fn add(
        &self,
        screen: &mut Screen,
        frame: &Frame,
        title: Heading,
        slot: impl Fn(usize) -> Slot,
    ) {
        if self.count == 0 {
            return;
        }
        let header = Area {
            top: self.top,
            height: HEADER,
            ..frame.divider
        };
        screen.headings.push((title, header));
        let width = (frame.panel.width - 2.0 * INSET) / self.columns as f32;
        screen.cells.extend((0..self.count).map(|i| {
            let area = Area {
                left: frame.panel.left + INSET + (i % self.columns) as f32 * width,
                top: self.top + HEADER + (i / self.columns) as f32 * self.row_height,
                width,
                height: self.row_height,
            };
            (slot(i), area)
        }));
    }
}

/// Lays out page `page` on a screen `width` by `height`.
pub fn screen(
    width: f32,
    height: f32,
    pinned: usize,
    recommended: usize,
    apps: usize,
    page: usize,
) -> Screen {
    let frame = frame(width, height);
    let columns = frame.columns;
    let top = frame.panel.top + ABOVE_GRID;
    let bottom = frame.divider.top;
    let rows = if height < 860.0 { 1 } else { 2 };
    let recent_columns = ((columns as f32 * CELL_WIDTH / 252.0) as usize).clamp(1, 3);

    let pins = Section::fit(
        top,
        bottom,
        columns,
        CELL_HEIGHT,
        pinned.min(rows * columns),
    );
    let recent = Section::fit(
        pins.end(),
        bottom,
        recent_columns,
        RECOMMENDED_HEIGHT,
        recommended.min(rows * recent_columns),
    );
    // On a small screen the first page may hold only pins and recent files.
    let first = Section::fit(recent.end(), bottom, columns, CELL_HEIGHT, apps);
    let later = Section::fit(top, bottom, columns, CELL_HEIGHT, apps);
    let capacity = later.count.max(columns);
    let pages = 1 + (apps - first.count).div_ceil(capacity);
    let page = page.min(pages - 1);

    let mut screen = Screen {
        pages,
        cells: Vec::with_capacity(MAX_ROWS * columns + 12),
        headings: Vec::with_capacity(3),
    };
    screen.cells.push((Slot::Search, frame.search));
    if page == 0 {
        pins.add(&mut screen, &frame, Heading::Pinned, Slot::Pinned);
        recent.add(&mut screen, &frame, Heading::Recommended, Slot::Recommended);
        first.add(&mut screen, &frame, Heading::AllApps, Slot::App);
    } else {
        let start = first.count + (page - 1) * capacity;
        let section = Section {
            count: (apps - start).min(capacity),
            ..later
        };
        section.add(&mut screen, &frame, Heading::AllApps, |i| {
            Slot::App(start + i)
        });
    }
    let footer = Area {
        top: bottom + 8.0,
        height: FOOTER,
        ..frame.divider
    };
    add_footer(&mut screen, footer, page);
    screen
}

/// Window the page dots around the active page. Even thousands of apps
/// cannot push a dot outside the frame or over an account/power button.
fn add_footer(screen: &mut Screen, row: Area, page: usize) {
    let dot = 22.0;
    let room = ((row.width - 2.0 * (FOOTER + INSET)) / dot) as usize;
    let dots = if screen.pages > 1 {
        screen.pages.min(room).min(9)
    } else {
        0
    };
    let start = page.saturating_sub(dots / 2).min(screen.pages - dots);
    let from = row.left + (row.width - dots as f32 * dot) / 2.0;
    screen.cells.extend((0..dots).map(|i| {
        let place = Area {
            left: from + i as f32 * dot,
            top: row.top + (FOOTER - dot) / 2.0,
            width: dot,
            height: dot,
        };
        (Slot::Page(start + i), place)
    }));
    let user = Area {
        width: (from - row.left - INSET).clamp(FOOTER, USER_WIDTH),
        height: FOOTER,
        ..row
    };
    let power = Area {
        left: row.left + row.width - FOOTER,
        width: FOOTER,
        height: FOOTER,
        ..row
    };
    screen
        .cells
        .extend([(Slot::User, user), (Slot::Power, power)]);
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

/// The files opened lately, newest first, from Windows' own Recent folder.
/// Resolves shortcuts, so it runs on a thread with COM initialized.
pub fn recent_files(limit: usize) -> Vec<Entry> {
    let Some(folder) = std::env::var_os("APPDATA") else {
        return Vec::new();
    };
    let folder = Path::new(&folder).join(r"Microsoft\Windows\Recent");
    let Ok(listing) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut links: Vec<_> = listing
        .filter_map(|item| {
            let item = item.ok()?;
            let path = item.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".lnk")?;
            // Shortcuts to folders and pages have no file extension.
            Path::new(name).extension()?;
            let changed = item.metadata().ok()?.modified().ok()?;
            Some((
                changed,
                name.to_string(),
                path.to_string_lossy().into_owned(),
            ))
        })
        .collect();
    links.sort_by_key(|link| std::cmp::Reverse(link.0));
    links
        .into_iter()
        // As Start, only files still there: programs also leave shortcuts
        // to pages and to their own links here.
        .filter(|(_, _, path)| crate::shell::file_behind(path).is_some())
        .take(limit)
        .map(|(_, name, path)| Entry::new(Kind::File, name, path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_catalog_and_stale_page_keep_search_at_the_same_position() {
        let empty = screen(1440.0, 2560.0, 0, 0, 0, 11);
        assert_eq!(empty.pages, 1);
        assert_eq!(empty.cells.len(), 3);
        assert_eq!(empty.neighbour(None, 1, 0), None);
        assert_eq!(empty.at(0.0, 0.0), None);
        let last = screen(1440.0, 2560.0, 0, 0, 49, 11);
        assert_eq!(last.pages, 2);
        assert_eq!(last.area(Slot::Search), empty.area(Slot::Search));
        assert_eq!(last.neighbour(None, 1, 0), Some(Slot::App(48)));
    }

    #[test]
    fn portrait_pages_remain_compact_and_centered() {
        let (width, height) = (2160.0 / 1.25, 3840.0 / 1.25);
        for page in [0, 1, 4] {
            let laid = screen(width, height, 12, 6, 250, page);
            let (Some(search), Some(power), Some(user)) = (
                laid.area(Slot::Search),
                laid.area(Slot::Power),
                laid.area(Slot::User),
            ) else {
                panic!("missing launcher controls");
            };
            let margin = height - power.top - power.height;
            assert!((search.top - margin).abs() <= 80.0);
            assert!(power.top + power.height - search.top < 1000.0);
            let heading = laid.headings[0].1;
            assert_eq!(user.left, heading.left);
            assert_eq!(power.left + power.width, heading.left + heading.width);
            let icons = laid
                .cells
                .iter()
                .filter(|(slot, _)| matches!(slot, Slot::App(_) | Slot::Pinned(_)))
                .count();
            assert!((1..=48).contains(&icons));
        }
    }

    #[test]
    fn results_below_the_search_field_have_the_same_origin_on_every_monitor() {
        for (width, height) in [(1728., 3072.), (3072., 1728.), (1280., 720.)] {
            let layout = frame(width, height);
            assert_eq!(layout.results_top() + 8.0, layout.search.top);
            assert!(layout.results_top() + layout.search.height < height);
        }
    }

    #[test]
    fn every_visible_cell_can_be_clicked_even_with_many_pages() {
        for (width, height) in [
            (320.0, 360.0),
            (683.0, 384.0),
            (640.0, 480.0),
            (800.0, 600.0),
            (1366.0, 768.0),
            (3840.0, 2160.0),
        ] {
            let pages = screen(width, height, 12, 6, 2000, 0).pages;
            for page in [0, pages / 2, pages - 1] {
                let laid = screen(width, height, 12, 6, 2000, page);
                assert!(laid.area(Slot::Page(page)).is_some());
                let frame = frame(width, height);
                assert_eq!(laid.area(Slot::Search), Some(frame.search));
                assert!(
                    laid.cells
                        .iter()
                        .filter(|(s, _)| matches!(s, Slot::Page(_)))
                        .count()
                        <= 9
                );
                for &(slot, a) in &laid.cells {
                    if matches!(slot, Slot::App(_) | Slot::Pinned(_) | Slot::Recommended(_)) {
                        assert!(a.top + a.height <= frame.divider.top);
                    }
                    assert!(a.left >= 0.0 && a.left + a.width <= width);
                    assert!(a.top >= 0.0 && a.top + a.height <= height);
                    assert_eq!(
                        laid.at(a.left + a.width / 2.0, a.top + a.height / 2.0),
                        Some(slot)
                    );
                }
            }
        }
    }

    #[test]
    fn twelve_pins_take_two_rows_and_the_footer_stays_above_the_dock() {
        let overlap = |a: &Area, b: &Area| {
            a.left < b.left + b.width
                && b.left < a.left + a.width
                && a.top < b.top + b.height
                && b.top < a.top + a.height
        };
        for (width, height) in [(1920.0, 1080.0), (1280.0, 720.0), (800.0, 600.0)] {
            let laid = screen(width, height, 12, 6, 137, 0);
            let pins: Vec<&Area> = laid
                .cells
                .iter()
                .filter(|(slot, _)| matches!(slot, Slot::Pinned(_)))
                .map(|(_, area)| area)
                .collect();
            if height >= 860.0 {
                assert_eq!(pins.len(), 12);
                assert!(pins[11].top > pins[0].top, "a second row");
            } else {
                assert!(pins.iter().all(|pin| pin.top == pins[0].top), "one row");
            }
            let place = |wanted: Slot| {
                laid.cells
                    .iter()
                    .find(|(slot, _)| *slot == wanted)
                    .map(|(_, area)| *area)
            };
            let (Some(user), Some(power)) = (place(Slot::User), place(Slot::Power)) else {
                panic!("no footer");
            };
            for footer in [user, power] {
                // The dock takes the bottom of the screen, below the dots.
                assert!(
                    footer.top + footer.height <= height - DOCK,
                    "{width}x{height}"
                );
                for (slot, area) in &laid.cells {
                    if !matches!(slot, Slot::User | Slot::Power) {
                        assert!(!overlap(&footer, area), "{slot:?} at {width}x{height}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_app_gets_a_place_on_exactly_one_page() {
        for (width, height) in [(1920.0, 1080.0), (1280.0, 720.0), (800.0, 600.0)] {
            let pages = screen(width, height, 8, 6, 137, 0).pages;
            let mut seen = Vec::new();
            for page in 0..pages {
                let laid = screen(width, height, 8, 6, 137, page);
                for (slot, area) in laid.cells {
                    assert!(area.left >= 0.0 && area.left + area.width <= width);
                    if let Slot::App(i) = slot {
                        seen.push(i);
                    }
                }
            }
            assert_eq!(seen, (0..137).collect::<Vec<_>>(), "{width}x{height}");
        }
    }

    #[test]
    fn arrows_move_between_neighbours() {
        let laid = screen(1920.0, 1080.0, 8, 6, 40, 0);
        let first = laid.neighbour(None, 1, 0);
        assert_eq!(first, Some(Slot::Pinned(0)));
        assert_eq!(laid.neighbour(first, 1, 0), Some(Slot::Pinned(1)));
        assert_eq!(laid.neighbour(first, -1, 0), first);
        assert_eq!(laid.neighbour(first, 0, 1), Some(Slot::Recommended(0)));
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
