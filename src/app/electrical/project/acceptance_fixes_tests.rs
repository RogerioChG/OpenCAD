//! Regressões dos cinco defeitos observados no aceite de 14/12/2026.
use super::*;

fn command(app:&mut OpenCADStudio,name:&str){let task=app.project_command(name,"");drive(app,task);}
fn fields(app:&mut OpenCADStudio,values:&[(&str,&str)]){
 for (key,value) in values{app.palettes.electrical.project.state.form.as_mut().unwrap().fields.iter_mut().find(|f|f.key==*key).unwrap().value=(*value).into();}
}
fn submit(app:&mut OpenCADStudio){let task=app.project_submit();drive(app,task);}
fn ok(app:&OpenCADStudio){assert!(app.palettes.electrical.project.error.is_none(),"{:?}",app.palettes.electrical.project.error);}
fn session(app:&OpenCADStudio)->Session{app.palettes.electrical.project.session.as_ref().unwrap().clone()}

#[test]
fn f1_01_recusa_com_troca_de_modo_preserva_arvore_bancos_e_reabertura(){
 for conflict in [true,false]{for (old,new) in [("R","S"),("S","R")]{
  let (_dir,mut app)=if conflict{let (d,a,_,_)=ftf_fixture(true);(d,a)}else{fixture(2)};
  let mut saved=session(&app);let mut next=saved.manifest.clone();next.defaults.insert("TAGMODE".into(),old.into());run(saved.save_manifest(next)).unwrap();app.palettes.electrical.project.session=Some(saved.clone());
  let before=ftf_tree(saved.repo.root());let original=saved.manifest.clone();
  command(&mut app,"AEPROJUPDATE");fields(&mut app,&[("tagmode",new),("tags","1"),("wires","0"),("xref","1"),("title","0"),("ladders",if conflict{"0"}else{"1"}),("ladder_start","4294967295")]);submit(&mut app);
  assert!(app.palettes.electrical.project.error.is_some());assert_eq!(ftf_tree(saved.repo.root()),before,"recusa deve preservar inclusive bancos e tarefas, {old} → {new}");
  assert_eq!(session(&app).manifest,original);
  let repo=saved.repo.clone();drop(saved);app.project_release_for_exit();drop(app);
  assert_eq!(run(repo.open()).unwrap().manifest,original);
 }}
}

#[test]
fn f1_01_modo_e_desenhos_compartilham_tarefa_e_desfazer_refazer(){
 let (_dir,mut app)=fixture(2);let before=session(&app);let tasks=before.tasks.len();let revision=before.manifest.revision;
 command(&mut app,"AEPROJUPDATE");fields(&mut app,&[("tagmode","S"),("start","875"),("wires","0"),("title","0"),("ladders","0")]);submit(&mut app);ok(&app);
 let saved=session(&app);assert_eq!(saved.tasks.len(),tasks+1);assert_eq!(saved.manifest.revision,revision+1);assert_eq!(project_tag_mode(&saved.manifest),"S");assert_eq!(drawing::read(&saved_document(&saved,0)).schematic.components[0].tag,"K875");
 for (redo,mode,rev) in [(false,"R",revision+2),(true,"S",revision+3)]{let task=app.project_undo(redo);drive(&mut app,task);ok(&app);assert_eq!(project_tag_mode(&session(&app).manifest),mode);assert_eq!(session(&app).manifest.revision,rev);}
}

fn gap(app:&mut OpenCADStudio){
 let mut saved=session(app);let mut next=saved.manifest.clone();next.sheets.remove(1);run(saved.save_manifest(next)).unwrap();app.palettes.electrical.project.session=Some(saved);
}
#[test]
fn f1_02_lacuna_propoe_numero_livre_e_adiciona_atual_e_lote_sem_orfaos(){
 let (_dir,mut app)=fixture(4);gap(&mut app);let saved=session(&app);let removed=ftf_tree(saved.repo.root());
 command(&mut app,"AENEWSHEET");assert_eq!(app.palettes.electrical.project.state.form.as_ref().unwrap().fields.iter().find(|f|f.key=="number").unwrap().value,"2");
 let task=app.project_add_current();drive(&mut app,task);ok(&app);assert_eq!(session(&app).manifest.sheets.last().unwrap().number,"2");
 let mut saved=session(&app);let bytes=run(saved.repo.read(&saved.manifest.sheets[0].path)).unwrap();run(drawings::add_files(&mut saved,vec![("a.dwg".into(),bytes.clone()),("b.dwg".into(),bytes)])).unwrap();
 let numbers:std::collections::BTreeSet<_>=saved.manifest.sheets.iter().map(|s|s.number.as_str()).collect();assert_eq!(numbers,std::collections::BTreeSet::from(["1","2","3","4","5","6"]));
 for (path,hash) in removed.iter().filter(|(p,_)|p.ends_with(".dwg")){assert_eq!(&ftf_tree(saved.repo.root())[path],hash,"não apagar nem alterar o desenho de folha removida");}
}

