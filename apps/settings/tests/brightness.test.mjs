import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";
import { renderToStaticMarkup } from "react-dom/server";

const require = createRequire(import.meta.url);
const filename = fileURLToPath(new URL("../src/Brightness.tsx", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const load = runInThisContext("(function(require,module,exports,window){" + code + "\n})", { filename });

function fixture(t, replies, ru = false) {
  const slots = [], calls = [], mod = {exports:{}};
  let index, timer, cleanup, stopped = false, lateWrites = 0, opened = 0;
  const hooks = {
    useState(initial) {
      const key = index++;
      if (!(key in slots)) slots[key] = initial;
      return [slots[key], value => { if (stopped) lateWrites++; slots[key] = value; }];
    },
    useRef(initial) { return slots[index++] ??= {current:initial}; },
    useEffect(effect) { cleanup ??= effect(); },
  };
  const window = {
    setTimeout(fn, delay) { assert.equal(delay, 80); timer = fn; return 1; },
    clearTimeout() { timer = undefined; },
  };
  const core = { async invoke(cmd, args) {
    const reply = replies[calls.length];
    calls.push([cmd, args]);
    if (reply instanceof Error) throw reply;
    return reply;
  }};
  load(id => id === "react" ? hooks : id === "@tauri-apps/api/core" ? core : require(id), mod, mod.exports, window);
  const render = () => {
    index = 0;
    return mod.exports.Brightness({ ru, settings: () => { opened++; } });
  };
  const stop = () => { if (!stopped) cleanup(); stopped = true; };
  t.after(() => { stop(); assert.equal(timer, undefined); assert.equal(lateWrites, 0); });
  render();
  return {
    calls, stop, render, opened: () => opened, start: () => timer(),
    slider: () => render().props.children[1].props.children[1].props,
    html: () => renderToStaticMarkup(render()),
  };
}

const event = valueAsNumber => ({currentTarget:{valueAsNumber}});
const settle = () => new Promise(resolve => setImmediate(resolve));

test("brightness reads once after opening, commits only at the end of a drag or keyboard edit", async t => {
  const panel = fixture(t, [0, 60, 74, 100, 91], true);
  assert.match(panel.html(), /Настройки экрана/);
  assert.deepEqual(panel.calls, []);
  panel.start();
  assert.match(panel.html(), /…/);
  await settle();
  assert.equal(panel.slider().value, 0);
  assert.match(panel.html(), /Яркость экрана/);
  panel.slider().onPointerUp(event(33));
  for (const [action, value] of [["onPointerUp",61],["onKeyUp",74],["onBlur",100]]) {
    panel.slider().onChange(event(value));
    assert.equal(panel.slider().value, value);
    panel.slider()[action](event(value));
    assert.equal(panel.slider().disabled, true);
    panel.slider().onBlur(event(value));
    await settle();
    assert.equal(panel.slider().value, value === 61 ? 60 : value);
  }
  panel.slider().onChange(event(42));
  panel.slider().onPointerCancel();
  await settle();
  assert.equal(panel.slider().value, 91);
  assert.deepEqual(panel.calls, [null,61,74,100,null].map(percent => ["center_brightness",{percent}]));
  panel.render().props.children[0].props.children[0].props.onClick();
  assert.equal(panel.opened(), 1);
});

test("unsupported displays, denied calls and invalid readings offer only Display settings", async t => {
  for (const reply of [null, -1, 101, 2.5, "12", new Error("private device ID")]) {
    const panel = fixture(t, [reply]);
    panel.start();
    await settle();
    assert.match(panel.html(), /Display settings/);
    assert.doesNotMatch(panel.html(), /input|private device ID/);
    panel.render().props.onClick();
    assert.equal(panel.opened(), 1);
  }
});

test("closing before the delayed read or while it is pending cancels updates", async t => {
  const early = fixture(t, []);
  early.stop();
  assert.deepEqual(early.calls, []);
  for (const reply of [27, new Error("cancelled")]) {
    const pending = fixture(t, [reply]);
    pending.start();
    pending.stop();
    await settle();
  }
});
