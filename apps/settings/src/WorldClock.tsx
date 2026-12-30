import { memo, useLayoutEffect, useRef } from "react";

// Only these identifiers can reach Intl. Labels never come from local storage.
const cities = {
  UTC: ["UTC", "UTC"],
  "Europe/Kaliningrad": ["Kaliningrad", "Калининград"],
  "Europe/Moscow": ["Moscow", "Москва"],
  "Europe/Samara": ["Samara", "Самара"],
  "Asia/Yekaterinburg": ["Yekaterinburg", "Екатеринбург"],
  "Asia/Omsk": ["Omsk", "Омск"],
  "Asia/Novosibirsk": ["Novosibirsk", "Новосибирск"],
  "Asia/Irkutsk": ["Irkutsk", "Иркутск"],
  "Asia/Yakutsk": ["Yakutsk", "Якутск"],
  "Asia/Vladivostok": ["Vladivostok", "Владивосток"],
  "Asia/Magadan": ["Magadan", "Магадан"],
  "Asia/Kamchatka": ["Kamchatka", "Камчатка"],
  "Europe/London": ["London", "Лондон"],
  "Europe/Berlin": ["Berlin", "Берлин"],
  "Europe/Paris": ["Paris", "Париж"],
  "Europe/Warsaw": ["Warsaw", "Варшава"],
  "Europe/Istanbul": ["Istanbul", "Стамбул"],
  "Asia/Tbilisi": ["Tbilisi", "Тбилиси"],
  "Asia/Yerevan": ["Yerevan", "Ереван"],
  "Asia/Dubai": ["Dubai", "Дубай"],
  "Asia/Almaty": ["Almaty", "Алматы"],
  "Asia/Tashkent": ["Tashkent", "Ташкент"],
  "Asia/Kolkata": ["Delhi", "Дели"],
  "Asia/Kathmandu": ["Kathmandu", "Катманду"],
  "Asia/Bangkok": ["Bangkok", "Бангкок"],
  "Asia/Singapore": ["Singapore", "Сингапур"],
  "Asia/Shanghai": ["Shanghai", "Шанхай"],
  "Asia/Hong_Kong": ["Hong Kong", "Гонконг"],
  "Asia/Seoul": ["Seoul", "Сеул"],
  "Asia/Tokyo": ["Tokyo", "Токио"],
  "Australia/Sydney": ["Sydney", "Сидней"],
  "Pacific/Auckland": ["Auckland", "Окленд"],
  "Pacific/Honolulu": ["Honolulu", "Гонолулу"],
  "America/Los_Angeles": ["Los Angeles", "Лос-Анджелес"],
  "America/Denver": ["Denver", "Денвер"],
  "America/Chicago": ["Chicago", "Чикаго"],
  "America/New_York": ["New York", "Нью-Йорк"],
  "America/Toronto": ["Toronto", "Торонто"],
  "America/St_Johns": ["St. John’s", "Сент-Джонс"],
  "America/Sao_Paulo": ["São Paulo", "Сан-Паулу"],
  "Africa/Cairo": ["Cairo", "Каир"],
  "Africa/Johannesburg": ["Johannesburg", "Йоханнесбург"],
} as const;

type Zone = keyof typeof cities;
export type WorldPrefs = { enabled: boolean; zones: readonly Zone[] };
export const defaultZones: readonly Zone[] = ["America/New_York", "Europe/London", "Asia/Tokyo"];
const maxCities = 3;
const ids = Object.keys(cities) as Zone[];
const valid = (value: unknown): value is Zone => typeof value === "string" && Object.hasOwn(cities, value);

export function worldSettings(raw: unknown): WorldPrefs | undefined {
  if (!raw || typeof raw !== "object" || !("enabled" in raw) || typeof raw.enabled !== "boolean") return;
  const input = "zones" in raw && Array.isArray(raw.zones) ? raw.zones.slice(0, 16) : [];
  const zones = [...new Set<Zone>(input.filter(valid))].slice(0, maxCities);
  return { enabled: raw.enabled, zones: zones.length ? zones : defaultZones };
}

export function changeZone(zones: readonly Zone[], index: number, value: string): readonly Zone[] {
  if (!Number.isInteger(index) || index < 0 || index >= maxCities || index > zones.length) return zones;
  if (value === "" && zones.length > 1) return zones.filter((_, i) => i !== index);
  if (!valid(value) || zones.includes(value)) return zones;
  return [...zones.slice(0, index), value, ...zones.slice(index + 1)];
}

const formatters = new Map<Zone, Intl.DateTimeFormat>();
function formatter(zone: Zone) {
  const cached = formatters.get(zone);
  if (cached) return cached;
  const fmt = new Intl.DateTimeFormat("en-US", {
    timeZone: zone, year: "numeric", month: "numeric", day: "numeric",
    hour: "2-digit", minute: "2-digit", hourCycle: "h23",
  });
  formatters.set(zone, fmt);
  return fmt;
}

