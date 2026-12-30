import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { WorldClock, WorldEditor, defaultZones, worldSettings, type WorldPrefs } from "./WorldClock";

type Props = { ru: boolean; close: () => void };
type NetworkIssue = "offline" | "local" | "airplane";
type Snapshot = {
  cpu: number | null;
  ram: number | null;
  battery: number | null;
  up: string;
  down: string;
  network: NetworkIssue | "Wi-Fi" | "Ethernet";
  plugins: string[];
};
type Notice = { id: number; at: number; app: string; title: string; body: string };
type Alert = { id: "cpu" | "ram" | "battery" | "plugins" | NetworkIssue; at: number; value: number | null };
type EventIdentity = Pick<Notice | Alert, "id" | "at">;
type Widgets = { clock: boolean; calendar: boolean; system: boolean; utc: boolean; world?: WorldPrefs };
type Feed = { snapshot: Snapshot | null; alerts: Alert[]; unavailable: boolean };

const storageKey = "muelle.notification-center.widgets.v1";
const locale = (ru: boolean) => ru ? "ru-RU" : "en-GB";
// Avoid constructing an Intl formatter per notice on every metrics tick.
export function time(date: Date, utc = false) {
  const hour = utc ? date.getUTCHours() : date.getHours();
  const minute = utc ? date.getUTCMinutes() : date.getMinutes();
  return String(hour).padStart(2, "0") + ":" + String(minute).padStart(2, "0");
}

export function widgetSettings(raw: string | null): Widgets {
  const defaults = { clock: true, calendar: true, system: true, utc: false };
  try {
    const saved = raw && JSON.parse(raw);
    if (!saved) return defaults;
    const choice = (key: keyof typeof defaults) => typeof saved[key] === "boolean" ? saved[key] : defaults[key];
    const world = worldSettings(saved.world);
    return { clock: choice("clock"), calendar: choice("calendar"), system: choice("system"),
      utc: choice("utc"), ...(world && { world }) };
  } catch {
    return defaults;
  }
}

function readWidgets() {
  try {
    return widgetSettings(typeof window === "undefined" ? null : window.localStorage.getItem(storageKey));
  } catch {
    return widgetSettings(null);
  }
}

export function alertEvents(snapshot: Snapshot, existing: Alert[], now: number, lastCount?: number): Alert[] {
  const { cpu, ram, battery, plugins, network } = snapshot;
  const active = (id: Alert["id"], value: number | null) => ({
    id, value, at: existing.find(event => event.id === id)?.at ?? now,
  });
  const pluginChange = lastCount != null && plugins.length !== lastCount;
  return [
    ...(battery != null && battery <= 20 ? [active("battery", battery)] : []),
    ...(ram != null && ram >= 90 ? [active("ram", ram)] : []),
    ...(cpu != null && cpu >= 90 ? [active("cpu", cpu)] : []),
    ...(network === "offline" || network === "local" || network === "airplane" ? [active(network, null)] : []),
    ...(pluginChange ? [{ id: "plugins" as const, value: plugins.length, at: now }]
      : existing.filter(event => event.id === "plugins")),
  ];
}

// Keep only the previous count between panel visits. Never persist message
// text, notification identifiers or plugin output to disk.
let previousCount: number | undefined;
function useFeed() {
  const [feed, setFeed] = useState<Feed>({ snapshot: null, alerts: [], unavailable: false });
  const [notices, setNotices] = useState<Notice[] | null>();
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let generation = 0, active = false;
    let metricsTimer: number;
    let messageTimer: number;
    const pause = () => {
      active = false;
      generation++;
      window.clearTimeout(metricsTimer);
      window.clearTimeout(messageTimer);
      setNotices(undefined);
    };
    const resume = () => {
      if (document.hidden || !document.hasFocus()) { pause(); return; }
      if (active) return;
      active = true;
      const current = generation;
      const metrics = async () => {
        const snapshot = await invoke<Snapshot>("center_snapshot").catch(() => null);
        if (generation !== current) return;
        const date = new Date();
        const lastCount = previousCount;
        if (snapshot) previousCount = snapshot.plugins.length;
        setNow(date);
        setFeed(old => ({
          snapshot, unavailable: !snapshot,
          alerts: snapshot ? alertEvents(snapshot, old.alerts, date.getTime(), lastCount) : [],
        }));
        metricsTimer = window.setTimeout(metrics, 3000);
      };
      const messages = async () => {
        const rows = await invoke<Notice[] | null>("center_notices").catch(() => null);
        if (generation !== current) return;
        setNotices(rows);
        if (rows) messageTimer = window.setTimeout(messages, 15000);
      };
      void metrics();
      void messages();
    };
    resume();
    window.addEventListener("focus", resume);
    window.addEventListener("blur", pause);
    document.addEventListener("visibilitychange", resume);
    return () => {
      pause();
      window.removeEventListener("focus", resume);
      window.removeEventListener("blur", pause);
      document.removeEventListener("visibilitychange", resume);
    };
  }, []);
  return { ...feed, notices, now };
}

