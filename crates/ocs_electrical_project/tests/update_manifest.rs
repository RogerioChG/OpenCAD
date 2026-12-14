//! O manifesto e os desenhos compartilham a tarefa recuperável da atualização.
use ocs_electrical_project::{Manifest,Repository,Session,Sheet,guid,hash};
use ocs_electrical_project::updates::{Update,FileChange};
use std::{future::Future,pin::pin,task::{Context,Poll,Waker}};
fn run<F:Future>(f:F)->F::Output{let mut f=pin!(f);let mut cx=Context::from_waker(Waker::noop());match f.as_mut().poll(&mut cx){Poll::Ready(v)=>v,Poll::Pending=>panic!("operação nativa pendente")}}
fn fixture()->(tempfile::TempDir,Session,Update){
 let dir=tempfile::tempdir().unwrap();let mut m=Manifest::new("Teste combinado".into()).unwrap();m.sheets.push(Sheet{id:guid().unwrap(),path:"sheets/a.dwg".into(),number:"1".into(),drawing:String::new(),description:String::new(),folder:String::new(),section:String::new(),subsection:String::new(),overrides:Default::default()});
 let s=run(Repository::new(dir.path().join("teste.ocep").to_string_lossy().into_owned()).unwrap().create(m)).unwrap();run(s.repo.write("sheets/a.dwg",b"antes",None,true)).unwrap();
 let mut next=s.manifest.clone();next.defaults.insert("TAGMODE".into(),"S".into());
 let u=Update{files:vec![FileChange{sheet:s.manifest.sheets[0].id.clone(),path:"sheets/a.dwg".into(),before:b"antes".to_vec(),after:b"depois".to_vec()}],forward:vec![],reverse:vec![],manifest:Some(FileChange{sheet:s.manifest.id.clone(),path:s.repo.filename().unwrap().into(),before:run(s.repo.read(s.repo.filename().unwrap())).unwrap(),after:next.bytes().unwrap()})};(dir,s,u)
}
#[test]
fn f1_01_recupera_manifesto_com_desenhos_apos_interrupcao_e_reabertura(){
 for published_manifest in [false,true]{
  let (_dir,mut s,u)=fixture();let id=run(s.queue_update("project_update",u)).unwrap();let planned:Update=serde_json::from_str(&s.tasks.iter().find(|t|t.op_id==id).unwrap().payload).unwrap();
  assert!(run(s.package()).unwrap_err().contains("Recover pending manifest edits"));
  run(s.repo.write("sheets/a.dwg",b"depois",None,false)).unwrap();if published_manifest{let f=planned.manifest.as_ref().unwrap();run(s.repo.write(&f.path,&f.after,None,false)).unwrap();}
  let repo=s.repo.clone();drop(s);let mut s=run(repo.open()).unwrap();let applied=run(s.recover_update(&id)).unwrap();assert_eq!(s.manifest.defaults["TAGMODE"],"S");assert_eq!(s.manifest.revision,1);assert_eq!(s.manifest_hash,hash(&run(s.repo.read(s.repo.filename().unwrap())).unwrap()));
  let before=std::fs::read(s.repo.root().join(&s.manifest.logical)).unwrap();run(s.recover_update(&id)).unwrap();assert_eq!(std::fs::read(s.repo.root().join(&s.manifest.logical)).unwrap(),before);
  let undo=run(s.queue_update("undo_project",applied.reversed())).unwrap();run(s.recover_update(&undo)).unwrap();assert!(!s.manifest.defaults.contains_key("TAGMODE"));assert_eq!(s.manifest.revision,2);assert_eq!(run(s.repo.read("sheets/a.dwg")).unwrap(),b"antes");
 }
}
#[test]
fn f1_01_recusa_redirecionamento_ou_fonte_alterada_antes_de_criar_tarefa(){
 for variant in 0..3{
  let (_dir,mut s,mut u)=fixture();
  match variant{0=>{let f=u.manifest.as_mut().unwrap();let mut next=Manifest::parse(&f.after).unwrap();next.logical="outro.data.db".into();f.after=next.bytes().unwrap();},1=>{u.manifest.as_mut().unwrap().path="outro.ocep".into();},_=>{run(s.repo.write("sheets/a.dwg",b"externo",None,false)).unwrap();}}
  let before=std::fs::read(s.repo.root().join(&s.manifest.logical)).unwrap();let manifest=std::fs::read(&s.repo.manifest).unwrap();assert!(run(s.queue_update("project_update",u)).is_err());assert!(s.tasks.is_empty());assert_eq!(std::fs::read(s.repo.root().join(&s.manifest.logical)).unwrap(),before);assert_eq!(std::fs::read(&s.repo.manifest).unwrap(),manifest);
 }
}
