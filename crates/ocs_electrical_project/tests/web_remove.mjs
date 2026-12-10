// Unit test of the real bridge body with an in-memory File System API.
// This does not certify browser/OPFS support. Run with Node, or import this
// function from a Node REPL and pass web/ocs-electrical-project.js verbatim.
import {webcrypto} from 'node:crypto';
import {mkdir,writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';

export async function testProjectRemovalBridge(source,scratchDirectory) {
  const events=[];
  const failure=name=>Object.assign(new Error(name),{name});
  const assert=(ok,message)=>{if(!ok)throw new Error(message);};
  class Directory {
    entries=new Map();
    async getDirectoryHandle(name,{create=false}={}) {
      if(!this.entries.has(name)&&create)this.entries.set(name,new Directory());
      const value=this.entries.get(name);
      if(!value)throw failure('NotFoundError');
      if(!(value instanceof Directory))throw failure('TypeMismatchError');
      return value;
    }
    async getFileHandle(name,{create=false}={}) {
      if(!this.entries.has(name)&&create)this.entries.set(name,{bytes:new Uint8Array()});
      const value=this.entries.get(name);
      if(!value)throw failure('NotFoundError');
      if(value instanceof Directory)throw failure('TypeMismatchError');
      return {
        getFile:async()=>({arrayBuffer:async()=>value.bytes.slice().buffer}),
        createWritable:async()=>{let next;return {write:async bytes=>{next=bytes.slice();},close:async()=>{value.bytes=next;},abort:async()=>{}};},
      };
    }
    async *keys(){yield* this.entries.keys();}
    async removeEntry(name){if(!this.entries.has(name))throw failure('NotFoundError');this.entries.delete(name);events.push(`remove:${name}`);}
  }
  const root=new Directory();
  const requests=[];
  const ElectricalDatabase={open:async()=>({request:async request=>{requests.push(request);return null;},close:async()=>{events.push('close');}})};
  // Load a normal ES module: replace only its dependency import with local
  // injected dependencies; the implementation body stays verbatim.
  const body=source.replace("import {ElectricalDatabase} from './ocs-electrical-db.js';",'const {ElectricalDatabase,navigator,crypto}=globalThis[Symbol.for("ocs-f18-unit")];');
  assert(body!==source,'Bridge import changed; update test explicitly');
  await mkdir(scratchDirectory,{recursive:true});
  const modulePath=join(scratchDirectory,`bridge-${webcrypto.randomUUID()}.mjs`);
  await writeFile(modulePath,body);
  globalThis[Symbol.for('ocs-f18-unit')]={ElectricalDatabase,navigator:{storage:{getDirectory:async()=>root}},crypto:webcrypto};
  let api;
  try{api=(await import(pathToFileURL(modulePath).href)).projectRequest;}
  finally{delete globalThis[Symbol.for('ocs-f18-unit')];}
  const manifest='opfs/project/source.ocep';
  const bytes=new TextEncoder().encode('original manifest');
  const digest=async bytes=>Buffer.from(await webcrypto.subtle.digest('SHA-256',bytes)).toString('hex');
  const rejects=async request=>{let rejected=false;try{await api(request);}catch{rejected=true;}assert(rejected,'Expected removal to be refused');};
  await api({op:'write',manifest,path:'source.ocep',bytes:Array.from(bytes),create:true});
  await api({op:'write',manifest,path:'trash/recovery.zip',bytes:[1,2,3],create:true});
  for(const path of ['other.ocep','data.db','../source.ocep'])await rejects({op:'remove',manifest,path,expected:await digest(bytes)});
  await rejects({op:'remove',manifest,path:'source.ocep',expected:null});
  assert((await api({op:'read',manifest,path:'source.ocep'})).length===bytes.length,'Invalid removal altered the source');
  await rejects({op:'remove',manifest,path:'source.ocep',expected:'0'.repeat(64)});
  assert((await api({op:'read',manifest,path:'trash/recovery.zip'})).join(',')==='1,2,3','Hash conflict removed the recovery ZIP');
  const command={op:'remove_capture',path:'ocs-capture-00000000-0000-0000-0000-000000000001.bak'};
  await api({op:'database',manifest,request:command});
  const prefix=(await digest(new TextEncoder().encode('project'))).slice(0,32)+'-';
  assert(requests.at(-1).path===prefix+command.path&&command.path.startsWith('ocs-capture-'),'Capture removal lost namespace or mutated the caller request');
  const removing=api({op:'remove',manifest,path:'source.ocep',expected:await digest(bytes)});
  const closing=api({op:'close'});
  await Promise.all([removing,closing]);
  assert(events.indexOf('remove:source.ocep')<events.indexOf('close'),'Worker closed before manifest removal finished');
  let missing=false;try{await api({op:'read',manifest,path:'source.ocep'});}catch(error){missing=error.name==='NotFoundError';}assert(missing,'Original manifest remained openable');
  assert((await api({op:'read',manifest,path:'trash/recovery.zip'})).join(',')==='1,2,3','Removal changed the recovery ZIP');
  return {runtime:'Node mock File System API',passed:4,cases:['path/hash guards','conflict preserves recovery ZIP','capture SQL namespace','manifest removed before worker close']};
}
