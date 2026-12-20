# Dock4Win — a macOS-style dock and menu bar for Windows 11

**Powered by MacUniverse IT** · [Русский](README.ru.md) · [Download for Windows x64](https://github.com/zhurik77/Dock4Win/releases/latest) · [Report a bug](https://github.com/zhurik77/Dock4Win/issues)

Dock4Win is an open-source Windows desktop app. Pin apps to a magnifying dock, preview windows across virtual desktops in Mission Control, or press **Win** to open Launchpad. An interactive notch puts media controls, CPU and RAM usage, network speeds and Codex limits in one place.

<p align="center">
  <img src="assets/brand/dock4win-player.png" width="570" alt="Dock4Win media controls and system audio spectrum in the notch"><br>
  <em>An example track and simulated spectrum shown in the media panel.</em>
</p>

## Install Dock4Win 0.2.0

You need Windows 11 x64 and the Microsoft Edge WebView2 Runtime for Settings and desktop panels. The installer targets the current Windows user.

1. Open the [0.2.0 release](https://github.com/zhurik77/Dock4Win/releases/tag/v0.2.0). Download [Dock4Win_0.2.0_x64-setup.exe](https://github.com/zhurik77/Dock4Win/releases/download/v0.2.0/Dock4Win_0.2.0_x64-setup.exe) and [SHA256SUMS.txt](https://github.com/zhurik77/Dock4Win/releases/download/v0.2.0/SHA256SUMS.txt).
2. This installer is **unsigned**. Windows may show a SmartScreen warning. In PowerShell, run the command below from your download folder. Compare the entire hash with the entry in `SHA256SUMS.txt`. If they differ, stop.
3. Run the installer. On a first interactive install, the privacy page lets you disable update checks, AI usage and weather before launch. See [Privacy](#privacy) for the data each feature uses.
4. Right-click a gap between dock icons and choose **Dock4Win Settings**. Press **Ctrl+F**, type a setting name such as `CPU` or `hover`, then press **Enter** to go to it.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\Dock4Win_0.2.0_x64-setup.exe
```

Dock4Win hides the Windows taskbar while running. A fresh install enables startup at login. Change that in **System**. To bring back the taskbar, right-click a gap in the dock and choose **Quit Dock4Win**. To uninstall, use **Windows Settings → Apps → Installed apps → Dock4Win**.

## Set up your desktop

Start with **Appearance → Dock4Win** to enable the extra desktop controls. Alternatively, pick **macOS · Clean** or **macOS · Work** in **Appearance**. Work enables system stats and window previews. Both presets turn off music, AI usage, weather and the mascot. Set those up after choosing a profile. **Undo profile** is available until Settings closes.

| Goal | Where to start |
| --- | --- |
| Keep two monitors organized | In **Dock**, choose displays, set each dock’s edge and filter running apps by display. Pinned apps stay available across displays. |
| Get a quieter dock | Adjust magnification and hiding, or turn off shimmer and the mascot. Add clock, calendar, battery and weather widgets individually. |
| Preview a window | In **Windows**, choose when previews appear. Change how clicks select, cycle or minimize windows. The optional Genie effect changes Windows animations while active. |
| Replace Start with a grid | In **Search → Search style**, choose **Launchpad** or **Both**. Tap **Win**. The centered grid adapts to portrait and landscape screens. Enable **Blur wallpaper** for a softened background independent of the Spotlight glass setting. The launcher caches a static preview of the Windows wallpaper for up to a minute between openings. Turn blur off to see live wallpaper motion. **Ctrl+Esc** still opens Windows Start. |
| Find files and apps | Choose **Spotlight** or **Both**. Press **Win+S** and type an app, a Windows setting, a calculation or a filename. Prefix a query with `in:` for content indexed by Windows Search. |
| Save a window layout | Open **Spaces** from the top menu. Save up to 16 arrangements. Restoring a layout moves windows that are still open. Closed apps stay closed. |
| Check notifications | Click the dock calendar for Notification Center. Enable clock, calendar and system widgets, and switch between local time and UTC. Message previews depend on Windows permissions. If unavailable, open the Windows notification panel from there. |

### One notch for music, system stats and Codex

1. In **Menu bar**, enable **Media player** and **System monitor**. For a live equalizer, enable **System audio spectrum** and **Notch → Music visualizer**.
2. In **Notch**, turn on **Interactive notch**, choose **CPU, memory, network** and enable **Expand on hover**. Hover over the notch or a top menu name for quick actions. Click the notch to open its full panel.
3. For account limits, turn on **Menu bar → AI usage** and leave **Separate AI usage** off. With an active signed-in client, the percentage shows the share of a quota used. A reset time is shown when supplied by the provider. For local Codex counters only, turn off **AI usage** and follow the [opt-in instructions](scripts/plugins/README.md#local-codex-meter).

Reorder or hide the Today, Media, Files, Timer and Note modules in **Customize notch**. Drop up to 12 local files on the shelf. Removing an entry leaves the file intact. The timer remembers its deadline when the panel closes. No background alarm sounds while the panel is closed.

### Keyboard shortcuts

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

**Update checks, AI usage and weather are enabled by default** unless disabled during setup or in existing preferences. You can change each setting separately.

| Feature | What it accesses |
| --- | --- |
| Updates and wallpaper | When **System → Check automatically** is on, opening Settings checks [GitHub Releases](https://github.com/zhurik77/Dock4Win/releases). **Open release** opens your browser. You choose whether to download and install. Gallery wallpapers are fetched from GitHub. |
| AI usage | For active clients, Dock4Win can read existing sign-in credentials and request quota data from [OpenAI](https://chatgpt.com/), [Anthropic](https://www.anthropic.com/), [Google](https://ai.google.dev/), [OpenCode](https://opencode.ai/) or [Z.ai](https://z.ai/). Local session logs can also supply counters. The separate opt-in Codex meter uses recent local log counters without account requests. |
| Claude notices | Enabling this option adds hooks to Claude Code settings and makes a backup. Turning it off removes the hooks. |
| Weather | City search uses [Open-Meteo](https://open-meteo.com/) with [GeoNames](https://www.geonames.org/). With Windows location access, automatic city lookup can use [BigDataCloud](https://www.bigdatacloud.com/). Forecasts send approximate coordinates to Open-Meteo or [MET Norway](https://www.met.no/en). |
| Search and panels | File indexing and search history stay local. Opening a web search sends the query to your selected engine. Shelf paths, notes and timer settings are stored locally. Notification previews are temporary. |
| Equalizer and plugins | The spectrum analyzes system playback locally without using the microphone or saving audio. Plugin values, window titles, notifications and AI limits may be visible in screen shares. Keep secrets out of labels and notes. |

## Build and contribute

Use Windows x64, PowerShell 7.3+, Rust with the MSVC toolchain, Visual Studio C++ Build Tools, a Windows SDK, WebView2, Python 3.11+, Node.js and pnpm. The release environment uses Node.js 25.9.0 and pnpm 11.8.0. From the repository root, [the build script](scripts/build-installer.ps1) installs locked frontend dependencies and writes the NSIS installer and its SHA-256 manifest to `target/release/bundle/nsis/` by default. The remaining commands run the tests.

```powershell
pwsh -File .\scripts\build-installer.ps1
cargo test --workspace --locked
pnpm --dir apps/settings test
python -m unittest discover -s scripts/tests
```

The Rust desktop app lives in [apps/dock](apps/dock/), the React and Tauri settings app in [apps/settings](apps/settings/) and the shared Rust libraries in [crates](crates/).

For [bug reports](https://github.com/zhurik77/Dock4Win/issues/new), include steps to reproduce, the Windows build, monitor orientation and scaling. **System → Advanced → Copy diagnostics** helps collect details. Review the text and redact any private material before posting.

## License

[MIT](LICENSE) · Copyright © 2026 MacUniverse IT. See [NOTICE](NOTICE) for additional attribution and license terms. The installer includes third-party notices.
