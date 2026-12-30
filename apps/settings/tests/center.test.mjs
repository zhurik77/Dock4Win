import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInThisContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { renderToStaticMarkup } from "react-dom/server";
import { transformWithEsbuild } from "vite";

const require = createRequire(import.meta.url);
const file = new URL("../src/Center.tsx",import.meta.url);
const {code} = await transformWithEsbuild(readFileSync(file,"utf8"),"Center.tsx",{format:"cjs",jsx:"automatic"});
const mod = {exports:{}};
const load=runInThisContext("(function(require,module,exports){" + code + "\n})",{filename:fileURLToPath(file)});
load((id) => id==="./NookModules" ? {NookMedia:"media-panel"} : id==="./MemoryPanel" ? {MemoryPanel:"memory-panel"} :
  id==="./WinRustTools" ? {WinRustTools:"winrust-tools"} :
  id.startsWith(".") || id.startsWith("@tauri") ? {} : require(id),mod,mod.exports);
const { isPage, networkName, level, ControlTiles } = mod.exports;
test("the notch is separate from the center tabs and accepts only known routes",()=>{
  for (const target of ["nook","nook-hover","nook-files","nook-media","nook-ai"]) {
    assert.equal(isPage(target),false);
    assert.equal(mod.exports.isNook(target),true);
  }
  for (const target of ["windows","settings","nook-other",null,["nook"]]) {
    assert.equal(mod.exports.isNook(target),false);
  }
});
test("panel navigation only accepts known targets",()=>{
  for (const page of ["control","notifications","windows","spaces","plugins"]) assert.ok(isPage(page));
  for (const page of ["settings","__proto__","home",null,["control"]]) assert.equal(isPage(page),false);
});
test("no fabricated loading readings and no overflows",()=>{
  assert.equal(level(null),"—");
  assert.equal(level(0),"0%");
  assert.equal(level(100),"100%");
  assert.equal(level(101),"—");
  assert.equal(level(-1),"—");
  assert.equal(level(NaN),"—");
  assert.equal(networkName("offline",true),"Нет сети");
  assert.equal(networkName("Wi-Fi",false),"Wi-Fi");
  assert.equal(networkName("local",false),"Local only");
  assert.equal(networkName("other",true),"—");
});
test("control tiles route to the system and show real, escaped labels",()=>{
  for (const ru of [true,false]){
    const invoked=[];
    const props = {ru, snapshot:{cpu:0,ram:78,down:"220 KB/s",up:"0 KB/s",battery:null,network:"Ethernet",plugins:["UTC 17:05", "<script>"]}, act:(k)=>invoked.push(k)};
    const tree=ControlTiles(props);
    const html=renderToStaticMarkup(tree);
    assert.ok(html.includes("Ethernet") && html.includes("220 KB/s"));
    assert.match(html, /<memory-panel[^>]*ram="78"/);
    assert.match(html, /<media-panel/);
    assert.match(html, /<winrust-tools/);
    assert.match(html, /class="cc-player" data-glass=""/);
    assert.match(html, /class="cc-connectivity" role="group"[^>]+>.*?data-action="network".*?data-action="bluetooth"/);
    assert.ok(!html.includes("<script>"));
    assert.ok(html.includes("UTC 17:05"));
    assert.ok(!renderToStaticMarkup(ControlTiles({...props,snapshot:null})).includes("undefined"));
    function click(n){
      if(Array.isArray(n)) return n.forEach(click);
      if(!n?.props) return;
      if(n.type==="button") n.props.onClick();
      else click(n.props.children);
    }
    click(tree);
    assert.deepEqual(invoked.sort(),["bluetooth","display","focus","network","power","quick"]);
  }
});

