//! Electrical Project Manager. Messages carry a project epoch, so stale
//! callbacks/controls never act on another project. No storage lives in UI.
use std::collections::HashSet;
use iced::{Element,Length,widget::{column,container}};
use crate::ui::{kit,message::Message,dock::{PanelId,ElectricalPanelKind,Chrome}};

#[derive(Debug,Clone)]
pub enum ProjectMsg {
    Command {epoch:u64,name:String},
    Select {epoch:u64,id:String},
    Open {epoch:u64,id:String},
    Fold {epoch:u64,folder:String},
    Filter {epoch:u64,text:String},
    Page {epoch:u64,page:usize},
    Field {epoch:u64,index:usize,value:String},
    FormPage {epoch:u64,page:usize},
    Submit {epoch:u64},Cancel {epoch:u64},
    Recent {epoch:u64,path:String},
    Recover {epoch:u64,id:String},
    Planned {epoch:u64,id:String},
    Done(u64),
}
impl ProjectMsg {pub fn epoch(&self)->u64 {match self {
    Self::Command{epoch,..}|Self::Select{epoch,..}|Self::Open{epoch,..}|Self::Fold{epoch,..}|Self::Filter{epoch,..}|Self::Page{epoch,..}|Self::Field{epoch,..}|Self::FormPage{epoch,..}|Self::Submit{epoch}|Self::Cancel{epoch}|Self::Recent{epoch,..}|Self::Recover{epoch,..}|Self::Planned{epoch,..}=>*epoch,Self::Done(epoch)=>*epoch,
}}}
#[derive(Debug,Default)]
pub struct State {pub selected:Option<String>,pub selected_function:Option<String>,pub folded:HashSet<String>,pub filter:String,pub page:usize,pub form:Option<Form>,pub choose_project:bool}
#[derive(Debug,Clone)]
pub struct Form {pub command:String,pub title:String,pub fields:Vec<Field>,pub tabs:Vec<String>,pub page:usize}
#[derive(Debug,Clone)]
pub struct Field {pub key:String,pub label:String,pub value:String,pub page:usize}
#[derive(Debug,Clone)]
pub struct SheetRow {pub id:String,pub number:String,pub description:String,pub path:String,pub folder:String,pub status:String}
#[derive(Debug,Clone)]
pub struct TaskRow {pub id:String,pub description:String}
#[derive(Debug,Clone)]
pub struct FunctionRow {pub id:String,pub description:String,pub placed:bool}
#[derive(Default)]
pub struct Model {pub name:Option<String>,pub source:String,pub sheets:Vec<SheetRow>,pub folders:Vec<String>,pub details:Vec<(String,String)>,pub preview:Option<Preview>,pub tasks:Vec<TaskRow>,pub functions:Vec<FunctionRow>,pub recent:Vec<String>,pub available_projects:Vec<(String,String)>,pub busy:bool,pub status:String,pub error:Option<String>}
#[derive(Debug,Clone)]
pub enum Preview {Image(iced::widget::image::Handle),Schematic(iced::widget::svg::Handle)}
fn msg(value:ProjectMsg)->Message{Message::ElectricalProject(value)}
fn button<'a>(epoch:u64,name:&str,title:&str,enabled:bool)->Element<'a,Message>{kit::text_button(crate::t!(title).into_owned(),enabled.then(||msg(ProjectMsg::Command{epoch,name:name.into()})),false)}

fn stored_project_picker<'a>(epoch:u64,state:&'a State,projects:Vec<(String,String)>,ready:bool)->Element<'a,Message>{
 let mut filter=kit::search_field(&crate::t!("Filter projects"),&state.filter,move|text|msg(ProjectMsg::Filter{epoch,text}));
 if !ready{filter=filter.on_input_maybe(None::<fn(String)->Message>);}
 let empty=projects.is_empty();
 let query=state.filter.trim().to_lowercase();
 let mut rows=column![].spacing(4);
 let mut shown=0;
 for (path,title) in projects{
  if !query.is_empty()&&!title.to_lowercase().contains(&query)&&!path.to_lowercase().contains(&query){continue;}
  shown+=1;
  let title=if title.trim().is_empty(){path.rsplit('/').next().unwrap_or(&path).to_string()}else{title};
  let row=iced::widget::button(column![kit::name_text(title),kit::footer_text(path.clone())].spacing(2))
    .width(Length::Fill).padding(6).style(kit::text_button_style(false))
    .on_press_maybe(ready.then(||msg(ProjectMsg::Recent{epoch,path:path.clone()})));
  rows=rows.push(super::plugin_dialog::isolated_tab_page(&path,0,row.into()));
 }
 let content=if empty{kit::empty_state(crate::t!("No stored projects. Create a project or import a project package.").into_owned())}
   else if shown==0{kit::empty_state(crate::t!("No projects match the filter.").into_owned())}
   else{kit::scroll_area(rows)};
 let picker=column![kit::band(kit::name_text(crate::t!("Open stored project").into_owned())),kit::band(filter),
   container(content).height(Length::Fill),
   kit::toolbar(vec![kit::text_button(crate::t!("Cancel").into_owned(),ready.then(||msg(ProjectMsg::Cancel{epoch})),false)])]
   .height(Length::Fill);
 super::plugin_dialog::isolated_tab_page(&format!("electrical-project-picker:{epoch}"),0,picker.into())
}

