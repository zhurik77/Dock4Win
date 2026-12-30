import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { runInThisContext } from 'node:vm';
import { fileURLToPath } from 'node:url';
import { transformWithEsbuild } from 'vite';
import { renderToStaticMarkup } from "react-dom/server";

const require = createRequire(import.meta.url);
const file = new URL("../src/Spectrum.tsx",import.meta.url);
const {code} = await transformWithEsbuild(readFileSync(file,"utf8"),"Spectrum.tsx",{format:"cjs",jsx:"automatic"});
const load=runInThisContext("(function(require,module,exports){" + code + "\n})",{filename:fileURLToPath(file)});
function instance(mocks={}) {
  const mod={exports:{}};
  load(id=>mocks[id]??require(id),mod,mod.exports);
  return mod.exports;
}
const {reading,styleName,Trace} = instance();
const silence=Array(24).fill(0);
test("stable silence backs off, active sound resumes, hidden panels stop IPC",async t=>{
  const prior={window:globalThis.window,document:globalThis.document};
  const page=new EventTarget();
  page.hidden=false;
  const jobs=new Map(),painted=[];
  let release, sequence=0, calls=0, sound=false;
  globalThis.document=page;
  globalThis.window={localStorage:{getItem:()=>null},matchMedia:()=>({matches:false}),
    setTimeout(cb,ms){jobs.set(++sequence,{cb,ms});return sequence;},
    clearTimeout(id){jobs.delete(id);}};
  t.after(()=>{release?.();Object.assign(globalThis,prior);});
  const {Spectrum}=instance({
    react:{...require("react"),useState:init=>[typeof init==="function"?init():init,v=>painted.push(v)],useEffect:cb=>{release=cb();}},
    "@tauri-apps/api/core":{invoke:async()=>{calls++;return {status:"ready",bands:sound?silence.map(()=>4):[...silence]};}},
  });
  Spectrum({ru:false,children:null});
  await new Promise(resolve=>setImmediate(resolve));
  const step=async()=>{
    assert.equal(jobs.size,1);
    const [[id,job]]=[...jobs];
    jobs.delete(id);
    await job.cb();
    return job.ms;
  };
  for(let i=0;i<10;i++) await step();
  assert.equal(painted.length,1,"do not redraw identical snapshots");
  assert.ok((await step())>=100);
  sound=true;
  await step();
  assert.equal(await step(),34);
  assert.equal(painted.length,2);
  page.hidden=true;page.dispatchEvent(new Event("visibilitychange"));
  assert.equal(jobs.size,0);
  const before=calls;
  page.hidden=false;page.dispatchEvent(new Event("visibilitychange"));
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(calls,before+1);
  release();
  assert.equal(jobs.size,0);
  page.dispatchEvent(new Event("visibilitychange"));
  assert.equal(calls,before+1);
});
test('accepts only a well formed acoustic snapshot',()=>{
  const ready={status:'ready',bands:silence};
  assert.deepEqual(reading(ready),ready);
  for(const entry of [null,undefined,{},[],{status:'other'}, {...ready,bands:[33]},...[-1,256,1.3,NaN,"2"].map(n=>({...ready,bands:[n,...silence.slice(1)]}))]){
    assert.equal(reading(entry).status,'unavailable');
  }
  assert.equal(reading({status:'off',bands:silence}).status,'off');
});
test('all views work at zero and maximum, no synthetic movement',()=>{
  assert.equal(styleName("__proto__"),"bars");
  for (const style of ['bars','ribbon','mirror']) {
    assert.equal(styleName(style),style);
    const render=bands=>renderToStaticMarkup(Trace({style,bands}));
    const silent=render(silence);
    assert.equal(silent,render(silence));
    assert.doesNotMatch(silent,/NaN|Infinity|undefined|<animate/);
    const sample=render(silence.map((_,i)=>i===8?255:50));
    assert.notEqual(sample,silent);
    if(style==='bars') assert.equal((sample.match(/<rect /g)||[]).length,24);
  }
});
test('the panel stops polling when disposed, even after an outstanding IPC',async t=>{
  const timers=[],states=[],calls=[];
  let dispose,finish;
  const prior=globalThis.window;
  globalThis.window={localStorage:{getItem:()=>null,setItem(){}},
    matchMedia:()=>({matches:false}),setTimeout:cb=>timers.push(cb),clearTimeout:()=>timers.pop()};
  t.after(()=>{globalThis.window=prior;});
  const ui=instance({
    react:{...require("react"),useState:init=>[typeof init==="function"?init():init,v=>states.push(v)],useEffect:cb=>{dispose=cb();}},
    "@tauri-apps/api/core":{invoke:cmd=>{calls.push(cmd);return new Promise(done=>{finish=done;});}},
  });
  const node=ui.Spectrum({ru:true,children:null});
  assert.ok(node);
  assert.deepEqual(calls,['spectrum_frame']);
  finish({status:'ready',bands:silence});
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(timers.length,1);
  timers.shift()();
  const before=states.length;
  dispose();
  finish({status:'ready',bands:silence});
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(timers.length,0);
  assert.equal(states.length,before);
});