function fixture(t) {
  const calls=[], state=[], refs=[], handlers={}, effects=[];
  let index=0, ref=0, refresh;
  const mocks={
    react:{
      ...require("react"),
      useState(initial){
        const i=index++;
        if (!(i in state)) state[i]=initial;
        return [state[i],x=>{state[i]=typeof x==="function"?x(state[i]):x;}];
      },
      useRef(initial){return refs[ref++]??={current:initial};},
      useEffect(cb){effects.push(cb);},
    },
    "@tauri-apps/api/window":{getCurrentWindow:()=>({close:async()=>calls.push(["closed"])})},
    "@tauri-apps/api/event":{listen:async(_,cb)=>{handlers.page=cb;return ()=>delete handlers.page;}},
    "@tauri-apps/api/core":{invoke:async(cmd,args)=>{
      calls.push([cmd,args]);
      switch(cmd){
        case "center_page":return "control";
        case "center_snapshot":return {cpu:51,ram:33,plugins:[],network:"Wi-Fi"};
        case "center_audio":return {percent:args.percent??44,muted:args.toggle};
        case "open_center":case "center_action":return;
        default:throw Error(cmd);
      }
    }},
    "./config":{loadConfig:async()=>({language:"ru"}),logError:()=>assert.fail},
    "./language":{resolveLanguage:lang=>lang},
    "./NotificationCenter":{NotificationCenter:"news"},
    "./Nook":{Nook:"nook"},
    "./brand":{PRODUCT:"Dock4Win",CREDIT:"Powered by MacUniverse IT"},
    "./NookModules":{NookMedia:"media-panel",addNookFiles:async paths=>{calls.push(["shelf",paths]);return true;}},
    "./Brightness":{Brightness:"brightness-control"},
    "./Connections":{Connections:"connections"},
    "@tauri-apps/api/webview":{getCurrentWebview:()=>({onDragDropEvent:async cb=>{
      handlers.drop=cb;
      return ()=>delete handlers.drop;
    }})},
    "./PluginCatalog":{PluginCatalog:"catalog"},
    "./MemoryPanel":{MemoryPanel:"memory-panel"},
    "./WinRustTools":{WinRustTools:"winrust-tools"},
    "./Spaces":{Spaces:"spaces"},
  };
  const globals={window:globalThis.window,document:globalThis.document};
  globalThis.window={
    addEventListener:(name,cb)=>{
      if(name==="blur" && !handlers.centerBlur) handlers.centerBlur=cb;
      handlers[name]=cb;
    },
    removeEventListener:name=>delete handlers[name],
    setTimeout(cb){refresh=cb;return 1;},
    clearTimeout(){refresh=undefined;},
  };
  globalThis.document={
    documentElement:{},hasFocus:()=>true,querySelector:()=>null,
    addEventListener:(name,cb)=>{handlers[name]=cb;},
    removeEventListener:name=>delete handlers[name],
  };
  const module={exports:{}};
  load(id=>mocks[id]??require(id),module,module.exports);
  const cleanup=[];
  t.after(()=>{
    cleanup.forEach(cb=>cb?.());
    for (const [k,v] of Object.entries(globals)) {
      if (v===undefined) delete globalThis[k];
      else globalThis[k]=v;
    }
  });
  function* walk(n){
    if(Array.isArray(n)){for(const child of n) yield* walk(child);return;}
    if(!n?.props)return;
    yield n;
    if(typeof n.type==="function") yield* walk(n.type(n.props));
    else yield* walk(n.props.children);
  }
  const render=()=>{
    index=ref=effects.length=0;
    const nodes=[...walk(module.exports.Center())];
    for(const cb of effects.slice(cleanup.length)) cleanup.push(cb());
    return nodes;
  };
  const settle=async()=>{
    render();
    await new Promise(resolve=>setImmediate(resolve));
    render();
    await new Promise(resolve=>setImmediate(resolve));
  };
  return {calls,handlers,settle,refresh:()=>refresh(),pending:()=>refresh,find:fn=>render().find(fn)?.props};
}

test("the first render stays transparent until the panel route arrives",async t=>{
  const {find,settle}=fixture(t);
  const host=n=>n.props.className==="cc-panel";
  assert.equal(find(host),undefined);
  await settle();
  assert.equal(find(host)["data-page"],"control");
});

test("gaps dismiss a detached panel without closing it on tiles, scroll or other pages",async t=>{
  const {handlers,calls,settle}=fixture(t);
  await settle();
  const closed=()=>calls.filter(([cmd])=>cmd==="closed").length;
  const press=(tile, button=0, pointerType="mouse")=>handlers.pointerdown({
    button,pointerType,target:{closest:selector=>selector==="[data-glass]" && tile}
  });
  let detached=true;
  document.querySelector=selector=>detached && selector.includes("data-page") ? {} : null;
  press(true);
  press(false,2);
  press(false,0,"touch");
  assert.equal(closed(),0);
  press(false);
  assert.equal(closed(),1);
  detached=false;
  press(false);
  assert.equal(closed(),1);
});

