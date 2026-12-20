import type { Config } from "./config";

// Only appearance settings. Never restore permissions, file paths, keyboard
// shortcuts or which apps are pinned when a user tries a different style.
const visualKeys = [
  "appearance", "menuBarAppearance", "menuBarWindowTint", "iconSize", "magnifiedSize",
  "magnification", "iconTiles", "iconTileStyle", "iconTileScale", "iconTint",
  "dockDensity", "dockEdgeGap", "dockWindowGap", "dockShimmer", "showIndicators",
  "menuBarIconSize", "menuBarIconSpacing", "menuBarClockSize", "menuBarClockFormat",
  "menuBarIslandStyle", "menuBarIslandPosition", "menuBarIslandMerged", "nookStyle",
  "menuBarPlayerStyle", "menuBarIslandCoverTint", "menuBarIslandDarkPopups",
  "menuBarUsageGauge", "menuBarUsagePercent", "menuBarUsageWeekly", "menuBarUsageGrouping",
  "menuBarUsageManualSpacing", "menuBarUsageSpacing", "menuBarUsageInnerSpacing",
] as const satisfies readonly (keyof Config)[];

type VisualKey = typeof visualKeys[number];
export type LookHistory = Partial<Record<VisualKey, {
  before: Config[VisualKey];
  applied: Config[VisualKey];
}>>;

export function recordLook(history: LookHistory, config: Config, patch: Partial<Config>): LookHistory {
  const changes = visualKeys.flatMap((key) => {
    const applied = patch[key];
    if (applied === undefined || applied === config[key] || config[key] === undefined) return [];
    const earlier = history[key];
    const before = earlier && earlier.applied === config[key] ? earlier.before : config[key];
    return [[key, { before, applied }] as const];
  });
  return changes.length ? { ...history, ...Object.fromEntries(changes) } : history;
}

export function restoreLook(history: LookHistory, current: Config): Partial<Config> {
  return Object.fromEntries(visualKeys.flatMap((key) => {
    const entry = history[key];
    return entry && entry.applied === current[key] && entry.before !== entry.applied
      ? [[key, entry.before]] : [];
  }));
}
