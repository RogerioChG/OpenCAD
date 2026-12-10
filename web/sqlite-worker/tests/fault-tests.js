// Native OPFS diagnostic fault probes. Requires a browser-tests bundle.
import {ElectricalDatabase} from './ocs-electrical-db.js';
const assert=(value,message)=>{if(!value)throw new Error(message);};
const logical=(db,path,command)=>db.request({op:'logical',path,command});
const hash=async bytes=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new Uint8Array(bytes)))).map(b=>b.toString(16).padStart(2,'0')).join('');
const save=(name,value)=>fetch('/evidence/'+name,{method:'POST',body:value});
const image=async(db,path,name)=>{const bytes=await db.request({op:'export',path,kind:'logical'});await save(name,new Uint8Array(bytes));return bytes;};
async function open(){
 for(let attempt=0;;attempt++){
  try{return await ElectricalDatabase.open({workerUrl:new URL('./validation-worker.js?faults=1',import.meta.url)});}
  catch(error){if(attempt>=19)throw error;await new Promise(resolve=>setTimeout(resolve,50));}
 }
}
async function rejection(operation){try{await operation();}catch(error){return error;}throw new Error('Expected explicit failure');}
async function inspect(db,path){const state=await db.request({op:'validate',scenario:'inspect',path});assert(state.check==='ok'&&state.leftovers===0,'Invalid reopened database');return state;}

export async function runFaultInjectionTests(){
 assert(location.hostname==='127.0.0.1','Fault tests require a private loopback origin');
 const records=[];let db;
 const record=async(name,detail)=>{records.push({name,detail,date:new Date().toISOString()});document.querySelector('#result').textContent=JSON.stringify(records,null,2);await save('fault-tests-progress.json',JSON.stringify(records));};
 try{
  for(const {label,method,errorName} of [
   {label:'writeQuotaExceededError',method:'write',errorName:'QuotaExceededError'},
   {label:'writeUnknownError',method:'write',errorName:'UnknownError'},
   {label:'flushUnknownError',method:'flush',errorName:'UnknownError'},
  ]){
   const path=`opfs-review-${crypto.randomUUID()}.${label.toLowerCase()}.db`,owner=crypto.randomUUID();
   db=await open();await db.request({op:'create_logical',path,owner});await logical(db,path,{op:'apply',ops:[{SetProperty:{key:'nonce',value:'before'}}]});
   await image(db,path,`fault-${label}-baseline.db`);
   await db.request({op:'fault_control',action:'arm',method,errorName,scope:'sqlite-data'});
   let error=null;try{await logical(db,path,{op:'apply',ops:[{SetProperty:{key:'nonce',value:'after'}},{SetProperty:{key:'commit-marker',value:'after'}}]});}catch(failure){error={code:failure.code,message:String(failure)};}
   const trace=await db.request({op:'fault_control',action:'status'});await db.request({op:'fault_control',action:'disarm'});
   assert(trace?.hits===1,`No real native ${method} interception`);assert(trace.scope==='sqlite-data','Stale or non-data fault controller');assert(method==='write'?trace.offset>=4096:trace.dataWritesObserved>0,'Fault did not reach SQLite data IO');assert(error,'Native fault returned a successful commit');
   // A lost/failed reply never proves rollback. Terminate and inspect OPFS in
   // a new worker; record an intact durable commit separately from rollback.
   db.fail(new Error('Deliberate fault test restart'));db=await open();
   assert(await logical(db,path,{op:'project_id'})===owner,'Permanent source missing or owner changed');
   const nonce=await logical(db,path,{op:'property',key:'nonce'}),marker=await logical(db,path,{op:'property',key:'commit-marker'});
   assert((nonce==='before'&&marker===null)||(nonce==='after'&&marker==='after'),'Partial logical transaction after I/O error');
   const state=await inspect(db,path);await image(db,path,`fault-${label}-reopened.db`);
   await record(`Native OPFS ${label} failure`,{label,method,errorName,path,owner,error,trace,state,nonce,marker,commit_outcome:nonce==='before'?'rolled_back':'durable_after_error_requires_review',quota_exhausted:false});
   await db.close();db=null;
  }
  // The exact remove->import boundary is inside the shared real restore()
  // implementation. Neither scenario calls remove directly from this page.
  for(const action of ['restore_import_error','restore_after_remove_trap']){
   db=await open();const path=`opfs-review-${crypto.randomUUID()}.${action==='restore_import_error'?'restore-error':'restore-trap'}.db`;
   let notice=null,trap=null,resolveNotice;const notified=new Promise(resolve=>{resolveNotice=resolve;});
   const client=db;
   const listener=({data})=>{
    if(data.type==='restore-checkpoint'&&data.path===path){notice=data;if(data.action!=='trap')resolveNotice(data);}
    if(data.type==='wasm-trap-observed'&&data.path===path&&notice?.action==='trap'){trap=data;client.fail(new Error('Test termination after observed WASM trap'));resolveNotice(notice);}
   };
   client.worker.addEventListener('message',listener);
   let error;
   try{
    const operation=client.request({op:'validate',scenario:action,path}).then(value=>({ok:true,value}),failure=>({ok:false,error:failure}));
    let timer;try{await Promise.race([notified,new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error('No real restore boundary notification')),5000);})]);}finally{clearTimeout(timer);}
    const outcome=await operation;assert(!outcome.ok,'Restore fault returned success');error=outcome.error;
   }finally{client.worker.removeEventListener('message',listener);}
   assert(notice.phase==='after-remove-before-import','Wrong checkpoint');
   if(action==='restore_import_error'){
    assert(error.code==='recovery_required','Missing StoreError::Recovery');assert(error.path===path&&error.backup===notice.backup,'Recovery paths lost');
    await record('Recovery error envelope',{code:error.code,path:error.path,backup:error.backup,message:error.message});
    await db.close();
   }else{assert(trap?.name==='RuntimeError'&&trap.message.includes('unreachable'),'Real WASM trap not observed');await record('Interrupted real restore boundary',{notice,trap,error:String(error)});}
   db=await open();
   assert(await db.request({op:'exists',path})===false,'Interrupted destination was silently recreated');
   const missing=await rejection(()=>logical(db,path,{op:'project_id'}));assert(missing.code==='missing','Missing permanent did not fail explicitly');
   assert(await db.request({op:'exists',path:notice.backup})===true,'Migration backup lost');
   const before=await image(db,notice.backup,`fault-${action}-backup.db`);const backupHash=await hash(before);
   const manual=`${path}.manual.db`;await db.request({op:'import',path:manual,kind:'logical',bytes:before});
   const state=await inspect(db,manual);assert(state.nonce==='before'&&state.version===1,'Manual recovery lost baseline');
   assert(await hash(await db.request({op:'export',path:notice.backup,kind:'logical'}))===backupHash,'Manual recovery modified backup');
   await image(db,manual,`fault-${action}-manual.db`);
   await record('Fresh worker/manual recovery',{action,path,backup:notice.backup,backupHash,manual,state});await db.close();db=null;
  }
  await save('fault-tests.json',JSON.stringify({date:new Date().toISOString(),records,userAgent:navigator.userAgent,origin:location.origin}));return records;
 }catch(error){
  if(db)db.fail(error);await save('fault-tests-failure.json',JSON.stringify({date:new Date().toISOString(),records,error:String(error.stack)}));throw error;
 }
}
