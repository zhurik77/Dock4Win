import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

type Kind = "wifi" | "bluetooth";
type Props = { kind: Kind; ru: boolean; back: () => void };
type Entry = {
  id:string; name:string; connected:boolean; quality?:number; saved?:boolean;
  canPair?:boolean; paired?:boolean; canConnect?:boolean;
};
type Join = "wifi" | "pair" | "connect";

function joinAction(item:Entry, wifi:boolean): Join|null {
  if (item.connected) return null;
  if (wifi) return item.saved ? "wifi" : null;
  if (!item.paired && item.canPair) return "pair";
  return item.paired && item.canConnect ? "connect" : null;
}

function status(item: Entry, wifi: boolean, ru:boolean) {
  if (item.connected) return ru ? "Подключено" : "Connected";
  if (wifi) return item.saved ? (ru ? "Сохранена" : "Saved") : (ru ? "Через Windows" : "Via Windows");
  if (item.paired) return ru ? "Сопряжено" : "Paired";
  return ru ? "Рядом" : "Nearby";
}

function Signal({ quality }: { quality: number }) {
  const bars = [1,26,51,76];
  return <svg viewBox="0 0 20 18" aria-hidden="true">
    {bars.map((min,i)=><rect key={min} x={i*5} y={12-i*3} width="3.5" height={4+i*3}
      rx="1.5" fill="currentColor" opacity={quality>=min?1:0.23}/>)}
  </svg>;
}

