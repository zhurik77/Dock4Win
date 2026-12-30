import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Nook } from "./Nook";
import { CREDIT, PRODUCT } from "./brand";
import { addNookFiles, NookMedia } from "./NookModules";
import { Brightness } from "./Brightness";
import { Connections } from "./Connections";
import { useEffect, useRef, useState, type KeyboardEvent as KeyInput, type ReactNode } from "react";
import { loadConfig, logError } from "./config";
import { resolveLanguage } from "./language";
import { NotificationCenter } from "./NotificationCenter";
import { MemoryPanel } from "./MemoryPanel";
import { WinRustTools } from "./WinRustTools";
import { Spaces } from "./Spaces";
import { PluginCatalog } from "./PluginCatalog";

const pages = ["control","notifications","windows","spaces","plugins"] as const;
type Page = typeof pages[number];
type Connection = "wifi" | "bluetooth";
const isConnection = (v:unknown): v is Connection => v==="wifi" || v==="bluetooth";
export function isNook(target: unknown): target is "nook" | "nook-hover" | "nook-files" | "nook-media" | "nook-ai" {
  return target === "nook" || target === "nook-hover" || target === "nook-files" || target === "nook-media" || target === "nook-ai";
}
export function isPage(v: unknown): v is Page {
  return typeof v === "string" && pages.some(p => p === v);
}

function movePanel(event: KeyInput<HTMLButtonElement>, current: number, select: (page: Page) => void) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const count = pages.length;
  let next: number;
  switch (event.key) {
    case "ArrowLeft": next = (current + count - 1) % count; break;
    case "ArrowRight": next = (current + 1) % count; break;
    case "Home": next = 0; break;
    case "End": next = count - 1; break;
    default: return;
  }
  event.preventDefault();
  const target = event.currentTarget.parentElement?.children[next] as HTMLButtonElement | undefined;
  target?.focus({preventScroll:true});
  select(pages[next]);
}

const icons = {
  control: "M5 5h14a3 3 0 0 1 0 6H5a3 3 0 1 1 0-6Zm0 10h14a3 3 0 0 1 0 6H5a3 3 0 0 1 0-6ZM7 8h.1m9.9 10h.1",
  notifications:"M5 10a7 7 0 0 1 14 0v3l2 4H3l2-4zM10 20q2 2 4 0M12 2v1",
  windows:"M7 8h14v12H7zM3 16V4h14M7 12h14",
  spaces:"M3 4h18v16H3zM11 4v16m0-8h10",
  plugins:"M4 4h6a2.5 2.5 0 1 1 5 0h5v6a2.5 2.5 0 1 0 0 5v5h-5a2.5 2.5 0 1 0-5 0H4v-5a2.5 2.5 0 1 0 0-5z",
  close:"m6 6 12 12M6 18 18 6",
  settings:"M12 3v2m0 14v2M3 12h2m14 0h2M5.5 5.5 7 7m10 10 1.5 1.5m-13 0L7 17M17 7l1.5-1.5M19 12a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-4 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z",
  network:"M2 8q10-9 20 0M5 12q7-6.5 14 0m-11 4q4-4 8 0m-4 3v.4",
  ethernet:"M5 4h14v11h-4v4H9v-4H5zM9 4v4m3-4v4m3-4v4m-3 11v3",
  chevron:"m9 6 6 6-6 6",
  bluetooth:"m5 7 13 10-6 5V2l6 5L5 17",
  focus:"M20 14A9 9 0 0 1 10 4 9 9 0 1 0 20 14Z",
  display:"M3 4h18v13H3zM8 21h8m-4-4v4",
  quick:"M4 6h4m4 0h8M4 12h8m4 0h4M4 18h4m4 0h8M10 4v4m4 2v4m-4 2v4",
  power:"M13 2 5 14h6l-1 8 9-13h-7z",
  sound:"M3 9h4l5-5v16l-5-5H3zM16 8q3 4 0 8m3-11q6 7 0 14",
  muted:"M3 9h4l5-5v16l-5-5H3zM16 9l6 6m-6 0 6-6",
};
function Icon({name}:{name:keyof typeof icons}) {
  return <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={icons[name]} /></svg>;
}

