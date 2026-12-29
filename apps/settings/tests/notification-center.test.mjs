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
const require = createRequire(filename);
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