export function monthGrid(date: Date) {
  const month = date.getMonth();
  const year = date.getFullYear();
  const offset = (new Date(year, month, 1).getDay() + 6) % 7;
  const days = new Date(year, month + 1, 0).getDate();
  return Array.from({ length: 42 }, (_, day) => day >= offset && day < offset + days ? day - offset + 1 : null);
}

type WidgetProps = { now: Date; ru: boolean };
function Calendar({ now, ru }: WidgetProps) {
  const [offset, setOffset] = useState(0);
  const date = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  const title = date.toLocaleDateString(locale(ru), { month: "long", year: "numeric" }).replace(" г.", "");
  const weekdays = ru ? ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"] : ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
  return <section className="nc-card nc-calendar" data-glass="">
    <div className="nc-row">
      <button type="button" aria-label={ru ? "Предыдущий месяц" : "Previous month"}
        onClick={() => setOffset(offset - 1)}>‹</button>
      <b aria-live="polite">{title}</b>
      <button type="button" aria-label={ru ? "Следующий месяц" : "Next month"}
        onClick={() => setOffset(offset + 1)}>›</button>
    </div>
    <div className="nc-grid">
      {weekdays.map(day => <b key={day}>{day}</b>)}
      {monthGrid(date).map((day, i) => <span key={i}
        aria-current={offset === 0 && day === now.getDate() ? "date" : undefined}>{day}</span>)}
    </div>
    <button className="nc-today" type="button" onClick={() => setOffset(0)}>{ru ? "Сегодня" : "Today"}</button>
  </section>;
}

function Clock({ now, utc, swap, ru }: WidgetProps & { utc: boolean; swap: () => void }) {
  const hours = utc ? now.getUTCHours() : now.getHours();
  const minutes = utc ? now.getUTCMinutes() : now.getMinutes();
  const local = ru ? "Местное" : "Local";
  return <button type="button" className="nc-card nc-clock" data-glass="" onClick={swap} aria-pressed={utc}
    title={ru ? "Поменять часовые пояса местами" : "Swap time zones"}>
    <svg aria-hidden="true" viewBox="0 0 100 100" width="104" height="104" strokeLinecap="round">
      <circle cx="50" cy="50" r="49" fill="var(--nc-dial)" />
      <circle cx="50" cy="50" r="43" fill="none" stroke="currentColor" opacity=".34"
        pathLength="60" strokeDasharray=".16 .84" strokeWidth="2.3" strokeLinecap="butt" />
      {[["12",50,22],["3",80,54],["6",50,85],["9",20,54]].map(([label,x,y]) =>
        <text key={label} x={x} y={y} fill="currentColor" textAnchor="middle" fontSize="12" fontWeight="600">{label}</text>)}
      {Array.from({ length: 12 }, (_, i) =>
        <path key={i} d="M50 8v4" stroke="currentColor" opacity={i % 3 ? 0.4 : 0.9} strokeWidth="2"
          transform={"rotate(" + i * 30 + " 50 50)"} />)}
      <path d="M50 51V27" stroke="currentColor" strokeWidth="5"
        transform={"rotate(" + (hours * 30 + minutes / 2) + " 50 50)"} />
      <path d="M50 51V18" stroke="currentColor" strokeWidth="3"
        transform={"rotate(" + minutes * 6 + " 50 50)"} />
      <circle cx="50" cy="50" r="3" fill="#ff9f0a" />
    </svg>
    <strong>{time(now, utc)}</strong>
    <span>{utc ? "UTC" : local}</span>
    <span>{utc ? local : "UTC"} <b>{time(now, !utc)}</b></span>
  </button>;
}

function Gauge({ value, label, tint }: { value: number | null; label: string; tint: string }) {
  return <div className="nc-gauge">
    <svg viewBox="0 0 48 48" width="48" height="48" aria-hidden="true" fill="none" strokeWidth="4">
      <circle cx="24" cy="24" r="21" stroke="var(--line)" />
      {value != null && <circle cx="24" cy="24" r="21" stroke={tint} strokeLinecap="round"
        pathLength="100" strokeDasharray={value + " 100"} transform="rotate(-90 24 24)" />}
    </svg>
    <b>{value == null ? "—" : Math.round(value) + "%"}</b><span>{label}</span>
  </div>;
}

