import { invoke } from "@tauri-apps/api/core";
import { useState, useRef, useEffect } from "react";
import { formatMib, level, parseMemory, type Memory } from "./memory";

type Reading = { cpu: number | null; ram: number | null };
type Props = Reading & { ru: boolean; history?: readonly Reading[] };
type Tool = "manager" | "startup";

function Breakdown({ data, ru, open }: { data: Memory; ru: boolean; open: (id: Tool) => void }) {
  const size = (n: number) => formatMib(n, ru);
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
      <button onClick={() => open("manager")}>{ru ? "Диспетчер задач Windows" : "Windows Task Manager"}</button>
    </div>
  </>;
}

function Activity({history, metric}: {history: readonly Reading[]; metric: keyof Reading}) {
  return <svg className="cc-history" viewBox="0 0 300 102" preserveAspectRatio="none" aria-hidden="true">
    {[1, 51, 101].map(y => <path key={y} d={"M0 " + y + "h300"} stroke="var(--cc-edge)" strokeDasharray="3 4"/>)}
    {history.map((point, index) => {
      const value = point[metric];
      if (value === null) return null;
      const x = 301 - 10*(history.length-index);
      return <rect key={index} x={x} y={100-value} width="8" height={value+2} rx="2" fill="currentColor"/>;
    })}
  </svg>;
}

export function MemoryPanel({ ru, cpu, ram, history }: Props) {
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
    {history && <div className="cc-history-heading">
      <strong>{ru ? "Нагрузка системы" : "System activity"}</strong>
      <small>{ru ? "Замеров" : "Samples"} · {history.length}</small>
    </div>}
    <div className="cc-gauges">
      {([[ru ? "ЦП" : "CPU", cpu], [ru ? "Память" : "Memory", ram]] as const).map(([label,n],i) =>
        <div key={label}><div>{i === 0 ? label :
          <button type="button" className="mem-toggle" aria-expanded={expanded} onClick={toggle}>
            {label}<span aria-hidden="true">{expanded ? "⌄" : "›"}</span>
          </button>}<b>{level(n)}</b></div>
          {level(n)==="—" ? <span className="cc-track-empty" aria-hidden="true"/>
            : <meter min={0} max={100} value={n!} aria-label={label}/>}
          {history && <Activity history={history} metric={i === 0 ? "cpu" : "ram"}/>}
        </div>)}
    </div>
    {expanded && <div className="mem-detail" aria-busy={busy}>
      <div className="mem-pair"><strong>{ru ? "Память системы" : "System memory"}</strong>
        <button disabled={busy} onClick={() => void run()}>{busy ? "…" : ru ? "Обновить" : "Refresh"}</button></div>
      {failed && <span role="alert">{ru ? "Не удалось выполнить действие. Повторите попытку." : "Action failed. Try again."}</span>}
      {data && <Breakdown data={data} ru={ru} open={tool => { if (!busy) void run(tool); }}/>}
    </div>}
  </div>;
}
