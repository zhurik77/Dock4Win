import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { openPlugins, saveConfig } from "./config";
import { Toggle } from "./controls";

interface Plugin {
  id: string;
  label: string;
  kind: "clock" | "fastllm" | "local" | "disk" | "uptime" | "iso-week";
  installed: boolean;
  enabled: boolean;
  status: "available" | "off" | "paused" | "ready" | "overflow" | "sourceOff"
    | "missing" | "invalid" | "expired" | "stale" | "unavailable";
  value: string | null;
}

interface Catalog {
  enabled: boolean;
  items: Plugin[];
}

const load = () => invoke<Catalog>("plugin_catalog");

function unchanged(previous: Catalog | null, next: Catalog) {
  return previous?.enabled === next.enabled && previous.items.length === next.items.length &&
    previous.items.every((a, index) => {
      const b = next.items[index];
      return a.id === b.id && a.kind === b.kind && a.label === b.label &&
        a.installed === b.installed && a.enabled === b.enabled &&
        a.status === b.status && a.value === b.value;
    });
}

function useCatalog() {
  const [data, setData] = useState<Catalog | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const writing = useRef(false);
  const reading = useRef<number | null>(null);
  const revision = useRef(0);
  const live = useRef(false);

  // A slow poll cannot replace the result of a more recent user action.
  const refresh = useCallback(async (action?: () => Promise<Catalog>) => {
    if (writing.current || (!action && reading.current === revision.current)) return;
    const request = ++revision.current;
    if (action) {
      writing.current = true;
      setBusy(true);
    } else reading.current = request;
    try {
      const next = await (action ?? load)();
      if (request === revision.current) {
        live.current = next.enabled;
        setData(previous => unchanged(previous, next) ? previous : next);
        setError(false);
      }
    } catch {
      if (request === revision.current) setError(true);
    } finally {
      if (reading.current === request) reading.current = null;
      if (action) {
        writing.current = false;
        if (request === revision.current) setBusy(false);
      }
    }
  }, []);

  useEffect(() => {
    const reload = () => { void refresh(); };
    reload();
    window.addEventListener("focus", reload);
    const poll = window.setInterval(() => {
      if (live.current && (typeof document === "undefined" || !document.hidden)) reload();
    }, 5000);
    return () => {
      revision.current++;
      window.removeEventListener("focus", reload);
      window.clearInterval(poll);
    };
  }, [refresh]);

  return {
    data, busy, error,
    retry: () => void refresh(),
    folder: () => void refresh(async () => { await openPlugins(); return load(); }),
    master: (menuBarPlugins: boolean) => void refresh(async () => {
      await saveConfig({ menuBarPlugins });
      return load();
    }),
    change: (id: string, enabled: boolean) =>
      void refresh(() => invoke<Catalog>("set_plugin_enabled", { id, enabled })),
  };
}

function title(plugin: Plugin, ru: boolean) {
  if (ru && plugin.kind === "disk") return "Свободное место";
  if (ru && plugin.kind === "uptime") return "Время работы ПК";
  if (ru && plugin.kind === "iso-week") return "Неделя ISO";
  if (ru && plugin.id === "moscow.json") return "Москва";
  if (ru && plugin.id === "tokyo.json") return "Токио";
  return plugin.label;
}

function detail(plugin: Plugin, ru: boolean) {
  switch (plugin.status) {
    case "ready": return plugin.value;
    case "overflow": return [plugin.value, ru ? "Нет места в меню" : "Menu bar full"].join(" · ");
    case "off": return ru ? "Выключено" : "Off";
    case "paused": return ru ? "Показ в меню выключен" : "Menu bar disabled";
    case "sourceOff": return ru ? "Отключено в JSON" : "Disabled by source";
    case "expired":
      if (plugin.kind === "fastllm") return ru ? "Сеанс SSO истёк" : "SSO session expired";
      return ru ? "Срок действия истёк" : "Expired";
    case "stale": return ru ? "Данные устарели" : "Outdated data";
    case "unavailable": return ru ? "Нет показаний" : "Reading unavailable";
    case "missing": return ru ? "Нет данных · usage.json / stats.json" : "No data · usage.json / stats.json";
    case "invalid": return ru ? "Проверьте файл JSON" : "Check the JSON file";
    case "available":
      if (plugin.kind === "disk") return ru ? "На диске с Windows" : "On the Windows drive";
      if (plugin.kind === "uptime") return ru ? "С момента загрузки Windows" : "Since Windows started";
      if (plugin.kind === "iso-week") return ru ? "Год и неделя по местному времени" : "Local week number and year";
      if (plugin.kind === "fastllm") return ru ? "Локальные данные о расходе" : "Local usage data";
      if (plugin.id === "moscow.json") return "UTC +03:00";
      if (plugin.id === "tokyo.json") return "UTC +09:00";
      return ru ? "Всемирное время" : "Universal time";
  }
}

