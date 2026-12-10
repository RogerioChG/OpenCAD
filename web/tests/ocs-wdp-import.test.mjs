// Controlled File/input contract tests, not proof of native browser selection.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';
import {webcrypto} from 'node:crypto';
const source=await readFile(new URL('../ocs-wdp-import.js',import.meta.url),'utf8');
async function setup({capable=true,action='cancel',files=[]}={}) {
  const calls={reads:[],uuid:0,appended:0,removed:0,clicked:0};
  const input={files,handlers:{},addEventListener(type,callback){this.handlers[type]=callback;},click(){calls.clicked++;this.handlers[action]?.();},remove(){calls.removed++;}};
  if(capable){input.webkitdirectory=false;input.oncancel=null;}
  const context=vm.createContext({TextEncoder,Uint8Array,Map,Set,crypto:{subtle:webcrypto.subtle,randomUUID(){return `review-token-${++calls.uuid}`;}},document:{createElement(){return input;},body:{append(){calls.appended++;}}}});
  const module=new vm.SourceTextModule(source,{context});await module.link(()=>{throw new Error('No acquisition dependency allowed');});await module.evaluate();
  const api=module.namespace;
  function file(path,content=[7],options={}){
    return {name:path.split('/').at(-1),webkitRelativePath:path,size:options.size??content.length,async arrayBuffer(){calls.reads.push(path);return options.read?options.read():Uint8Array.from(content).buffer;}};
  }
  return {api,calls,file,input};
}
async function withSelection(f,files,run,selected){
  const selection=await f.api.registerWdpFiles(files,selected);
  try{return await run(selection);}finally{f.api.releaseWdpSources(selection.token);await assert.rejects(f.api.readWdpSource(selection.token,'a.dwg',16),/expired|released/);}
}
test('exact relative paths from WDP subfolder preserve homonyms',async()=>{
  const f=await setup();await withSelection(f,[f.file('root/importação/p.wdp'),f.file('root/importação/a/x.dwg',[1,2]),f.file('root/importação/b/x.dwg',[3,4]),f.file('root/x.dwg',[9])],async s=>{
    assert.equal(s.name,'p');assert.equal(s.wdp_path,'root/importação/p.wdp');
    assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,'a/x.dwg',2)),[1,2]);assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,'b/x.dwg',2)),[3,4]);
    await assert.rejects(f.api.readWdpSource(s.token,'x.dwg',2),/missing/);
    assert.ok(!f.calls.reads.includes('root/x.dwg'),'must not infer basename outside WDP root');
  });
});
test('several WDPs require explicit complete path and name every candidate',async()=>{
  const f=await setup(),files=[f.file('root/a/x.wdp'),f.file('root/b/x.wdp')];
  await assert.rejects(f.api.registerWdpFiles(files),error=>error.message.includes('root/a/x.wdp')&&error.message.includes('root/b/x.wdp'));
  assert.equal(f.calls.uuid,0);assert.equal(f.calls.reads.length,0);
  await assert.rejects(f.api.registerWdpFiles(files,'x.wdp'),/explicitly/);
  await withSelection(f,files,async s=>assert.equal(s.wdp_path,'root/b/x.wdp'),'root/b/x.wdp');
});
test('selection without real relative paths is refused without basename fallback',async()=>{
  const f=await setup();const file=f.file('p.wdp');file.webkitRelativePath='';
  await assert.rejects(f.api.registerWdpFiles([file]),/Unsafe/);assert.equal(f.calls.reads.length,0);assert.equal(f.calls.uuid,0);
});
test('unsupported directory selection fails before click and does not append an input',async()=>{
  const f=await setup({capable:false});await assert.rejects(f.api.pickWdpSources(),/cannot select/);assert.equal(f.calls.clicked,0);assert.equal(f.calls.appended,0);
});
test('picker cancellation removes input without allocating a token',async()=>{
  const f=await setup();assert.equal(await f.api.pickWdpSources(),null);assert.equal(f.calls.clicked,1);assert.equal(f.calls.removed,1);assert.equal(f.calls.uuid,0);
});
test('picker consumes same validated registration and removes input on success',async()=>{
  const f=await setup({action:'change'});f.input.files=[f.file('root/p.wdp'),f.file('root/a.dwg',[1])];
  const s=await f.api.pickWdpSources();try{assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,'a.dwg',1)),[1]);assert.equal(f.calls.removed,1);}finally{f.api.releaseWdpSources(s.token);}
});
test('picker removes input when selection validation rejects multiple WDPs',async()=>{
  const f=await setup({action:'change'});f.input.files=[f.file('root/p.wdp'),f.file('root/q.wdp')];await assert.rejects(f.api.pickWdpSources(),/explicitly/);assert.equal(f.calls.removed,1);assert.equal(f.calls.uuid,0);
});
test('duplicate, case, traversal, prefix and UTF8 length collisions reject before content reads',async()=>{
  for(const paths of [['root/P.wdp','root/p.wdp'],['root/p.wdp','root/a/../bad.dwg'],['root/p.wdp','root/a','root/a/b.dwg'],['root/p.wdp','root/'+ 'é'.repeat(2049)+'.dwg'],['root/p.wdp','root/a\\b.dwg']]){
    const f=await setup();await assert.rejects(f.api.registerWdpFiles(paths.map(path=>f.file(path))));assert.equal(f.calls.reads.length,0);assert.equal(f.calls.uuid,0);
  }
});
test('WDP oversize is rejected before arrayBuffer and no token is published',async()=>{
  const f=await setup();await assert.rejects(f.api.registerWdpFiles([f.file('root/p.wdp',[],{size:512*1024+1})]),/budget/);assert.equal(f.calls.reads.length,0);assert.equal(f.calls.uuid,0);
});
test('invalid source budgets and traversal reject before source materialization',async()=>{
  const f=await setup();await withSelection(f,[f.file('root/p.wdp'),f.file('root/a.dwg')],async s=>{
    for(const budget of [-1,0.5,64*1024*1024+1])await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',budget),/budget/);
    await assert.rejects(f.api.readWdpSource(s.token,'../a.dwg',16),/Unsafe/);assert.deepEqual(f.calls.reads,['root/p.wdp']);
    assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,'a.dwg',1)),[7],'queue survives earlier rejection');
  });
});
test('source size and aggregate raw budget are checked before allocation without creating 64MiB fixtures',async()=>{
  const f=await setup();await withSelection(f,[f.file('root/p.wdp'),f.file('root/a.dwg',[],{size:64*1024*1024})],async s=>{
    await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',64*1024*1024),/budget/);assert.deepEqual(f.calls.reads,['root/p.wdp']);
  });
});
test('materialized size mismatch is rejected and selection can be released',async()=>{
  const f=await setup();await withSelection(f,[f.file('root/p.wdp'),f.file('root/a.dwg',[1,2],{size:1})],async s=>{
    await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',2),/size changed/);
  });
});
test('a repeated captured source cannot silently increase its reserved byte count',async()=>{
  const f=await setup();let content=[1];const file=f.file('root/a.dwg',[1],{read:async()=>Uint8Array.from(content).buffer});
  await withSelection(f,[f.file('root/p.wdp'),file],async s=>{
    await f.api.readWdpSource(s.token,'a.dwg',2);file.size=2;content=[1,2];await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',2),/Captured.*changed/);
  });
});
test('only necessary sources are read; repeated paths do not spend extra source count',async()=>{
  const f=await setup(),files=[f.file('root/p.wdp'),...Array.from({length:257},(_,i)=>f.file(`root/f${i}.bin`,[]))];
  await withSelection(f,files,async s=>{
    for(let i=0;i<256;i++)assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,`f${i}.bin`,0)),[]);
    await f.api.readWdpSource(s.token,'f0.bin',0);await assert.rejects(f.api.readWdpSource(s.token,'f256.bin',0),/count/);
    assert.ok(!f.calls.reads.includes('root/f256.bin'));
  });
});
test('release during a native read rejects the result and every queued read',async()=>{
  const f=await setup();let finish;const deferred=new Promise(resolve=>{finish=resolve;});
  const s=await f.api.registerWdpFiles([f.file('root/p.wdp'),f.file('root/a.dwg',[1],{read:()=>deferred})]);
  const first=f.api.readWdpSource(s.token,'a.dwg',1),second=f.api.readWdpSource(s.token,'a.dwg',1);
  const rejections=[assert.rejects(first,/expired|released/),assert.rejects(second,/expired|released/)];
  await Promise.resolve();f.api.releaseWdpSources(s.token);finish(Uint8Array.from([1]).buffer);await Promise.all(rejections);
  f.api.releaseWdpSources(s.token);await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',1),/expired|released/);
});
test('only an unselected source is typed as missing; selected read failures remain errors',async()=>{
  const f=await setup();await withSelection(f,[f.file('root/p.wdp'),f.file('root/a.dwg',[],{size:1,read:async()=>{throw Object.assign(new Error('native read failed'),{name:'NotReadableError'});}})],async s=>{
    await assert.rejects(f.api.readWdpSource(s.token,'not-selected.ttf',16),error=>error.code==='wdp_source_missing');
    await assert.rejects(f.api.readWdpSource(s.token,'a.dwg',16),error=>error.name==='NotReadableError'&&error.code!=='wdp_source_missing');
    await assert.rejects(f.api.readWdpSource(s.token,'../not-selected.ttf',16),error=>error.code!=='wdp_source_missing');
  });
});
test('captured opaque bytes changing at the same size are rejected by digest',async()=>{
  const f=await setup();let content=[1,2];const file=f.file('root/author.shx',[1,2],{read:async()=>Uint8Array.from(content).buffer});
  await withSelection(f,[f.file('root/p.wdp'),file],async s=>{
    assert.deepEqual(Array.from(await f.api.readWdpSource(s.token,'author.shx',2)),[1,2]);content=[3,4];
    await assert.rejects(f.api.readWdpSource(s.token,'author.shx',2),/Captured.*changed/);
  });
});
