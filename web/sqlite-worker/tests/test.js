import {ElectricalDatabase} from './ocs-electrical-db.js';
const records=[];
const record=(name,detail)=>{records.push({name,ok:true,detail});document.querySelector('#result').textContent=JSON.stringify(records,null,2);};
function assert(ok,message){if(!ok) throw new Error(message);}
async function rejects(f,code){try{await f();}catch(error){if(code)assert(error.code===code,`${error.code} != ${code}: ${error}`);return error.message;}throw new Error('Expected rejection');}
const guid=n=>`00000000-0000-4000-8000-${String(n).padStart(12,'0')}`;
const logical=(db,path,command)=>db.request({op:'logical',path,command});
const catalog=(db,path,command)=>db.request({op:'catalog',path,command});
const index=(db,path,owner,command)=>db.request({op:'index',path,owner,command});
const hash=async bytes=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new Uint8Array(bytes)))).map(x=>x.toString(16).padStart(2,'0')).join('');
window.runTests=async()=>{
try{
  const nonce=crypto.randomUUID();
  const path=`${nonce}.data.db`, cat=`${nonce}.catalog.db`, idx=`${nonce}.index.db`;
  const owner=guid(1), part=guid(2), sheet=guid(3), object=guid(4);
  const db=await ElectricalDatabase.open(); window.db=db;
  record('OPFS ready',{secure:isSecureContext,isolated:crossOriginIsolated,userAgent:navigator.userAgent,nonce});
  await rejects(()=>logical(db,path,{op:'project_id'}),'missing');
  for(const suffix of ['-journal','-wal','-shm','-mj0123456789']) {
    await rejects(()=>db.request({op:'create_catalog',path:path+suffix,owner,name:'must not be created'}),'invalid');
  }
  await db.request({op:'create_logical',path,owner});
  await logical(db,path,{op:'apply',ops:[{SetProperty:{key:'nonce',value:nonce}}]});
  assert(await logical(db,path,{op:'project_id'})===owner,'owner changed');
  await rejects(()=>db.request({op:'create_logical',path,owner}),'already_exists');
  record('Permanent missing/create/duplicate');
  for(const suffix of ['-journal','-wal','-shm','-mj0123456789']) {
    await rejects(()=>db.request({op:'create_catalog',path:path+suffix,owner,name:'must not be created'}),'invalid');
    await rejects(()=>db.request({op:'backup',path,kind:'logical',dest:path+suffix}),'invalid');
  }
  record('SQLite sidecar names reserved before/after source creation and in backups');

  await Promise.all(Array.from({length:8},(_,n)=>logical(db,path,{op:'apply',ops:[{SetProperty:{key:`parallel${n}`,value:String(n)}}]})));
  assert((await logical(db,path,{op:'properties'})).length===9,'serialized commits missing');
  record('Concurrent requests serialized',8);
  const badFunction={guid:guid(10),device:guid(99),definition:'relay',role:'aux',placement:{state:'unplaced'},properties:{}};
  await rejects(()=>logical(db,path,{op:'apply',ops:[{SetProperty:{key:'nonce',value:'BROKEN'}},{PutFunction:badFunction}]}));
  assert(await logical(db,path,{op:'property',key:'nonce'})===nonce,'partial logical batch');
  record('Logical rollback');

  await db.request({op:'create_catalog',path:cat,owner:guid(11),name:'OPFS catalog'});
  const p={guid:part,family:'CR',manufacturer:'ACME',catalog:'K1',assembly_code:'',description:nonce,attributes:{}};
  await catalog(db,cat,{op:'apply',ops:[{PutPart:p}]});
  await rejects(()=>catalog(db,cat,{op:'apply',ops:[{SetName:'BROKEN'},{PutPart:{...p,guid:guid(12)}}]}));
  assert((await catalog(db,cat,{op:'info'})).revision===1,'catalog revision changed after rollback');
  assert((await catalog(db,cat,{op:'info'})).name==='OPFS catalog','partial catalog batch');
  assert((await catalog(db,cat,{op:'find_parts',query:{family:'cr',manufacturer:'acme'}})).length===1,'catalog filters');
  record('Catalog rollback/revision/filters');

  const entry={source:{sheet,content_hash:nonce,mtime_ms:123},objects:[{guid:object,sheet,function:null,kind:'component',tag:'-K1',attributes:{}}]};
  await index(db,idx,owner,{op:'replace_all',sheets:[entry]});
  await rejects(()=>index(db,idx,owner,{op:'replace_all',sheets:[{...entry,objects:[...entry.objects,...entry.objects]}]}));
  assert((await index(db,idx,owner,{op:'object',guid:object})).tag==='-K1','partial index rebuild');
  record('Index atomic replacement');

  const backup=`${nonce}.backup.db`;
  await db.request({op:'backup',path,kind:'logical',dest:backup});
  assert(await logical(db,backup,{op:'property',key:'nonce'})===nonce,'backup content');
  await rejects(()=>db.request({op:'backup',path,kind:'logical',dest:backup}),'already_exists');
  record('Consistent backup/no overwrite');
  const bytes=await db.request({op:'export',path,kind:'logical'});
  const checksum=await hash(bytes);
  assert(new TextDecoder().decode(new Uint8Array(bytes.slice(0,16)))==='SQLite format 3\0','not SQLite');
  const imported=`${nonce}.import.db`;
  await db.request({op:'import',path:imported,kind:'logical',bytes});
  assert(await logical(db,imported,{op:'project_id'})===owner,'import identity');
  assert(await logical(db,imported,{op:'property',key:'nonce'})===nonce,'import data');
  assert(await hash(await db.request({op:'export',path:imported,kind:'logical'}))===checksum,'import changed SQLite bytes');
  await fetch('/evidence/logical.db',{method:'POST',body:new Uint8Array(bytes)});
  record('SQLite export/import/native image',{bytes:bytes.length,checksum,nonce});

  const bad=`${nonce}.bad.db`;
  await rejects(()=>db.request({op:'import',path:bad,kind:'catalog',bytes}),'wrong_kind');
  await db.request({op:'create_logical',path:bad,owner});
  const newer=Uint8Array.from(bytes);new DataView(newer.buffer).setUint32(60,999,false);
  const newerPath=`${nonce}.newer.db`;
  await rejects(()=>db.request({op:'import',path:newerPath,kind:'logical',bytes:Array.from(newer)}),'newer_schema');
  await rejects(()=>logical(db,newerPath,{op:'project_id'}),'missing');
  await rejects(()=>db.request({op:'logical',path:':memory:',command:{op:'project_id'}}),'invalid');
  record('Wrong kind/newer schema/RAM name rejected');
  const malformed=new Uint8Array(512);malformed.set(new TextEncoder().encode('SQLite format 3\0'));
  const malformedPath=`${nonce}.malformed.db`;
  await rejects(()=>db.request({op:'import',path:malformedPath,kind:'logical',bytes:Array.from(malformed)}),'corrupt');
  await rejects(()=>logical(db,malformedPath,{op:'project_id'}),'missing');
  record('Malformed page size classified as corrupt without publishing file');

  await rejects(()=>db.request({op:'discard_index',path}),'wrong_kind');
  await rejects(()=>db.request({op:'discard_index',path:cat}),'wrong_kind');
  assert(await hash(await db.request({op:'export',path,kind:'logical'}))===checksum,'permanent changed by discard');
  await db.request({op:'discard_index',path:idx});
  assert((await index(db,idx,owner,{op:'status'})).state.state==='empty','index not reset');
  assert((await catalog(db,cat,{op:'info'})).revision===1,'catalog lost');
  record('Derived discard protects permanent sources');

  const oldIndex=Uint8Array.from(await db.request({op:'export',path:idx,kind:'index'}));new DataView(oldIndex.buffer).setUint32(60,0,false);
  const oldPath=`${nonce}.old-index.db`;
  await db.request({op:'import',path:oldPath,kind:'index',bytes:Array.from(oldIndex)});
  const oldChecksum=await hash(await db.request({op:'export',path:oldPath,kind:'index'}));
  await rejects(()=>index(db,oldPath,guid(99),{op:'status'}),'project_mismatch');
  assert(await hash(await db.request({op:'export',path:oldPath,kind:'index'}))===oldChecksum,'wrong owner reset file');
  await index(db,oldPath,owner,{op:'status'});
  record('Old index owner checked before schema reset');

  const lockError=await rejects(()=>ElectricalDatabase.open());
  assert(lockError.includes('Access')||lockError.includes('access'),'not an OPFS lock error');
  record('Second worker refused without fallback',lockError);

  const wasm=await import('./sqlite_worker_pkg/ocs_electrical_db_worker.js');await wasm.default();
  const unready=JSON.parse(await wasm.ocs_db_request(JSON.stringify({op:'create_logical',path:'main-thread.db',owner})));
  assert(!unready.ok&&unready.error.code==='backend','request before init succeeded');
  await rejects(()=>wasm.ocs_db_init());
  record('Main thread/OPFS missing rejected');

  await db.close();
  const reopened=await ElectricalDatabase.open();window.db=reopened;
  assert(await logical(reopened,path,{op:'property',key:'nonce'})===nonce,'worker restart lost nonce');
  assert((await catalog(reopened,cat,{op:'info'})).revision===1,'worker restart lost catalog');
  record('Fresh worker restored solely from OPFS');
  localStorage.setItem('opfs-validation',JSON.stringify({path,cat,idx,owner,nonce}));
  await reopened.close();
  record('Graceful shutdown released OPFS');
  await fetch('/evidence/browser-tests.json',{method:'POST',body:JSON.stringify({date:new Date().toISOString(),records})});
  return records;
}catch(error){document.querySelector('#result').textContent=String(error.stack);throw error;}
};
window.runRecoveryTests=async()=>{
 const nonce=crypto.randomUUID();
 let db=await ElectricalDatabase.open({workerUrl:new URL('./validation-worker.js',import.meta.url)});
 const paths={};
 for(const scenario of ['success','rollback','restore']) {
   const path=`${nonce}.${scenario}.db`;paths[scenario]=path;
   const result=await db.request({op:'validate',scenario,path});
   assert(result.state.check==='ok'&&result.state.leftovers===0&&result.state.journal==='delete','invalid recovery state');
   assert(result.state.version===(scenario==='success'?2:1),'wrong recovered schema');
   assert(result.state.nonce===(scenario==='success'?'after':'before'),'wrong recovered data');
   if(scenario!=='success')assert(result.migration.restored===(scenario==='restore'),'wrong restore flag');
   assert(await logical(db,result.migration.backup,{op:'property',key:'nonce'})==='before','backup not preserved');
   record(`OPFS migration ${scenario}`,result);
 }
 const wal=await db.request({op:'validate',scenario:'wal_export',path:`${nonce}.wal-export.db`});
 assert(wal.committed_content_preserved&&wal.backup_content_preserved,'export lost committed content');
 assert(wal.actual_mode.toLowerCase()!=='wal'||wal.direct_refused,'WAL export was not explicitly refused');
 record('OPFS journal mode and committed export/import content',wal);
 const crashPath=`${nonce}.crash.db`;
 const crash=await db.request({op:'validate',scenario:'crash_begin',path:crashPath});
 assert(crash.transaction_open&&crash.journal_exists,'hot journal was not created');
 db.fail(new Error('Deliberate test-only worker termination before COMMIT'));
 record('Terminated worker with open transaction and real rollback journal',crash);
 // Browser termination releases sync handles asynchronously; bounded retry
 // awaits ownership release, never substitutes an in-memory database.
 for(let attempt=0;;attempt++){
   try{db=await ElectricalDatabase.open({workerUrl:new URL('./validation-worker.js',import.meta.url)});break;}
   catch(error){if(attempt>=19)throw error;await new Promise(resolve=>setTimeout(resolve,50));}
 }
 for(const [scenario,path] of Object.entries({...paths,crash:crashPath})) {
   const result=await db.request({op:'validate',scenario:'inspect',path});
   assert(result.check==='ok'&&result.leftovers===0,'reopened DB invalid');
   assert(result.nonce===(scenario==='success'?'after':'before'),'restart recovery lost baseline');
   record(`Fresh worker verified ${scenario}`,result);
 }
 await fetch('/evidence/recovered.db',{method:'POST',body:new Uint8Array(await db.request({op:'export',path:crashPath,kind:'logical'}))});
 await db.close();
 await fetch('/evidence/recovery-tests.json',{method:'POST',body:JSON.stringify({date:new Date().toISOString(),records})});
 return records;
};
window.resumeTests=async()=>{
 const {path,cat,idx,owner,nonce}=JSON.parse(localStorage.getItem('opfs-validation'));
 const db=await ElectricalDatabase.open();
 assert(await logical(db,path,{op:'property',key:'nonce'})===nonce,'page reload lost data');
 assert((await catalog(db,cat,{op:'info'})).revision===1,'page reload lost catalog');
 assert((await index(db,idx,owner,{op:'status'})).state.state==='empty','page reload lost index');
 await db.close();
 record('New page restored solely from OPFS',{nonce,path});
 await fetch('/evidence/page-reload.json',{method:'POST',body:JSON.stringify({date:new Date().toISOString(),records})});
 return records;
};

// Diagnostic-only invocation; production does not export validation probes.
window.runFaultInjectionTests=()=>import('./fault-tests.js').then(module=>module.runFaultInjectionTests());