function PluginIcon({ kind }: { kind: Plugin["kind"] | "folder" }) {
  return (
    <span className={"pc-icon pc-" + kind} aria-hidden="true">
      <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor"
        strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        {kind === "clock" && <><circle cx="12" cy="12" r="9" /><path d="M12 6v6l4 2" /></>}
        {kind === "fastllm" && <path d="M3 11v2m4.5-6v10M12 3v18m4.5-13v8M21 10v4" />}
        {kind === "disk" && <><path d="M2 14l3-9h14l3 9v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM2 14h20M6 17h1M10 17h1" /></>}
        {kind === "uptime" && <><circle cx="12" cy="14" r="8" /><path d="M9 2h6m-3 0v4m0 8 3-4m3-2 2-2" /></>}
        {kind === "iso-week" && <><rect x="3" y="5" width="18" height="16" rx="3" /><path d="M8 3v4m8-4v4M3 10h18M7 14h2m2 0h2m2 0h2M7 17h2m2 0h2" /></>}
        {kind === "local" && <path d="M7 7l-5 5 5 5M17 7l5 5-5 5M14 4l-4 16" />}
        {kind === "folder" && <path d="M2 7q0-2 2-2h6l2 2h8q2 0 2 2v9q0 2-2 2H4q-2 0-2-2zM3 10h18" />}
      </svg>
    </span>
  );
}

function PluginRow({ item, ru, busy, change }: {
  item: Plugin; ru: boolean; busy: boolean; change: (id: string, enabled: boolean) => void;
}) {
  const name = title(item, ru);
  const connect = ru ? "Подключить" : "Connect";
  const target = ru && item.kind === "clock" ? "часы " + (name === "Москва" ? "Москвы" : name) : name;
  const hint = detail(item, ru);
  return (
    <div className="pc-row">
      <PluginIcon kind={item.kind} />
      <span className="pc-label">
        <strong title={item.id}>{name}</strong>
        <small title={hint ?? undefined} data-status={item.status} dir="auto">{hint}</small>
      </span>
      {item.installed
        ? <Toggle label={name} checked={item.enabled} disabled={busy}
            onChange={(enabled) => change(item.id, enabled)} />
        : <button className="pc-connect" type="button" disabled={busy}
            aria-label={connect + " " + target} onClick={() => change(item.id, true)}>{connect}</button>}
    </div>
  );
}

function LocalGuide({ ru }: { ru: boolean }) {
  const example = (value: object) => <pre dir="ltr">{JSON.stringify(value, null, 2)}</pre>;
  return (
    <details className="pc-guide">
      <summary>{ru ? "Как добавить свой плагин" : "How to add a plugin"}</summary>
      <p>{ru ? "Создайте файл build.json в папке плагинов и вставьте пример. Сохраните в UTF-8."
        : "Create build.json in the plugins folder, paste the example and save in UTF-8."}</p>
      {example({ version: 1, label: "Build", value: "OK" })}
      <p>{ru ? "Ваше приложение может обновлять значение в этом файле. Для часов создайте отдельный файл india.json со смещением в минутах от UTC."
        : "Your app can update the value in this file. For a clock, save india.json separately with an offset in minutes from UTC."}</p>
      {example({ version: 1, label: "India", utcOffsetMinutes: 330 })}
      <p>{ru ? "В меню помещаются три плагина. Сначала FastLLM, затем файлы по имени, затем системные показатели. Метка до 16 символов, значение до 32."
        : "The menu fits three plugins. FastLLM comes first, followed by files in name order, then system indicators. Use up to 16 characters for labels and 32 for values."}</p>
    </details>
  );
}

export function PluginCatalog({ ru }: { ru: boolean }) {
  const { data, busy, error, retry, folder, master, change } = useCatalog();
  const items = data?.items ?? [];
  const active = items.filter((item) => item.status === "ready").length;
  const show = ru ? "Показывать в строке меню" : "Show in menu bar";
  const open = ru ? "Открыть папку плагинов" : "Open plugins folder";
  const rows = (local: boolean) => items.filter((item) => (item.kind === "local") === local)
    .map((item) => <PluginRow key={item.id} item={item} ru={ru} busy={busy} change={change} />);

  return (
    <section className="plugin-catalog" aria-label={ru ? "Плагины" : "Plugins"} aria-busy={busy}>
      {error && <div role="alert" className="pc-error">
        {ru ? "Не удалось обновить плагины." : "Could not update plugins."}
        <button type="button" onClick={retry}>{ru ? "Повторить" : "Retry"}</button>
      </div>}
      {!data && !error && <p role="status">{ru ? "Загрузка плагинов…" : "Loading plugins…"}</p>}
      {data && <>
        <div className="pc-group pc-master">
          <strong>{show}</strong>
          <Toggle label={show} checked={data.enabled} onChange={master} disabled={busy} />
        </div>
        <h3>{ru ? "Встроенные плагины" : "Built-in plugins"}
          <span>{ru ? "В меню" : "In menu"} · {active}/3</span>
        </h3>
        <div className="pc-group">{rows(false)}</div>
        <h3>{ru ? "Локальные плагины" : "Local plugins"}</h3>
        <div className="pc-group">
          {rows(true)}
          <button type="button" className="pc-row pc-open" onClick={folder} disabled={busy} aria-label={open}>
            <PluginIcon kind="folder" />{open}<span aria-hidden="true">›</span>
          </button>
        </div>
        <p>{ru ? "Добавьте в папку файл JSON формата Dock4Win v1. Плагины показывают текст и не запускают код."
          : "Add a Dock4Win v1 JSON file to this folder. Plugins display text without running code."}</p>
        <LocalGuide ru={ru} />
      </>}
    </section>
  );
}
