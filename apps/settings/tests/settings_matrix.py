"""Run 'pnpm exec vite build' then 'python tests/settings_matrix.py' with Playwright Chromium installed.

Run individual scenarios with e.g. 'python tests/settings_matrix.py dock island'.
SETTINGS_DIST can point to an isolated build output directory.

Clicks real React controls in the production bundle. The entire native boundary is
a test double and all browser traffic is intercepted. No user preferences, desktop
windows, shortcuts, registry keys, clipboard contents or external services are used.
"""
import json
import os
import re
import subprocess
import sys
import traceback
from collections import defaultdict
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright


ROOT = Path(__file__).resolve().parents[1]
DIST = Path(os.getenv("SETTINGS_DIST", ROOT / "dist")).resolve()
EN = json.loads((ROOT / "src/i18n/en.json").read_text(encoding="utf-8-sig"))
FOLDER = "D:\\Example"
CITY = {"latitudeE2": 1270, "longitudeE2": 3250, "label": "Demo"}
BASE = json.loads(subprocess.check_output([
    "node", "--input-type=module", "-e",
    'import {base} from "./tests/settings-base.mjs"; console.log(JSON.stringify(base))',
], cwd=ROOT))
SECTIONS = ["dock", "mascot", "menubar", "island", "appearance", "windows", "search", "system"]
SCENARIOS = [*SECTIONS, "reopen", "restore"]


def fixture(route):
    url = urlsplit(route.request.url)
    file = (DIST / (url.path.lstrip("/") or "index.html")).resolve()
    if url.hostname != "fixture.invalid" or not file.is_relative_to(DIST) or not file.is_file():
        route.abort()
        return
    route.fulfill(path=file)


def field(obj, key):
    for part in key.split("."):
        obj = obj[part]
    return obj


