// Simulated handles test pre-allocation guards; real OPFS is a separate gate.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';
import {webcrypto} from 'node:crypto';
const source=await readFile(new URL('../ocs-electrical-project.js',import.meta.url),'utf8');
async function fixture(size,actual=size){
  const calls={buffers:0,storage:0,sql:0,options:[]};
  const handle={async getDirectoryHandle(_name,options){calls.options.push(options);return handle;},async getFileHandle(){return {async getFile(){return {size,async arrayBuffer(){calls.buffers++;return new Uint8Array(actual).buffer;}};}};}};
  const context=vm.createContext({navigator:{storage:{async getDirectory(){calls.storage++;return handle;}}},Uint8Array,TextEncoder,structuredClone,crypto:webcrypto});
  context.testDatabase={async open(){calls.sql++;throw new Error('bounded raw reads must not open SQLite');}};
  const dependency=new vm.SourceTextModule('export const ElectricalDatabase=globalThis.testDatabase;',{context});
  const module=new vm.SourceTextModule(source,{context});await module.link(()=>dependency);await module.evaluate();
  return {calls,read:(max_bytes,path='sheets/ação.dwg')=>module.namespace.projectRequest({op:'read_limited',manifest:'opfs/plant/project.ocep',path,max_bytes}),hash:max_bytes=>module.namespace.projectRequest({op:'hash_limited',manifest:'opfs/plant/project.ocep',path:'sheets/ação.dwg',max_bytes})};
}
test('exact budget succeeds without SQL or writable handles',async()=>{
  const api=await fixture(16);assert.equal((await api.read(16)).length,16);assert.equal(api.calls.buffers,1);assert.equal(api.calls.sql,0);assert.ok(api.calls.options.every(options=>options.create===false));
});
test('oversized source is rejected before arrayBuffer allocation',async()=>{
  const api=await fixture(17);await assert.rejects(api.read(16),/byte budget/);assert.equal(api.calls.buffers,0);assert.equal(api.calls.sql,0);
});
test('invalid budgets are rejected before touching OPFS',async()=>{
  const api=await fixture(1);for(const limit of [-1,NaN,Infinity,1.5,64*1024*1024+1])await assert.rejects(api.read(limit),/byte budget/);assert.equal(api.calls.storage,0);assert.equal(api.calls.buffers,0);
});
test('unexpected oversized materialized result is rejected explicitly',async()=>{
  const api=await fixture(16,17);await assert.rejects(api.read(16),/byte budget/);assert.equal(api.calls.buffers,1);
});
test('bounded reads retain traversal validation and queued errors do not poison following reads',async()=>{
  const api=await fixture(1);await assert.rejects(api.read(1,'../outside.dwg'),/Unsafe project path/);assert.equal(api.calls.storage,0);assert.equal((await api.read(1)).length,1);assert.equal(api.calls.sql,0);
});
test('digest revalidation rejects file growth before materializing bytes',async()=>{
 const over=await fixture(17);await assert.rejects(over.hash(16),/byte budget/);assert.equal(over.calls.buffers,0);
 const exact=await fixture(16);assert.equal(await exact.hash(16),'374708fff7719dd5979ec875d56cd2286f6d3cf7ec317a3b25632aab28ec37bb');assert.equal(exact.calls.buffers,1);assert.equal(exact.calls.sql,0);
});
