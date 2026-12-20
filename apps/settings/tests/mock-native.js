// Playwright init script. A new copy of this in-memory state is created at each navigation.
window.calls = [];
const city = { latitudeE2: 1270, longitudeE2: 3250, label: "Demo" };
window.model = {
  ...window.base, autoHide: false, iconTiles: false, dockAllDisplays: false,
  iconTileColors: { demo: "#00ff00" }, bounceOnOpen: true, showIndicators: true,
  showRecents: false, jumpLists: true, mascot: true, mascotCharacter: "fox", showMinimized: false,
  menuBarMusic: true, aiUsage: true, accessoryBattery: false, ultimate: true, nook: false,
  menuBarIsland: true, menuBarIslandStyle: "notch", menuBarUsageSeparate: false, menuBarCircle: true,
  menuBarClockTarget: null, menuBarNotifications: true, menuBarAllDisplays: true, menuBarPlugins: false,
  weather: true, weatherLocationMode: "city", weatherAutoCity: city,
  weatherLocation: { latitudeE2: 1270, longitudeE2: 3250, updatedAt: Math.round(Date.now() / 1000) },
  weatherTemperatureUnit: "celsius", weatherStyle: "sky", weatherCompact: false,
  menuBarAppearance: null, menuBarWindowTint: false, menuBarUsageManualSpacing: false,
};
Object.defineProperty(navigator, "clipboard", {value: {writeText: async () => {}}});
if (location.hostname === "fixture.invalid" && sessionStorage.getItem("test-reopen")) {
  window.model = JSON.parse(sessionStorage.getItem("test-reopen"));
  sessionStorage.removeItem("test-reopen");
}
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
let cb = 0;
window.__TAURI_INTERNALS__ = {
  metadata: {currentWindow: {label: "main"}, currentWebview: {windowLabel: "main", label: "main"}},
  transformCallback: () => ++cb,
  unregisterCallback() {},
  invoke: async (cmd, args = {}) => {
    if (cmd.startsWith("plugin:")) return cmd.endsWith("version") ? "0.2.0" : null;
    const {progress, ...params} = args;
    window.calls.push({cmd, args: structuredClone(params)});
    switch (cmd) {
      case "get_config": return structuredClone(window.model);
      case "set_config":
        if (window.holdSave) {
          window.holdSave = false;
          await new Promise(resolve => { window.releaseSave = resolve; });
        }
        const merged = {...window.model, ...args.patch};
        window.model = {...merged, magnifiedSize: Math.max(merged.iconSize, merged.magnifiedSize)};
        return structuredClone(window.model);
      case "get_autostart": return false;
      case "check_update": return {version: "99.0.0"};
      case "windows_preferences":
        return {animations: false, displays: [
          {id: "A", name: "One", primary: true, width: 1920, height: 1080},
          {id: "B", name: "Two", primary: false, width: 1600, height: 900},
        ]};
      case "search_weather_cities": return [city];
      case "locate_weather": return {latitudeE2: 1270, longitudeE2: 3250, updatedAt: 2000000000, city};
      case "pick_folder": return "D:\\Example";
      case "pick_clock_target": return "clock.exe";
      case "pick_menu_icon": return "icon.png";
      case "wallpaper_slideshow": return {enabled: false, intervalMinutes: 4};
      case "set_wallpaper_slideshow": return params;
      case "search_status": return {running: true, hotkey: window.model.search.hotkey, dictionary: true};
      case "add_clock_plugin": return true;
      case "default_config": return {...window.base, smartHide: true};
      case "import_settings": return {...window.model, ...JSON.parse(args.text)};
      case "diagnostics": return "{}";
      default: return null;
    }
  },
};