pub fn view<'a>(epoch:u64,state:&'a State,model:Model,width:f32,chrome:Chrome)->Element<'a,Message>{
 let id=PanelId::Electrical(ElectricalPanelKind::Project);
 let title=crate::ui::dock::title_bar(id,crate::t!("Electrical Project Manager").into_owned(),chrome);
 let ready=!model.busy;
 let mut header=vec![button(epoch,"AENEWPROJECT","New",ready),button(epoch,"AEOPENPROJECT","Open",ready),button(epoch,"AECLOSEPROJECT","Close",ready&&model.name.is_some())];
 if model.name.is_none(){header.push(button(epoch,"AEIMPORTWDP","Import WDP",ready));}
 let mut body=column![kit::band(kit::toolbar(header))];
 if let Some(error)=model.error {body=body.push(kit::band(kit::footer_text(error)));}
 if model.busy {body=body.push(kit::band(kit::footer_text(crate::t!("Project operation in progress").into_owned())));}
 if state.choose_project{
   body=body.push(stored_project_picker(epoch,state,model.available_projects,ready));
   return kit::palette(title,body,width);
 }
 if let Some(form)=&state.form {
   body=body.push(kit::band(kit::name_text(form.title.clone())));
   if !form.tabs.is_empty(){body=body.push(kit::tabs(form.tabs.iter().enumerate().map(|(page,title)|(crate::t!(title.as_str()).into_owned(),msg(ProjectMsg::FormPage{epoch,page}))).collect(),form.page));}
   let mut fields=column![];
   for (index,field) in form.fields.iter().enumerate().filter(|(_,field)|form.tabs.is_empty()||field.page==form.page){
     fields=fields.push(kit::row_view(kit::name_text(crate::t!(field.label.as_str()).into_owned()),kit::search_field("",&field.value,move|value|msg(ProjectMsg::Field{epoch,index,value})).into(),false,None));
   }
   let page_id=format!("electrical-project:{epoch}:{}",form.command);
   let fields=super::plugin_dialog::isolated_tab_page(&page_id,form.page,fields.into());
   body=body.push(kit::scroll_area(fields)).push(kit::toolbar(vec![kit::text_button(crate::t!("Apply").into_owned(),ready.then(||msg(ProjectMsg::Submit{epoch})),true),kit::text_button(crate::t!("Cancel").into_owned(),ready.then(||msg(ProjectMsg::Cancel{epoch})),false)]));
   return kit::palette(title,body,width);
 }
 let Some(name)=model.name else {
   body=body.push(kit::empty_state(crate::t!("Create or open an electrical project.").into_owned()));
   let mut recents=column![];for path in model.recent{let caption=path.clone();recents=recents.push(kit::tree_row(caption).on_press(msg(ProjectMsg::Recent{epoch,path})).view());}
   body=body.push(kit::scroll_area(recents));return kit::palette(title,body,width);
 };
 body=body.push(kit::band(kit::name_text(name))).push(kit::band(kit::footer_text(model.source)));
 body=body.push(kit::toolbar(vec![button(epoch,"AEPROJECTPROPERTIES","Properties",ready),button(epoch,"AESAVEPROJECT","Save project",ready),button(epoch,"AEREBUILDINDEX","Rebuild index",ready)]));
 body=body.push(kit::tabs(vec![(crate::t!("Sheets").into_owned(),msg(ProjectMsg::Page{epoch,page:0})),(crate::t!("Planned Functions").into_owned(),msg(ProjectMsg::Page{epoch,page:1})),(crate::t!("Pending Tasks").into_owned(),msg(ProjectMsg::Page{epoch,page:2}))],state.page));
 body=body.push(kit::band(kit::search_field(&crate::t!("Filter"),&state.filter,move|text|msg(ProjectMsg::Filter{epoch,text}))));
 let mut content=column![];
 match state.page {
  1=>{
   content=content.push(kit::toolbar(vec![button(epoch,"AEPLANFUNCTION","New function",ready),button(epoch,"AEPLACEFUNCTION","Place function",ready&&state.selected_function.is_some()),button(epoch,"AEUNPLACEFUNCTION","Unplace function",ready&&state.selected_function.is_some())]));
   for function in model.functions{let id=function.id;content=content.push(kit::tree_row(format!("{} {}",if function.placed{"●"}else{"○"},function.description)).selected(state.selected_function.as_ref()==Some(&id)).on_press(msg(ProjectMsg::Planned{epoch,id})).view());}
  }
  2=>{for task in model.tasks{content=content.push(kit::tree_row(task.description).on_press(msg(ProjectMsg::Recover{epoch,id:task.id})).view());}}
  _=>{
   content=content.push(kit::toolbar(vec![button(epoch,"AEADDDRAWINGS","Add drawings",ready),button(epoch,"AENEWSHEET","New sheet",ready),button(epoch,"AEADDCURRENT","Add current",ready)]));
   let mut folders=std::collections::BTreeMap::<String,Vec<SheetRow>>::new();
   for folder in model.folders{folders.entry(folder).or_default();}
   for sheet in model.sheets{if state.filter.is_empty()||format!("{} {} {}",sheet.number,sheet.description,sheet.path).to_lowercase().contains(&state.filter.to_lowercase()){folders.entry(sheet.folder.clone()).or_default().push(sheet);}}
   for (folder,sheets) in folders{
     let open=!state.folded.contains(&folder);
     content=content.push(kit::tree_row(if folder.is_empty(){crate::t!("Project sheets").into_owned()}else{folder.clone()}).fold(open,msg(ProjectMsg::Fold{epoch,folder})).view());
     if open{for sheet in sheets{let id=sheet.id;let label=format!("{}  {}  {}",sheet.number,sheet.description,sheet.status);
       content=content.push(kit::tree_row(label).depth(1).selected(state.selected.as_ref()==Some(&id)).on_press(msg(ProjectMsg::Select{epoch,id:id.clone()})).on_double_click(msg(ProjectMsg::Open{epoch,id})).view());
     }}
   }
   content=content.push(kit::toolbar(vec![button(epoch,"AEPREV","Previous",ready),button(epoch,"AENEXT","Next",ready),button(epoch,"AESHEETPROPERTIES","Sheet properties",ready&&state.selected.is_some())]));
   content=content.push(kit::toolbar(vec![button(epoch,"AEMOVESHEETUP","Move up",ready&&state.selected.is_some()),button(epoch,"AEMOVESHEETDOWN","Move down",ready&&state.selected.is_some()),button(epoch,"AEREMOVESHEET","Remove from project",ready&&state.selected.is_some())]));
   for (label,value) in model.details{content=content.push(kit::row_view(kit::name_text(crate::t!(label.as_str()).into_owned()),kit::footer_text(value),false,None));}
   if let Some(preview)=model.preview{let image:Element<'a,Message>=match preview{Preview::Image(handle)=>iced::widget::image(handle).height(180).into(),Preview::Schematic(handle)=>iced::widget::svg(handle).height(180).into()};content=content.push(image);}
  }
 }
 body=body.push(container(kit::scroll_area(content)).height(Length::Fill));
 body=body.push(kit::toolbar(vec![button(epoch,"AEPROJUPDATE","Update project",ready),button(epoch,"AESURF","Surfer",ready),button(epoch,"AEZIPPROJECT","Package",ready)]));
 body=body.push(kit::toolbar(vec![button(epoch,"AECOPYPROJECT","Copy project",ready),button(epoch,"AEIMPORTWDP","Import WDP",ready),button(epoch,"AEEXPORTWDP","Export WDP",ready)]));
 body=body.push(kit::footer(kit::footer_text(model.status)));
 kit::palette(title,body,width)
}

#[cfg(test)]
#[path = "electrical_project_focus_tests.rs"]
mod focus_tests;

#[cfg(test)]
#[path = "electrical_project_picker_tests.rs"]
mod picker_tests;

#[cfg(test)]
#[path = "electrical_project_wdp_tests.rs"]
mod wdp_import_tests;
