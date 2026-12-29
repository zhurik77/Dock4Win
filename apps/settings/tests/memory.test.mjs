import test from "node:test";
import assert from "node:assert/strict";
import { parseMemory, formatMib, level } from "../src/memory.ts";
const sample={totalMib:16384, availableMib:512, dockPrivateMib:170, top:[{name:"Example.exe",privateMib:20}],winrustInstalled:false};

test("distinguish private bytes from physical availability, keep genuine zero",()=>{
  assert.equal(parseMemory(sample).availableMib,512);
  assert.equal(parseMemory({...sample,availableMib:0}).availableMib,0);
  assert.equal(formatMib(1536,false),"1.5 GiB");
  assert.equal(formatMib(512,true),"512 МиБ");
  assert.equal(level(0),"0%");
  assert.equal(level(null),"—");
  assert.equal(level(101),"—");
});
test("reject malformed data and paths, never accept a binary from the webview",()=>{
  for (const bad of [null, {},{...sample,totalMib:0},{...sample,availableMib:16385},
    {...sample,winrustInstalled:"C:\\test"},{...sample,dockPrivateMib:-1},{...sample,top:[{}]},
    {...sample,top:Array(6).fill(sample.top[0])},{...sample,top:[{name:"C:\\app.exe",privateMib:8}]}]) {
    assert.throws(()=>parseMemory(bad));
  }
  assert.deepEqual(parseMemory({...sample,path:'ignore'}),sample);
});
