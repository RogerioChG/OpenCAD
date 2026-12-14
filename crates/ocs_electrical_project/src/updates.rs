//! Commits explícitos e reexecutáveis de desenho/SQLite. Cada arquivo só é aceito
//! no seu digest de antes ou de depois. Um commit parcial continua como tarefa pendente.
use crate::{db,Session,Result,hash,guid};
use serde::{Serialize,Deserialize};

#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct FileChange {pub sheet:db::Guid,pub path:String,pub before:Vec<u8>,pub after:Vec<u8>}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Update {pub files:Vec<FileChange>,pub forward:Vec<db::LogicalOp>,pub reverse:Vec<db::LogicalOp>,
 /// Alteração opcional dos padrões, publicada e recuperada com os desenhos.
 #[serde(default,skip_serializing_if="Option::is_none")] pub manifest:Option<FileChange>}
impl Update {
 pub fn reversed(&self)->Self {let reverse=|f:&FileChange|FileChange{sheet:f.sheet.clone(),path:f.path.clone(),before:f.after.clone(),after:f.before.clone()};Self{files:self.files.iter().map(reverse).collect(),forward:self.reverse.clone(),reverse:self.forward.clone(),manifest:self.manifest.as_ref().map(reverse)}}
}
impl Session {
 pub async fn queue_update(&mut self,kind:&str,mut update:Update)->Result<db::Guid>{
  self.validate_update(&update)?;
  if hash(&self.repo.read(self.repo.filename()?).await?)!=self.manifest_hash{return Err("Project manifest changed outside the active session".into());}
  if let Some(file)=&mut update.manifest{
   // Desfazer/refazer restauram os padrões, mantendo a revisão monotônica.
   let mut next=crate::Manifest::parse(&file.after)?;
   next.revision=self.manifest.revision.checked_add(1).ok_or("Project revision overflow")?;
   file.after=next.bytes()?;
  }
  // Recusas de fonte ocorrem antes de criar tarefa ou invalidar o índice.
  for file in update.files.iter().chain(update.manifest.iter()){
   if self.repo.read(&file.path).await?!=file.before{return Err(format!("{} changed since the operation; task and drawing were preserved",file.path));}
  }
  let id=guid()?;
  let task=db::PendingTask{op_id:id.clone(),kind:kind.into(),state:db::TaskState::Pending,objects:vec![],expected_revisions:update.files.iter().map(|f|(f.sheet.to_string(),hash(&f.before))).collect(),payload:serde_json::to_string(&update).map_err(|e|e.to_string())?};
  self.apply(vec![db::LogicalOp::PutTask(task)]).await?;Ok(id)
 }
 fn validate_update(&self,update:&Update)->Result<()> {
  let mut seen=std::collections::HashSet::new();
  for file in &update.files {
   if !self.manifest.sheets.iter().any(|s|s.id==file.sheet&&s.path==file.path)||!seen.insert(file.sheet.clone()){return Err("Update does not match the active project sheets".into());}
  }
  if let Some(file)=&update.manifest{
   if file.sheet!=self.manifest.id||file.path!=self.repo.filename()?{return Err("Update does not match the active project sheets".into());}
   let before=crate::Manifest::parse(&file.before)?;let after=crate::Manifest::parse(&file.after)?;
   let mut base=self.manifest.clone();base.defaults=before.defaults.clone();base.revision=before.revision;
   let mut candidate=base.clone();candidate.defaults=after.defaults.clone();candidate.revision=after.revision;
   if base!=before||candidate!=after{return Err("Project identity cannot change during editing".into());}
  }
  Ok(())
 }
 pub async fn recover_update(&mut self,id:&db::Guid)->Result<Update>{
  let task:db::PendingTask=serde_json::from_value(self.repo.logical(&self.manifest,serde_json::json!({"op":"task","guid":id})).await?).map_err(|e|format!("Project update task not found: {e}"))?;
  let update:Update=serde_json::from_str(&task.payload).map_err(|e|format!("Invalid project update: {e}"))?;
  self.validate_update(&update)?;
  if task.state==db::TaskState::Done{self.refresh().await?;return Ok(update);}
  // Invalida ANTES de publicar arquivos. Uma falha SQL posterior pode deixar uma
  // operação parcial recuperável e nunca pode deixar uma projeção Fresh.
  self.stale("Project update is pending; source files may change").await?;
  // Confere todas as fontes antes de publicar a primeira substituição. Dados
  // conflitantes são mantidos; a recuperação explícita nunca sobrescreve um desenho mais novo.
  for file in update.files.iter().chain(update.manifest.iter()) {let current=self.repo.read(&file.path).await?;if current!=file.before&&current!=file.after{return Err(format!("{} changed since the operation; task and drawing were preserved",file.path));}}
  for file in update.files.iter().chain(update.manifest.iter()) {let current=self.repo.read(&file.path).await?;if current!=file.after{self.repo.write(&file.path,&file.after,Some(&hash(&file.before)),false).await?;}}
  if let Some(file)=&update.manifest{self.manifest=crate::Manifest::parse(&file.after)?;self.manifest_hash=hash(&file.after);}
  self.repo.logical(&self.manifest,serde_json::json!({"op":"advance_task","guid":id,"payload":task.payload,"complete":false})).await?;
  self.repo.logical(&self.manifest,serde_json::json!({"op":"advance_task","guid":id,"payload":task.payload,"complete":true})).await?;
  self.refresh().await?;
  Ok(update)
 }
}