test("after a native consent prompt the panel closes only if focus stayed elsewhere",async t=>{
  const {handlers,calls,settle,pending}=fixture(t);
  await settle();
  let prompt=true, focused=false;
  document.hasFocus=()=>focused;
  document.querySelector=selector=>prompt && selector.includes("data-native") ? {} : null;
  const closed=()=>calls.filter(([cmd])=>cmd==="closed").length;
  handlers.centerBlur();
  const first=pending();
  first();
  assert.equal(closed(),0);
  assert.notEqual(pending(),first,"blur must be rechecked once the dialog finishes");
  focused=true;
  prompt=false;
  pending()();
  assert.equal(closed(),0);
  focused=false;
  prompt=true;
  handlers.centerBlur();
  pending()();
  prompt=false;
  pending()();
  assert.equal(closed(),1);
});

test("the shelf opens on request, leaving the notch asks the host to resize",async t=>{
  const {handlers,calls,settle,find}=fixture(t);
  await settle();
  handlers.page({payload:"nook-files"});
  const panel=find(n=>n.type==="nook");
  assert.ok(panel.filesRequest>0);
  handlers.page({payload:"nook-hover"});
  assert.equal(find(n=>n.type==="nook").preview,true);
  handlers.page({payload:"nook-media"});
  const music=find(n=>n.type==="nook");
  assert.equal(music.preview,false);
  assert.ok(music.musicRequest>0);
  assert.equal(music.filesRequest,0);
  handlers.page({payload:"nook-ai"});
  const ai=find(n=>n.type==="nook");
  assert.ok(ai.aiRequest>0);
  assert.equal(ai.musicRequest,0);
  assert.equal(ai.filesRequest,0);
  handlers.page({payload:"nook-ai"});
  assert.equal(find(n=>n.type==="nook").aiRequest,ai.aiRequest+1);
  handlers.page({payload:"nook-media"});
  assert.equal(find(n=>n.type==="nook").aiRequest,0);
  await panel.go("windows");
  assert.deepEqual(calls.at(-1),["open_center",{page:"windows"}]);
  handlers.page({payload:"control"});
  assert.equal(find(n=>n.type==="h1").children,"Пункт управления");
});

test("the switcher refreshes even on repeated navigation, Escape dismisses the panel",async t=>{
  const {handlers,calls,settle,find}=fixture(t);
  await settle();
  assert.equal(find(n=>n.type==="h1").children,"Пункт управления");
  handlers.page({payload:"windows"});
  assert.equal(find(n=>n.type==="spaces").mode,"windows");
  handlers.page({payload:"windows"});
  assert.equal(find(n=>n.props["data-panel"]==="windows")["aria-pressed"],true);
  handlers.page({payload:"bogus"});
  assert.equal(find(n=>n.type==="spaces").mode,"windows");
  find(n=>n.props["data-panel"]==="notifications").onClick();
  assert.equal(find(n=>n.type==="news").ru,true);
  find(n=>n.props["data-panel"]==="plugins").onClick();
  assert.equal(find(n=>n.type==="catalog").ru,true);
  handlers.keydown({key:"Escape",defaultPrevented:true});
  assert.notEqual(calls.at(-1)[0],"closed");
  handlers.keydown({key:"Escape"});
  assert.equal(calls.at(-1)[0],"closed");
});

test("polling reads output and only a committed slider change sets volume",async t=>{
  const {find,calls,settle,refresh}=fixture(t);
  await settle();
  const slider=()=>find(n=>n.type==="input");
  assert.equal(slider().value,44);
  const event={currentTarget:{valueAsNumber:57}};
  slider().onPointerUp(event);
  assert.equal(calls.filter(([cmd])=>cmd==="center_audio").length,1);
  slider().onChange(event);
  await refresh();
  assert.equal(calls.filter(([cmd])=>cmd==="center_audio").length,1,"do not poll through a volume drag");
  assert.equal(slider().value,57);
  assert.equal(slider()["aria-valuetext"],"57%");
  slider().onPointerUp(event);
  await settle();
  assert.deepEqual(calls.at(-1),["center_audio",{percent:57,toggle:false}]);
  await find(n=>n.props["aria-label"]==="Выключить звук").onClick();
  assert.deepEqual(calls.at(-1),["center_audio",{percent:null,toggle:true}]);
  await find(n=>n.props["data-action"]==="display").onClick();
  await settle();
  assert.deepEqual(calls.slice(-2),[["center_action",{action:"display"}],["closed"]]);
});

