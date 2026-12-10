// Project files in OPFS; all databases go through the single SQLite worker.
// Manifest, drawing and SQLite commits are separate. Rust records recoverable
// tasks before a cross-file edit and verifies hashes before replacing files.
import {ElectricalDatabase} from './ocs-electrical-db.js';
let database;
let queue=Promise.resolve();
const sqlite=()=>database??=(ElectricalDatabase.open().catch(error=>{database=undefined;throw error;}));
function parts(path){
  if(typeof path!=='string'||!path||path.includes('\\')||path.includes(':')||path.includes('\0'))throw new Error('Unsafe project path');
  const parts=path.split('/');
  if(parts.some(part=>!part||part==='.'||part==='..'))throw new Error('Unsafe project path');
  return parts;
}
function root(manifest){
  const path=parts(manifest);
  if(path.length<3||path[0]!=='opfs')throw new Error('Expected an OPFS project location');
  return path.slice(1,-1);
}
async function directory(manifest,path,create){
  const names=[...root(manifest),...parts(path)];const name=names.pop();
  let dir=await navigator.storage.getDirectory();
  dir=await dir.getDirectoryHandle('opencad-electrical-projects',{create});
  for(const part of names)dir=await dir.getDirectoryHandle(part,{create});
  return {dir,name};
}
async function bytes(manifest,path){
  const {dir,name}=await directory(manifest,path,false);
  return new Uint8Array(await (await dir.getFileHandle(name)).getFile().then(file=>file.arrayBuffer()));
}
async function limitedBytes(manifest,path,maxBytes){
  if(!Number.isSafeInteger(maxBytes)||maxBytes<0||maxBytes>64*1024*1024)throw new Error('Invalid project source byte budget');
  const {dir,name}=await directory(manifest,path,false);
  const file=await (await dir.getFileHandle(name)).getFile();
  if(!Number.isSafeInteger(file.size)||file.size<0||file.size>maxBytes)throw new Error(`Project source exceeds remaining byte budget: ${path}`);
  const result=new Uint8Array(await file.arrayBuffer());
  if(result.byteLength>maxBytes)throw new Error(`Project source exceeds remaining byte budget: ${path}`);
  return result;
}
async function hash(bytes){return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))).map(b=>b.toString(16).padStart(2,'0')).join('');}