type Snapshot = {
  cpu:number|null; ram:number|null; network:string; battery:number|null;
  up:string; down:string; plugins:string[];
};
type Audio = {percent:number; muted:boolean};
export function sameSnapshot(a:Snapshot|null,b:Snapshot|null) {
  if(a===b) return true;
  return !!a && !!b && a.cpu===b.cpu && a.ram===b.ram && a.network===b.network && a.battery===b.battery
    && a.up===b.up && a.down===b.down && a.plugins.length===b.plugins.length
    && a.plugins.every((value,index)=>value===b.plugins[index]);
}
export const level = (n?:number|null) =>
  n != null && Number.isInteger(n) && n >= 0 && n <= 100 ? n + "%" : "—";

export function networkName(id:string|undefined, ru:boolean) {
  switch(id) {
    case "offline": return ru ? "Нет сети" : "Offline";
    case "airplane": return ru ? "Авиарежим" : "Airplane mode";
    case "local": return ru ? "Локальная" : "Local only";
    case "Wi-Fi": case "Ethernet": return id;
    default: return "—";
  }
}

type SystemAction = "network" | "bluetooth" | "power" | "focus" | "display" | "quick";
type Props = {ru:boolean; close:()=>void};
type Reading = Pick<Snapshot, "cpu" | "ram">;
const sampleLimit = 30;
export function recordSample(history: readonly Reading[], data: Reading | null) {
  const valid = (value?: number | null) => value != null && level(value) !== "—" ? value : null;
  return [...history.slice(1-sampleLimit), {cpu:valid(data?.cpu), ram:valid(data?.ram)}];
}

type TileProps = {ru:boolean; snapshot:Snapshot|null; history?:readonly Reading[]; act:(id:SystemAction)=>void; children?:ReactNode};
export function ControlTiles({ru,snapshot:s,history=[],act,children}:TileProps) {
  const offline = s != null && ["offline", "local", "airplane"].includes(s.network);
  const tile=(id:SystemAction,text:string,note?:string)=>
      <button type="button" onClick={()=>act(id)} data-action={id}
        data-glass={id==="network" || id==="bluetooth" || id==="quick" ? undefined : ""}
        aria-label={text+(note?" · "+note:"")} title={text+(note?" · "+note:"")}
        data-offline={id==="network" && offline || undefined}>
        <i><Icon name={id==="network" && s?.network==="Ethernet" ? "ethernet" : id} /></i>
        <span>{text}{note && <small>{note}</small>}</span>
        <Icon name="chevron"/>
      </button>;
  return <>
    <div className="cc-tiles">
      <div className="cc-connectivity" role="group" data-glass="" aria-label={ru?"Подключения и быстрые настройки":"Connections and quick settings"}>
        {tile("network",s?.network==="Wi-Fi"?"Wi-Fi":ru?"Сеть":"Network",
          s?.network==="Wi-Fi"?(ru?"Подключено":"Connected"):networkName(s?.network,ru))}
        {tile("bluetooth","Bluetooth")}
        {tile("quick",ru?"Быстрые настройки":"Quick settings")}
      </div>
      <div className="cc-player" data-glass=""><NookMedia ru={ru}/></div>
      {tile("focus",ru?"Фокус":"Focus")}
      {tile("display",ru?"Дисплей":"Display")}
      {tile("power",ru?"Питание":"Power",s?.battery == null ? undefined : level(s.battery))}
    </div>
    {children}
    <WinRustTools ru={ru}/>
    <div className="cc-readings" data-glass="">
      <MemoryPanel ru={ru} cpu={s?.cpu ?? null} ram={s?.ram ?? null} history={history}/>
      <div className="cc-network"><span>{ru?"Загрузка":"Download"} <b>↓ {s?.down ?? "—"}</b></span>
        <span>{ru?"Отдача":"Upload"} <b>↑ {s?.up ?? "—"}</b></span></div>
      {!!s?.plugins.length && <div className="cc-plugins">{s.plugins.map((p,i)=>
        <span key={i} dir="auto" title={p}>{p}</span>)}</div>}
    </div>
  </>;
}