#[test]
fn f1_02_segunda_fonte_invalida_recusa_lote_sem_criar_arquivo(){
 let (_dir,app)=fixture(4);let mut saved=session(&app);let bytes=run(saved.repo.read(&saved.manifest.sheets[0].path)).unwrap();let before=ftf_tree(saved.repo.root());
 assert!(run(drawings::add_files(&mut saved,vec![("valido.dwg".into(),bytes),("invalido.dwg".into(),b"CAD invalido".to_vec())])).is_err());assert_eq!(ftf_tree(saved.repo.root()),before);
}

#[test]
fn f1_03_projeto_novo_e_wdp_recalculam_com_formato_exibido_ou_personalizado(){
 for imported in [false,true]{for custom in [None,Some("[%S]:%N")]{
  let (_dir,mut app)=fixture(4);let mut saved=session(&app);let mut next=saved.manifest.clone();next.defaults.clear();if let Some(fmt)=custom{next.defaults.insert("XREFFMT".into(),fmt.into());}run(saved.save_manifest(next)).unwrap();
  // Duas setas em folhas distintas, para cobrir também AEUPDATESIGREF.
  for (n,kind) in [(1,ocs_electrical::signals::SignalKind::Source),(2,ocs_electrical::signals::SignalKind::Destination)]{
   let i=app.active_tab;app.tabs[i].scene.session.document=saved_document(&saved,n);app.signal(i,super::super::super::signals::SigRequest::Insert{kind,at:p(60.0,-20.0),side:1,code:"S1".into(),desc:String::new()});
   run(saved.repo.write(&saved.manifest.sheets[n].path,&ocs_save::serialize_document(&app.tabs[i].scene.session.document,"dwg").unwrap(),None,false)).unwrap();
  }
  let target=tempfile::tempdir().unwrap();
  if imported{
   let path=saved.repo.root().join("teste.wdp");operations::export_wdp(&saved,&path).unwrap();let mut selection=wdp_import::acquire_native(&path).unwrap();let prepared=run(wdp_import::prepare_wdp("Importado",&selection.bytes,&mut selection.sources,None)).unwrap();
   saved=run(wdp_import::import_new(Repository::new(target.path().join("novo.ocep").to_string_lossy().into_owned()).unwrap(),prepared)).unwrap();
   // O WDP não transporta os padrões nativos; uma escolha explícita deve vencer.
   if let Some(fmt)=custom{let mut next=saved.manifest.clone();next.defaults.insert("XREFFMT".into(),fmt.into());run(saved.save_manifest(next)).unwrap();}
  }
  let mut app=OpenCADStudio::new_for_test();app.palettes.electrical.project.session=Some(saved);
  command(&mut app,"AEPROJECTPROPERTIES");let displayed=app.palettes.electrical.project.state.form.as_ref().unwrap().fields.iter().find(|f|f.key=="XREFFMT").unwrap().value.clone();assert_eq!(displayed,custom.unwrap_or("%S-%N"));
  for signals_only in [false,true]{let task=app.project_references(signals_only).unwrap();drive(&mut app,task);ok(&app);}
  command(&mut app,"AEPROJUPDATE");fields(&mut app,&[("tags","0"),("wires","0"),("ladders","0"),("xref","1"),("title","0")]);submit(&mut app);ok(&app);
  let saved=session(&app);let child=saved_document(&saved,1);let component=drawing::read(&child).schematic.components[0].key;let expected=custom.unwrap_or("%S-%N").replace("%S","1").replace("%N","100");assert_eq!(attribute(&child,component,"XREF"),expected);
  let arrows=super::super::super::signals::read_arrows(&child);assert_eq!(arrows.len(),1);assert_eq!(attribute(&child,arrows[0].key,"XREF"),custom.unwrap_or("%S-%N").replace("%S","3").replace("%N","101"));
 }}
}

