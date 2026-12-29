import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { ageText, nextReset, parseStatus, period, tokenCount, type AiStatus, type Limit } from "./aiStatus";

type Props = { ru: boolean; settings: () => void };
const unixTime = () => Math.floor(Date.now() / 1000);

function Quota({ limit, ru, now }: { limit: Limit; ru: boolean; now: number }) {
  const { usedPercent, resetsAt, windowMinutes } = limit;
  const label = period(windowMinutes, ru);
  const title = resetsAt ? new Date(resetsAt * 1000).toLocaleString(ru ? "ru-RU" : "en-GB") : undefined;
  const level = usedPercent >= 95 ? "critical" : usedPercent >= 80 ? "warning" : "normal";
  return <section className="ai-limit" data-level={level} aria-label={label}>
    <div className="ai-ring" role="meter" aria-valuenow={usedPercent} aria-valuemin={0} aria-valuemax={100}
      aria-label={label + (ru ? " · использовано" : " · used")}>
      <svg viewBox="0 0 70 70" fill="none" strokeWidth="5" aria-hidden="true">
        <circle cx="35" cy="35" r="31" stroke="#ffffff1f"/>
        {usedPercent > 0 && <circle cx="35" cy="35" r="31" pathLength="100"
          strokeDasharray={usedPercent + " 100"} stroke="currentColor" strokeLinecap="round"/>}
      </svg>
      <b>{usedPercent}%</b>
    </div>
    <div><strong>{label}</strong>
      <span>{ru ? "Осталось " : "Remaining "}{100 - usedPercent}%</span>
      <small title={title}>{nextReset(resetsAt, now, ru)}</small>
    </div>
  </section>;
}

function Explanation({ status, ru }: { status: AiStatus; ru: boolean }) {
  if (status.reason === "plugins") return <p>{ru
    ? "Включите плагины в разделе «Панель меню», чтобы читать локальную статистику Codex."
    : "Enable plugins under Menu bar to read local Codex statistics."}</p>;
  if (status.state === "disabled") return <p>{ru
    ? "Показывать токены и лимиты из журналов Codex на этом ПК? Сводка работает локально. Сетевой монитор настраивается отдельно в разделе «Панель меню»."
    : "Show tokens and limits from Codex logs on this PC? This summary works locally. Network usage monitoring is separate under Menu bar."}</p>;
  return <p>{ru
    ? "За последние сутки нет данных. Выполните задачу в Codex, затем обновите сводку."
    : "No data in the last 24 hours. Run a task in Codex, then refresh here."}</p>;
}

export function AiPanel({ ru, settings }: Props) {
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [now, setNow] = useState(unixTime);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const request = useRef(0);

  async function load(enabled?: boolean) {
    const id = ++request.current;
    setBusy(true);
    try {
      const result = enabled === undefined ? await invoke("ai_status")
        : await invoke("set_local_codex", { enabled });
      if (request.current !== id) return;
      setStatus(parseStatus(result));
      setNow(unixTime());
      setFailed(false);
    } catch {
      if (request.current === id) {
        setStatus(null);
        setFailed(true);
      }
    } finally {
      if (request.current === id) setBusy(false);
    }
  }

  useEffect(() => {
    void load();
    return () => { request.current++; };
  }, []);
  useEffect(() => {
    if (busy) return;
    const refresh = () => { if (!document.hidden) void load(); };
    const timer = window.setInterval(refresh, 60_000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [busy]);

  const enabled = status?.consented;
  const measured = status?.state === "ready" || status?.state === "stale";
  const refresh = ru ? "Обновить" : "Refresh";
  return <div className="ai-panel" aria-busy={busy}>
    <div className="ai-head">
      <strong>Codex</strong>
      <span data-stale={status?.state === "stale"} role="status">{measured ?
        (status.state === "stale" ? (ru ? "Устарело · " : "Stale · ") : "") + ageText(status.observedAt, now, ru)
        : (ru ? "На этом ПК" : "On this PC")}</span>
      <button onClick={() => void load()} disabled={busy} title={refresh} aria-label={refresh}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8"
          strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 5v5h5M4.6 9a8 8 0 1 1-.2 5"/>
        </svg>
      </button>
    </div>
    {failed ? <p role="alert">{ru ? "Не удалось прочитать сводку. Обновите её." : "Could not read the summary. Try refreshing."}</p>
      : !status ? <p>{ru ? "Читаю локальную статистику…" : "Reading local statistics…"}</p>
      : !measured ? <Explanation status={status} ru={ru}/>
      : status.limits.length === 0 ? <p>{ru ? "Codex не передал данные о лимитах." : "Codex did not report quota information."}</p>
      : <div className="ai-quotas">{status.limits.map((limit, index) =>
          <Quota limit={limit} key={index} ru={ru} now={now}/>)}</div>}
    <div className="ai-bottom">
      {measured ? <div>
        <span>{ru ? "Токены последней сессии" : "Latest session tokens"}</span>
        <strong>{tokenCount(status.sessionTokens, ru)}</strong>
      </div> : <span>{ru ? "Локальная статистика" : "Local statistics"}</span>}
      {status?.reason === "plugins" && <button onClick={settings}>{ru ? "Настройки" : "Settings"}</button>}
      {status && (enabled || status.reason !== "plugins") && <button onClick={() => void load(!enabled)} disabled={busy}>
          {enabled ? (ru ? "Отключить" : "Turn off") : (ru ? "Включить" : "Turn on")}
        </button>}
    </div>
  </div>;
}
