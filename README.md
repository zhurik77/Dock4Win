<h1 align="center">Dock4Win</h1>

<p align="center">
  <strong>A macOS-style dock, interactive notch and app launcher for Windows 11</strong><br>
  Open Source · Powered by MacUniverse IT · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <strong><a href="https://github.com/zhurik77/Dock4Win/releases/download/v0.3.4/Dock4Win_0.3.4_x64-setup.exe">Download for Windows 11 x64</a></strong> ·
  <a href="https://github.com/zhurik77/Dock4Win/releases/download/v0.3.4/Dock4Win-0.3.4-promo-en.mp4">Video tour · 20 s · MP4</a> ·
  <a href="https://github.com/zhurik77/Dock4Win/releases/tag/v0.3.4">Release notes</a>
</p>

<p align="center">
  <a href="assets/promo/dock4win-cover-en.png"><img src="assets/promo/dock4win-cover-en.png" width="43%" alt="Dock4Win on Windows 11 with the notch, Spotlight and dock"></a>
  &nbsp;
  <a href="https://github.com/zhurik77/Dock4Win/releases/download/v0.3.4/Dock4Win-0.3.4-promo-en.mp4"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="assets/promo/dock4win-still-en.webp">
    <img src="assets/promo/dock4win-preview-en.webp" width="43%" alt="Download the 20-second tour of the dock, notch, Spotlight and Launchpad">
  </picture></a>
</p>

<p align="center">
  <em>The preview and video use sample data.</em><br>
  <a href="assets/screenshots/desktop.png">Desktop screenshot</a> · <a href="https://github.com/zhurik77/Dock4Win/issues">Report a bug</a>
</p>

Pin apps to the dock, hover over an icon to preview its windows and switch desktops with Mission Control. Use the notch to skip a track, check CPU and memory usage or see how much of your Codex quota is left.