const digits = (n: number) => String(n).padStart(2, "0");

// Both dates are represented as UTC midnights so a 23/25-hour local day
// cannot change the relative date. Offsets are for this instant, not Jan 1.
export function cityTime(zone: Zone, epoch: number, localDay: number, ru: boolean) {
  const values = Object.fromEntries(formatter(zone).formatToParts(epoch)
    .map(({ type, value }) => [type, Number(value)]));
  const { year, month, day, hour, minute } = values;
  const date = Date.UTC(year, month - 1, day);
  const delta = (date - localDay) / 86400000;
  const labels = ru ? ["Вчера", "Сегодня", "Завтра"] : ["Yesterday", "Today", "Tomorrow"];
  const minutes = date / 60000 + hour * 60 + minute - Math.floor(epoch / 60000);
  const abs = Math.abs(minutes);
  const offset = "UTC" + (minutes < 0 ? "−" : "+") + Math.floor(abs / 60)
    + (abs % 60 ? ":" + digits(abs % 60) : "");
  const relative = labels[delta + 1] ?? (delta > 0 ? "+" : "−") + Math.abs(delta) + (ru ? " дн." : " days");
  return { hour, minute, time: digits(hour) + ":" + digits(minute), day: relative, offset };
}

function Dial({ hour, minute }: { hour: number; minute: number }) {
  const night = hour < 6 || hour >= 18;
  return <svg width="48" height="48" viewBox="0 0 48 48" aria-hidden="true"
    color={night ? "#fff" : "#121724"} stroke="currentColor">
    <circle cx="24" cy="24" r="23" fill={night ? "#14161c" : "#fff"} strokeOpacity=".22"/>
    <circle cx="24" cy="24" r="19" fill="none" pathLength="12" strokeDasharray=".13 .87"
      strokeDashoffset=".065" strokeWidth="3" opacity=".7"/>
    <path d="M24 25V13" transform={"rotate(" + (hour * 30 + minute / 2) + " 24 24)"} strokeWidth="3" strokeLinecap="round"/>
    <path d="M24 25V8" transform={"rotate(" + minute * 6 + " 24 24)"} strokeWidth="2" strokeLinecap="round"/>
    <circle cx="24" cy="24" r="2" fill="#ff9f0a" stroke="none"/>
  </svg>;
}

type Props = { zones: readonly Zone[]; ru: boolean };
export const WorldClock = memo(function WorldClock({ zones, ru, minute, localDay }: Props & {
  minute: number; localDay: number;
}) {
  return <section className="nc-card nc-world" data-glass="" aria-label={ru ? "Мировые часы" : "World Clock"}>
    {zones.map(zone => {
      const name = cities[zone][ru ? 1 : 0];
      const value = cityTime(zone, minute * 60000, localDay, ru);
      return <div key={zone}>
        <Dial hour={value.hour} minute={value.minute}/>
        <strong title={name}>{name}</strong>
        <time>{value.time}</time>
        <small>{value.day}</small>
        <small>{value.offset}</small>
      </div>;
    })}
  </section>;
});

const ZoneOptions = memo(function ZoneOptions({ zones, ru, current }: Props & { current: string }) {
  return <>
    {!current && <option value="">+</option>}
    {ids.filter(id => id === current || !zones.includes(id)).map(id =>
      <option value={id} key={id}>{cities[id][ru ? 1 : 0]}</option>)}
    {current && zones.length > 1 && <option value="">{ru ? "Убрать город" : "Remove city"}</option>}
  </>;
});

export function WorldEditor({ zones, ru, onChange }: Props & { onChange: (zones: readonly Zone[]) => void }) {
  const editor = useRef<HTMLDivElement>(null);
  // On narrow screens each new clock adds a row above the picker. Keep its
  // controls clear of the fixed toolbar, without scrolling on metrics ticks.
  useLayoutEffect(() => {
    editor.current?.scrollIntoView({ block: "nearest" });
  }, [zones]);
  const add = ru ? "Добавить город" : "Add city";
  const rows = zones.length < maxCities ? [...zones, ""] : zones;
  return <div className="nc-world-editor" role="group" data-glass="" ref={editor}
    aria-label={ru ? "Мировые часы" : "World Clock"}>
    {rows.map((zone, i) => <label key={i}>
      <span>{zone ? (ru ? "Город " : "City ") + (i + 1) : add}</span>
      <select value={zone} onChange={event => onChange(changeZone(zones, i, event.currentTarget.value))}>
        <ZoneOptions zones={zones} current={zone} ru={ru}/>
      </select>
    </label>)}
  </div>;
}
