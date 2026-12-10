import {faultControl,requireFaultOrigin} from "./io-fault-control.js";
// Test bundle only: browser-tests feature adds probes for migration/crash.
import init, {ocs_db_init,ocs_db_request,ocs_db_shutdown,ocs_db_validate}
  from './sqlite_worker_pkg/ocs_electrical_db_worker.js';
const ready=init().then(()=>ocs_db_init());
ready.then(()=>postMessage({type:'ready',protocol:1,storage:'sqlite-opfs'}),error=>{
  postMessage({type:'failed',error:String(error)});self.close();
});
let queue=Promise.resolve();
onmessage=({data})=>{queue=queue.then(async()=>{
  try{
    await ready;
    if(data.request.op==='shutdown'){
      ocs_db_shutdown();postMessage({id:data.id,ok:true,value:null});self.close();return;
    }
    if(data.request.op==='fault_control'){postMessage({id:data.id,ok:true,value:faultControl(data.request)});return;}
    if(data.request.op==='validate'){
      if(data.request.scenario.startsWith('restore_'))requireFaultOrigin(data.request.path);
      // Let the production capacity policy grow before the synchronous probe.
      await ocs_db_request(JSON.stringify({op:'logical',path:'probe-capacity.db',command:{op:'project_id'}}));
      const result=JSON.parse(ocs_db_validate(data.request.scenario,data.request.path));
      postMessage({id:data.id,...result});return;
    }
    postMessage({id:data.id,...JSON.parse(await ocs_db_request(JSON.stringify(data.request)))});
  }catch(error){
    if(error instanceof WebAssembly.RuntimeError){postMessage({type:'wasm-trap-observed',path:data.request.path,scenario:data.request.scenario,name:error.name,message:error.message,stack:String(error.stack)});}
    postMessage({id:data.id,ok:false,error:{code:'backend',message:String(error)}});
  }
});};