fn tags(doc:&Document,key:u64)->Vec<(String,String)>{let Some(EntityType::Insert(ins))=doc.get_entity(document::Handle::new(key))else{panic!()};ins.attributes.iter().filter(|a|["TAG1","TAG1F"].contains(&a.tag.as_str())).map(|a|(a.tag.clone(),a.value.clone())).collect()}
#[test]
fn f1_04_tag_fixa_liberada_e_renumerada_tem_atributo_unico_apos_reabrir(){
 let (_dir,mut app)=fixture(1);let saved=session(&app);let mut doc=saved_document(&saved,0);let key=drawing::read(&doc).schematic.components[0].key;
 let EntityType::Insert(ins)=doc.get_entity_mut(document::Handle::new(key)).unwrap()else{panic!()};ins.attributes.iter_mut().find(|a|a.tag=="TAG1").unwrap().tag="TAG1F".into();run(saved.repo.write(&saved.manifest.sheets[0].path,&ocs_save::serialize_document(&doc,"dwg").unwrap(),None,false)).unwrap();
 let task=app.project_update_drawings(true,false,false,false,875);drive(&mut app,task);ok(&app);let saved=session(&app);let doc=saved_document(&saved,0);assert_eq!(tags(&doc,key),vec![("TAG1F".into(),"CR100".into())]);
 let i=app.active_tab;app.tabs[i].scene.session.document=doc;app.electrical(i,Request::FixTag(key));let doc=&app.tabs[i].scene.session.document;assert_eq!(tags(doc,key),vec![("TAG1".into(),"CR100".into())]);run(saved.repo.write(&saved.manifest.sheets[0].path,&ocs_save::serialize_document(doc,"dwg").unwrap(),None,false)).unwrap();
 let task=app.project_update_drawings(true,false,false,false,875);drive(&mut app,task);ok(&app);let doc=saved_document(&session(&app),0);assert_eq!(tags(&doc,key),vec![("TAG1".into(),"K875".into())]);
 let EntityType::Insert(ins)=doc.get_entity(document::Handle::new(key)).unwrap()else{panic!()};let map:std::collections::HashMap<_,_>=ins.attributes.iter().map(|a|(a.tag.clone(),a.value.clone())).collect();assert_eq!(map["TAG1"],"K875");
 app.tabs[i].scene.session.document=doc;
 let query=app.automation_op(r#"{"op":"query","type":"INSERT","detail":"full"}"#);
 let parent=query["entities"].as_array().unwrap().iter().find(|e|e["attributes"]["TAG1"]=="K875").expect("mapa da API deve expor a tag atual");
 assert_eq!(parent["attribute_children"].as_array().unwrap().iter().filter(|a|a["tag"]=="TAG1"||a["tag"]=="TAG1F").count(),1);
}

#[test]
fn f1_04_repara_so_duplicata_segura_e_preserva_conflito_do_autor(){
 for fixed in [false,true]{
  let (_dir,mut app)=fixture(1);let saved=session(&app);let mut doc=saved_document(&saved,0);let key=drawing::read(&doc).schematic.components[0].key;
  let EntityType::Insert(ins)=doc.get_entity_mut(document::Handle::new(key)).unwrap()else{panic!()};let authored=ins.attributes.iter_mut().find(|a|a.tag=="TAG1").unwrap();authored.value="ATUAL".into();if fixed{authored.tag="TAG1F".into();}
  let mut generated=document::entities::AttributeEntity::new("TAG1".into(),"VELHA".into());generated.flags.invisible=true;generated.common.layer="MISC".into();generated.insertion_point=ins.insert_point;ins.attributes.push(generated);
  run(saved.repo.write(&saved.manifest.sheets[0].path,&ocs_save::serialize_document(&doc,"dwg").unwrap(),None,false)).unwrap();assert_eq!(tags(&saved_document(&saved,0),key).len(),2);
  let task=app.project_update_drawings(false,false,true,false,1);drive(&mut app,task);ok(&app);
  let reopened=saved_document(&session(&app),0);assert_eq!(tags(&reopened,key),vec![(if fixed{"TAG1F"}else{"TAG1"}.into(),"ATUAL".into())],"a remoção segura deve persistir no DWG");
 }
 let (_dir,app)=fixture(1);let mut doc=saved_document(&session(&app),0);let key=drawing::read(&doc).schematic.components[0].key;
 let EntityType::Insert(ins)=doc.get_entity_mut(document::Handle::new(key)).unwrap()else{panic!()};let original=ins.attributes.iter().find(|a|a.tag=="TAG1").unwrap().clone();let mut generated=original.clone();generated.flags.invisible=true;generated.common.layer="MISC".into();generated.insertion_point=ins.insert_point;generated.value="VELHA".into();ins.attributes.push(generated);
 assert_eq!(drawing::normalize_parent_tag(ins),Ok(true));assert_eq!(ins.attributes.iter().filter(|a|a.tag=="TAG1").count(),1);assert_eq!(ins.attributes.iter().find(|a|a.tag=="TAG1").unwrap().value,original.value);
 let mut conflict=original.clone();conflict.value="OUTRA".into();ins.attributes.push(conflict);let before=ins.attributes.clone();assert_eq!(drawing::normalize_parent_tag(ins),Err(()));assert_eq!(ins.attributes,before);
}

#[test]
fn f1_05_primeira_busca_reinicia_ao_fechar_ou_trocar_diretamente_projeto(){
 for close in [false,true]{
  let (_a,mut app)=fixture(4);let (_b,other)=fixture(4);let repo=session(&other).repo.clone();drop(other);
  let task=app.project_surf("CR100".into());drive(&mut app,task);ok(&app);assert_eq!(app.palettes.electrical.project.surf_cursor,0);
  let task=app.project_surf("CR100".into());drive(&mut app,task);ok(&app);assert_eq!(app.palettes.electrical.project.surf_cursor,1);
  if close{command(&mut app,"AECLOSEPROJECT");assert!(app.palettes.electrical.project.surf_query.is_empty());}
  let task=app.project_open(Some(repo.manifest.clone()));drive(&mut app,task);ok(&app);let task=app.project_surf("CR100".into());drive(&mut app,task);ok(&app);assert_eq!(app.palettes.electrical.project.surf_cursor,0);assert_eq!(app.palettes.electrical.project.state.selected,Some(session(&app).manifest.sheets[0].id.to_string()));
 }
}