class Matrix:
    def __init__(self, browser):
        self.keys = defaultdict(set)
        self.writes = defaultdict(int)
        self.page = browser.new_page(reduced_motion="reduce", viewport={"width": 920, "height": 720})
        self.page.set_default_timeout(6000)
        self.page.route("**/*", fixture)
        self.errors = []
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        self.page.add_init_script("window.base = " + json.dumps(BASE) + ";\n" +
                                  (ROOT / "tests/mock-native.js").read_text(encoding="utf-8"))

    def open(self, section):
        self.section = section
        self.page.goto("https://fixture.invalid/")
        self.visit(section if section in SECTIONS else "dock")

    def visit(self, section):
        nav = self.page.locator("nav button")
        expect(nav).to_have_count(len(SECTIONS))
        nav.nth(SECTIONS.index(section)).click()
        for summary in self.page.locator("details.advanced-settings:not([open]) > summary").all():
            summary.click()
        self.body = self.page.locator("main .content-body")

    def saved(self, expected, action, command="set_config"):
        self.page.evaluate("window.calls = []")
        action()
        self.page.wait_for_function("cmd => window.calls.some(x => x.cmd === cmd)", arg=command)
        calls = self.page.evaluate("cmd => window.calls.filter(x => x.cmd === cmd)", command)
        assert len(calls) == 1, (expected, calls)
        args = calls[0]["args"]
        result = args["patch"] if command == "set_config" else args
        for key, value in expected.items():
            assert field(result, key) == value, (key, value, result)
        if command == "set_config":
            assert not ({"pinned", "recent", "version"} & result.keys())
            self.keys[self.section].update(expected.keys())
            self.writes[self.section] += 1
        else:
            self.keys[self.section].add("@" + command)

    def toggle(self, key, label=None):
        button = self.body.get_by_role("switch", name=EN.get(label or key, label or key), exact=True)
        expect(button).to_be_enabled()
        value = button.get_attribute("aria-checked") == "false"
        self.saved({key: value}, button.click)
        expect(button).to_have_attribute("aria-checked", str(value).lower())

    def scale(self, key, label=None):
        item = self.body.get_by_role("slider", name=EN[label or key], exact=True)
        target = int(item.input_value()) + 1
        self.saved({key: target}, lambda: item.press("ArrowRight"))
        expect(item).to_have_value(str(target))

    def select(self, key, value, label=None, expected=None):
        item = self.body.get_by_role("combobox", name=EN[label or key], exact=True)
        self.saved(expected or {key: value}, lambda: item.select_option(value))
        if key != "language":
            expect(item).to_have_value(value)

    def choose(self, key, value, label=None, expected=None):
        group = self.body.get_by_role("group", name=EN[label or key], exact=True)
        if not group.count():
            group = self.body.get_by_role("radiogroup", name=EN[label or key], exact=True)
        radio = group.locator('input[value="' + value + '"]')
        self.saved(expected or {key: value}, radio.locator("..").click)
        expect(radio).to_be_checked()

    def button(self, label):
        return self.body.get_by_role("button", name=EN.get(label, label), exact=True)

    def dock(self):
        for edge in ("left", "right", "bottom"):
            self.choose("dockPosition", edge)
        self.select("dockMonitor", "B", expected={"dockMonitor": "B", "dockAllDisplays": False})
        self.select("dockMonitor", "__all_displays__", expected={"dockAllDisplays": True})
        radio = self.body.locator('.display-position-row').last.locator('input[value=left]')
        self.saved({"dockPositionByDisplay": {"B": "left"}}, radio.locator("..").click)
        self.select("dockApps", "display")
        self.toggle("startOnPointerDisplay")
        self.scale("dockEdgeGap")
        self.scale("iconSize", "size")
        for density in ("compact", "spacious", "normal"):
            self.choose("dockDensity", density)
        for style in ("light", "dark", "tinted"):
            self.choose("iconTiles", style, "iconStyle", {"iconTiles": True, "iconTileStyle": style})
        swatch = self.body.locator("button.tint-swatch").first
        self.saved({"iconTint": swatch.get_attribute("aria-label")}, swatch.click)
        self.saved({"iconTint": ""}, self.button("iconTintAuto").click)
        self.scale("iconTileScale")
        self.saved({"iconTileScale": 100}, self.button("iconTileScaleReset").click)
        self.saved({"iconTileColors": {}}, self.button(EN["iconTileColorsReset"].replace("{count}", "1")).click)
        self.choose("iconTiles", "original", "iconStyle", {"iconTiles": False})
        self.scale("magnifiedSize")
        self.toggle("magnification")
        self.scale("dockWindowGap")
        self.hiding("dock")
        for key in ("bounceOnOpen", "dockShimmer", "showIndicators", "showRecents", "separatePinned",
                    "jumpLists", "dockClock", "dockCalendar", "dockBattery",
                    "showStart", "pinExplorer", "showDownloads", "showTrash"):
            self.toggle(key)
        self.saved({"shortcutsFolder": FOLDER}, self.button("shortcutsFolderChoose").click)
        self.saved({"shortcutsFolder": None}, self.button("shortcutsFolderRemove").click)
        self.select("weatherTemperatureUnit", "fahrenheit")
        self.choose("weatherStyle", "glass")
        self.toggle("weatherCompact")
        self.body.get_by_role("searchbox", name=EN["weatherCity"], exact=True).fill(CITY["label"])
        self.body.locator(".weather-city-search button").click()
        self.saved({"weatherCity": CITY}, self.button(CITY["label"]).click)
        self.select("weatherLocationMode", "auto", "weatherLocation")
        self.saved({"weatherLocation": {**{k: v for k, v in CITY.items() if k != "label"}, "updatedAt": 2000000000},
                    "weatherAutoCity": CITY}, self.button("weatherUpdateLocation").click)
        self.toggle("weather", "weatherShow")

    def hiding(self, section):
        keys = ["autoHide", "smartHide"] if section == "dock" else ["menuBarAutoHide", "menuBarSmartHide"]
        for mode in ("automatic", "intelligent", "visible"):
            self.choose(keys[0], mode, section + "HidingMode",
                        {keys[0]: mode == "automatic", keys[1]: mode == "intelligent"})
            if section == "dock" and mode == "automatic":
                self.choose("dockAutoHideSpeed", "smooth")

    def mascot(self):
        self.toggle("mascotAlwaysVisible")
        self.toggle("mascotBreakReminder", "mascotBreak")
        self.toggle("mascot")
        choices = self.body.locator(".mascot-gallery input")
        names = choices.evaluate_all("inputs => inputs.map(i => i.value)")
        assert len(set(names)) == len(names) >= 10
        for name in [x for x in names if x != "fox"] + ["fox"]:
            self.choose("mascotCharacter", name)
            assert not self.page.evaluate("window.model.mascot")
        self.toggle("mascot")
        print("Characters", names, flush=True)

    def menubar(self):
        self.hiding("menuBar")
        for label, key, value in [
            ("menuBarMusicFolderChoose", "menuBarMusicFolder", FOLDER),
            ("menuBarMusicFolderReset", "menuBarMusicFolder", None),
            ("clockTargetChoose", "menuBarClockTarget", "clock.exe"),
            ("clockTargetReset", "menuBarClockTarget", None),
        ]:
            self.saved({key: value}, self.button(label).first.click)
        for key in ("menuBarIconSize", "menuBarIconSpacing", "menuBarClockSize"):
            self.scale(key)
        for fmt in ("time", "day", "full"):
            self.choose("menuBarClockFormat", fmt)
        for icon in ("ring", "macos", "windows", "custom"):
            self.choose("menuBarIcon", icon, "menuBarIconStyle")
        self.saved({"menuBarIconFile": "icon.png"}, self.button("menuBarIconChoose").last.click)
        self.saved({"menuBarIconFile": None}, self.button("menuBarIconRemove").click)
        for key in ("menuBarCircleMenu", "menuBarCircle", "menuBarDimInactive", "audioSpectrum",
                    "menuBarLocalMusic", "menuBarMusic", "aiUsage", "accessoryBattery",
                    "menuBarSystemMonitor", "menuBarNotifications", "menuBarAllDisplays", "menuBarPlugins"):
            self.toggle(key)
        self.saved({}, self.button("pluginsClock").click, "add_clock_plugin")
        self.saved({}, self.button("pluginsOpen").click, "open_plugins")
        # Usage keeps the island available but music-only controls should disappear.
        self.toggle("aiUsage")
        self.visit("island")
        # Animated subrows retain a full-size child clipped by a zero-height inert parent.
        cover = self.page.get_by_role("switch", name=EN["menuBarIslandCoverTint"], exact=True, include_hidden=True)
        row = self.body.locator(".row-sub").filter(has=cover)
        expect(row).to_have_attribute("data-open", "false")
        expect(row).to_have_attribute("inert", "")
        self.visit("menubar")
        self.toggle("menuBar", "menuBarShow")

    def island(self):
        self.toggle("nook")
        self.toggle("menuBarSystemMonitor")
        for style in ("compact", "minimal", "full"):
            self.choose("nookStyle", style)
        self.saved({"page": "nook"}, self.button("nookSettings").click, "open_center")
        self.toggle("menuBarIslandHoverExpand", "islandHoverExpand")
        for pos in ("left", "right", "center"):
            self.choose("menuBarIslandPosition", pos, "islandPosition")
        self.toggle("menuBarIslandAiNotices")
        self.toggle("menuBarMusicVisualizer", "musicVisualizer")
        self.toggle("menuBarIslandMerged")
        self.toggle("menuBarIslandDarkPopups")
        self.choose("menuBarPlayerStyle", "card")
        self.choose("menuBarIslandStyle", "bubble", "islandStyle")
        self.toggle("menuBarIslandCoverTint")
        self.toggle("menuBarUsageSeparate")
        self.choose("menuBarUsagePosition", "left")
        self.choose("menuBarUsageGrouping", "capsules")
        for gauge in ("ring", "border", "classic"):
            self.choose("menuBarUsageGauge", gauge)
        self.toggle("menuBarUsageWeekly")
        self.toggle("menuBarUsageManualSpacing")
        self.scale("menuBarUsageSpacing")
        self.scale("menuBarUsageInnerSpacing")
        self.toggle("menuBarUsagePercent")
        self.toggle("menuBarIsland", "islandShow")

    def appearance(self):
        modes = ("dark", "light", "frosted", "clear", "liquidGlass", "auto")
        for mode in modes:
            self.choose("appearance", mode, "theme")
        same = self.body.get_by_role("switch", name=EN["menuBarThemeSame"], exact=True)
        self.saved({"menuBarAppearance": "auto"}, same.click)
        for mode in modes:
            self.choose("menuBarAppearance", mode, "menuBarTheme")
        self.saved({"menuBarAppearance": None}, same.click)
        self.toggle("menuBarWindowTint")
        self.saved({}, self.button("Mission Control").click, "open_mission_control")
        self.saved({"page": "control"}, self.button("controlCenter").click, "open_center")
        self.saved({"page": "plugins"}, self.button("pluginCatalog").click, "open_center")
        self.toggle("missionShortcut", "Mission Control · Ctrl + Alt + ↑")
        self.toggle("ultimateShortcuts", "ultimateKeyboard")
        self.toggle("ultimate", "Dock4Win")
        for profile in ("work", "clean"):
            self.choose("profile", profile, "desktopProfiles", {"menuBarSystemMonitor": profile == "work"})
        self.saved({"ultimate": False}, self.button("undoProfile").click)
        self.saved({"id": 1}, self.body.locator('[data-wallpaper-id="1"]').click, "apply_wallpaper")
        automatic = self.body.get_by_role("switch", name=EN["wallpaperAutomatic"], exact=True)
        self.saved({"enabled": True}, automatic.click, "set_wallpaper_slideshow")
        interval = self.body.get_by_role("combobox", name=EN["wallpaperInterval"], exact=True)
        self.saved({"intervalMinutes": 6}, lambda: interval.select_option("6"), "set_wallpaper_slideshow")

    def windows(self):
        self.saved({}, self.button("genieOffAction").click, "open_animation_settings")
        for speed in ("fast", "faster", "normal"):
            self.choose("genieSpeed", speed)
        for mode in ("always", "never", "multiple"):
            self.choose("windowPreviews", mode)
        for key in ("genie", "showMinimized", "clickShowsWindows", "minimizeOnClick", "showOtherWorkspaces"):
            self.toggle(key)


    def search(self):
        self.choose("search.style", "launchpad", "searchStyle")
        self.toggle("search.launchBlur", "searchBlur")
        self.scale("search.launchDim", "searchBackgroundDim")
        self.choose("search.style", "both", "searchStyle")
        hot = self.body.locator('button[aria-label*="Win+S"]')
        hot.click()
        self.saved({"search.hotkey": "Ctrl+Shift+K"}, lambda: hot.press("Control+Shift+k"))
        self.select("search.monitor", "primary", "searchMonitor")
        self.select("search.theme", "dark", "searchTheme")
        for key, suffix in (("opacity", "Opacity"), ("corners", "Corners"), ("width", "Width"),
                            ("position", "Position"), ("maxRows", "Rows"), ("contentResults", "ContentResults")):
            self.scale("search." + key, "search" + suffix)
        for key in ("glass", "keepQuery", "closeOnBlur", "compact", "headers", "showApps",
                    "showSystemSettings", "showDefinitions", "showCalculator", "showAddresses",
                    "learn", "hiddenFiles"):
            self.toggle("search." + key, "search" + key[0].upper() + key[1:])
        for name in BASE["search"]["standardFolders"]:
            self.toggle("search.standardFolders." + name, "search" + name.title())
        self.saved({}, self.button("searchHistoryClear").click, "clear_search_history")
        self.saved({}, self.button("searchRebuildAction").click, "rebuild_search_index")
        self.select("search.refreshMinutes", "5", "searchRefresh", {"search.refreshMinutes": 5})
        self.select("search.engine", "custom", "searchEngine")
        url = "https://example.org?q={query}"
        self.saved({"search.customSearch": url},
                   lambda: self.body.get_by_label(EN["searchCustomAddress"], exact=True).fill(url))
        self.body.get_by_label(EN["searchKeywordWord"], exact=True).fill("go")
        self.body.get_by_label(EN["searchKeywordAddress"], exact=True).fill(url)
        self.saved({"search.keywords": BASE["search"]["keywords"] + [{"word": "go", "url": url}]},
                   self.button("searchKeywordAdd").click)
        self.toggle("search.keywordsEnabled", "searchKeywords")
        for i, key in enumerate(("folders", "excludedFolders")):
            self.saved({"search." + key: [FOLDER]}, self.button("searchAddFolder").nth(i).click)
        for key in ("showContents", "showFiles", "showFolders"):
            self.toggle("search." + key, "search" + key[0].upper() + key[1:])
        self.toggle("search.showWebSearch", "searchShowWeb")
        self.toggle("search.enabled", "searchEnabled")

    def system(self):
        self.saved({}, self.button("forkGitHub").click, "open_fork")
        self.saved({"enabled": True}, self.body.get_by_role("switch", name=EN["autostart"]).click,
                   "set_autostart")
        self.toggle("checkUpdates")
        self.saved({}, self.button("updatesCheck").click, "check_update")
        self.saved({}, self.button("updatesInstall").click, "open_release_notes")
        self.saved({}, self.button("diagnosticsCopy").click, "diagnostics")
        self.button("importSettingsOpen").click()
        text = '{"iconSize":66}'
        self.body.locator("textarea").fill(text)
        self.saved({"text": text}, self.button("importSettingsApply").click, "import_settings")
        self.button("resetButton").click()
        self.saved({"smartHide": True}, self.button("resetConfirm").click)
        self.select("language", "ru")

    def reopen(self):
        # A slow first save must not overwrite edits made while it completes.
        size = self.body.get_by_role("slider", name=EN["size"], exact=True)
        self.page.evaluate("window.holdSave = true")
        size.press("ArrowRight")
        self.page.wait_for_function("() => !!window.releaseSave")
        for _ in range(7):
            size.press("ArrowRight")
        shimmer = self.body.get_by_role("switch", name=EN["dockShimmer"], exact=True)
        shimmer.click()
        expect(size).to_have_value("56")
        self.page.evaluate("window.releaseSave()")
        self.page.wait_for_function("() => window.model.iconSize === 56 && !window.model.dockShimmer")
        self.visit("island")
        self.choose("menuBarIslandPosition", "right", "islandPosition")
        self.page.evaluate("sessionStorage.setItem('test-reopen', JSON.stringify(window.model))")
        self.page.reload()
        self.visit("island")
        expect(self.body.locator('input[value="right"]').first).to_be_checked()
        self.visit("dock")
        expect(size).to_have_value("56")
        expect(shimmer).to_have_attribute("aria-checked", "false")

    def restore(self):
        # A larger base icon implicitly raises the magnification floor.
        # Restoring the previous appearance must restore both original values.
        size = self.body.get_by_role("slider", name=EN["size"], exact=True)
        zoom = self.body.get_by_role("slider", name=EN["magnifiedSize"], exact=True)
        self.saved({"iconSize": 96, "magnifiedSize": 96}, lambda: size.press("End"))
        expect(zoom).to_have_value("96")
        self.visit("appearance")
        self.saved({"iconSize": BASE["iconSize"], "magnifiedSize": BASE["magnifiedSize"]},
                   self.button("restoreLook").click)
        self.visit("dock")
        expect(size).to_have_value(str(BASE["iconSize"]))
        expect(zoom).to_have_value(str(BASE["magnifiedSize"]))


