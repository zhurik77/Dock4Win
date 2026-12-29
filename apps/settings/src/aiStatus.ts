export type Limit = {
  usedPercent: number;
  windowMinutes: number;
  resetsAt: number | null;
};

export type AiStatus = {
  consented: boolean;
  state: "disabled" | "unavailable" | "stale" | "ready";
  observedAt: number | null;
  sessionTokens: number | null;
  reason: "plugins" | "codex" | null;
  limits: Limit[];
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value);

function count(value: unknown, max = Number.MAX_SAFE_INTEGER): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0 || value > max) {
    throw new Error("Invalid meter value");
  }
  return value;
}

const time = (value: unknown) => value === null ? null : count(value, 253402300799);

export function parseStatus(value: unknown): AiStatus {
  if (!isRecord(value)) throw new Error("Invalid status");
  const { state, limits, reason, consented } = value;
  if (typeof consented !== "boolean" || (!consented && state !== "disabled")) {
    throw new Error("Missing local permission");
  }
  if (state === "unavailable" || state === "disabled") {
    return { state, consented, reason: reason === "plugins" || reason === "codex" ? reason : null,
      limits: [], observedAt: null, sessionTokens: null };
  }
  if ((state !== "ready" && state !== "stale") || !Array.isArray(limits) || limits.length > 2) {
    throw new Error("Invalid usage windows");
  }
  return {
    state, consented, reason: null, observedAt: time(value.observedAt),
    sessionTokens: value.sessionTokens === null ? null : count(value.sessionTokens),
    limits: limits.map(limit => {
      if (!isRecord(limit)) throw new Error("Invalid limit");
      return { usedPercent: count(limit.usedPercent, 100),
        windowMinutes: count(limit.windowMinutes, 525600), resetsAt: time(limit.resetsAt) };
    }),
  };
}

export function period(minutes: number, ru: boolean) {
  if (!minutes) return ru ? "Лимит" : "Limit";
  if (minutes % 1440 === 0) {
    const days = minutes / 1440;
    return days + (ru ? " дн." : days === 1 ? " day" : " days");
  }
  if (minutes % 60 === 0) return minutes / 60 + (ru ? " ч" : "h");
  return minutes + (ru ? " мин" : " min");
}

export function nextReset(unix: number | null, now: number, ru: boolean) {
  if (!unix) return ru ? "Сброс неизвестен" : "No reset time";
  const minutes = Math.ceil((unix - now) / 60);
  if (minutes <= 0) return ru ? "Ждём обновления" : "Awaiting update";
  if (minutes >= 1440) {
    const date = new Date(unix * 1000).toLocaleString(ru ? "ru-RU" : "en-GB",
      { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
    return (ru ? "Сброс " : "Resets ") + date;
  }
  const h = Math.floor(minutes / 60), m = minutes % 60;
  const hours = h ? h + (ru ? " ч" : "h") : "";
  const mins = m ? m + (ru ? " мин" : "m") : "";
  return (ru ? "Сброс через " : "Resets in ") + [hours, mins].filter(Boolean).join(" ");
}

export function ageText(unix: number | null, now: number, ru: boolean) {
  if (!unix) return ru ? "Нет отметки времени" : "Time unavailable";
  const minutes = Math.floor((now - unix) / 60);
  if (minutes < 1) return ru ? "Только что" : "Just now";
  if (minutes < 60) return minutes + (ru ? " мин назад" : " min ago");
  return Math.floor(minutes / 60) + (ru ? " ч назад" : "h ago");
}

export function tokenCount(value: number | null, ru: boolean) {
  if (value === null) return "—";
  return new Intl.NumberFormat(ru ? "ru-RU" : "en-US").format(value);
}