function SystemWidget({ ru, snapshot }: { ru: boolean; snapshot: Snapshot | null }) {
  return <section className="nc-card nc-system" data-glass="">
    <Gauge value={snapshot?.cpu ?? null} label={ru ? "ЦП" : "CPU"} tint="var(--accent)" />
    <Gauge value={snapshot?.ram ?? null} label={ru ? "Память" : "Memory"} tint="#af69eb" />
    {snapshot?.battery != null && <Gauge value={snapshot.battery} label={ru ? "Заряд" : "Battery"}
      tint={snapshot.battery <= 20 ? "#ff9f0a" : "#31ba67"} />}
    <div className="nc-network">
      <span>{snapshot?.network === "Wi-Fi" || snapshot?.network === "Ethernet" ? snapshot.network
        : ru ? "Скорость сети" : "Network speed"}</span>
      <b>↓ {snapshot?.down || "—"}</b>
      <b>↑ {snapshot?.up || "—"}</b>
    </div>
  </section>;
}

export const noticeKey = (row: EventIdentity) => row.id + "-" + row.at;

// Scope dismissal to this visit. A new alert can reuse a previous identifier.
export function hideNotices(hidden: readonly string[], rows: readonly EventIdentity[]) {
  return [...new Set([...hidden, ...rows.map(noticeKey)])].slice(-40);
}

// Reserve the compact layout for widgets and allow for multi-line notices.
export function previewCount(height?: number) {
  if (!height || !Number.isFinite(height)) return 2;
  return 2 + Math.floor(Math.max(0, height - 670) / 128);
}

export function EventList({ ru, alerts, notices, now }: WidgetProps & { alerts: Alert[]; notices?: Notice[] | null }) {
  const [hidden, setHidden] = useState<string[]>([]);
  const [expanded, setExpanded] = useState(false);
  const [preview, setPreview] = useState(() => previewCount(typeof window === "undefined" ? undefined : window.innerHeight));
  useEffect(() => {
    const resize = () => setPreview(previewCount(window.innerHeight));
    window.addEventListener("resize", resize);
    resize();
    return () => window.removeEventListener("resize", resize);
  }, []);
  const names = ru ? {
    battery: "Низкий заряд", ram: "Память занята", cpu: "Высокая нагрузка на ЦП", plugins: "Активных плагинов",
    offline: "Нет подключения к сети", airplane: "Включён режим полёта", local: "Wi-Fi без доступа в интернет",
  } : {
    battery: "Low battery", ram: "Memory in use", cpu: "High CPU usage", plugins: "Active plugins",
    offline: "Network disconnected", airplane: "Airplane mode enabled", local: "Wi-Fi has no internet access",
  };
  const local = alerts.map(({ id, at, value }) => ({
    id, at, app: "Dock4Win", body: "",
    title: value == null ? names[id] : names[id] + " · " + Math.round(value) + (id === "plugins" ? "" : "%"),
  }));
  const all = [...local, ...(notices ?? [])];
  const rows = all
    .filter(row => !hidden.includes(noticeKey(row)))
    .sort((a, b) => b.at - a.at);
  const dismissed = all.length - rows.length;
  const card = (row: typeof rows[number]) => {
      const key = noticeKey(row);
      const source = row.app.trim() || "Windows";
      const date = new Date(row.at);
      const today = now.toDateString() === date.toDateString();
      return <article className="nc-card nc-notice" key={key} data-glass=""
        data-warning={typeof row.id === "string" && row.id !== "plugins" || undefined}>
        {typeof row.id === "string" ? <img className="nc-source" src="/dock4win.svg" alt="" />
          : <span className="nc-source" aria-hidden="true">{Array.from(source)[0]}</span>}
        <div className="nc-row">
          <strong dir="auto" title={source}>{source}</strong>
          <time dateTime={date.toISOString()}>
            {today ? "" : date.toLocaleDateString(locale(ru), { month: "short", day: "numeric" }) + " · "}{time(date)}
          </time>
          <button type="button" aria-label={(ru ? "Скрыть в Dock4Win · " : "Hide in Dock4Win · ") + source}
            onClick={() => setHidden(ids => hideNotices(ids, [row]))}>×</button>
        </div>
        <b dir="auto">{row.title}</b>
        {row.body && <div dir="auto">{row.body}</div>}
      </article>;
  };
  return <section className="nc-events" aria-label={ru ? "Уведомления" : "Notifications"}>
    {!rows.length && <div className="nc-card nc-empty" role="status" data-glass="">
      {dismissed ? (ru ? "Уведомления скрыты в Dock4Win" : "Notifications hidden in Dock4Win")
        : notices ? (ru ? "Нет новых уведомлений" : "No new notifications")
        : (ru ? "Нет предупреждений Dock4Win" : "No Dock4Win alerts")}
      {notices === null && <small>{ru ? "Сообщения приложений доступны в Windows" : "View app messages in Windows"}</small>}
    </div>}
    {rows.slice(0,preview).map(card)}
    {(rows.length > 1 || dismissed > 0) && <div className="nc-batch">
      {rows.length > preview && <button type="button" data-glass="" aria-expanded={expanded} onClick={()=>setExpanded(!expanded)}>
        {expanded ? (ru ? "Свернуть" : "Show less")
          : (ru ? "Ещё" : "Show more") + " (" + (rows.length - preview) + ")"}</button>}
      {rows.length > 1 && <button type="button" data-glass="" onClick={()=>{setHidden(ids=>hideNotices(ids,rows));setExpanded(false);}}
        title={ru ? "Только до выхода из этого раздела" : "Only until you leave this panel"}>
        {ru ? "Скрыть все" : "Hide all"} ({rows.length})</button>}
      {dismissed > 0 && <button type="button" data-glass="" onClick={()=>setHidden([])}>
        {ru ? "Вернуть скрытые" : "Show hidden"} ({dismissed})</button>}
    </div>}
    {expanded && rows.slice(preview).map(card)}
  </section>;
}

