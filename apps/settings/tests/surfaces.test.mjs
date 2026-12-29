import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { transformWithEsbuild } from "vite";

const filename = fileURLToPath(new URL("../src/surfaces.ts", import.meta.url));
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {format:"cjs"});
const args = "require,module,exports,document,window,requestAnimationFrame,cancelAnimationFrame,ResizeObserver,MutationObserver,getComputedStyle";
const load = runInThisContext("(function(" + args + "){" + code + "\n})", { filename });

function fixture({ reject = false, detached = true } = {}) {
  const calls = [], handlers = new Map(), frames = new Set(), observed = new Set();
  const listeners = {
    addEventListener(name, fn) { handlers.set(name, fn); },
    removeEventListener(name, fn) { if (handlers.get(name) === fn) handlers.delete(name); },
  };
  const tiles = [];
  function tile(top, bottom, inside = true, width = 25.25) {
    const left = 5.25;
    return { inside, getBoundingClientRect: () => ({ top, bottom, left, right:left+width, width }) };
  }
  const body = { ...listeners, getBoundingClientRect: () => ({top:20,bottom:120}), contains: t => t.inside };
  const panel = { isConnected:true, querySelector: () => body, querySelectorAll: () => tiles };
  const mod = {exports:{}};
  class Resize {
    constructor(cb) { handlers.set("geometry", cb); }
    observe(target) { observed.add(target); }
    disconnect() { observed.clear(); }
  }
  class Mutations {
    constructor(cb) { handlers.set("children", cb); }
    observe() {}
    disconnect() { handlers.delete("children"); }
  }
  const core = { async invoke(cmd, payload) {
    calls.push([cmd, payload.rects]);
    if (reject) throw Error("not available");
  }};
  load(() => core, mod, mod.exports, {querySelector: () => panel}, {...listeners,devicePixelRatio:2},
    fn => { frames.add(fn); return fn; }, fn => frames.delete(fn), Resize, Mutations, () => ({borderTopLeftRadius:"16px"}));
  const stop = mod.exports.watchSurfaces(detached);
  const flush = () => {
    assert.equal(frames.size, 1);
    const [frame] = frames;
    frames.clear();
    frame();
  };
  return { calls, handlers, observed, frames, tiles, tile, panel, flush, stop };
}

test("the native mask clips scrollable tiles only, skips hidden regions and rounds physical edges", () => {
  const {tile,tiles,handlers,calls,flush,stop} = fixture();
  tiles.push(tile(10,30),tile(90,140),tile(145,160,false),tile(130,150),tile(30,40,true,0));
  handlers.get("scroll")();
  handlers.get("resize")();
  flush();
  assert.deepEqual(calls, [["center_surfaces", [[11,40,50,20,10],[11,180,50,60,25],[11,290,50,30,15]]]]);
  handlers.get("geometry")();
  flush();
  assert.equal(calls.length, 1, "unchanged geometry must not invoke the host again");
  stop();
});

test("text updates are ignored, inserted tiles are tracked and cleanup cancels scheduled work", () => {
  const {tile,tiles,handlers,calls,frames,observed,panel,flush,stop} = fixture();
  flush();
  const mutate = handlers.get("children");
  mutate([{addedNodes:[{nodeType:3}], removedNodes:[]}]);
  assert.equal(frames.size, 0);
  tiles.push(tile(30,50));
  mutate([{addedNodes:[{nodeType:1}], removedNodes:[]}]);
  assert.ok(observed.has(tiles[0]));
  flush();
  assert.equal(calls.length, 2);
  panel.isConnected = false;
  handlers.get("scroll")();
  flush();
  assert.equal(calls.length, 2);
  handlers.get("resize")();
  stop();
  assert.equal(frames.size, 0);
  assert.equal(observed.size, 0);
  for (const key of ["scroll","resize","children"]) assert.ok(!handlers.has(key));
});

test("non-detached pages clear the mask and failed paints fall back only while mounted", async () => {
  const plain = fixture({detached:false});
  assert.deepEqual(plain.calls, [["center_surfaces",[]]]);
  assert.equal(plain.frames.size, 0);
  const live = fixture({reject:true}), closed = fixture({reject:true});
  live.tiles.push(live.tile(24,46));
  live.flush();
  closed.flush();
  closed.stop();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(live.calls[1], ["center_surfaces",[]]);
  assert.equal(closed.calls.length, 1);
  live.stop();
});
