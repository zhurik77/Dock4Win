//! The window as the full-screen launcher.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use muelle_shell::session;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, EnumWindows, GWL_EXSTYLE,
    GetWindowLongW, GetWindowThreadProcessId, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, WS_EX_TOPMOST,
};
use windows::core::BOOL;

use super::{Action, App};
use crate::icons;
use crate::launchpad::{self, Choice, Popup, Slot};
use crate::search::{Entry, Kind};
use crate::state::{Held, Launch};
use crate::{shell, uninstall};

mod page;

/// Apps pinned until the user chooses, where Start's pins cannot be read:
/// the dock's, then these of Windows.
const USUAL: [&str; 10] = [
    "Microsoft.Windows.Explorer",
    "MSEdge",
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
    "Microsoft.WindowsStore_8wekyb3d8bbwe!App",
    "Microsoft.Windows.Photos_8wekyb3d8bbwe!App",
    "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
    "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
    "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App",
    "Microsoft.ScreenSketch_8wekyb3d8bbwe!App",
    "Microsoft.Paint_8wekyb3d8bbwe!App",
];

/// How many apps of the list, after the pinned ones, show on the first page.
const FIRST_PAGE: usize = 48;

/// One notch of a mouse wheel.
const NOTCH: i32 = 120;
const TURN_PAUSE: Duration = Duration::from_millis(260);

/// Whether `launcher` (and optional `mirror` behind it) must be repositioned
/// to stay strictly below the lowest visible topmost Dock window.
/// Positions are top-to-bottom indices from `EnumWindows` (smaller = higher).
fn needs_reordering(
    lowest_dock: Option<usize>,
    launcher: Option<usize>,
    mirror: Option<usize>,
    has_mirror: bool,
) -> bool {
    let Some(dock_pos) = lowest_dock else {
        return false;
    };
    let launcher_below_dock = launcher.is_some_and(|pos| pos > dock_pos);
    let mirror_below_launcher = !has_mirror
        || match (launcher, mirror) {
            (Some(launcher_pos), Some(mirror_pos)) => mirror_pos > launcher_pos,
            _ => false,
        };
    !(launcher_below_dock && mirror_below_launcher)
}

