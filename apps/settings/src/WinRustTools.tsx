import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

const tools = [
  { key:"explorer", tool:"explorer", ru:"Проводник", en:"File manager",
    path:"M2 7V5a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2ZM2 9h20" },
  { key:"search", tool:"search", ru:"Поиск", en:"Search",
    path:"M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0Zm-2 5 6 6" },
  { key:"manager", tool:"winrust", ru:"Диспетчер задач", en:"Task Manager",
    path:"M3 13h4l3-9 4 16 3-9 2 2h2" },
] as const;
type Status = Record<typeof tools[number]["key"], boolean>;
type Action = typeof tools[number]["tool"] | "about";

function isStatus(value: unknown): value is Status {
  return value !== null && typeof value === "object" && !Array.isArray(value) &&
    tools.every(({key}) => typeof (value as Record<string, unknown>)[key] === "boolean");
}

function useWinRust() {
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(true);
  const generation = useRef(0);
  async function run(tool?: Action) {
    const request = ++generation.current;
    setBusy(true);
    setError(false);
    try {
      if (tool) await invoke("memory_tool", {tool});
      else {
        const result = await invoke<unknown>("winrust_status");
        if (!isStatus(result)) throw new Error("Invalid WinRust status");
        if (generation.current === request) setStatus(result);
      }
    } catch {
      if (generation.current === request) setError(true);
    } finally {
      if (generation.current === request) setBusy(false);
    }
  }
  useEffect(() => {
    void run();
    return () => { generation.current++; };
  }, []);
  return {status, busy, error, run};
}

export function WinRustTools({ru}: {ru:boolean}) {
  const {status, busy, error, run} = useWinRust();
  const count = tools.filter(({key}) => status?.[key]).length;
  const managerOnly = status?.manager && count === 1;
  const visible = managerOnly ? tools.filter(({key}) => key === "manager") : tools;
  const ready = count === visible.length;
  const summary = !status ? (busy ? "…" : "—")
    : ready ? (ru ? "Установлено" : "Installed")
    : !count ? (ru ? "Не установлено" : "Not installed")
    : (ru ? "Доступно " : "Available ") + count + "/" + tools.length;
  return <section className="cc-winrust" data-glass="" aria-label="WinRust" aria-busy={busy}>
    <div><strong>WinRust</strong>
      <small data-ready={ready}>{summary}</small>
    </div>
    <div className="wr-tools">
      {visible.map(({tool, key, path, ru:rus, en}) => {
        const label = ru ? rus : en;
        const available = !!status?.[key];
        return <button key={key} type="button" aria-label={label + " · WinRust"} data-winrust={tool}
          title={available ? label : summary} disabled={!available || busy} onClick={() => void run(tool)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85"
            strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={path}/></svg>
          <span>{label}</span>
        </button>;
      })}
    </div>
    {error && <span role="alert">{ru ? "WinRust недоступен. Проверьте установку." : "WinRust unavailable. Check your installation."}</span>}
    {(error || (status && !ready)) && <div className="wr-help">
      <button type="button" disabled={busy} onClick={() => void run("about")}>WinRust GitHub ↗</button>
      <button type="button" disabled={busy} onClick={() => void run()}>{ru ? "Проверить" : "Check again"}</button>
    </div>}
  </section>;
}
