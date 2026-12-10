// Bridge/protocol regression only. This is not the complete CAD app UI.
import {projectRequest} from './ocs-electrical-project.js';
import {ElectricalDatabase} from './ocs-electrical-db.js';
const records=[];
const assert=(condition,message)=>{if(!condition)throw new Error(message);};
async function rejected(fn){try{await fn();}catch(error){return String(error.message??error);}throw new Error('Expected an explicit rejection');}
const record=(name,detail)=>{records.push({name,ok:true,detail});document.querySelector('#result').textContent=JSON.stringify(records,null,2);};
const request=(manifest,body)=>projectRequest({...body,manifest});
const sql=(manifest,body)=>request(manifest,{op:'database',request:body});
const logical=(manifest,command,path='same.db')=>sql(manifest,{op:'logical',path,command});
const digest=async bytes=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new Uint8Array(bytes)))).map(b=>b.toString(16).padStart(2,'0')).join('');
window.runProjectBridgeTests=async()=>{
 try{
  const nonce=crypto.randomUUID();const a=`opfs/${nonce}/a/project.ocep`,b=`opfs/${nonce}/b/project.ocep`,c=`opfs/${nonce}/c/project.ocep`;
  const ownerA=crypto.randomUUID(),ownerB=crypto.randomUUID(),ownerC=crypto.randomUUID(),functionId=crypto.randomUUID(),taskId=crypto.randomUUID();
  await rejected(()=>logical(a,{op:'project_id'},'missing.db'));
  for(const [manifest,owner] of [[a,ownerA],[b,ownerB]]){assert(await sql(manifest,{op:'exists',path:'same.db'})===false,'nonexistent SQLite path claimed existing');await sql(manifest,{op:'create_logical',path:'same.db',owner});assert(await sql(manifest,{op:'exists',path:'same.db'})===true,'SQLite existence omitted created file');assert(await logical(manifest,{op:'project_id'})===owner,'namespace owner mismatch');}
  await logical(a,{op:'apply',ops:[{SetProperty:{key:'namespace',value:'A'}}]});await logical(b,{op:'apply',ops:[{SetProperty:{key:'namespace',value:'B'}}]});
  assert(await logical(a,{op:'property',key:'namespace'})==='A','A overwritten by B');assert(await logical(b,{op:'property',key:'namespace'})==='B','B overwritten by A');record('Homonymous databases in distinct project roots remain independent',{a,b});
  const original=Array.from(new TextEncoder().encode('saved Unicode drawing \u00e9 A'));
  assert(await request(a,{op:'exists',path:'sheets/one.dwg'})===false,'raw source unexpectedly exists');
  await request(a,{op:'write',path:'sheets/one.dwg',bytes:original,create:true});assert(await request(a,{op:'exists',path:'sheets'})===true,'directory not detected as occupied destination');
  await rejected(()=>request(a,{op:'write',path:'sheets/one.dwg',bytes:[9],create:true}));await rejected(()=>request(a,{op:'write',path:'sheets/one.dwg',bytes:[9],create:false,expected:'wrong digest'}));
  assert(JSON.stringify(await request(a,{op:'read',path:'sheets/one.dwg'}))===JSON.stringify(original),'CAS/create conflict damaged source');
  const replacement=Array.from(new TextEncoder().encode('saved Unicode drawing \u00e9 B'));await request(a,{op:'write',path:'sheets/one.dwg',bytes:replacement,create:false,expected:await digest(original)});
  for(const path of ['../outside.dwg','/absolute.dwg','sheets//alias.dwg','sheets/../alias.dwg'])await rejected(()=>request(a,{op:'write',path,bytes:[1],create:true}));
  record('Raw OPFS sources preserve bytes on conflicts and reject traversal');
  const functionRow={guid:functionId,device:null,definition:'HCR1',role:'standalone',placement:{state:'unplaced'},properties:{DESC1:'Author data \u00e9'}};
  const payload=JSON.stringify({files:[],forward:[{SetProperty:{key:'phase',value:'planned'}}],reverse:[]});
  const task={op_id:taskId,kind:'bridge-validation',state:'pending',objects:[functionId],expected_revisions:{},payload};
  await logical(a,{op:'apply',ops:[{PutFunction:functionRow},{PutTask:task}]});
  const advance={op:'advance_task',guid:taskId,payload,complete:true};const results=await Promise.all([logical(a,advance),logical(a,advance)]);
  assert(results.filter(Boolean).length===1,'task forward committed more than once');await logical(a,{op:'apply',ops:[{SetProperty:{key:'phase',value:'newer author edit'}}]});
  assert(await logical(a,{...advance,complete:false})===false,'Done regressed to drawing_applied');assert(await logical(a,advance)===false,'Done forward replayed');assert(await logical(a,{op:'property',key:'phase'})==='newer author edit','newer edit overwritten');record('Authoritative Done state prevents stale replay in SQLite worker');
  const bytes=await sql(a,{op:'export',path:'same.db',kind:'logical'});assert(new TextDecoder().decode(new Uint8Array(bytes.slice(0,16)))==='SQLite format 3\0','export is not SQLite');
  await sql(c,{op:'import',path:'same.db',kind:'logical',bytes});await sql(c,{op:'reidentify',path:'same.db',expected:ownerA,owner:ownerC});assert(await logical(c,{op:'project_id'})===ownerC,'independent owner not remapped');assert((await logical(c,{op:'function',guid:functionId})).guid===functionId,'copy changed function GUID');assert((await logical(c,{op:'task',guid:taskId})).payload===payload,'copy changed task payload');assert(await logical(a,{op:'project_id'})===ownerA,'copy changed source owner');
  await fetch('/evidence/f1-bridge-logical.db',{method:'POST',body:new Uint8Array(bytes)});record('Real SQLite image imports with independent owner and preserved internal GUIDs',{bytes:bytes.length,sha256:await digest(bytes)});
  const title='Elétrica — Unidade Á';
  for(const [manifest,id] of [[a,ownerA],[b,ownerB]]){const bytes=Array.from(new TextEncoder().encode(JSON.stringify({version:1,id,revision:0,name:title,description:'Bridge fixture',logical:'same.db',index:'same.index.db',catalogs:[],folders:[],sheets:[],defaults:{},title_block:{},dependencies:[]})));await request(manifest,{op:'write',path:'project.ocep',bytes,create:true});}
  const listed=(await projectRequest({op:'list_projects'})).filter(([path])=>path.startsWith(`opfs/${nonce}/`));assert(listed.length===2,'picker lost homonymous manifests');assert(listed.every(([,name])=>name===title),'picker lost Unicode titles');assert(new Set(listed.map(([path])=>path)).size===2,'picker merged homonymous paths');record('OPFS picker keeps distinct paths for Unicode homonyms',{listed});
  const state={a,b,c,ownerA,ownerB,ownerC,functionId,taskId,nonce,replacement,title};localStorage.setItem('f1-bridge-validation',JSON.stringify(state));
  await projectRequest({op:'close'});record('Bridge close completed; pool release requires another page oracle');
  await fetch('/evidence/f1-bridge-tests.json',{method:'POST',body:JSON.stringify({date:new Date().toISOString(),records,state,userAgent:navigator.userAgent})});return {records,state};
 }catch(error){document.querySelector('#result').textContent=String(error.stack);await fetch('/evidence/f1-bridge-failure.json',{method:'POST',body:JSON.stringify({date:new Date().toISOString(),records,error:String(error.stack)})});throw error;}
};
window.resumeProjectBridgeTests=async()=>{
 const state=JSON.parse(localStorage.getItem('f1-bridge-validation'));assert(state,'missing persisted test state');const listed=(await projectRequest({op:'list_projects'})).filter(([path])=>path.startsWith(`opfs/${state.nonce}/`));assert(listed.length===2&&listed.every(([,title])=>title===state.title),'reload lost picker inventory');
 assert(await logical(state.a,{op:'project_id'})===state.ownerA,'page reload lost project owner');assert(await logical(state.a,{op:'property',key:'phase'})==='newer author edit','page reload lost committed property');assert((await logical(state.a,{op:'function',guid:state.functionId})).properties.DESC1==='Author data \u00e9','page reload lost unplaced function data');assert((await logical(state.a,{op:'task',guid:state.taskId})).state==='done','page reload lost task state');assert(JSON.stringify(await request(state.a,{op:'read',path:'sheets/one.dwg'}))===JSON.stringify(state.replacement),'page reload lost raw drawing');await projectRequest({op:'close'});
 const result={date:new Date().toISOString(),name:'Real page reload preserves project raw files/functions/tasks solely in OPFS',ok:true};document.querySelector('#result').textContent=JSON.stringify(result);await fetch('/evidence/f1-bridge-reload.json',{method:'POST',body:JSON.stringify(result)});return result;
};
window.openProjectPeer=async()=>{const state=JSON.parse(localStorage.getItem('f1-bridge-validation'));assert(state,'missing test state');assert(await logical(state.a,{op:'property',key:'phase'})==='newer author edit','peer page read wrong committed value');return {ok:true,owner:state.ownerA};};
window.closeProjectPeer=()=>projectRequest({op:'close'});
window.checkProjectPoolBlocked=()=>rejected(()=>ElectricalDatabase.open());
document.querySelector('#result').textContent='Ready: runProjectBridgeTests(), reload then resumeProjectBridgeTests(); use a second page to verify pool release.';

window.listProjectWhilePeerOwnsPool=async()=>{const state=JSON.parse(localStorage.getItem('f1-bridge-validation'));const listed=await projectRequest({op:'list_projects'});assert(listed.some(([path])=>path===state.a),'readonly inventory unavailable while another page owns SQLite');return {ok:true,listed};};