function Control({ru,close,connect}:Props & {connect:(kind:Connection)=>void}) {
  const [snapshot,sample]=useState<Snapshot|null>(null);
  const [history,record]=useState<readonly Reading[]>([]);
  const [audio,setAudio]=useState<Audio|null>(null);
  const [volume,setVolume]=useState<number|null>(null);
  const [error,setError]=useState(false);
  const [unavailable,setUnavailable]=useState(false);
  const audioSeq=useRef(0);
  const adjusting=useRef(false);
  const audioBusy=useRef(false);
  const change=async(percent:number|null,toggle:boolean)=>{
    if (percent==null && !toggle && (adjusting.current || audioBusy.current)) return;
    const seq=++audioSeq.current;
    audioBusy.current=true;
    try {
      const current=await invoke<Audio>("center_audio",{percent,toggle});
      if (seq===audioSeq.current) {
        setAudio(old=>old?.percent===current.percent && old.muted===current.muted ? old : current);
        if ((percent!=null || toggle) && !adjusting.current) setVolume(null);
      }
    } catch {
      if(seq===audioSeq.current && !adjusting.current) { setAudio(null); setVolume(null); }
    } finally {
      if(seq===audioSeq.current) audioBusy.current=false;
    }
  };
  useEffect(()=>{
    let active=false, generation=0;
    let timer:number;
    const pause=()=>{
      active=false;
      generation++;
      window.clearTimeout(timer);
    };
    const resume=()=>{
      if(document.hidden || !document.hasFocus()) { pause(); return; }
      if(active) return;
      active=true;
      const current=generation;
      const tick=async()=>{
        if(current!==generation) return;
        void change(null,false);
        const data=await invoke<Snapshot>("center_snapshot").catch(()=>null);
        if(current!==generation) return;
        sample(previous=>sameSnapshot(previous,data) ? previous : data);
        if (window.innerHeight >= 1100) record(previous => recordSample(previous,data));
        setUnavailable(!data);
        timer=window.setTimeout(tick,2000);
      };
      void tick();
    };
    resume();
    window.addEventListener("blur",pause);
    window.addEventListener("focus",resume);
    document.addEventListener("visibilitychange",resume);
    return ()=>{
      pause();
      ++audioSeq.current;
      audioBusy.current=false;
      window.removeEventListener("blur",pause);
      window.removeEventListener("focus",resume);
      document.removeEventListener("visibilitychange",resume);
    };
  },[]);
  const commitVolume=(input:HTMLInputElement)=>{
    if (!adjusting.current) return;
    adjusting.current=false;
    void change(input.valueAsNumber,false);
  };
  const act=(action:SystemAction|"sound")=>{
    if (action==="network" || action==="bluetooth") return connect(action==="network"?"wifi":"bluetooth");
    return invoke("center_action",{action}).then(close).catch(()=>setError(true));
  };
  const sound=ru?"Звук":"Sound";
  return <div className="cc-control">
    <ControlTiles ru={ru} snapshot={snapshot} history={history} act={act}>
    <Brightness ru={ru} settings={()=>act("display")}/>
    <div className="cc-audio" data-glass="">
      <div><button onClick={()=>act("sound")}>{sound} ›</button>
        <span>{audio?.muted && (ru?"Без звука · ":"Muted · ")}{level(volume ?? audio?.percent)}</span></div>
      {audio ? <div>
        <button aria-label={audio.muted ? (ru?"Включить звук":"Unmute") : (ru?"Выключить звук":"Mute")}
          onClick={()=>change(null,true)}><Icon name={audio.muted?"muted":"sound"}/></button>
        <input aria-label={sound} type="range" min={0} max={100} value={volume ?? audio.percent}
          aria-valuetext={level(volume ?? audio.percent)}
          style={{backgroundSize:level(volume ?? audio.percent)+" 100%"}}
          onChange={e=>{adjusting.current=true; setVolume(e.currentTarget.valueAsNumber);}}
          onPointerUp={e=>commitVolume(e.currentTarget)}
          onKeyUp={e=>commitVolume(e.currentTarget)}
          onBlur={e=>commitVolume(e.currentTarget)}
          onPointerCancel={()=>{adjusting.current=false; setVolume(null);}} />
        <button aria-label={ru?"Настройки звука":"Sound settings"} onClick={()=>act("sound")}><Icon name="sound"/></button>
      </div> : <small>{ru?"Выбрать устройство вывода":"Select an output device"}</small>}
    </div>
    </ControlTiles>
    {unavailable && <small data-glass="" role="status">{ru?"Нет данных о нагрузке":"System metrics unavailable"}</small>}
    {error && <span data-glass="" role="alert">{ru?"Не удалось открыть настройки Windows":"Could not open Windows settings"}</span>}
  </div>;
}

