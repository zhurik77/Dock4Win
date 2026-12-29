import { invoke } from "@tauri-apps/api/core";
import { useState, useRef, useEffect } from "react";
import { formatMib, level, parseMemory, type Memory } from "./memory";

type Props = { ru: boolean; cpu: number | null; ram: number | null };
type Tool = "manager" | "startup" | "winrust" | "about";

function Breakdown({ data, ru, open }: { data: Memory; ru: boolean; open: (id: Tool) => void }) {
  const size = (n: number) => formatMib(n, ru);
  const winrust = data.winrustInstalled;
  return <>
    <div className="mem-pair"><span>{ru ? "Доступно" : "Available"}</span>
      <b>{size(data.availableMib)} / {size(data.totalMib)}</b></div>
    <div className="mem-sub">{ru ? "Выделенная частная память" : "Private committed memory"}</div>
    <div className="mem-pair"><span>Dock4Win + WebView2</span><b>{size(data.dockPrivateMib)}</b></div>
    <ol>{data.top.map(item => <li className="mem-pair" key={item.name}>
      <bdi dir="ltr" title={item.name}>{item.name}</bdi><span>{size(item.privateMib)}</span>
    </li>)}</ol>
    <div className="mem-tools">
      <button onClick={() => open("startup")}>{ru ? "Автозагрузка" : "Startup apps"}</button>
      <button onClick={() => open(winrust ? "winrust" : "manager")}>{winrust ? "WinRust" : ru ? "Диспетчер задач" : "Task Manager"}</button>
      {!winrust && <button title={ru ? "Открыть проект WinRust на GitHub" : "View WinRust on GitHub"}
        onClick={() => open("about")}>WinRust ↗</button>}
    </div>
  </>;
}

export function MemoryPanel({ ru, cpu, ram }: Props) {
  const [expanded, setExpanded] = useState(false);
  const [data, setData] = useState<Memory | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const request = useRef(0);
  const panel = useRef<HTMLDivElement>(null);

  async function run(tool?: Tool) {
    const id = ++request.current;
    setBusy(true);
    setFailed(false);
    try {
      if (tool) await invoke("memory_tool", { tool });
      else {
        const sample = parseMemory(await invoke("memory_snapshot"));
        if (id === request.current) setData(sample);
      }
    } catch {
      if (id === request.current) {
        if (!tool) setData(null);
        setFailed(true);
      }
    } finally {
      if (id === request.current) setBusy(false);
    }
  }

  useEffect(() => () => { request.current++; }, []);
  useEffect(() => {
    if (expanded) panel.current?.scrollIntoView({ block: "nearest" });
  }, [expanded, data, failed]);
  function toggle() {
    setExpanded(!expanded);
    if (!expanded) void run();
    else {
      request.current++;
      setBusy(false);
      setFailed(false);
      setData(null);
    }
  }

  return <div ref={panel} className="mem-panel">
    <div className="cc-gauges">
      {([[ru ? "ЦП" : "CPU", cpu], [ru ? "Память" : "Memory", ram]] as const).map(([label,n],i) =>
        <div key={label}><div>{i === 0 ? label :
          <button type="button" className="mem-toggle" aria-expanded={expanded} onClick={toggle}>
            {label}<span aria-hidden="true">{expanded ? "⌄" : "›"}</span>
          </button>}<b>{level(n)}</b></div>
          {level(n)==="—" ? <span className="cc-track-empty" aria-hidden="true"/>
            : <meter min={0} max={100} value={n!} aria-label={label}/>}</div>)}
    </div>
    {expanded && <div className="mem-detail" aria-busy={busy}>
      <div className="mem-pair"><strong>{ru ? "Память системы" : "System memory"}</strong>
        <button disabled={busy} onClick={() => void run()}>{busy ? "…" : ru ? "Обновить" : "Refresh"}</button></div>
      {failed && <span role="alert">{ru ? "Не удалось выполнить действие. Повторите попытку." : "Action failed. Try again."}</span>}
      {data && <Breakdown data={data} ru={ru} open={tool => { if (!busy) void run(tool); }}/>}
    </div>}
  </div>;
}