export function Connections({ kind, ru, back }: Props) {
  const wifi = kind === "wifi";
  const label = wifi ? "Wi-Fi" : "Bluetooth";
  const [enabled,setEnabled]=useState<boolean|null>(null);
  const [items,setItems]=useState<Entry[]>([]);
  const [busy,setBusy]=useState(false);
  const [consent,setConsent]=useState(false);
  const [confirm,setConfirm]=useState(false);
  const [error,setError]=useState("");
  const [pending,setPending]=useState<string|null>(null);
  const seq=useRef(0);
  const timer=useRef<number|undefined>(undefined);

  function fail(err:unknown) {
    if (err==="wifi-ambiguous") return ru ? "Найдено несколько сетей с таким именем. Выберите сеть через Windows." :
      "Multiple networks have this name. Choose one in Windows.";
    const permission = String(err).includes("permission");
    if (wifi && permission) return ru ? "Windows ограничила доступ. Проверьте разрешение на геолокацию для Wi-Fi." :
      "Windows restricted access. Check location permission for Wi-Fi.";
    if (permission) return ru ? "Windows не разрешила управление устройством." : "Windows denied access to the device.";
    return ru ? "Действие не выполнено. Обновите список или откройте Windows." : "Could not complete the action. Refresh or open Windows.";
  }

  async function load(change:boolean|null=null,discover=false) {
    const id=++seq.current;
    window.clearTimeout(timer.current);
    setBusy(true); setConfirm(false); setPending(null); setError("");
    setConsent(change!==null);
    try {
      const radio=await invoke<boolean|null>("radio_state",{kind,enabled:change}).catch(err=>{
        if(change!==null) throw err;
        return null;
      });
      if(id!==seq.current) return;
      setConsent(false);
      setEnabled(radio);
      if (radio===false) { setItems([]); return; }
      const result=wifi ? await invoke<Entry[]>("wifi_networks") :
        await invoke<Entry[]>("bluetooth_devices",{discover});
      if (id===seq.current) setItems(result);
    } catch (e) {
      if (id===seq.current) { setError(fail(e)); setItems([]); if(change!==null) setEnabled(null); }
    } finally { if(id===seq.current) {setConsent(false);setBusy(false);} }
  }

  useEffect(()=>{
    // Coalesce StrictMode's setup/cleanup cycle before starting device discovery.
    let alive=true;
    void Promise.resolve().then(()=>{if(alive) void load();});
    return ()=>{alive=false;seq.current++;window.clearTimeout(timer.current);};
  },[kind]);

  async function join(entry:Entry,action:Join) {
    if (busy || action!==joinAction(entry,wifi)) return;
    const id=++seq.current;
    setBusy(true); setPending(entry.id); setError("");
    setConsent(action==="pair");
    try {
      if(wifi) await invoke("wifi_join",{id:entry.id});
      else await invoke("bluetooth_action",{id:entry.id,action});
      if(id!==seq.current) return;
      timer.current=window.setTimeout(()=>{if(id===seq.current) void load();},wifi ? 2800 : 1200);
    } catch(e) {
      if(id===seq.current) {setError(fail(e));setPending(null);setBusy(false);}
    } finally { if(id===seq.current) setConsent(false); }
  }

  const system = async() => {
    const id=seq.current;
    try { await invoke("center_action",{action:wifi?"network":"bluetooth"}); }
    catch (e) { if (seq.current===id) setError(fail(e)); }
  };
  return <section className="cc-connections" aria-label={label} aria-busy={busy}
      data-native={consent||undefined} data-glass="">
    <header>
      <button data-action="back" onClick={back} aria-label={ru?"Назад":"Back"}>‹</button>
      <h2>{label}</h2>
      <button data-action="refresh" disabled={busy} onClick={()=>void load()} aria-label={ru?"Обновить":"Refresh"}>↻</button>
      {enabled!==null && <button role="switch" aria-label={label} aria-checked={enabled} disabled={busy}
        onClick={()=>enabled ? setConfirm(true) : void load(true)}><i/></button>}
    </header>
    {confirm && <div className="conn-confirm" role="group">
      <span>{wifi ? (ru?"Выключить Wi-Fi и отключиться от сети?":"Turn off Wi-Fi and disconnect?") :
        (ru?"Выключить Bluetooth? Мышь, клавиатура и наушники могут отключиться.":"Turn off Bluetooth? Your mouse, keyboard and headphones may disconnect.")}</span>
      <button onClick={()=>setConfirm(false)}>{ru?"Отмена":"Cancel"}</button>
      <button data-action="confirm" onClick={()=>void load(false)}>{ru?"Выключить":"Turn off"}</button>
    </div>}
    {!confirm && <>
      {enabled===false && <p>{label} {ru?"выключен":"is off"}</p>}
      {busy && !pending && <p role="status">{ru?"Обновляю…":"Updating…"}</p>}
      {error && <p role="alert">{error}</p>}
      {!busy && !error && !items.length && enabled!==false &&
        <p>{wifi ? (ru?"Нет доступных сетей":"No networks in range") : (ru?"Устройств в списке нет":"No devices in the list")}</p>}
      <ul>{items.map(item=>{
        const action=joinAction(item,wifi);
        const waiting=pending===item.id;
        return <li key={item.id}>
          {wifi && <Signal quality={item.quality??0}/>}
          <div><bdi title={item.name}>{item.name}</bdi>
          <small>{waiting ? (ru?"Подключение…":"Connecting…") : status(item,wifi,ru)}</small></div>
          {item.connected ? <span aria-hidden="true">✓</span> : action ?
            <button disabled={busy} data-join={action} onClick={()=>void join(item,action)}>
              {action==="pair"?(ru?"Создать пару":"Pair"):action==="connect"?(ru?"Подключить · до 60 с":"Connect · up to 60s"):(ru?"Подключить":"Connect")}
            </button> :
            <button disabled={busy} onClick={()=>void system()}>Windows ↗</button>}
        </li>;
      })}</ul>
      {!wifi && enabled!==false && <button disabled={busy} data-action="discover" onClick={()=>void load(null,true)}>
        {ru?"Найти устройства рядом":"Find nearby devices"}
      </button>}
    </>}
    <button className="conn-settings" onClick={()=>void system()}>{ru?"Открыть в Windows":"Open in Windows"} ↗</button>
  </section>;
}
