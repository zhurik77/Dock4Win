import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";
import * as React from "react";
import * as memory from "../src/memory.ts";

const require = createRequire(import.meta.url);
const filename = fileURLToPath(new URL("../src/MemoryPanel.tsx", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const load = runInThisContext("(function(require,module,exports){" + code + "\n})", { filename });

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
  const slots = [], effects = [], calls = [];
  let index, tree, stopped = false, writesAfterStop = 0;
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
  const imports = { react: hooks, "./memory": memory, "@tauri-apps/api/core": core };
  load(id => imports[id] ?? require(id), mod, mod.exports);
  function render() {
    index = 0;
    tree = [...elements(mod.exports.MemoryPanel({ ru, cpu: 0, ram: null }))];
    for (const run of effects.splice(0)) run();
  }
  function stop() {
    if (stopped) return;
    stopped = true;
    slots.forEach(slot => slot?.cleanup?.());
  }
  t.after(() => {
    stop();
    assert.equal(writesAfterStop, 0);
  });
  const nodes = () => tree.filter(React.isValidElement);
  const buttons = () => nodes().filter(n => n.type === "button").map(n => n.props);
  render();
  return {
    calls, stop, buttons,
    find: match => nodes().find(match)?.props,

    text: () => tree.filter(item => !React.isValidElement(item)).join(" "),
    async settle() {
      await new Promise(resolve => setImmediate(resolve));
      if (!stopped) render();
    },
    click(label) {
      const button = buttons().find(b => label.test(b.children));
      assert.ok(button, "Missing " + label);
      assert.ok(!button.disabled);
      button.onClick();
      render();
    },
  };
}

const sample = { totalMib: 16384, availableMib: 1024, dockPrivateMib: 125,
  winrustInstalled: false, top: [{ name: "Application.exe", privateMib: 300 }] };

test("memory is sampled on demand and the collapsed panel forgets process data", async t => {
  const panel = fixture(t, [sample, null, null, null]);
  assert.equal(panel.calls.length, 0);
  assert.equal(panel.find(n => n.type === "meter").value, 0);
  assert.match(panel.text(), /—/);
  panel.click(/Memory/);
  assert.equal(panel.find(n => n.props.className === "mem-detail")["aria-busy"], true);
  await panel.settle();
  assert.match(panel.text(), /125 MiB.*Application\.exe/);
  for (const action of [/Startup apps/, /Task Manager/, /WinRust/]) {
    panel.click(action);
    await panel.settle();
  }
  assert.deepEqual(panel.calls, [["memory_snapshot", undefined], ["memory_tool", { tool: "startup" }],
    ["memory_tool", { tool: "manager" }], ["memory_tool", { tool: "about" }]]);
  panel.click(/Memory/);
  assert.doesNotMatch(panel.text(), /Application\.exe/);
});

test("bad snapshots offer a retry and WinRust can open only as an explicit action", async t => {
  const panel = fixture(t, [{ ...sample, availableMib: -1 }, { ...sample, winrustInstalled: true },
    new Error("sensitive path")], true);
  panel.click(/Память/);
  await panel.settle();
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /Application\.exe/);
  panel.click(/Обновить/);
  await panel.settle();
  assert.match(panel.text(), /Доступно.*ГиБ/);
  assert.doesNotMatch(panel.text(), /Диспетчер задач/);
  panel.click(/WinRust/);
  await panel.settle();
  assert.deepEqual(panel.calls.at(-1), ["memory_tool", { tool:"winrust" }]);
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /sensitive path/);
});

test("failed refresh clears the old process list", async t => {
  const panel = fixture(t, [sample, new Error("unavailable")]);
  panel.click(/Memory/);
  await panel.settle();
  assert.match(panel.text(), /Application\.exe/);
  panel.click(/Refresh/);
  await panel.settle();
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /Application\.exe/);
});

test("a late memory read cannot replace a newer snapshot or update a closed panel", async t => {
  const first = Promise.withResolvers(), last = Promise.withResolvers();
  const panel = fixture(t, [first.promise, { ...sample, top: [] }, last.promise]);
  panel.click(/Memory/);
  panel.click(/Memory/);
  panel.click(/Memory/);
  await panel.settle();
  first.resolve(sample);
  await panel.settle();
  assert.doesNotMatch(panel.text(), /Application\.exe/);
  panel.click(/Refresh/);
  panel.stop();
  last.reject(new Error("cancelled"));
  await panel.settle();
});
