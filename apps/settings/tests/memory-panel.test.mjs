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
async function component(name) {
  const filename = fileURLToPath(new URL("../src/" + name + ".tsx", import.meta.url));
  const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
    format: "cjs", jsx: "automatic",
  });
  return runInThisContext("(function(require,module,exports){" + code + "\n})", { filename });
}
const load = await component("MemoryPanel");

function* elements(node) {
  if (Array.isArray(node)) {
    for (const child of node) yield* elements(child);
  } else if (React.isValidElement(node)) {
    yield node;
    yield* elements(typeof node.type === "function" ? node.type(node.props) : node.props.children);
  } else if (typeof node === "string" || typeof node === "number") yield node;
}

// Keep native responses under test control, including requests completing after unmount.
function fixture(t, replies, ru = false, loader = load, history) {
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
  loader(id => imports[id] ?? require(id), mod, mod.exports);
  function render() {
    index = 0;
    tree = [...elements((mod.exports.MemoryPanel ?? mod.exports.WinRustTools)({ ru, cpu: 0, ram: null, history }))];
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
      const button = buttons().find(b => label.test(b["aria-label"] ?? b.children));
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
  for (const action of [/Startup apps/, /Task Manager/]) {
    panel.click(action);
    await panel.settle();
  }
  assert.deepEqual(panel.calls, [["memory_snapshot", undefined], ["memory_tool", { tool: "startup" }],
    ["memory_tool", { tool: "manager" }]]);
  panel.click(/Memory/);
  assert.doesNotMatch(panel.text(), /Application\.exe/);
});

test("bad snapshots offer a retry and Windows Task Manager stays available with WinRust", async t => {
  const panel = fixture(t, [{ ...sample, availableMib: -1 }, { ...sample, winrustInstalled: true },
    new Error("sensitive path")], true);
  panel.click(/Память/);
  await panel.settle();
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /Application\.exe/);
  panel.click(/Обновить/);
  await panel.settle();
  assert.match(panel.text(), /Доступно.*ГиБ/);
  assert.doesNotMatch(panel.text(), /WinRust/);
  panel.click(/Диспетчер задач/);
  await panel.settle();
  assert.deepEqual(panel.calls.at(-1), ["memory_tool", { tool:"manager" }]);
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /sensitive path/);
});

test("WinRust shows installed tools without sampling memory or opening programs", async t => {
  const panel = fixture(t, [{explorer:true,search:true,manager:true}, null, null, null],
    true, await component("WinRustTools"));
  await panel.settle();
  assert.deepEqual(panel.calls, [["winrust_status", undefined]]);
  assert.match(panel.text(), /WinRust.*Установлено/);
  for (const label of [/Проводник/, /Поиск/, /Диспетчер задач/]) {
    panel.click(label);
    await panel.settle();
  }
  assert.deepEqual(panel.calls.slice(1), ["explorer","search","winrust"].map(tool => ["memory_tool", {tool}]));
});

test("the manager-only profile has a single task manager action", async t => {
  const panel = fixture(t, [{explorer:false,search:false,manager:true},null],
    true, await component("WinRustTools"));
  await panel.settle();
  assert.doesNotMatch(panel.text(), /Проводник|Поиск|1\/3|GitHub/);
  panel.click(/Диспетчер задач/);
  await panel.settle();
  assert.deepEqual(panel.calls.at(-1), ["memory_tool", {tool:"winrust"}]);
});

test("missing and partial WinRust installs have distinct help and disabled actions", async t => {
  const tools = await component("WinRustTools");
  const panel = fixture(t, [{explorer:false,search:true,manager:false},new Error("private"),null], false, tools);
  await panel.settle();
  assert.ok(panel.find(n => n.props["data-winrust"] === "explorer").disabled);
  assert.ok(panel.find(n => n.props["data-winrust"] === "winrust").disabled);
  panel.click(/Search/);
  await panel.settle();
  assert.ok(panel.find(n => n.props.role === "alert"));
  assert.doesNotMatch(panel.text(), /private/);
  panel.click(/GitHub/);
  await panel.settle();
  assert.deepEqual(panel.calls.at(-1), ["memory_tool", {tool:"about"}]);
  for (const reply of [null, {explorer:"true",search:true,manager:true}, new Error("private")]) {
    const failed = fixture(t, [reply], true, tools);
    await failed.settle();
    assert.ok(failed.find(n => n.props.role === "alert"));
    assert.ok(failed.find(n => n.props["data-winrust"] === "search").disabled);
    assert.doesNotMatch(failed.text(), /private/);
  }
});

test("a late WinRust probe cannot update an unmounted control center", async t => {
  const late = Promise.withResolvers();
  const panel = fixture(t, [late.promise], false, await component("WinRustTools"));
  panel.stop();
  late.resolve({explorer:true,search:true,manager:true});
  await panel.settle();
});

test("the history charts skip unavailable points and show the actual sample count", t => {
  const history = [{cpu:42,ram:null},{cpu:0,ram:100}];
  const panel = fixture(t, [], false, load, history);
  assert.match(panel.text(), /Samples.*2/);
  assert.equal(panel.find(n => n.type === "rect").x,281);
  assert.equal(panel.find(n => n.type === "rect" && n.props.y === 0).x,291);
  assert.equal(panel.find(n => n.type === "rect" && n.props.y === 100).x,291);
  assert.equal(panel.calls.length,0);
});

test("an absent WinRust installation offers help and a fresh probe", async t => {
  const panel = fixture(t, [{explorer:false, manager:false, search:false},
    {explorer:true, manager:true, search:true}], false, await component("WinRustTools"));
  await panel.settle();
  assert.match(panel.text(), /Not installed/);
  assert.ok(panel.find(n => n.props["data-winrust"] === "explorer").disabled);
  panel.click(/Check again/);
  await panel.settle();
  assert.match(panel.text(), /Installed/);
  assert.equal(panel.find(n => n.props["data-winrust"] === "explorer").disabled, false);
  assert.deepEqual(panel.calls, [["winrust_status",undefined],["winrust_status",undefined]]);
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