To try the shortcuts in the video, choose **Search → Search style → Both**. Press **Win** for the [Launchpad app grid](#launchpad) or **Win+S** to [search with Spotlight](#spotlight).

[Set up the notch](#one-notch-for-music-system-stats-and-codex) · [Keyboard shortcuts](#keyboard-shortcuts) · [Plugins](#local-plugins) · [All releases](https://github.com/zhurik77/Dock4Win/releases)

## Install Dock4Win 0.3.4

You need Windows 11 x64 and the Microsoft Edge WebView2 Runtime for Settings and desktop panels. The installer targets the current Windows user.

1. Open the [0.3.4 release](https://github.com/zhurik77/Dock4Win/releases/tag/v0.3.4). Download [Dock4Win_0.3.4_x64-setup.exe](https://github.com/zhurik77/Dock4Win/releases/download/v0.3.4/Dock4Win_0.3.4_x64-setup.exe) and [SHA256SUMS.txt](https://github.com/zhurik77/Dock4Win/releases/download/v0.3.4/SHA256SUMS.txt).
2. This installer is **unsigned**. Windows may show a SmartScreen warning. In PowerShell, run the command below from your download folder. Compare the entire hash with the entry in `SHA256SUMS.txt`. If they differ, stop.
3. Run the installer. On a first interactive install, the privacy page lets you disable update checks, AI usage and weather before launch. See [Privacy](#privacy) for the data each feature uses.
4. Right-click a gap between dock icons and choose **Dock4Win Settings**. Press **Ctrl+F**, type a setting name such as `CPU` or `hover`, then press **Enter** to go to it.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\Dock4Win_0.3.4_x64-setup.exe
```

Dock4Win hides the Windows taskbar while running. A fresh install enables startup at login. Change that in **System**. To bring back the taskbar, right-click a gap in the dock and choose **Quit Dock4Win**. To uninstall, use **Windows Settings → Apps → Installed apps → Dock4Win**.

## What's new in Dock4Win 0.3.4

- In **Notifications → Edit widgets → World Clock**, choose up to three time zones from 41 cities and UTC. The clock marks yesterday and tomorrow relative to your local date.
- Open **Plugins** in Control Center to enable free space on the Windows drive, PC uptime or the ISO week number. All three are local and start disabled. [How the three menu bar slots work](scripts/plugins/README.md#built-in-indicators).
- In Spotlight, try `23:45 UTC to UTC+05:30`, `100 Mbps to MB/s` or `2.5 weeks to hours`. Press **Enter** on a conversion to copy the result. Exact conversions skip the file index in the default view.
- The notch updates individual CPU, memory and network labels across displays. The panel loads separately from Settings, and the audio visualizer slows down during silence.

<p align="center">
  <img src="assets/screenshots/world-clock.png" width="378" alt="World Clock in Notification Center shows the local day and time in New York, Moscow and Tokyo">
</p>

## Spotlight

Press **Win+S** and start typing an app name. For example, type `paint` and press **Enter** to open Paint. If it is already running, Spotlight brings its window forward. When a completion appears, press **→** at the end of the query to accept it. Use **↑** and **↓** to select a result.

![Spotlight finds Paint by application name](assets/screenshots/spotlight-app.png)

**Try the calculation in the screenshot.** Press **Win+S**, type `128*1.25` and select **= 160**. Press **Enter** to copy `160`. Paste it into a spreadsheet with **Ctrl+V**.

![Spotlight calculates 128 times 1.25 and offers to copy 160](assets/screenshots/spotlight.png)

Spotlight opens on the monitor under the pointer by default. Change its key in **Search → Shortcut**. If the shortcut is already taken, check the shortcut shown there.

| Type this | What you can do |
| --- | --- |
| `paint` | Select Paint. **Enter** switches to its window if available or launches it. **Shift+Enter** requests a fresh launch if the app allows it. |
| `budget` | Find a document or folder by name. Press **Ctrl+Enter** on it to reveal it in File Explorer. |
| `in:budget 2026` | Search inside files covered by the Windows Search content index. |
| `1.5 km to m` | Convert units. Select the result and press **Enter** to copy `1500 m`. |
| `>` | List built-in actions. Try `>mission` for Mission Control, `>windows` for the window switcher or `>plugins` for plugins. |
| `gh Dock4Win` | Select the GitHub search result to open it in your browser. The other default keywords are `yt`, `wiki` and `maps`. |
| `define orbit` | Look up an English word with the optional WordNet 3.1 dictionary. The setup hint is under **Search → Definitions**. |

**Narrow the results.** Hold **Ctrl** to see numbers on the category buttons. Use **Ctrl+1**, **Ctrl+2** and so on to filter by the visible categories — Applications, Documents, Folders and System Settings. **Ctrl+0** shows everything again. Move with **↑/↓** or **Tab** and **Shift+Tab**. **Esc** removes the filter, clears the query and closes the panel on successive presses. **Ctrl+,** opens Search settings.

**If a file is missing**, open **Search**. Check **Other folders** and **Excluded folders**, then choose **File index → Rebuild**. The name index covers Desktop, Documents, Downloads, Pictures, Music and Videos by default. Hidden files are excluded. For `in:` results, check the Windows Search service and its indexed locations.

**Privacy.** Indexing, calculations and command filtering run locally. Websites receive a query when you open a web result. You can edit **Keyword searches**, disable **Web search** and clear **Search history** in Settings.

## Launchpad

![Launchpad app grid over blurred wallpaper](assets/screenshots/launchpad.png)

[See the portrait layout](assets/screenshots/launchpad-portrait.png)

Choose the behavior you want under **Search → Search style**.

| Mode | Tap **Win** | Press **Win+S** with the default shortcut |
| --- | --- | --- |
| Spotlight (default) | Windows Start | Spotlight |
| Launchpad | App grid | Left available to Windows |
| Both | App grid | Spotlight |

Pinned apps come first. Landscape displays fit up to seven columns and five rows. Portrait displays fit up to five columns and seven rows. The grid adjusts to the available height on smaller screens.

The dock’s Start button also opens the grid in Launchpad and Both modes. Type to search, use **Page Up / Page Down** to change pages, or select an app with the arrow keys and press **Enter**. Right-click an app to pin or hide it. **Ctrl+Esc** opens Windows Start.

The grid stays centered on portrait and landscape screens. **Blur wallpaper** works independently of Spotlight transparency. Launchpad reuses a static Windows wallpaper preview for up to a minute between openings. Turn blur off to see live wallpaper motion.

## Set up your desktop

<p align="center">
  <img src="assets/screenshots/dock.png" width="1040" alt="Dock4Win app dock on the Windows desktop">
</p>

Start with **Appearance → Dock4Win** to enable the extra desktop controls. Alternatively, pick **macOS · Clean** or **macOS · Work** in **Appearance**. Work enables system stats and window previews. Both presets turn off music, AI usage and weather. They preserve your mascot choice and visibility. **Undo profile** is available until Settings closes.

Try a theme, then choose **Restore look** in the same window to undo changes to sizes, colors and the notch. Pins and keyboard shortcuts stay intact. If the menu bar matches the maximized window, turn off window tinting to see the selected theme.

Changes save automatically. Check the status at the top of Settings. If a save fails, choose **Retry** before closing the window.

| Goal | Where to start |
| --- | --- |
| Keep two monitors organized | In **Dock**, choose displays, set each dock’s edge and filter running apps by display. Pinned apps stay available across displays. |
| Get a quieter dock | Adjust magnification and hiding, or turn off shimmer and the mascot. Add clock, calendar, battery and weather widgets individually. |
| Preview a window | In **Windows**, choose when previews appear. Change how clicks select, cycle or minimize windows. The optional Genie effect changes Windows animations while active. |
| Save a window layout | Open **Spaces** from the top menu. Save up to 16 arrangements. Restoring a layout moves windows that are still open. Closed apps stay closed. |
| Check notifications | Click the dock calendar for Notification Center. Enable clock, calendar and system widgets, and switch between local time and UTC. Message previews depend on Windows permissions. If unavailable, open the Windows notification panel from there. |

### Dock shortcuts

Right-click a running app to keep it in the dock, open another window or locate the executable. The selection follows your Windows accent color. With high contrast, a screen reader or a very long list of actions, Dock4Win uses the Windows menu.

| Light | Dark |
| --- | --- |
| ![Light menu for a pinned PowerShell window](assets/screenshots/menu-light.png) | ![Dark menu with Keep in Dock selected](assets/screenshots/menu-dark.png) |

### Mascot

Open **Settings → Mascot**, the second item in the sidebar. Choose one of ten characters, including the penguin, red panda and owl, then enable the switch to show it on the dock. You can keep it visible when the pointer is over the dock and set break reminders. Type a character’s name in Settings search to get back here.

![Mascot settings and the ten available characters](assets/screenshots/mascot.png)

### One notch for music, system stats and Codex

<p align="center">
  <img src="assets/screenshots/notch.png" width="680" alt="The collapsed Dock4Win notch in the top menu bar">
</p>

<p align="center">
  <img src="assets/screenshots/notch-open.png" width="620" alt="Expanded Dock4Win notch with quick actions"><br>
  <em>Hover for shortcuts or click to open the full panel.</em>
</p>

1. In **Menu bar**, enable **Media player** and **System monitor**. For a live equalizer, enable **System audio spectrum** and **Notch → Music visualizer**.
2. In **Notch**, turn on **Interactive notch**, choose **CPU, memory, network** and enable **Expand on hover**. Rest the pointer on the notch to open all tabs. Move into the panel to use it or move away to dismiss it. Click inside to keep it open until focus changes or you press **Esc**.
3. Enable plugins under **Menu bar**. Choose **AI** in the notch or **Notch → Codex · On this PC → Turn on**. Each ring shows the share of a quota used. Check the remaining percentage, reset time and sample age alongside it. The token total covers the latest session with available data. It is not a bill.
4. To query providers, enable **Menu bar → Online AI usage** separately. If both sources are enabled, the online Codex indicator takes precedence on the bar. The **AI** tab still shows the local summary.

**Keyboard navigation.** Type the first letters of a command in an open context menu. Both Cyrillic and Latin input work. Home and End jump to the first and last item. Use arrow keys on the notch or Control Center tab strip. Esc closes the panel.

<p align="center">
  <img src="assets/screenshots/codex-demo.png" width="570" alt="Dock4Win · Codex"><br>
  <em>Two quota windows and a session token total with sample data.</em>
</p>

<details>
<summary>Notch settings, monitor layout and hover controls</summary>

![Notch settings, monitor layout and hover controls](assets/screenshots/settings.png)

</details>

<p align="center">
  <img src="assets/brand/dock4win-player.png" width="570" alt="Dock4Win media controls and system audio spectrum in the notch"><br>
  <em>An example track and simulated spectrum shown in the media panel.</em>
</p>

Reorder or hide the Today, Media, Files, Timer, Note and AI modules in **Customize notch**. Drop up to 12 local files on the shelf. Removing an entry leaves the file intact. The timer remembers its deadline when the panel closes. No background alarm sounds while the panel is closed.

## Control Center and memory

| Control Center | Notification Center |
| --- | --- |
| ![Connectivity, volume and system load](assets/screenshots/control-demo.png) | ![Calendar, clock, widgets and events](assets/screenshots/notifications-demo.png) |

*Menu and panel screenshots use sample data. The panels above show the Russian locale.*

<details>
<summary>Wi-Fi and Bluetooth controls with sample networks and devices</summary>

| Bluetooth | Wi-Fi |
| --- | --- |
| ![Bluetooth device list and pairing](assets/screenshots/bluetooth-demo.png) | ![Wi-Fi profiles and signal strength](assets/screenshots/wifi-demo.png) |

</details>

Since 0.3.1, the Control Center and Notification Center draw their tiles and text together on a transparent window. Scrolling or expanding a notification keeps it aligned with its background. Click a gap between tiles or press **Esc** to dismiss the panel. You can start a touch scroll in a gap.

In 0.3.2 the panels fill the monitor’s available height, with the navigation strip at the bottom. Taller displays show more notifications and labelled controls. On short displays, scroll the content above the strip.

Use the bottom strip for notifications, windows, spaces and plugins. Media transport follows the active Windows media session. The brightness slider appears only when a single monitor reports a usable DDC/CI range. Otherwise **Display** opens Windows display settings.

- **Network** opens nearby Wi-Fi networks. Select a saved network to reconnect through its Windows profile. New networks, credentials and ambiguous names go through Windows. If the list is unavailable, check Windows location permissions or use **Open in Windows**.
- **Bluetooth** lists paired devices. Search for nearby devices and choose **Pair** to start Windows pairing. A compatible paired BLE peripheral can request a temporary GATT connection for up to 60 seconds while the settings process stays open. Use Windows for classic audio connections and duplicate device names.
- Both panels show a radio switch when Windows exposes one. Turning a radio off requires confirmation and can disconnect input devices or the network. The panels never request Wi-Fi passwords or Bluetooth PINs.

Open **Control Center → Memory** in the top bar. The snapshot reports available physical RAM, Dock4Win private commit including its WebView2 children and the five largest process groups. Private commit includes pages outside physical memory. The list is generated on demand and is never saved. Protected processes may be missing.

Open **Control Center → Memory** for Startup apps and Windows Task Manager. On taller displays the CPU and memory charts use up to 30 samples collected while the panel is open.

### WinRust in Dock4Win

Starting with 0.3.3, Control Center has a dedicated [WinRust](https://github.com/HuhDept/WinRust/releases/tag/v0.9.0) section. To opt in on Windows x64, run `python scripts/winrust_tools.py` from the repository root with Python 3.10 or later. It checks SHA-256 for the pinned 0.9.0 package and both executables, then places the tools and license under `%LOCALAPPDATA%\Dock4Win\WinRust\v0.9.0\tools`. It never runs the full installer.

- **File manager** opens WinRust Explorer. The Dock Explorer pin and regular local folders use it too.
- **Search** opens a new WinRust window with the search field active in your home folder. Spotlight and Windows indexing stay unchanged.
- **Task Manager** opens the installed WinRust Task Manager, falling back to the portable copy. When only Task Manager is available, the WinRust section shows just that button. Dock4Win leaves **Ctrl+Shift+Esc** unchanged.

To undo this integration, close the tools, rename `tools` to `tools.off`, then reopen Control Center. Dock4Win leaves the login shell, system folder associations and Windows services unchanged.

Search releases excess cached icons three seconds after closing. After 45 seconds of inactivity it lowers its own memory priority, restoring the previous priority on reopen.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| **Ctrl+Alt+↑** | Open Mission Control with window thumbnails and a virtual desktop strip. |
| **Ctrl+Alt+Space** | Search and switch between windows on the current desktop. |
| <kbd>Alt</kbd> + <kbd>&#96;</kbd> | Cycle through windows of the foreground app. |
| **Win** / **Win+S** | Open Launchpad / Spotlight, depending on Search style. Spotlight is the default on a fresh install. |

The first three shortcuts require **Appearance → Dock4Win → Keyboard shortcuts**. Mission Control also has its own switch. Another app may already own a shortcut.

In Mission Control, type to filter by app or title, navigate with the arrow keys and press **Enter** to activate a window. **Ctrl+L** switches between the current desktop and all desktops. **Ctrl+←/→** moves to a neighboring desktop, **Ctrl+1…9** selects one by number, and **Esc** clears the filter or exits. Windows may restrict previews of protected content. Use **Win+Tab** for Windows Task View if a desktop switch is unavailable.

## Local plugins

Open **Appearance → Plugin catalog**, enable **Show in menu bar** and connect UTC or [FastLLM](scripts/plugins/fastllm/README.md). FastLLM reads a local usage snapshot from a separate publisher. The catalog also accepts your own clocks and text indicators.

Choose **Open plugins folder**, save this as `build.json` in UTF-8 and look for **Build OK** in the menu bar. A running tool can replace the file when its status changes.

```json
{ "version": 1, "label": "Build", "value": "OK" }
```

The bar reads local JSON about every five seconds and shows up to three labels when space permits. Dock4Win never executes plugin files. See the [schema](scripts/plugins/plugin.schema.json), [publisher example](scripts/plugins/free-space.mjs) and [plugin guide](scripts/plugins/README.md).

## Privacy

Update checks and weather are enabled by default. **Local Codex statistics and online AI usage each need their own opt-in.** Upgrading preserves your preferences.

| Feature | What it accesses |
| --- | --- |
| Updates and wallpaper | When **System → Check automatically** is on, opening Settings checks [GitHub Releases](https://github.com/zhurik77/Dock4Win/releases). **Open release** opens your browser. You choose whether to download and install. Gallery wallpapers are fetched from GitHub. |
| AI usage | For active clients, Dock4Win can read existing sign-in credentials and request quota data from [OpenAI](https://chatgpt.com/), [Anthropic](https://www.anthropic.com/), [Google](https://ai.google.dev/), [OpenCode](https://opencode.ai/) or [Z.ai](https://z.ai/). This monitor never falls back to local logs. The [local Codex summary](scripts/plugins/README.md#local-codex-meter) reads recent counters without account requests. Data is marked stale after 30 minutes and excluded after 24 hours. |
| Claude notices | Enabling this option adds hooks to Claude Code settings and makes a backup. Turning it off removes the hooks. |
| Weather | City search uses [Open-Meteo](https://open-meteo.com/) with [GeoNames](https://www.geonames.org/). With Windows location access, automatic city lookup can use [BigDataCloud](https://www.bigdatacloud.com/). Forecasts send approximate coordinates to Open-Meteo or [MET Norway](https://www.met.no/en). |
| Search and panels | File indexing and search history stay local. Opening a web search sends the query to your selected engine. Shelf paths, notes and timer settings are stored locally. Notification previews are temporary. |
| Equalizer and plugins | The spectrum analyzes system playback locally without using the microphone or saving audio. Plugin values, window titles, notifications and AI limits may be visible in screen shares. Keep secrets out of labels and notes. |

## Build and contribute

Use Windows x64, PowerShell 7.3+, Rust with the MSVC toolchain, Visual Studio C++ Build Tools, a Windows SDK, WebView2, Python 3.11+, Node.js and pnpm. The release environment uses Node.js 25.9.0 and pnpm 11.8.0. From the repository root, [the build script](scripts/build-installer.ps1) installs locked frontend dependencies and writes the NSIS installer and its SHA-256 manifest to `target/release/bundle/nsis/` by default. The remaining commands run the tests.

```powershell
pwsh -File .\scripts\build-installer.ps1
cargo test --locked
pnpm --dir apps/settings test
python -m unittest discover -s scripts/tests
```

The Rust desktop app lives in [apps/dock](apps/dock/), the React and Tauri settings app in [apps/settings](apps/settings/) and the shared Rust libraries in [crates](crates/).

For [bug reports](https://github.com/zhurik77/Dock4Win/issues/new), include steps to reproduce, the Windows build, monitor orientation and scaling. **System → Advanced → Copy diagnostics** helps collect details. Review the text and redact any private material before posting.

## License

[MIT](LICENSE) · Copyright © 2026 MacUniverse IT. See [NOTICE](NOTICE) for additional attribution and license terms. The installer includes third-party notices.