// Listing is deliberately independent of sqlite(), directory(..., create)
// and the package reader. An invalid manifest remains a visible recovery
// candidate; resource limits fail the whole inventory instead of hiding rows.
async function storedProjects(){
  if(!globalThis.navigator?.storage?.getDirectory)throw new Error('OPFS project storage is unavailable');
  const origin=await navigator.storage.getDirectory();
  let base;
  try{base=await origin.getDirectoryHandle('opencad-electrical-projects',{create:false});}
  catch(error){if(error.name==='NotFoundError')return [];throw error;}
  const limit={depth:8,entries:4096,projects:256,manifestBytes:512*1024,totalBytes:8*1024*1024,path:4096,title:4096};
  let entries=0,totalBytes=0;
  const projects=[];
  async function walk(directory,names){
    for await(const [name,handle] of directory.entries()){
      if(++entries>limit.entries)throw new Error('Project listing entry limit exceeded');
      const manifestFile=handle.kind==='file'&&name.toLowerCase().endsWith('.ocep');
      if(handle.kind!=='directory'&&!manifestFile)continue;
      if(manifestFile&&names.length===0)throw new Error(`Project manifest ${name} is outside a project folder; import a project package to recover it`);
      if(parts(name).length!==1)throw new Error('Stored project entry has an incompatible name');
      const next=[...names,name];
      const path='opfs/'+next.join('/');
      if(path.length>limit.path)throw new Error('Project listing path limit exceeded');
      if(handle.kind==='directory'){
        if(next.length>limit.depth)throw new Error('Project listing depth limit exceeded');
        await walk(handle,next);
      }else if(manifestFile){
        if(projects.length>=limit.projects)throw new Error('Project listing project count limit exceeded');
        const file=await handle.getFile();
        if(!Number.isSafeInteger(file.size)||file.size<0||file.size>limit.manifestBytes)throw new Error('Project listing manifest byte limit exceeded');
        if(totalBytes+file.size>limit.totalBytes)throw new Error('Project listing total byte limit exceeded');
        totalBytes+=file.size;
        let title=name;
        try{
          const manifest=JSON.parse(await file.text());
          if(typeof manifest?.name==='string'&&manifest.name.trim())title=manifest.name;
        }catch(error){if(!(error instanceof SyntaxError))throw error;}
        if(title.length>limit.title)throw new Error('Project listing title limit exceeded');
        projects.push([path,title]);
      }
    }
  }
  await walk(base,[]);
  projects.sort((a,b)=>a[1].localeCompare(b[1],'pt-BR',{sensitivity:'base',numeric:true})||a[0].localeCompare(b[0],'pt-BR'));
  return projects;
}
async function execute(request){
  if(request.op==='list_projects')return storedProjects();
  if(request.op==='close'){
    if(database)await (await database).close();database=undefined;return null;
  }
  if(request.op==='database'){
    const command=structuredClone(request.request);
    const prefix=(await hash(new TextEncoder().encode(root(request.manifest).join('/')))).slice(0,32)+'-';
    for(const key of ['path','dest'])if(command[key]!==undefined){
      const name=parts(command[key]);if(name.length!==1)throw new Error('Database name must be one component');
      command[key]=prefix+name[0];
    }
    return (await sqlite()).request(command);
  }
  if(request.op==='read')return Array.from(await bytes(request.manifest,request.path));
  if(request.op==='read_limited')return Array.from(await limitedBytes(request.manifest,request.path,request.max_bytes));
  if(request.op==='hash')return hash(await bytes(request.manifest,request.path));
  if(request.op==='hash_limited')return hash(await limitedBytes(request.manifest,request.path,request.max_bytes));
  if(request.op==='exists'){
    try{const {dir,name}=await directory(request.manifest,request.path,false);for await(const key of dir.keys())if(key===name)return true;return false;}
    catch(error){if(error.name==='NotFoundError')return false;throw error;}
  }
  if(request.op==='remove'){
    // Only a verified manifest is removable. This operation stays in the
    // shared queue and must finish before the host closes the SQLite worker.
    if(request.path!==parts(request.manifest).at(-1)||!request.path.toLowerCase().endsWith('.ocep')||
       typeof request.expected!=='string'||!/^[0-9a-f]{64}$/.test(request.expected))throw new Error('Only the original manifest with an expected SHA-256 may be removed');
    await sqlite();
    const {dir,name}=await directory(request.manifest,request.path,false);
    const file=await dir.getFileHandle(name);
    if(await hash(new Uint8Array(await (await file.getFile()).arrayBuffer()))!==request.expected)throw new Error('Project manifest changed; removal refused and recovery ZIP retained');
    await dir.removeEntry(name);
    return null;
  }
  if(request.op==='write'){
    // Acquiring the shared pool first also prevents another F1 tab from
    // publishing project files while this app owns its SQLite session.
    await sqlite();
    const {dir,name}=await directory(request.manifest,request.path,true);
    let existing;
    try{existing=await dir.getFileHandle(name);}catch(error){if(error.name!=='NotFoundError')throw error;}
    if(request.create&&existing)throw new Error('Project destination already exists');
    if(request.expected!==null&&request.expected!==undefined){
      if(!existing||await hash(new Uint8Array(await (await existing.getFile()).arrayBuffer()))!==request.expected)throw new Error('Project file changed outside this session');
    }
    const file=existing??await dir.getFileHandle(name,{create:true});
    const writer=await file.createWritable({keepExistingData:false});
    try{await writer.write(new Uint8Array(request.bytes));await writer.close();}
    catch(error){try{await writer.abort();}catch{}throw error;}
    return null;
  }
  throw new Error('Unknown project storage operation');
}
export function projectRequest(request){
  const result=queue.then(()=>execute(request));
  queue=result.catch(()=>{});return result;
}
