import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";
import * as React from "react";

const require = createRequire(import.meta.url);
const filename = fileURLToPath(new URL("../src/Connections.tsx", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const load = runInThisContext("(function(require,module,exports,window){" + code + "\n})", { filename });

const networks = [
  {id:"a".repeat(64), name:"Office", connected:true, quality:100, saved:true},
  {id:"b".repeat(64), name:"Studio", connected:false, quality:72, saved:true},
  {id:"c".repeat(64), name:"Guest", connected:false, quality:24, saved:false},
];
const devices = [
  {id:"0fe21491-d4f2-4c7f-aa41-276c2a8ffcb0", name:"Mouse", connected:true, paired:true, canConnect:false, canPair:false},
  {id:"4a5b886e-804d-4abe-8a77-dc1cd2a8a141", name:"Headphones", connected:false, paired:true, canConnect:true, canPair:false},
  {id:"7c594ef4-d992-423d-90da-db6cef879610", name:"Keyboard", connected:false, paired:false, canConnect:false, canPair:true},
  {id:"bd9af6b2-b6d1-4482-b6a4-383a8d62c24f", name:"Phone", connected:false, paired:true, canConnect:false, canPair:false},
];

function* elements(node) {
  if (Array.isArray(node)) {
    for (const child of node) yield* elements(child);
  } else if (React.isValidElement(node)) {
    yield node;
    yield* elements(typeof node.type === "function" ? node.type(node.props) : node.props.children);
  } else if (typeof node === "string" || typeof node === "number") yield node;
}

// Use the real click handlers but never touch Windows radios or nearby devices.
function fixture(t, kind, {ru = false, initial = true, overrides = {}} = {}) {
  const slots = [], calls = [], effects = [];
  const timers = new Map();
  const window = {
    setTimeout(cb, delay) { timers.set(cb,delay); return cb; },
    clearTimeout(cb) { timers.delete(cb); },
  };
  let index, tree, stopped = false, lateWrites = 0, back = 0, enabled = initial;
  const hooks = {
    ...React,
    useState(initialValue) {
      const key = index++;
      if (!(key in slots)) slots[key] = typeof initialValue === "function" ? initialValue() : initialValue;
      return [slots[key], value => {
        if (stopped) lateWrites++;
        slots[key] = typeof value === "function" ? value(slots[key]) : value;
      }];
    },
    useRef(initialValue) { return slots[index++] ??= {current:initialValue}; },
    useEffect(effect, deps) {
      const key = index++, last = slots[key];
      if (last && deps?.every((d, i) => Object.is(d, last.deps[i]))) return;
      effects.push(() => {
        last?.cleanup?.();
        slots[key] = {deps, cleanup:effect()};
      });
    },
  };
  const core = { async invoke(cmd, args) {
    calls.push([cmd,args]);
    if (Object.hasOwn(overrides, cmd)) return overrides[cmd](args);
    switch (cmd) {
      case "radio_state":
        if (args.enabled !== null) enabled = args.enabled;
        return enabled;
      case "wifi_networks": return structuredClone(networks);
      case "bluetooth_devices": return structuredClone(devices.filter(row => row.paired || args.discover));
      case "wifi_join": case "bluetooth_action": case "center_action": return;
      default: throw Error("Unexpected native command: " + cmd);
    }
  }};
  const mod = {exports:{}};
  load(id => id === "react" ? hooks : id === "@tauri-apps/api/core" ? core : require(id), mod, mod.exports, window);
  function render() {
    index = 0;
    tree = [...elements(mod.exports.Connections({kind, ru, back:() => { back++; }}))];
    for (const run of effects.splice(0)) run();
  }
  function stop() {
    if (stopped) return;
    stopped = true;
    slots.forEach(slot => slot?.cleanup?.());
  }
  t.after(() => { stop(); assert.equal(lateWrites, 0); assert.equal(timers.size, 0); });
  const all = (key, value) => tree.filter(n => n?.props?.[key] === value).map(n => n.props);
  async function settle() {
    await new Promise(resolve => setImmediate(resolve));
    if (!stopped) render();
  }
  async function click(key, value) {
    const buttons = all(key,value);
    assert.equal(buttons.length, 1, key + "=" + value);
    assert.ok(!buttons[0].disabled);
    buttons[0].onClick();
    render();
    await settle();
  }
  async function advance(delay) {
    assert.deepEqual([...timers.values()], [delay]);
    const [cb] = timers.keys();
    timers.delete(cb);
    cb();
    await settle();
  }
  render();
  return { calls, settle, stop, all, click, advance, action: name => click("data-action",name),
    back: () => back, text: () => tree.filter(n => !React.isValidElement(n)).join(" ") };
}

test("Wi-Fi opens read-only, only an explicit click joins a saved disconnected network", async t => {
  const panel = fixture(t,"wifi");
  await panel.settle();
  assert.deepEqual(panel.calls, [
    ["radio_state",{kind:"wifi", enabled:null}], ["wifi_networks",undefined],
  ]);
  for (const item of networks) assert.ok(panel.text().includes(item.name));
  await panel.click("data-join","wifi");
  assert.deepEqual(panel.calls.filter(([cmd]) => cmd === "wifi_join"), [["wifi_join",{id:networks[1].id}]]);
  assert.ok(panel.all("data-join","wifi")[0].disabled);
  await panel.advance(2800);
  assert.equal(panel.calls.at(-1)[0],"wifi_networks");
  await panel.action("back");
  assert.equal(panel.back(),1);
});

test("Bluetooth discovery is manual and only a pairable device receives a pairing request", async t => {
  const panel = fixture(t,"bluetooth",{ru:true});
  await panel.settle();
  assert.deepEqual(panel.calls, [
    ["radio_state",{kind:"bluetooth", enabled:null}], ["bluetooth_devices",{discover:false}],
  ]);
  assert.equal(panel.all("data-join","pair").length,0);
  await panel.action("discover");
  assert.deepEqual(panel.calls.at(-1), ["bluetooth_devices",{discover:true}]);
  assert.ok(!panel.calls.some(([cmd]) => cmd === "bluetooth_action"));
  await panel.click("data-join","pair");
  assert.deepEqual(panel.calls.filter(([cmd]) => cmd === "bluetooth_action"),
    [["bluetooth_action",{id:devices[2].id,action:"pair"}]]);
  await panel.advance(1200);
  assert.deepEqual(panel.calls.at(-1), ["bluetooth_devices",{discover:false}]);
});

test("paired reconnectable devices require a deliberate connection request", async t => {
  const panel = fixture(t,"bluetooth");
  await panel.settle();
  assert.match(panel.text(),/up to 60/);
  await panel.click("data-join","connect");
  assert.equal(panel.all("data-native",true).length,0);
  assert.deepEqual(panel.calls.filter(([cmd]) => cmd === "bluetooth_action"),
    [["bluetooth_action",{id:devices[1].id,action:"connect"}]]);
});

test("ordinary reads and manual discovery do not suppress dismissal, pairing does until it resolves", async t => {
  const read = Promise.withResolvers(), scan = Promise.withResolvers(), pair = Promise.withResolvers();
  const panel = fixture(t,"bluetooth",{ru:true,overrides:{
    bluetooth_devices:({discover}) => discover ? scan.promise : read.promise,
    bluetooth_action:() => pair.promise,
  }});
  const native=()=>panel.all("data-native",true).length;
  await panel.settle();
  assert.equal(native(),0);
  read.resolve(devices.filter(d => d.paired));
  await panel.settle();
  assert.match(panel.text(),/до 60/);
  await panel.action("discover");
  assert.equal(native(),0);
  scan.resolve(devices);
  await panel.settle();
  await panel.click("data-join","pair");
  assert.equal(native(),1);
  pair.resolve();
  await panel.settle();
  assert.equal(native(),0);
});

test("a radio write protects its consent prompt, not the following network query", async t => {
  const gate = Promise.withResolvers(), scan = Promise.withResolvers();
  const panel = fixture(t,"wifi",{overrides:{
    radio_state:({enabled}) => enabled === null ? false : gate.promise,
    wifi_networks:() => scan.promise,
  }});
  await panel.settle();
  await panel.click("role","switch");
  assert.equal(panel.all("data-native",true).length,1);
  gate.resolve(true);
  await panel.settle();
  assert.equal(panel.all("data-native",true).length,0);
  scan.resolve(networks);
  await panel.settle();
  await panel.click("data-join","wifi");
  assert.equal(panel.all("data-native",true).length,0);
});

test("a disabled radio is not scanned, turning it off again requires confirmation", async t => {
  for (const kind of ["wifi","bluetooth"]) {
    const panel = fixture(t,kind,{initial:false});
    await panel.settle();
    assert.deepEqual(panel.calls, [["radio_state",{kind,enabled:null}]]);
    await panel.click("role","switch");
    assert.deepEqual(panel.calls[1], ["radio_state",{kind,enabled:true}]);
    const before = panel.calls.length;
    await panel.click("role","switch");
    assert.equal(panel.calls.length,before);
    await panel.action("confirm");
    assert.deepEqual(panel.calls[before], ["radio_state",{kind,enabled:false}]);
  }
});

test("unknown radio state allows reads without guessing which adapter to change", async t => {
  for (const kind of ["wifi","bluetooth"]) {
    const panel = fixture(t,kind,{initial:null});
    await panel.settle();
    assert.ok(panel.all("role","switch").every(button => button.disabled));
    const read = kind === "wifi" ? ["wifi_networks",undefined] : ["bluetooth_devices",{discover:false}];
    assert.deepEqual(panel.calls, [["radio_state",{kind,enabled:null}],read]);
  }
});

test("connected and unsupported devices offer no automatic pairing, joining or connecting", async t => {
  const overrides = {
    wifi_networks: () => networks.filter(row => row.connected || !row.saved),
    bluetooth_devices: () => devices.filter(row => row.connected || !row.canConnect && !row.canPair),
  };
  for (const kind of ["wifi","bluetooth"]) {
    const panel = fixture(t,kind,{overrides});
    await panel.settle();
    for (const join of ["pair","connect","wifi"]) assert.equal(panel.all("data-join",join).length,0);
    assert.equal(panel.calls.length,2);
    await panel.click("children","Windows ↗");
    assert.deepEqual(panel.calls.at(-1),["center_action",{action:kind === "wifi" ? "network" : "bluetooth"}]);
  }
});

test("unmounting during a native read ignores a late result or rejection", async t => {
  for (const failed of [false,true]) {
    const {promise,resolve,reject} = Promise.withResolvers();
    const panel = fixture(t,"wifi",{overrides:{wifi_networks:() => promise}});
    await panel.settle();
    assert.equal(panel.calls.at(-1)[0],"wifi_networks");
    panel.stop();
    if (failed) reject(Error("cancelled"));
    else resolve(networks);
    await panel.settle();
  }
});

test("declining confirmation never disables a radio; denied writes are reported safely", async t => {
  for (const kind of ["wifi","bluetooth"]) {
    const panel = fixture(t,kind,{ru:true,overrides:{radio_state:({enabled}) => {
      if (enabled !== null) throw Error("permission: private device name");
      return true;
    }}});
    await panel.settle();
    await panel.click("role","switch");
    await panel.click("children","Отмена");
    assert.equal(panel.calls.length,2);
    assert.equal(panel.all("data-action","confirm").length,0);
    await panel.click("role","switch");
    await panel.action("confirm");
    assert.equal(panel.all("role","alert").length,1);
    assert.doesNotMatch(panel.text(),/private device name/);
    assert.equal(panel.all("role","switch").length,0);
  }
});

test("Wi-Fi permission failure explains location access and refresh can recover", async t => {
  let blocked = true;
  const panel = fixture(t,"wifi",{overrides:{
    radio_state:() => { throw Error("unavailable"); },
    wifi_networks:() => { if (blocked) throw Error("wifi-permission"); return []; },
  }});
  await panel.settle();
  assert.match(panel.text(),/location permission/);
  blocked = false;
  await panel.action("refresh");
  assert.equal(panel.all("role","alert").length,0);
  assert.match(panel.text(),/No networks/);
});

test("failed pairing clears the pending state and failed Settings navigation is safe", async t => {
  const panel = fixture(t,"bluetooth",{overrides:{
    bluetooth_action:() => { throw Error("permission"); },
    center_action:() => { throw Error("private path"); },
  }});
  await panel.settle();
  await panel.action("discover");
  await panel.click("data-join","pair");
  assert.match(panel.text(),/Windows denied/);
  assert.equal(panel.all("data-join","pair")[0].disabled,false);
  await panel.click("className","conn-settings");
  assert.match(panel.text(),/Could not complete/);
  assert.doesNotMatch(panel.text(),/private path/);
});

test("closing before startup or between radio and list reads starts no discovery", async t => {
  const early = fixture(t,"bluetooth");
  early.stop();
  await early.settle();
  assert.deepEqual(early.calls,[]);
  const {promise,resolve} = Promise.withResolvers();
  const late = fixture(t,"bluetooth",{overrides:{radio_state:() => promise}});
  await late.settle();
  late.stop();
  resolve(true);
  await late.settle();
  assert.deepEqual(late.calls,[["radio_state",{kind:"bluetooth",enabled:null}]]);
});