function close(){void getCurrentWindow().close().catch(logError("close center"));}
export function Center() {
  const [page,setPage]=useState<Page|null>(null);
  const [connection,connect]=useState<Connection|null>(null);
  const [toolbarActive,setToolbarActive]=useState(false);
  const [nook,setNook]=useState(false);
  const [preview,setPreview]=useState(false);
  const [merged,setMerged]=useState(true);
  const [filesRequest,requestFiles]=useState(0);
  const [musicRequest,requestMusic]=useState(0);
  const [aiRequest,requestAi]=useState(0);
  const [dragging,setDragging]=useState(false);
  const [revision,refresh]=useState(0);
  const [ru,setRu]=useState(false);
  const [failed,setFailed]=useState(false);
  useEffect(()=>{
    let live=true, received=false;
    const show=(target: string)=>{
      setFailed(false);
      setNook(isNook(target));
      setPreview(target==="nook-hover");
      connect(isConnection(target)?target:null);
      setPage(isConnection(target)?"control":isPage(target)?target:null);
      setToolbarActive(false);
      requestFiles(n=>target==="nook-files"?n+1:0);
      requestMusic(n=>target==="nook-media"?n+1:0);
      requestAi(n=>target==="nook-ai"?n+1:0);
      setDragging(false);
      refresh(n=>n+1);
    };
    const subscription=listen<string>("center-page",({payload})=>{
      if(live && (isPage(payload)||isNook(payload)||isConnection(payload))){received=true;show(payload);}
    });
    Promise.all([loadConfig(),subscription.then(()=>invoke<string>("center_page"))]).then(([config,initial])=>{
      if(!live) return;
      const language=resolveLanguage(config.language,navigator.language);
      setMerged(config.menuBarIslandMerged !== false);
      setRu(language==="ru");
      document.documentElement.lang=language==="ru"?"ru":"en";
      if(!received) show(isPage(initial)||isNook(initial)||isConnection(initial)?initial:"control");
    }).catch(()=>{if(live)setFailed(true);});
    const key=(e:KeyboardEvent)=>{if(e.key==="Escape" && !e.defaultPrevented) close();};
    let timer:number;
    const checkFocus=()=>{
      if(!live || document.hasFocus()) return;
      // A Windows consent prompt can take focus without returning it to the WebView.
      if(document.querySelector(".cc-connections[data-native='true']")) {
        timer=window.setTimeout(()=>checkFocus(),180);
        return;
      }
      if(!document.querySelector(".sp-new, .nm-files[data-picking='true']")) close();
    };
    const blur=()=>{
      window.clearTimeout(timer);
      timer=window.setTimeout(checkFocus,180);
    };
    // The transparent margin also includes the strip left of the panel.
    // Let touch gestures scroll even when they start between two tiles.
    const dismissGap=(event:PointerEvent)=>{
      if(event.button!==0 || event.pointerType==="touch") return;
      if(!document.querySelector('.cc-panel:is([data-page="control"],[data-page="notifications"])')) return;
      if(!(event.target as Element | null)?.closest?.("[data-glass]")) close();
    };
    window.addEventListener("pointerdown",dismissGap);
    window.addEventListener("blur",blur);
    window.addEventListener("keydown",key);
    return ()=>{
      live=false;
      window.clearTimeout(timer);
      window.removeEventListener("pointerdown",dismissGap);
      window.removeEventListener("blur",blur);
      window.removeEventListener("keydown",key);
      void subscription.then(stop=>stop()).catch(logError("center listener"));
    };
  },[]);
  useEffect(()=>{
    if(!nook) return;
    let live=true;
    const subscription=getCurrentWebview().onDragDropEvent(({payload})=>{
      if(!live) return;
      setDragging(payload.type==="enter" || payload.type==="over");
      if(payload.type!=="drop") return;
      requestFiles(n=>n+1);
      requestMusic(0);
      requestAi(0);
      setFailed(false);
      void addNookFiles(payload.paths).catch(()=>{if(live)setFailed(true);});
    });
    void subscription.catch(()=>{if(live)setFailed(true);});
    return ()=>{
      live=false;
      void subscription.then(stop=>stop()).catch(logError("notch listener"));
    };
  },[nook]);
  // Avoid a flash of the full-size settings sheet on a cold WebView start.
  if(!page && !nook && !failed) return null;
  if(nook) return <>
    <Nook ru={ru} preview={preview} merged={merged} close={close} filesRequest={filesRequest} musicRequest={musicRequest} aiRequest={aiRequest}
      go={page=>invoke("open_center",{page}).catch(()=>setFailed(true))}/>
    {dragging && <div className="nook-drop">{ru?"Добавить на полку":"Add to shelf"}</div>}
    {failed && <button className="nook-error" onClick={()=>setFailed(false)}>
      {ru?"Не удалось выполнить действие · Закрыть":"Action unavailable · Dismiss"}</button>}
  </>;
  const names=ru?["Пункт управления","Центр уведомлений","Окна","Пространства","Плагины"]
    :["Control Center","Notification Center","Windows","Spaces","Plugins"];
  const settings=ru?"Настройки "+PRODUCT:PRODUCT+" Settings";
  return <main className="cc-panel" data-page={page} aria-label={page?names[pages.indexOf(page)]:PRODUCT}>
    <header data-tauri-drag-region="" data-glass="">
      <div className="cc-heading" data-tauri-drag-region="">
        <h1 data-tauri-drag-region="">{page?names[pages.indexOf(page)]:PRODUCT}</h1>
        <small data-tauri-drag-region="">{PRODUCT} · {CREDIT}</small>
      </div>
      <button title={settings+" · "+CREDIT} aria-label={settings}
        onClick={()=>invoke("open_center",{page:"settings"}).catch(()=>setFailed(true))}><Icon name="settings"/></button>
      <button aria-label={ru?"Закрыть":"Close"} onClick={close}><Icon name="close"/></button>
    </header>
    <nav data-glass="" role="toolbar" aria-label={ru?"Разделы":"Panels"}>{pages.map((p,i)=>
      <button type="button" key={p} data-panel={p} title={names[i]} aria-label={names[i]}
        aria-pressed={p===page} tabIndex={p===(page??"control")?0:-1}
        onKeyDown={event=>movePanel(event,i,next=>{connect(null); setToolbarActive(true); setPage(next);})}
        onClick={()=>{connect(null); setToolbarActive(false); setPage(p);}}><Icon name={p}/></button>)}</nav>
    {failed && <p data-glass="" role="alert">{ru?"Не удалось открыть панель":"Panel unavailable"}</p>}
    <section key={String(page)+revision} className="cc-body">
      {page==="control" && (connection
        ? <Connections key={connection} kind={connection} ru={ru} back={()=>connect(null)}/>
        : <Control ru={ru} close={close} connect={connect}/>)}
      {page==="notifications" && <NotificationCenter ru={ru} close={close} />}
      {(page==="windows" || page==="spaces") && <Spaces mode={page} ru={ru} close={close} focusOnOpen={!toolbarActive} />}
      {page==="plugins" && <PluginCatalog ru={ru}/>}
    </section>
  </main>;
}
