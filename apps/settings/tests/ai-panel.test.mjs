import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";
import * as React from "react";
import * as aiStatus from "../src/aiStatus.ts";

const require = createRequire(import.meta.url);
const filename = fileURLToPath(new URL("../src/AiPanel.tsx", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const load = runInThisContext("(function(require,module,exports,window,document){" + code + "\n})", { filename });

function* elements(node) {
  if (Array.isArray(node)) {
    for (const child of node) yield* elements(child);
  } else if (React.isValidElement(node)) {
    yield node;
    yield* elements(typeof node.type === "function" ? node.type(node.props) : node.props.children);
  } else if (typeof node === "string" || typeof node === "number") yield node;
}

// Keep native responses under test control, including requests completing after unmount.
function fixture(t, replies, ru = false) {
  const slots = [], effects = [], calls = [], timers = new Map(), listeners = new Map();
  let index, tree, stopped = false, writesAfterStop = 0;
  const window = {
    setInterval(fn, ms) { timers.set(fn, ms); return fn; },
    clearInterval(fn) { timers.delete(fn); },
  };
  const document = {
    hidden: false,
    addEventListener(type, fn) { listeners.set(type, fn); },
    removeEventListener(type, fn) { if (listeners.get(type) === fn) listeners.delete(type); },
  };
  const hooks = {
    ...React,
    useState(initial) {
      const key = index++;
      if (!(key in slots)) slots[key] = typeof initial === "function" ? initial() : initial;
      return [slots[key], value => {
        if (stopped) writesAfterStop++;
        slots[key] = typeof value === "function" ? value(slots[key]) : value;
      }];
    },
    useRef(value) { return slots[index++] ??= { current: value }; },
    useEffect(effect, deps) {
      const key = index++, last = slots[key];
      if (last && deps?.every((d, i) => Object.is(d, last.deps[i]))) return;
      effects.push(() => {
        last?.cleanup?.();
        slots[key] = { deps, cleanup: effect() };
      });
    },
  };
  const core = { async invoke(cmd, args) {
    const reply = replies[calls.length];
    calls.push([cmd, args]);
    if (reply instanceof Error) throw reply;
    return reply;
  }};
  const mod = { exports: {} };
  const imports = { react: hooks, "./aiStatus": aiStatus, "@tauri-apps/api/core": core };
  load(id => imports[id] ?? require(id), mod, mod.exports, window, document);
  function render() {
    index = 0;
    tree = [...elements(mod.exports.AiPanel({ ru, settings: () => calls.push(["settings"]) }))];
    for (const run of effects.splice(0)) run();
  }
  function stop() {
    if (stopped) return;
    stopped = true;
    slots.forEach(slot => slot?.cleanup?.());
  }
  t.after(() => {
    stop();
    assert.equal(listeners.size, 0);
    assert.equal(timers.size, 0);
    assert.equal(writesAfterStop, 0);
  });
  const nodes = () => tree.filter(React.isValidElement);
  const buttons = () => nodes().filter(n => n.type === "button").map(n => n.props);
  render();
  render(); // Commit the initial busy state before resolving the first request.
  return {
    calls, stop, document, listeners, timers, buttons,
    byRole: role => nodes().filter(n => n.props.role === role).map(n => n.props),
    levels: () => nodes().map(n => n.props["data-level"]).filter(Boolean),
    text: () => tree.filter(item => !React.isValidElement(item)).join(" "),
    async settle() {
      await new Promise(resolve => setImmediate(resolve));
      if (!stopped) render();
    },
    click(label) {
      const button = buttons().find(b => label.test(b["aria-label"] ?? b.children));
      assert.ok(button, "Missing " + label);
      assert.ok(!button.disabled);
      button.onClick();
      render();
    },
  };
}

const empty = { observedAt: null, limits: [], sessionTokens: null };
const disabled = { ...empty, state: "disabled", reason: "codex", consented: false };
const unavailable = { ...empty, state: "unavailable", reason: null, consented: true };
const now = Math.floor(Date.now() / 1000);
const quota = { windowMinutes: 300, resetsAt: now + 1800, usedPercent: 0 };
const ready = { state: "ready", reason: null, consented: true, sessionTokens: 12345, observedAt: now,
  limits: [quota, { windowMinutes: 10080, resetsAt: null, usedPercent: 97 }] };

test("local statistics are opt-in and missing data can be turned off", async t => {
  const panel = fixture(t, [disabled, unavailable, disabled]);
  assert.match(panel.text(), /Reading/);
  assert.ok(panel.buttons().every(b => b.disabled));
  await panel.settle();
  assert.deepEqual(panel.calls, [["ai_status", undefined]]);
  assert.match(panel.text(), /works locally.*Network.*separate/);
  panel.click(/Turn on/);
  assert.ok(panel.buttons().every(b => b.disabled));
  await panel.settle();
  assert.match(panel.text(), /24 hours/);
  assert.equal(panel.byRole("meter").length, 0);
  panel.click(/Turn off/);
  await panel.settle();
  assert.deepEqual(panel.calls.slice(1), [
    ["set_local_codex", { enabled: true }], ["set_local_codex", { enabled: false }],
  ]);
  assert.match(panel.text(), /Turn on/);
});

test("plugins off opens Settings without asking for consent or enabling anything", async t => {
  const panel = fixture(t, [{ ...disabled, reason: "plugins" }], true);
  await panel.settle();
  assert.match(panel.text(), /плагин/i);
  assert.doesNotMatch(panel.text(), /Отключить/);
  panel.click(/Настройки/);
  assert.deepEqual(panel.calls, [["ai_status", undefined], ["settings"]]);
});

test("a previous local consent can still be revoked while plugins are off", async t => {
  const off = { ...disabled, reason: "plugins" };
  const panel = fixture(t, [{ ...off, consented: true }, off]);
  await panel.settle();
  panel.click(/Turn off/);
  await panel.settle();
  assert.deepEqual(panel.calls.at(-1), ["set_local_codex", { enabled: false }]);
  assert.doesNotMatch(panel.text(), /Turn off|Turn on/);
  assert.match(panel.text(), /Settings/);
});

test("denied toggle and malformed responses show a safe error and can be retried", async t => {
  const panel = fixture(t, [disabled, new Error("private-path"), { ...ready, limits: [{}] }, unavailable], true);
  await panel.settle();
  assert.match(panel.text(), /локально.*Сетевой.*отдельно/);
  panel.click(/Включить/);
  await panel.settle();
  assert.equal(panel.byRole("alert").length, 1);
  assert.doesNotMatch(panel.text(), /private-path/);
  assert.deepEqual(panel.calls.at(-1), ["set_local_codex", { enabled: true }]);
  panel.click(/Обновить/);
  await panel.settle();
  assert.equal(panel.byRole("alert").length, 1);
  panel.click(/Обновить/);
  await panel.settle();
  assert.equal(panel.byRole("alert").length, 0);
  assert.match(panel.text(), /сутки/);
});

test("quota meters distinguish zero from missing data and mark stale readings", async t => {
  const panel = fixture(t, [ready, { ...ready, state: "stale", observedAt: now - 3600, sessionTokens: null,
    limits: [{ ...quota, usedPercent: 81 }] }, { ...ready, limits: [] }]);
  await panel.settle();
  assert.deepEqual(panel.levels(), ["normal", "critical"]);
  assert.deepEqual(panel.byRole("meter").map(n => n["aria-valuenow"]), [0, 97]);
  assert.match(panel.text(), /12,345/);
  assert.match(panel.text(), /No reset time/);
  panel.click(/Refresh/);
  await panel.settle();
  assert.deepEqual(panel.levels(), ["warning"]);
  assert.ok(panel.byRole("status")[0]["data-stale"]);
  assert.match(panel.text(), /Stale.*—/);
  panel.click(/Refresh/);
  await panel.settle();
  assert.match(panel.text(), /did not report quota/);
  assert.equal(panel.byRole("meter").length, 0);
});

test("hidden panels skip automatic refresh, visible panels refresh once per minute", async t => {
  const panel = fixture(t, [ready, { ...ready, limits: [] }, { ...ready, state: "stale", observedAt: now - 3600 }], true);
  await panel.settle();
  assert.deepEqual([...panel.timers.values()], [60_000]);
  const tick = () => [...panel.timers.keys()][0]();
  panel.document.hidden = true;
  panel.listeners.get("visibilitychange")();
  tick();
  assert.equal(panel.calls.length, 1);
  panel.document.hidden = false;
  panel.listeners.get("visibilitychange")();
  await panel.settle();
  assert.match(panel.text(), /не передал данные о лимитах/);
  tick();
  await panel.settle();
  assert.deepEqual(panel.calls.map(([cmd]) => cmd), ["ai_status", "ai_status", "ai_status"]);
  assert.match(panel.text(), /Устарело.*Осталось/);
});

test("late success and failure after cleanup never update unmounted state", async t => {
  for (const fail of [false, true]) {
    const { promise, resolve, reject } = Promise.withResolvers();
    const panel = fixture(t, [promise]);
    panel.stop();
    if (fail) reject(new Error("cancelled"));
    else resolve(ready);
    await panel.settle();
  }
});