/// Keeps the launcher (and its wallpaper mirror) directly behind the Dock's
/// lowest visible topmost window, without touching or reversing the Dock's own
/// internal Z-order (for example weather/clock cards above the Dock glass,
/// issue #242).
pub(super) fn place_below_dock(dock: u32, launcher: HWND, mirror: Option<HWND>) {
    struct Scan {
        dock: u32,
        launcher: HWND,
        mirror: Option<HWND>,
        index: usize,
        launcher_pos: Option<usize>,
        mirror_pos: Option<usize>,
        lowest_dock: Option<(usize, HWND)>,
    }

    unsafe extern "system" fn inspect(window: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` points to `scan` for the duration of `EnumWindows`.
        let scan = unsafe { &mut *(param.0 as *mut Scan) };
        let pos = scan.index;
        scan.index += 1;
        if window == scan.launcher {
            scan.launcher_pos = Some(pos);
            return true.into();
        }
        if scan.mirror == Some(window) {
            scan.mirror_pos = Some(pos);
            return true.into();
        }
        // SAFETY: Read-only Win32 queries on an enumerated window handle.
        unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            let topmost = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            if process == scan.dock && topmost && IsWindowVisible(window).as_bool() {
                scan.lowest_dock = Some((pos, window));
            }
        }
        true.into()
    }

    let mut scan = Scan {
        dock,
        launcher,
        mirror,
        index: 0,
        launcher_pos: None,
        mirror_pos: None,
        lowest_dock: None,
    };
    // SAFETY: `scan` lives until `EnumWindows` returns synchronously.
    unsafe {
        let _ = EnumWindows(Some(inspect), LPARAM((&raw mut scan) as isize));
    }
    let Some((dock_pos, anchor)) = scan.lowest_dock else {
        return;
    };
    if !needs_reordering(
        Some(dock_pos),
        scan.launcher_pos,
        scan.mirror_pos,
        mirror.is_some(),
    ) {
        return;
    }
    let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    let count = if mirror.is_some() { 2 } else { 1 };
    // SAFETY: `launcher` and `mirror` belong to this UI thread; moving them
    // directly behind `anchor` keeps them in the topmost band while leaving
    // every Dock window untouched in its exact relative Z-order.
    unsafe {
        let deferred = BeginDeferWindowPos(count)
            .and_then(|hdwp| DeferWindowPos(hdwp, launcher, Some(anchor), 0, 0, 0, 0, flags))
            .and_then(|hdwp| match mirror {
                Some(behind) => DeferWindowPos(hdwp, behind, Some(launcher), 0, 0, 0, 0, flags),
                None => Ok(hdwp),
            })
            .and_then(|hdwp| EndDeferWindowPos(hdwp));
        if deferred.is_err() {
            let _ = SetWindowPos(launcher, Some(anchor), 0, 0, 0, 0, flags);
            if let Some(behind) = mirror {
                let _ = SetWindowPos(behind, Some(launcher), 0, 0, 0, 0, flags);
            }
        }
    }
}

impl App {
    /// Fills the launcher for a screen of this size, with what Start showed
    /// last until it is read again.
    pub(super) fn open_launch(&mut self, width: f32, height: f32) {
        self.read_start();
        self.launch = Some(Launch {
            width,
            height,
            pinned: Vec::new(),
            recommended: self.start.recent.clone(),
            apps: Vec::new(),
            page: 0,
            selected: None,
            popup: None,
            confirming: None,
            user: self.start.user.clone(),
            show_hidden: false,
            hold: None,
        });
        self.list_apps();
    }

    /// Asks for Start's pins and recent files again.
    pub(super) fn read_start(&mut self) {
        let _ = self.start_requests.send(self.strings);
    }

    /// What Start shows has been read: the launcher shows it if open.
    pub(super) fn receive_start(&mut self) -> Action {
        let Some(view) = self.start_views.try_iter().last() else {
            return Action::None;
        };
        if self.start.unchanged(&view) {
            return Action::None;
        }
        self.start = view;
        let Some(launch) = &mut self.launch else {
            self.preload_icons();
            return Action::None;
        };
        launch.recommended = self.start.recent.clone();
        launch.user.clone_from(&self.start.user);
        self.list_apps();
        Action::Redraw
    }

    /// Reads the icons of the launcher's first page before it is first opened,
    /// so that page does not pop in one by one. Later pages load on demand.
    pub(super) fn preload_icons(&mut self) {
        if !self.config.launchpad() {
            return;
        }
        self.request_icons(self.first_page_icons());
    }

    fn request_icons(&mut self, keys: Vec<String>) {
        self.trim_icons();
        for key in keys {
            if self.icons_requested.insert(key.clone()) {
                let _ = self
                    .icon_requests
                    .send(icons::Request::new(key, self.tiles));
            }
        }
    }

    /// Lets go of the icons beyond the first page, which the next opening
    /// reads again.
    pub(super) fn forget_launcher_icons(&mut self) {
        self.launch = None;
        self.page_icons.clear();
        let kept = if self.config.launchpad() {
            self.first_page_icons()
        } else {
            Vec::new()
        };
        let kept: HashSet<String> = kept.into_iter().collect();
        let stays = |key: &str| !key.starts_with(launchpad::LARGE) || kept.contains(key);
        self.renderer.retain_icons(stays);
        self.icons_requested.retain(|key| stays(key));
    }

    /// The icons seen on opening: the recommended files, the pinned apps and
    /// the start of the list.
    fn first_page_icons(&self) -> Vec<String> {
        let pinned = self.pinned_entries(&self.catalog);
        let visible = |app: &&Entry| !self.hidden.contains(&app.target);
        pinned
            .iter()
            .filter(visible)
            .take(16)
            .chain(self.catalog.iter().filter(visible).take(FIRST_PAGE))
            .chain(self.start.recent.iter().map(|(entry, _)| entry))
            .map(|entry| launchpad::large(&entry.target))
            .collect()
    }

    /// The apps under "Pinned": Start's own, as Start shows them, unless the
    /// user has chosen others.
    fn pinned_entries(&self, apps: &[Entry]) -> Vec<Entry> {
        let suggested: Vec<String> = self.start.pins.clone().unwrap_or_else(|| {
            self.dock_pins
                .iter()
                .cloned()
                .chain(USUAL.iter().map(|id| (*id).to_string()))
                .collect()
        });
        self.pins.entries(apps, &suggested)
    }

    /// Brings the launcher's lists up to date with the index.
    pub(super) fn list_apps(&mut self) {
        let Some(launch) = &self.launch else {
            return;
        };
        let apps: Vec<_> = self
            .catalog
            .iter()
            .filter(|app| launch.show_hidden || !self.hidden.contains(&app.target))
            .cloned()
            .collect();
        let pinned = self.pinned_entries(&apps);
        let Some(launch) = &mut self.launch else {
            return;
        };
        launch.apps = apps;
        launch.pinned = pinned;
        page::partition_pins(launch);
        self.request_page_icons();
    }

    fn request_page_icons(&mut self) {
        if let Some(launch) = &self.launch {
            let keys = page::visible_icons(launch);
            self.page_icons = keys.iter().cloned().collect();
            self.request_icons(keys);
        }
    }

    /// Whether the grid is showing, rather than a search's results.
    pub(super) fn on_grid(&self) -> bool {
        self.launch.is_some() && self.field.is_empty()
    }

    /// Turns a page once the wheel has moved a notch. Touchpads send many
    /// small steps, so each turn is given time to be seen before the next.
    pub(super) fn page_wheel(&mut self, onward: i32) -> Action {
        if self.turned.is_some_and(|at| at.elapsed() < TURN_PAUSE) {
            return Action::None;
        }
        self.wheel += onward;
        let Some(launch) = &mut self.launch else {
            return Action::None;
        };
        if self.wheel.abs() < NOTCH {
            return Action::None;
        }
        let page = launch.page;
        launch.popup = None;
        launch.turn(if self.wheel > 0 { 1 } else { -1 });
        self.wheel = 0;
        if launch.page == page {
            return Action::None;
        }
        self.turned = Some(Instant::now());
        self.request_page_icons();
        Action::Redraw
    }

    /// Keys that move around the grid. `None` leaves the key to the search
    /// field.
    pub(super) fn grid_key(&mut self, key: VIRTUAL_KEY) -> Option<Action> {
        // Escape closes a menu first, over the grid or over results.
        if key == VK_ESCAPE
            && let Some(launch) = &mut self.launch
            && launch.popup.take().is_some()
        {
            return Some(Action::Redraw);
        }
        if !self.on_grid() {
            return None;
        }
        let launch = self.launch.as_mut()?;
        let (dx, dy) = match key {
            VK_LEFT => (-1, 0),
            VK_RIGHT => (1, 0),
            VK_UP => (0, -1),
            VK_DOWN => (0, 1),
            VK_PRIOR | VK_NEXT => {
                launch.turn(if key == VK_NEXT { 1 } else { -1 });
                self.request_page_icons();
                return Some(Action::Redraw);
            }
            VK_ESCAPE => return Some(Action::Hide),
            VK_RETURN => {
                let slot = launch.selected;
                return Some(slot.map_or(Action::None, |slot| self.open_slot(slot)));
            }
            _ => return None,
        };
        launch.selected = launch.screen().neighbour(launch.selected, dx, dy);
        Some(Action::Redraw)
    }

    fn open_slot(&mut self, slot: Slot) -> Action {
        let Some(target) = self
            .launch
            .as_ref()
            .and_then(|launch| launch.entry(slot))
            .map(|entry| entry.target.clone())
        else {
            return Action::None;
        };
        if self.config.learn {
            self.record("", &target);
        }
        if matches!(slot, Slot::Pinned(_) | Slot::App(_)) && !crate::input::key_down(VK_SHIFT) {
            Action::OpenApp(target)
        } else {
            Action::Open(target)
        }
    }

    pub(super) fn grid_moved(&mut self, x: f32, y: f32) -> Action {
        let Some(launch) = &mut self.launch else {
            return Action::None;
        };
        if let Some(popup) = &mut launch.popup {
            let hovered = popup.item_at(x, y, launch.width, launch.height);
            if popup.hovered == hovered {
                return Action::None;
            }
            popup.hovered = hovered;
            return Action::Redraw;
        }
        let over = launch
            .screen()
            .at(x, y)
            .filter(|&slot| launch.entry(slot).is_some());
        if over == launch.selected {
            return Action::None;
        }
        launch.selected = over;
        Action::Redraw
    }

    pub(super) fn grid_clicked(&mut self, x: f32, y: f32) -> Action {
        if let Some(action) = self.popup_clicked(x, y) {
            return action;
        }
        let Some(launch) = &mut self.launch else {
            return Action::None;
        };
        match launch.screen().at(x, y) {
            Some(Slot::Search) => Action::None,
            Some(Slot::Page(page)) => {
                launch.page = page;
                launch.selected = None;
                self.request_page_icons();
                Action::Redraw
            }
            Some(Slot::User) => Action::Open("ms-settings:yourinfo".into()),
            Some(Slot::Power) => {
                launch.confirming = None;
                launch.hold = None;
                launch.popup = Some(Popup {
                    items: vec![
                        Choice::Lock,
                        Choice::Sleep,
                        Choice::SignOut,
                        Choice::Restart,
                        Choice::ShutDown,
                    ],
                    at: (x, y - 8.0),
                    hovered: None,
                });
                Action::Redraw
            }
            Some(slot) => self.open_slot(slot),
            // As in Launchpad, a click on the background closes it.
            None => Action::Hide,
        }
    }

    /// A click while a menu is open: on one of its items, or away from it.
    /// `None` when there is no menu.
    pub(super) fn popup_clicked(&mut self, x: f32, y: f32) -> Option<Action> {
        let launch = self.launch.as_mut()?;
        let popup = launch.popup.as_ref()?;
        let Some(index) = popup.item_at(x, y, launch.width, launch.height) else {
            launch.popup = None;
            return Some(Action::Redraw);
        };
        let choice = popup.items[index].clone();
        if choice.confirms() && launch.confirming != Some(index) {
            launch.confirming = Some(index);
            return Some(Action::Redraw);
        }
        launch.popup = None;
        Some(self.choose(choice))
    }

    /// The options for whatever is under the pointer: an app or file on the
    /// grid, the user, or one of a search's results.
    pub(super) fn item_menu(&mut self, x: f32, y: f32) -> Action {
        // The results may still be those of one keystroke ago.
        self.ensure_search_current();
        if self.launch.is_none() {
            return Action::None;
        }
        let found = if self.on_grid() {
            self.grid_item(x, y)
        } else {
            self.result_item(x, y)
        };
        let Some(launch) = &mut self.launch else {
            return Action::None;
        };
        launch.confirming = None;
        // The app the menu is for stays lifted while it is open.
        let on_app = launch
            .screen()
            .at(x, y)
            .filter(|slot| matches!(slot, Slot::Pinned(_) | Slot::App(_)));
        launch.hold = on_app
            .filter(|_| found.is_some() && self.field.is_empty())
            .map(|slot| (slot, Held::Open));
        launch.popup = found.map(|items| Popup {
            items,
            at: (x, y),
            hovered: None,
        });
        Action::Redraw
    }

    fn grid_item(&self, x: f32, y: f32) -> Option<Vec<Choice>> {
        let launch = self.launch.as_ref()?;
        let Some(slot) = launch.screen().at(x, y) else {
            // Away from everything: the way to what has been hidden.
            return (launch.show_hidden || !self.hidden.is_empty())
                .then(|| vec![Choice::ShowHidden(!launch.show_hidden)]);
        };
        if slot == Slot::User {
            return Some(vec![Choice::AccountSettings, Choice::Lock, Choice::SignOut]);
        }
        let entry = launch.entry(slot)?;
        // A recommended entry is Windows' shortcut to a file; the options are
        // for the file itself.
        if matches!(slot, Slot::Recommended(_)) {
            let file = shell::file_behind(&entry.target);
            return Some(self.choices(file.as_deref().unwrap_or(&entry.target), "", false));
        }
        Some(self.choices(&entry.target, &entry.name, true))
    }

    fn result_item(&mut self, x: f32, y: f32) -> Option<Vec<Choice>> {
        let (left, top) = self.launch.as_ref()?.panel_origin(self.look.width);
        let (x, y) = (x - left, y - top);
        if x < 0.0 || x >= self.look.width {
            return None;
        }
        let row = self.layout().row_at(y)?;
        let entry = &self.rows.get(row)?.entry;
        let (kind, target) = (entry.kind, entry.target.clone());
        let name = entry.name.clone();
        self.selected = row;
        match kind {
            Kind::App => Some(self.choices(&target, &name, true)),
            Kind::File | Kind::Folder => Some(self.choices(&target, &name, false)),
            _ => None,
        }
    }

    /// What can be done with `target`.
    fn choices(&self, target: &str, name: &str, app: bool) -> Vec<Choice> {
        let mut items = vec![Choice::Open(target.to_string())];
        if !app {
            if launchpad::is_runnable(target) {
                items.push(Choice::RunAsAdmin(target.to_string()));
            }
            items.push(Choice::Reveal(target.to_string()));
            items.push(Choice::CopyPath(target.to_string()));
            return items;
        }
        if let Some(path) = shell::file_behind(target) {
            if launchpad::is_runnable(&path) {
                items.push(Choice::RunAsAdmin(path.clone()));
            }
            items.push(Choice::Reveal(path));
        }
        let pinned = self
            .launch
            .as_ref()
            .is_some_and(|launch| launch.pinned.iter().any(|e| e.target == target));
        items.push(if pinned {
            Choice::Unpin(target.to_string())
        } else {
            Choice::Pin(target.to_string())
        });
        items.push(if self.hidden.contains(target) {
            Choice::Unhide(target.to_string())
        } else {
            Choice::Hide(target.to_string())
        });
        items.extend(uninstall::find(target, name).map(Choice::Uninstall));
        items
    }

    /// Lists the apps again after what is hidden has changed.
    fn relist(&mut self) -> Action {
        if let Some(launch) = &mut self.launch {
            launch.selected = None;
            launch.hold = None;
        }
        self.list_apps();
        if let Some(launch) = &mut self.launch {
            // The last page may have emptied.
            launch.turn(0);
        }
        Action::Redraw
    }

    fn choose(&mut self, choice: Choice) -> Action {
        let power: fn() -> windows::core::Result<()> = match choice {
            Choice::Lock => session::lock,
            Choice::Sleep => session::sleep,
            Choice::SignOut => session::sign_out,
            Choice::Restart => session::restart,
            Choice::ShutDown => session::shut_down,
            Choice::Pin(target) | Choice::Unpin(target) => {
                if let Some(launch) = &mut self.launch {
                    let pinned = launch.pinned.iter().any(|e| e.target == target);
                    self.pins.set(&launch.pinned, &target, !pinned);
                    launch.selected = None;
                }
                self.list_apps();
                return Action::Redraw;
            }
            Choice::Open(target) => {
                if self.config.learn {
                    self.record(&self.field.text(), &target);
                }
                self.field.clear();
                return if target.starts_with("shell:AppsFolder\\")
                    && !crate::input::key_down(VK_SHIFT)
                {
                    Action::OpenApp(target)
                } else {
                    Action::Open(target)
                };
            }
            Choice::RunAsAdmin(path) => {
                self.field.clear();
                return Action::RunAsAdmin(path);
            }
            Choice::Reveal(path) => {
                self.field.clear();
                return Action::Reveal(path);
            }
            Choice::CopyPath(path) => {
                shell::set_clipboard(self.window, &path);
                return Action::Redraw;
            }
            Choice::Uninstall(removal) => {
                self.field.clear();
                return Action::Uninstall(removal);
            }
            Choice::Hide(target) => {
                self.hidden.set(&target, true);
                return self.relist();
            }
            Choice::Unhide(target) => {
                self.hidden.set(&target, false);
                return self.relist();
            }
            Choice::ShowHidden(show) => {
                if let Some(launch) = &mut self.launch {
                    launch.show_hidden = show;
                }
                return self.relist();
            }
            Choice::AccountSettings => return Action::Open("ms-settings:yourinfo".into()),
        };
        Action::Session(power)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassW,
        SW_SHOWNOACTIVATE, ShowWindow, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use windows::core::w;

    #[test]
    fn needs_reordering_skips_work_when_launcher_and_mirror_are_already_below_dock() {
        assert!(!needs_reordering(None, Some(0), Some(1), true));
        assert!(!needs_reordering(Some(2), Some(3), None, false));
        assert!(!needs_reordering(Some(2), Some(3), Some(4), true));
        // Launcher above Dock, or mirror above launcher, requires reordering.
        assert!(needs_reordering(Some(2), Some(1), Some(4), true));
        assert!(needs_reordering(Some(2), Some(3), Some(2), true));
        assert!(needs_reordering(Some(2), Some(3), None, true));
    }

    #[test]
    fn place_below_dock_preserves_dock_card_z_order_across_repeated_calls()
    -> windows::core::Result<()> {
        unsafe extern "system" fn proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        let class = w!("MuelleLaunchZOrderTest");
        // SAFETY: Test-local off-screen 1x1 topmost windows destroyed before returning.
        let (card, dock_visual, launcher, mirror) = unsafe {
            let instance = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let make = || {
                let hwnd = CreateWindowExW(
                    style,
                    class,
                    None,
                    WS_POPUP,
                    -32_000,
                    -32_000,
                    1,
                    1,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )?;
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                Ok::<HWND, windows::core::Error>(hwnd)
            };
            let dock_visual = make()?;
            let card = make()?;
            let launcher = make()?;
            let mirror = make()?;
            // Initial stack: launcher > mirror > card > dock_visual.
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let _ = SetWindowPos(dock_visual, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(card, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(mirror, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(launcher, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            (card, dock_visual, launcher, mirror)
        };

        let pid = unsafe { GetCurrentProcessId() };
        // Repeat 13 times (same parity as 1 initial + 12 timer ticks).
        for _ in 0..13 {
            place_below_dock(pid, launcher, Some(mirror));
        }

        let order = {
            struct Collector {
                targets: [HWND; 4],
                seen: Vec<HWND>,
            }
            unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
                let state = unsafe { &mut *(param.0 as *mut Collector) };
                if state.targets.contains(&hwnd) {
                    state.seen.push(hwnd);
                }
                true.into()
            }
            let mut state = Collector {
                targets: [card, dock_visual, launcher, mirror],
                seen: Vec::with_capacity(4),
            };
            unsafe {
                let _ = EnumWindows(Some(collect), LPARAM((&raw mut state) as isize));
            }
            state.seen
        };

        unsafe {
            let _ = DestroyWindow(mirror);
            let _ = DestroyWindow(launcher);
            let _ = DestroyWindow(card);
            let _ = DestroyWindow(dock_visual);
        }

        assert_eq!(order, vec![card, dock_visual, launcher, mirror]);
        Ok(())
    }
}
