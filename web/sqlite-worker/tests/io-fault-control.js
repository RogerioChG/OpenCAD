// Diagnostic only: import from validation-worker.js, never production bootstrap.
let armed=null,last=null;
function restore(){if(armed)for(const [prototype,method,descriptor] of armed)Object.defineProperty(prototype,method,descriptor);armed=null;}
const allowed=()=>location.hostname==='127.0.0.1'&&new URL(location.href).searchParams.get('faults')==='1';
export function requireFaultOrigin(path){
 if(!allowed())throw new Error('Fault controls require an explicitly enabled private loopback worker');
 if(path&&!/^opfs-review-[0-9a-f-]+\.[a-z-]+\.db$/.test(path))throw new Error('Fault path must be a private review fixture');
}
export function faultControl(request){
 requireFaultOrigin();
 if(request.action==='status')return last;
 if(request.action==='disarm'){
  restore();return last;
 }
 if(request.action!=='arm'||!['write','flush'].includes(request.method)||!['QuotaExceededError','UnknownError'].includes(request.errorName))throw new Error('Unknown diagnostic fault');
 if(armed)throw new Error('A diagnostic fault is already armed');
 const prototype=FileSystemSyncAccessHandle.prototype,method=request.method;
 const descriptor=Object.getOwnPropertyDescriptor(prototype,method);
 if(!descriptor?.writable||typeof descriptor.value!=='function')throw new Error('Native prototype cannot be instrumented');
 const original=descriptor.value;
 // sqlite-wasm-vfs0.3 sahpool reserves the first4096 physical bytes for
 // association metadata. Distinguish that from real SQLite page/journal IO.
 const dataOnly=request.scope==='sqlite-data';const dataWritten=new WeakSet();
 const trace={method,errorName:request.errorName,scope:dataOnly?'sqlite-data':'any',armedAt:new Date().toISOString(),calls:0,hits:0,skippedMetadata:0,dataWritesObserved:0};last=trace;
 armed=[[prototype,method,descriptor]];
 if(dataOnly&&method==='flush'){
  const writeDescriptor=Object.getOwnPropertyDescriptor(prototype,'write'),write=writeDescriptor.value;
  armed.push([prototype,'write',writeDescriptor]);
  Object.defineProperty(prototype,'write',{...writeDescriptor,value:function(...args){const value=Reflect.apply(write,this,args);if(args[1]?.at>=4096){dataWritten.add(this);trace.dataWritesObserved++;}return value;}});
 }
 Object.defineProperty(prototype,method,{...descriptor,value:function(...args){
  trace.calls++;
  if(dataOnly&&(method==='write'?!(args[1]?.at>=4096):!dataWritten.has(this))){trace.skippedMetadata++;return Reflect.apply(original,this,args);}
  trace.hits++;trace.firedAt=new Date().toISOString();trace.offset=args[1]?.at??null;trace.bytes=args[0]?.byteLength??null;trace.stack=new Error('Native OPFS fault interception').stack;
  restore();
  postMessage({type:'io-fault-fired',...trace});
  throw new DOMException('Deliberate test-only native OPFS API fault',request.errorName);
 }});
 return trace;
}
