// Synthetic settings shared by the React unit and browser tests.
export const base = {
  language: "en", menuBar: true, smartHide: false,
  iconSize: 48, magnifiedSize: 77,
  magnification: true, dockPosition: "bottom", genie: true, genieSpeed: "normal",
  dockDensity: "normal", dockAutoHideSpeed: "fast", showStart: true,
  showTrash: true, pinExplorer: true,
  showDownloads: true,
  showOtherWorkspaces: false,
  menuBarIslandStyle: "notch", menuBarIslandDarkPopups: true, dockShimmer: true, checkUpdates: false, appearance: "auto",
  pinned: [], recent: [], shortcutsFolder: null,
  search: {
    enabled: true, hotkey: "Win+S", monitor: "mouse", keepQuery: true, closeOnBlur: true,
    width: 680, position: 17, maxRows: 10, compact: false, headers: false, style: "spotlight", launchBlur: true, launchDim: 30, theme: "dock", glass: true, opacity: 80, corners: 20,
    showApps: true, showSystemSettings: true, showFolders: true, showFiles: true, showContents: true,
    showDefinitions: true, showCalculator: true, showAddresses: true, showWebSearch: true,
    contentResults: 3, learn: true,
    standardFolders: { desktop: true, documents: true, downloads: true, pictures: true, music: true, videos: true },
    folders: [], excludedFolders: [], hiddenFiles: false, refreshMinutes: 2,
    engine: "google", customSearch: "", keywordsEnabled: true,
    keywords: [{ word: "yt", url: "https://www.youtube.com/results?search_query={query}" }],
  },
};
