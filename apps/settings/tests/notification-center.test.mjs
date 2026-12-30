import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { runInThisContext } from "node:vm";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { transformWithEsbuild } from "vite";

const filename = fileURLToPath(new URL("../src/NotificationCenter.tsx", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const module = { exports: {} };
const load = runInThisContext("(function(require,module,exports,window,document){" + code + "\n})", { filename });
const nativeRequire = createRequire(filename);
const worldFile = fileURLToPath(new URL("../src/WorldClock.tsx", import.meta.url));
const worldCode = await transformWithEsbuild(readFileSync(worldFile, "utf8"), worldFile, {
  format: "cjs", jsx: "automatic",
});
const world = { exports: {} };
runInThisContext("(function(require,module,exports){" + worldCode.code + "\n})", { filename: worldFile })
  (nativeRequire, world, world.exports);
const require = id => id === "./WorldClock" ? world.exports : nativeRequire(id);
load(require, module, module.exports);
const { monthGrid, widgetSettings, alertEvents, NotificationCenter } = module.exports;

test("local and UTC clocks use 24-hour time even at midnight", () => {
  const { time } = module.exports;
  assert.equal(time(new Date("2026-03-01T00:07:45Z"),true), "00:07");
  assert.equal(time(new Date(2026, 2, 1, 0, 9)), "00:09");
  assert.equal(time(new Date(2026, 2, 1, 23, 58)), "23:58");
});

test("calendar dates start on Monday and cover leap months and year changes", () => {
  const leap = monthGrid(new Date(2024, 1, 21));
  assert.deepEqual(leap.slice(0, 5), [null, null, null, 1, 2]);
  assert.equal(leap.filter(Boolean).length, 29);
  assert.equal(monthGrid(new Date(2024, 0, 1))[0], 1);
  assert.equal(monthGrid(new Date(2024, -1, 1))[34], 31);
  assert.equal(monthGrid(new Date(2026, 2, 1))[36], 31);
});

test("only known widget switches are restored, never notification content", () => {
  const defaults = { calendar: true, clock: true, system: true, utc: false };
  for (const raw of [null, "null", "{}", "bad", "[]", '{"clock":"false"}']) {
    assert.deepEqual(widgetSettings(raw), defaults);
  }
  assert.deepEqual(widgetSettings('{"system":false,"utc":true,"title":"private"}'),
    { ...defaults, system: false, utc: true });
});

test("world clock is opt-in and accepts only distinct known zones, preserving them when off", () => {
  const loadWorld = world => widgetSettings(JSON.stringify({ world })).world;
  for (const invalid of [7, null, {}, { enabled: "yes" }, "Europe/London"]) {
    assert.equal(loadWorld(invalid), undefined);
  }
  const zones = ["UTC", "Asia/Tokyo", "Asia/Kathmandu"];
  for (const enabled of [true, false]) {
    assert.deepEqual(loadWorld({ enabled, zones: ["__proto__", null, "Unknown", "UTC", ...zones, "Europe/London"] }),
      { enabled, zones });
  }
  assert.deepEqual(loadWorld({ enabled: true, zones: [] }).zones, world.exports.defaultZones);
  assert.deepEqual(loadWorld({ enabled: true, zones: null }).zones, world.exports.defaultZones);
});

test("world clock accounts for DST, year boundaries, midnight and fractional offsets", () => {
  const { cityTime } = world.exports;
  const stamp = (zone, iso, localDay = iso.slice(0, 10), ru = false) =>
    cityTime(zone, Date.parse(iso), Date.parse(localDay), ru);
  assert.deepEqual(stamp("America/New_York", "2026-03-08T06:59:37Z"),
    { hour: 1, minute: 59, time: "01:59", day: "Today", offset: "UTC−5" });
  assert.deepEqual(stamp("America/New_York", "2026-03-08T07:00:00Z"),
    { hour: 3, minute: 0, time: "03:00", day: "Today", offset: "UTC−4" });
  assert.deepEqual(stamp("Asia/Kathmandu", "2026-12-31T18:15:00Z", "2026-12-31", true),
    { hour: 0, minute: 0, time: "00:00", day: "Завтра", offset: "UTC+5:45" });
  assert.equal(stamp("UTC", "2026-12-31T23:59:00Z", "2027-01-01", true).day, "Вчера");
  assert.equal(stamp("Europe/London", "2026-10-25T00:30:00Z").offset, "UTC+1");
  assert.equal(stamp("Europe/London", "2026-10-25T01:30:00Z").offset, "UTC+0");
  assert.equal(stamp("America/St_Johns", "2026-01-05T05:30:00Z").offset, "UTC−3:30");
  assert.equal(stamp("Pacific/Honolulu", "2026-01-01T10:00:00Z", "2026-01-02").day, "Yesterday");
  assert.equal(stamp("Pacific/Auckland", "2026-01-01T11:30:00Z", "2025-12-31").day, "+2 days");
});

test("world clock builds formatters lazily and reuses them across DST changes", () => {
  const instance = { exports: {} };
  const constructed = [];
  const intl = { DateTimeFormat: class extends Intl.DateTimeFormat {
    constructor(language, options) {
      constructed.push(options.timeZone);
      super(language, options);
    }
  }};
  runInThisContext("(function(require,module,exports,Intl){" + worldCode.code + "\n})")
    (nativeRequire, instance, instance.exports, intl);
  assert.deepEqual(constructed, []);
  const { cityTime } = instance.exports;
  for (const epoch of [Date.parse("2026-01-01"), Date.parse("2026-07-01")]) {
    for (const ru of [true, false]) {
      cityTime("America/New_York", epoch, epoch, ru);
      cityTime("UTC", epoch, epoch, ru);
    }
  }
  assert.deepEqual(constructed, ["America/New_York", "UTC"]);
});

test("clock selection allows one to three zones with no duplicates, gaps or invalid values", () => {
  const { changeZone } = world.exports;
  const one = Object.freeze(["UTC"]);
  const three = Object.freeze(["UTC", "Asia/Tokyo", "Europe/London"]);
  assert.deepEqual(changeZone(one, 1, "Asia/Tokyo"), three.slice(0, 2));
  assert.deepEqual(changeZone(three, 1, ""), ["UTC", "Europe/London"]);
  assert.deepEqual(changeZone(three, 2, "Europe/Moscow"), ["UTC", "Asia/Tokyo", "Europe/Moscow"]);
  for (const [index, value] of [[-1,"Asia/Tokyo"],[0,""],[0,"fake"],[1,"UTC"],[2,"Europe/London"]]) {
    assert.deepEqual(changeZone(one, index, value), one);
  }
  assert.deepEqual(changeZone(three, 3, "Europe/Moscow"), three);
});

test("world clock markup is localized and its editor only offers available choices", () => {
  const { WorldClock, WorldEditor } = world.exports;
  const zones = ["Europe/Moscow", "Asia/Tokyo"];
  const minute = Date.parse("2026-01-01T22:17:00Z") / 60000;
  const localDay = Date.parse("2026-01-01");
  const render = ru => renderToStaticMarkup(createElement(WorldClock, { zones, ru, minute, localDay }));
  assert.match(render(true), /Мировые часы.*Москва.*01:17.*Завтра.*UTC\+3.*Токио.*07:17/);
  assert.match(render(false), /World Clock.*Moscow.*Tomorrow.*Tokyo/);
  const edit = zones => renderToStaticMarkup(createElement(WorldEditor, { zones, ru: false, onChange() {} }));
  assert.match(edit(zones), /City 1.*City 2.*Add city/);
  assert.equal(edit(zones).match(/value="Asia\/Tokyo"/g)?.length, 1);
  assert.doesNotMatch(edit([...zones, "UTC"]), /Add city/);
  assert.doesNotMatch(edit(["UTC"]), /Remove city/);
});

const quiet = { cpu: 2, ram: 42, battery: 84, plugins: [], down: "0", up: "0" };
test("live alerts reflect only real active conditions and preserve their start time", () => {
  const unknown = { ...quiet, cpu: null, ram: null, battery: null };
  assert.deepEqual(alertEvents(unknown, [], 1), []);
  const hot = { ...quiet, cpu: 95, ram: 91, battery: 10 };
  const raised = alertEvents(hot, [], 2);
  assert.deepEqual(raised.map(event => event.id).sort(), ["battery", "cpu", "ram"]);
  const sustained = alertEvents({ ...hot, cpu: 96, battery: 30 }, raised, 3);
  assert.equal(sustained.length, 2);
  assert.ok(sustained.every(event => event.at === 2));
  assert.equal(sustained.find(event => event.id === "cpu").value, 96);
  assert.deepEqual(alertEvents(quiet, sustained, 4), []);
  assert.ok(alertEvents(hot, [], 5).every(event => event.at === 5));
});

test("plugin alerts track count changes without treating ticking UTC as a new event", () => {
  const active = { ...quiet, plugins: ["UTC 22:41"] };
  assert.deepEqual(alertEvents(active, [], 10), []);
  const first = alertEvents(active, [], 11, 0);
  assert.deepEqual(first, [{ id: "plugins", at: 11, value: 1 }]);
  const tick = { ...active, plugins: ["UTC 22:42"] };
  assert.deepEqual(alertEvents(tick, first, 12, 1), first);
  assert.deepEqual(alertEvents(quiet, first, 13, 1), [{ id: "plugins", at: 13, value: 0 }]);
});

test("network alerts distinguish disconnected, local-only and airplane mode from online", () => {
  for (const network of ["offline", "local", "airplane"]) {
    const lost = alertEvents({ ...quiet, network }, [], 1);
    assert.deepEqual(lost.map(event => event.id), [network]);
    assert.deepEqual(alertEvents({ ...quiet, network: "Wi-Fi" }, lost, 2), []);
  }
});

test("local dismissal only covers the current set, never future notifications or their text", () => {
  const { noticeKey, hideNotices } = module.exports;
  const system = { id: 8, at: 133, title: "sensitive title" };
  const alert = { id: "cpu", at: 138 };
  const hidden = Object.freeze(["8-131"]);
  const next = hideNotices(hidden, [system, alert, system]);
  assert.deepEqual(next, ["8-131", "8-133", "cpu-138"]);
  assert.ok(!next.includes(noticeKey({ ...system, at: 140 })));
  assert.ok(!JSON.stringify(next).includes("sensitive"));
  const many = Array.from({length: 80}, (_, id) => ({ id, at: 140 }));
  const bounded = hideNotices(next, many);
  assert.equal(bounded.length, 40);
  assert.equal(bounded.at(-1), "79-140");
});

test("notification center renders localized, operable widgets before native data arrives", () => {
  const html = ru => renderToStaticMarkup(createElement(NotificationCenter, { ru, close() {} }));
  const russian = html(true);
  for (const label of ["Уведомления Windows", "Предыдущий месяц", "Сегодня", "Следующий месяц", "UTC", "Изменить"]) {
    assert.ok(russian.includes(label), label);
  }
  assert.equal(russian.match(/aria-current="date"/g)?.length, 1);
  assert.match(html(false), /Windows notifications/);
  assert.match(html(false), /Next month/);
  assert.match(html(false), /class="nc-card nc-clock"[^>]*aria-pressed="false"/);
  assert.ok(russian.indexOf("nc-events") < russian.indexOf("nc-widgets"));
  assert.ok(russian.indexOf("nc-widgets") < russian.indexOf("nc-footer"));
  assert.match(russian, /Изменить виджеты/);
  assert.equal((russian.match(/data-glass=""/g) ?? []).length, 6);
});

test("notification preview uses extra vertical room without changing short panels", () => {
  const { previewCount } = module.exports;
  for (const height of [0, 480, 630, undefined, NaN]) assert.equal(previewCount(height), 2);
  assert.ok(previewCount(900) > 2);
  assert.ok(previewCount(1340) > previewCount(900));
  assert.ok(previewCount(1340) < 10);
});

test("the compact notification stack keeps the newest two messages and expands on demand", () => {
  const { EventList } = module.exports;
  const now = new Date();
  const notices = [2,0,1,3].map(id => ({
    id, at: now.getTime() - id * 60000, title: "message " + id, app: "Inbox", body: "<private>",
  }));
  const props = { ru:false, now, notices, alerts:[] };
  const html = renderToStaticMarkup(createElement(EventList, props));
  assert.equal((html.match(/<article/g) ?? []).length, 2);
  assert.match(html, /message 0.*message 1.*Show more/);
  assert.doesNotMatch(html, /message 2|<private>/);
  assert.match(html, /aria-expanded="false"/);
  assert.equal((html.match(/data-glass=""/g) ?? []).length, 4);
  assert.deepEqual(notices.map(row => row.id), [2,0,1,3]);
});

test("editing from the footer reveals its detached controls and only stores widget choices", () => {
  const saved = [], state = [];
  let slot;
  const hooks = {
    useState(initial) {
      const i = slot++;
      if (!(i in state)) state[i] = typeof initial === "function" ? initial() : initial;
      return [state[i], value => { state[i] = value; }];
    },
    useEffect() {},
  };
  const instance = { exports: {} };
  const localStorage = { getItem: () => null, setItem: (_, text) => saved.push(JSON.parse(text)) };
  load(id => id === "react" ? hooks : require(id), instance, instance.exports, {localStorage});
  const render = () => {
    slot = 0;
    return instance.exports.NotificationCenter({ru:false, close() {}}).props.children;
  };
  const edit = () => render().find(node => node?.props?.className === "nc-footer").props.children[1].props;
  const editor = () => render().find(node => node?.props?.className === "nc-editor");
  assert.equal(edit()["aria-expanded"],false);
  edit().onClick();
  const group = editor();
  const scrolled = [];
  group.props.ref({ scrollIntoView: options => scrolled.push(options) });
  assert.deepEqual(scrolled, [{ block:"nearest" }]);
  assert.ok(group.props.children.every(child => child.props["data-glass"] === ""));
  group.props.children[1].props.onClick();
  assert.deepEqual(saved, [{ calendar:true, clock:false, system:true, utc:false }]);
  editor().props.children[3].props.onClick();
  assert.deepEqual(saved.at(-1).world, { enabled: true, zones: world.exports.defaultZones });
  const cities = () => render().find(node => node?.type === world.exports.WorldEditor);
  cities().props.onChange(["Europe/London", "UTC"]);
  editor().props.children[3].props.onClick();
  assert.equal(cities(), undefined);
  assert.deepEqual(saved.at(-1).world, { enabled: false, zones: ["Europe/London", "UTC"] });
  editor().props.children[3].props.onClick();
  assert.deepEqual(cities().props.zones, ["Europe/London", "UTC"]);
  edit().onClick();
  assert.equal(editor(), undefined);
});

test("focus and visibility share one feed and stop both timers while the panel is hidden", async () => {
  const calls = [], timers = new Map(), events = new Map();
  const target = {
    addEventListener(name, fn) { events.set(name, fn); },
    removeEventListener(name) { events.delete(name); },
  };
  const document = { ...target, hasFocus: () => true, hidden: true };
  const window = {
    ...target,
    setTimeout(fn, delay) { timers.set(delay, fn); return delay; },
    clearTimeout(id) { timers.delete(id); },
  };
  let start;
  const react = {
    useState(initial) { return [typeof initial === "function" ? initial() : initial, () => {}]; },
    useEffect(effect) { start = effect; },
  };
  const core = { async invoke(cmd) { calls.push(cmd); return cmd === "center_snapshot" ? quiet : []; } };
  const instance = { exports: {} };
  load(id => id === "react" ? react : id === "@tauri-apps/api/core" ? core : require(id),
    instance, instance.exports, window, document);
  instance.exports.NotificationCenter({ ru: false, close() {} });
  const stop = start();
  assert.deepEqual(calls, []);
  document.hidden = false;
  events.get("visibilitychange")();
  events.get("focus")();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(calls, ["center_snapshot", "center_notices"]);
  assert.deepEqual([...timers.keys()].sort((a, b) => a - b), [3000, 15000]);
  events.get("blur")();
  assert.equal(timers.size, 0);
  events.get("focus")();
  stop();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(calls.length, 4);
  assert.equal(events.size, 0);
  assert.equal(timers.size, 0);
});