def editable_fields():
    source = (ROOT / "src/config.ts").read_text(encoding="utf-8")
    def fields(name):
        body = source.split(f"export interface {name} {{", 1)[1].split("\n}", 1)[0]
        return set(re.findall(r"^  (\w+)\??:", body, re.MULTILINE))
    # Metadata, Dock-only drag operations and the retired unattended updater
    # have no React setting. Search is expanded into its individual controls.
    excluded = {"version", "pinned", "recent", "search", "dockWidgetOrder", "autoUpdate"}
    return (fields("Config") - excluded) | {
        "search." + key for key in fields("SearchConfig") - {"standardFolders"}
    } | {"search.standardFolders." + name for name in BASE["search"]["standardFolders"]}


def main():
    expect.set_options(timeout=6000)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=True)
        view = Matrix(browser)
        failed = []
        for section in sys.argv[1:] or SCENARIOS:
            try:
                view.open(section)
                getattr(view, section)()
            except Exception:
                traceback.print_exc(limit=4)
                failed.append(section)
            print(section, view.writes[section], "saves", sorted(view.keys[section]), flush=True)
        browser.close()
        if not sys.argv[1:]:
            seen = set.union(*(view.keys[name] for name in SECTIONS))
            required = editable_fields()
            print(f"Checked {len(seen & required)} of {len(required)} fields. Missing", sorted(required - seen))
            if required - seen:
                failed.append("coverage")
        if failed or view.errors:
            raise SystemExit(f"Failures {failed}, React errors {view.errors}")


if __name__ == "__main__":
    main()