// A stable callback ref reveals the editor on mount, never on a metrics tick.
function revealEditor(editor: HTMLDivElement | null) {
  editor?.scrollIntoView({ block: "nearest" });
}

export function NotificationCenter({ ru, close }: Props) {
  const { now, snapshot, alerts, notices, unavailable } = useFeed();
  const [widgets, setWidgets] = useState(readWidgets);
  const [editing, setEditing] = useState(false);
  const [volatile, setVolatile] = useState(false);
  const [openFailed, setOpenFailed] = useState(false);
  const zones = widgets.world?.zones ?? defaultZones;
  function save(next: Widgets) {
    setWidgets(next);
    try {
      window.localStorage.setItem(storageKey, JSON.stringify(next));
      setVolatile(false);
    } catch {
      setVolatile(true);
    }
  }
  function toggle(key: keyof Widgets) {
    if (key === "world") save({ ...widgets, world: { enabled: !widgets.world?.enabled, zones } });
    else save({ ...widgets, [key]: !widgets[key] });
  }
  async function showWindows() {
    try {
      await invoke("center_action", { action: "notifications" });
      close();
    } catch {
      setOpenFailed(true);
    }
  }
  const labels = ru ? { clock: "Часы", calendar: "Календарь", system: "Система", world: "Мировые часы" }
    : { clock: "Clock", calendar: "Calendar", system: "System", world: "World Clock" };
  return <div className="nc-panel">
    <EventList ru={ru} now={now} alerts={alerts} notices={notices} />
    <section className="nc-widgets" aria-label={ru ? "Виджеты" : "Widgets"}>
      {widgets.calendar && <Calendar ru={ru} now={now} />}
      {widgets.clock && <Clock ru={ru} now={now} utc={widgets.utc} swap={() => toggle("utc")} />}
      {widgets.world?.enabled && <WorldClock ru={ru} zones={zones} minute={Math.floor(now.getTime() / 60000)}
        localDay={Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())}/>}
      {widgets.system && <SystemWidget ru={ru} snapshot={snapshot} />}
    </section>
    <div className="nc-footer">
      <button type="button" data-glass="" onClick={showWindows}>
        {ru ? "Уведомления Windows" : "Windows notifications"} <span aria-hidden="true">↗</span>
      </button>
      <button type="button" data-glass="" aria-expanded={editing} onClick={() => setEditing(!editing)}>
        {editing ? (ru ? "Готово" : "Done") : (ru ? "Изменить виджеты" : "Edit widgets")}
      </button>
    </div>
    {editing && <div ref={revealEditor} className="nc-editor" role="group" aria-label={ru ? "Виджеты" : "Widgets"}>
      {(["calendar", "clock", "system", "world"] as const).map(key => {
        const enabled = key === "world" ? !!widgets.world?.enabled : widgets[key];
        return <button key={key} type="button" data-glass="" aria-pressed={enabled} onClick={() => toggle(key)}>
          {enabled ? "✓ " : "+ "}{labels[key]}
        </button>;
      })}
    </div>}
    {editing && widgets.world?.enabled && <WorldEditor ru={ru} zones={zones}
      onChange={next => save({ ...widgets, world: { enabled: true, zones: next } })}/>}
    {volatile && <small data-glass="" role="status">{ru ? "Изменения действуют до закрытия" : "Changes apply to this session only"}</small>}
    {openFailed && <small data-glass="" role="alert">{ru ? "Нажмите Win + N для открытия уведомлений" : "Press Win + N to open notifications"}</small>}
    {unavailable && <small data-glass="" role="status">{ru ? "Показатели системы недоступны" : "System metrics are unavailable"}</small>}
  </div>;
}