test("connectivity buttons and bar requests open local panels, with a working return path",async t=>{
  const {handlers,calls,settle,find}=fixture(t);
  await settle();
  find(n=>n.props["data-action"]==="network").onClick();
  const current=()=>find(n=>n.type==="connections");
  assert.equal(current().kind,"wifi");
  current().back();
  find(n=>n.props["data-action"]==="bluetooth").onClick();
  assert.equal(current().kind,"bluetooth");
  handlers.page({payload:"wifi"});
  assert.equal(current().kind,"wifi");
  handlers.page({payload:"control"});
  assert.equal(current(),undefined);
  assert.ok(!calls.some(([cmd])=>cmd==="center_action"));
});

test("the center toolbar wraps, jumps to its ends and leaves modified keys alone",async t=>{
  const {find,settle}=fixture(t);
  await settle();
  const focused=[];
  const names=["control","notifications","windows","spaces","plugins"];
  const buttons=names.map(name=>({focus:()=>focused.push(name)}));
  const send=(current,key,extra={})=>{
    const node=find(n=>n.props["data-panel"]===current);
    let handled=false;
    node.onKeyDown({key,currentTarget:{parentElement:{children:buttons}},preventDefault:()=>{handled=true;},...extra});
    return handled;
  };
  assert.equal(send("control","ArrowLeft"),true);
  assert.equal(find(n=>n.props["data-panel"]==="plugins")["aria-pressed"],true);
  assert.equal(send("plugins","ArrowRight"),true);
  assert.equal(send("control","End"),true);
  assert.equal(send("plugins","Home"),true);
  assert.equal(send("control","ArrowRight",{altKey:true}),false);
  assert.equal(send("control","ArrowDown"),false);
  assert.deepEqual(focused,["plugins","control","plugins","control"]);
});

test("backgrounded Control Center suspends both samplers and immediately refreshes on return",async t=>{
  const {handlers,calls,settle}=fixture(t);
  await settle();
  const reads=()=>calls.filter(([cmd])=>cmd==="center_snapshot"||cmd==="center_audio").length;
  assert.equal(reads(),2);
  document.hidden=true;
  handlers.visibilitychange();
  assert.equal(reads(),2);
  document.hidden=false;
  handlers.visibilitychange();
  await settle();
  assert.equal(reads(),4);
});

test("unknown readings do not announce a measured zero",()=>{
  const tiles=snapshot=>renderToStaticMarkup(ControlTiles({ru:false,snapshot,act(){}}));
  assert.doesNotMatch(tiles(null), /<memory-panel[^>]+(cpu|ram)=/);
  assert.match(tiles({cpu:0,ram:null,plugins:[],network:"offline"}),/<memory-panel[^>]*cpu="0"/);
  assert.match(tiles({cpu:null,ram:null,plugins:[],network:"airplane"}),/data-offline="true"/);
});

test("unchanged polls preserve the previous values and avoid needless rerendering", () => {
  const { sameSnapshot } = mod.exports;
  const before = { cpu:25,ram:79,network:"Wi-Fi",battery:null,up:"1",down:"2",plugins:["a","b"] };
  assert.ok(sameSnapshot(before,structuredClone(before)));
  assert.ok(sameSnapshot(null,null));
  assert.ok(!sameSnapshot(before,null));
  assert.ok(!sameSnapshot(null,before));
  for (const change of [{cpu:1},{ram:1},{battery:0},{up:"0"},{down:"3"},{network:"offline"},
    {plugins:["a"]},{plugins:["b","a"]}]) assert.ok(!sameSnapshot(before,{...before,...change}));
});

test("activity history caps retained samples and never fills in unavailable readings", () => {
  const {recordSample} = mod.exports;
  const first = recordSample([], {cpu:3, ram:null});
  const next = recordSample(first, {cpu:-1, ram:100});
  assert.deepEqual(first, [{cpu:3,ram:null}]);
  assert.deepEqual(next, [...first, {cpu:null,ram:100}]);
  assert.deepEqual(recordSample(next, null).at(-1), {cpu:null,ram:null});
  assert.equal(recordSample(Array(30).fill(first[0]), {cpu:0,ram:0}).length,30);
});
