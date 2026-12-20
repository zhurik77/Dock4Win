import type { SectionId } from "./icons";
import type { Texts } from "./i18n";

type Label = { [K in keyof Texts]: Texts[K] extends string ? K : never }[keyof Texts];

const controls = {
  dock: [
    "dockPosition", "dockMonitor", "dockApps", "startOnPointerDisplay", "dockEdgeGap",
    "size", "dockDensity", "iconStyle", "iconTint", "iconTileScale", "iconTileColors",
    "magnification", "magnifiedSize", "dockHidingMode", "dockWindowGap", "dockAutoHideSpeed",
    "bounceOnOpen", "dockShimmer", "showIndicators", "showRecents", "separatePinned", "jumpLists", "dockWidgets",
    "weatherShow", "weatherTitle", "dockClock", "dockCalendar", "dockBattery", "dockItems",
    "showStart", "pinExplorer", "showDownloads", "showTrash", "shortcutsFolder",
  ],
  mascot: [
    "mascotCharacter", "mascotAlwaysVisible", "mascotBreak", "mascotSanta", "mascotCrab",
    "mascotCat", "mascotFox", "mascotCapybara", "mascotMochi", "mascotGirl",
    "mascotPenguin", "mascotRedPanda", "mascotOwl",
  ],
  menubar: [
    "menuBarShow", "menuBarHidingMode", "menuBarMusic", "aiUsage", "accessoryBattery",
    "menuBarSystemMonitor", "menuBarNotifications", "menuBarAllDisplays", "menuBarDimInactive",
    "audioSpectrum", "menuBarLocalMusic", "menuBarMusicFolder", "clockTarget", "menuBarPlugins",
    "menuBarIconSize", "menuBarIconSpacing", "menuBarClockFormat", "menuBarClockSize",
    "menuBarCircle", "menuBarIconStyle", "menuBarIconFile", "menuBarCircleMenu",
  ],
  island: [
    "islandHoverExpand", "nook", "nookStyle", "nookSettings", "islandShow", "islandPosition",
    "menuBarIslandAiNotices", "menuBarUsageSeparate", "menuBarUsagePosition", "musicVisualizer",
    "islandStyle", "menuBarIslandMerged", "menuBarIslandCoverTint", "menuBarIslandDarkPopups",
    "menuBarPlayerStyle", "menuBarUsageGrouping", "menuBarUsageGauge", "menuBarUsagePercent",
    "menuBarUsageWeekly", "menuBarUsageManualSpacing", "menuBarUsageSpacing", "menuBarUsageInnerSpacing",
  ],
  appearance: [
    "desktopProfiles", "ultimateKeyboard", "controlCenter", "pluginCatalog", "theme", "themeDock",
    "menuBarThemeSame", "menuBarTheme", "menuBarWindowTint", "wallpaperGalleryTitle", "wallpaperAutomatic",
  ],
  windows: ["genie", "genieSpeed", "showMinimized", "windowPreviews", "clickShowsWindows", "minimizeOnClick", "showOtherWorkspaces"],
  search: [
    "searchEnabled", "searchStyle", "searchShortcut", "searchMonitor", "searchTheme", "searchGlass",
    "searchOpacity", "searchCorners", "searchKeepQuery", "searchCloseOnBlur", "searchWidth", "searchPosition",
    "searchRows", "searchFolders", "searchExcluded", "searchHiddenFiles", "searchRebuild", "searchEngine",
    "searchKeywords", "searchBlur", "searchBackgroundDim", "searchCompact", "searchHeaders",
    "searchShowApps", "searchShowSystemSettings", "searchShowCalculator", "searchShowDefinitions",
    "searchShowAddresses", "searchShowWeb", "searchShowFolders", "searchShowFiles", "searchShowContents",
    "searchContentResults", "searchLearn", "searchHistory", "searchRefresh", "searchCustomAddress",
    "searchDesktop", "searchDownloads", "searchDocuments", "searchPictures", "searchMusic", "searchVideos",
  ],
  system: ["about", "autostart", "language", "updates", "checkUpdates", "diagnostics", "importSettings", "reset"],
} as const satisfies Record<SectionId, readonly Label[]>;

const aliases: Partial<Record<Label, string>> = {
  mascotCharacter: "mascot pet персонажи питомец",
  mascotPenguin: "penguin пингвин",
  mascotRedPanda: "redpanda red panda красная панда рыжая панда малая панда",
  mascotOwl: "owl сова совенок",
  menuBarSystemMonitor: "cpu ram network цп озу память сеть",
  aiUsage: "codex claude",
  islandHoverExpand: "hover наведение",
  ultimateKeyboard: "mission control",
  searchStyle: "win launchpad spotlight",
  audioSpectrum: "equalizer эквалайзер",
};

const normalize = (text: string) => text.trim().toLowerCase().replaceAll("ё", "е");

export function settingsMatches(t: Texts, title: (id: SectionId) => string, query: string) {
  const term = normalize(query);
  return (Object.keys(controls) as SectionId[]).flatMap((id) => {
    if (!term || normalize(title(id)).includes(term)) return [{ id, label: "" }];
    const key: Label | undefined = controls[id].find((item) =>
      normalize(t[item]).includes(term) || aliases[item]?.includes(term));
    return key ? [{ id, label: t[key] }] : [];
  });
}

/** Search also reaches controls inside a collapsed group. Disabled features stay disabled. */
export function revealSetting(body: HTMLElement, label: string) {
  const candidates = body.querySelectorAll<HTMLElement>(".row-label, [aria-label], button, h2, h3, legend, .mascot-gallery .visual-choice");
  const matched = Array.from(candidates).find((node) =>
    !node.closest("[inert]") && (node.textContent === label || node.getAttribute("aria-label") === label));
  if (!matched) {
    body.scrollTop = 0;
    return;
  }
  const details = matched.closest("details");
  if (details) details.open = true;
  const row = matched.closest<HTMLElement>(".row") ?? matched;
  row.scrollIntoView({ block: "center" });
  row.querySelector<HTMLElement>("button:enabled,input:enabled,select:enabled")?.focus({ preventScroll: true });
}
