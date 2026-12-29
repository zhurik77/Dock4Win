import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

function Sun({ small = false }) {
  return <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    strokeWidth="1.8" strokeLinecap="round" aria-hidden="true" className={small ? "sun-small" : undefined}>
    <circle cx="12" cy="12" r="4.5"/>
    <path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>
  </svg>;
}

export function Brightness({ ru, settings }: {ru: boolean; settings: () => void}) {
  const [value,setValue] = useState<number|null>(null);
  const [busy,setBusy] = useState(false);
  const changed = useRef(false);
  const generation = useRef(0);
  async function request(percent: number | null) {
    const id = ++generation.current;
    setBusy(true);
    try {
      const raw = await invoke<number|null>("center_brightness", { percent });
      if (generation.current === id) {
        setValue(raw !== null && Number.isInteger(raw) && raw >= 0 && raw <= 100 ? raw : null);
      }
    } catch {
      if (generation.current === id) setValue(null);
    } finally {
      if (generation.current === id) setBusy(false);
    }
  }
  useEffect(() => {
    const timer = window.setTimeout(() => void request(null), 80);
    return () => { window.clearTimeout(timer); generation.current++; };
  }, []);
  const commit = (input: HTMLInputElement) => {
    if (!changed.current || busy) return;
    changed.current = false;
    void request(input.valueAsNumber);
  };
  const label = ru ? "Дисплей" : "Display";
  if (value === null) return <button type="button" className="cc-display" data-glass="" onClick={settings}>
    <Sun/><strong>{label}</strong>
    <span>{busy ? "…" : ru ? "Настройки экрана" : "Display settings"} ›</span>
  </button>;
  return <div className="cc-audio cc-brightness" data-glass="">
    <div><button onClick={settings}>{label} ›</button><span>{value}%</span></div>
    <div><Sun small/><input type="range" min={0} max={100} disabled={busy}
      aria-label={ru ? "Яркость экрана" : "Display brightness"} value={value}
      style={{backgroundSize:value+"% 100%"}}
      onChange={event => { changed.current = true; setValue(event.currentTarget.valueAsNumber); }}
      onPointerUp={event => commit(event.currentTarget)}
      onKeyUp={event => commit(event.currentTarget)}
      onBlur={event => commit(event.currentTarget)}
      onPointerCancel={() => { changed.current=false; void request(null); }} />
      <Sun/></div>
  </div>;
}
