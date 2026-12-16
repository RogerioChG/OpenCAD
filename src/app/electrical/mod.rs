//! A guia Elétrica executada sobre o desenho (as ferramentas esquemáticas do
//! AutoCAD Electrical): os comandos `AE*` da guia Elétrica da faixa de opções.
//!
//! Os passos interativos (caixas de diálogo, seleção de pontos e objetos) ficam
//! em [`commands`]; o que eles decidem vira um [`Request`] enfileirado aqui e
//! executado pelo comando oculto `_AEAPPLY`, que tem a aplicação inteira à
//! mão (desfazer, blocos, camadas, a cena).

mod commands;
mod drawing;
mod graphics;
mod ids;
mod live;
mod messages;
#[cfg(test)]
mod i18n_tests;
#[cfg(test)]
mod ui_gate_demo_tests;
pub(in crate::app) mod panel;
#[cfg(feature="electrical-project")]
pub(in crate::app) mod project;
mod signals;
mod association;
mod sync;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use document::entities::{Insert, Line};
use document::types::Vector3;
use document::{EntityType, Handle};
use iced::Task;
use ocs_electrical as el;
use el::geom::{p, P2};

use crate::app::{Message, OpenCADStudio};

/// O que um comando elétrico pede ao desenho.
#[derive(Debug, Clone)]
pub(super) enum Request {
    /// Gravar as configurações do projeto no bloco `WD_M`.
    Settings(el::settings::Settings),
    InsertLadder(el::ladder::Ladder),
    Graphics(graphics::Action),
    ReviseDialog(u64),
    /// Abrir a caixa de diálogo Inserir componente para `symbol` inserido em `at`.
    ComponentDialog { symbol: String, at: P2 },
    InsertComponent { symbol: String, at: P2, values: Vec<(String, String)> },
    /// Abrir a caixa de diálogo Editar componente.
    EditDialog(u64),
    EditComponent { key: u64, values: Vec<(String, String)> },
    EraseComponents(Vec<u64>),
    /// Refazer a tag de todo componente cuja tag não é fixa.
    Retag,
    ToggleNoNc(u64),
    FixTag(u64),
    Xref,
    WireNumbers { all: bool, fixed: bool },
    EditWireNumberDialog(u64),
    EditWireNumber { key: u64, text: String, fixed: bool },
    EraseWireNumbers(Option<Vec<u64>>),
    FixWireNumber(u64),
    AddRung(P2),
    DotTees,
    Report { kind: el::reports::ReportKind, csv: Option<String> },
    Audit,
    ZoomTo(u64),
    /// Gravar os tipos de fio (`AEWIRETYPE`) e criar as camadas que faltam.
    WireTypes(el::settings::Settings),
    SyncWireTypes { signals: bool, layers: Vec<String> },
    UpdateLive,
    /// Passar os fios `keys` para o tipo de fio da camada `layer` (`AECONVERTWIRETYPE`).
    ConvertWireType { keys: Vec<u64>, layer: String },
}

/// Um pedido aguardando na [`DocQueue`] de um documento.
#[derive(Debug)]
enum Job {
    Electrical(Request),
    Signal(signals::SigRequest),
}

#[derive(Debug)]
struct Queued {
    job: Job,
    /// A alteração continua o comando que a enfileirou (os pontos dos
    /// fios que o AEWIRE desenhou): ela entra no passo de desfazer desse comando.
    follows: bool,
}

/// Os pedidos que os comandos elétricos de um documento enfileiraram, à espera
/// do `_AEAPPLY`/`_AESIGAPPLY` oculto. Cada guia de documento tem uma; um comando
/// guarda um clone da fila do documento em que foi iniciado, de modo que o que
/// ele pede é executado nesse documento, seja qual for a guia atual quando
/// o despacho rodar.
#[derive(Clone, Default)]
pub(in crate::app) struct DocQueue(Arc<Mutex<VecDeque<Queued>>>);

impl DocQueue {
    fn put(&self, job: Job, follows: bool) {
        if let Ok(mut q) = self.0.lock() {
            q.push_back(Queued { job, follows });
        }
    }

    /// Enfileira `r` e devolve o resultado que o executa.
    pub(super) fn push(&self, r: Request) -> crate::command::CmdResult {
        self.put(Job::Electrical(r), false);
        crate::command::CmdResult::Dispatch("_AEAPPLY".into())
    }

    /// [`Self::push`] para a última alteração de um comando que já alterou
    /// o desenho: um só UNDO desfaz as duas.
    pub(super) fn push_following(&self, r: Request) -> crate::command::CmdResult {
        self.put(Job::Electrical(r), true);
        crate::command::CmdResult::Dispatch("_AEAPPLY".into())
    }

    /// Enfileira um pedido de sinal e devolve o resultado que o executa.
    fn push_signal(&self, r: signals::SigRequest) -> crate::command::CmdResult {
        self.put(Job::Signal(r), false);
        crate::command::CmdResult::Dispatch("_AESIGAPPLY".into())
    }

    fn take(&self) -> Vec<Queued> {
        self.0.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default()
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.0.lock().map(|q| q.len()).unwrap_or_default()
    }
}

/// O estado da guia Elétrica de uma guia de documento.
#[derive(Default)]
pub(in crate::app) struct TabState {
    queue: DocQueue,
    pending_live: Option<Box<association::Changes>>,
    /// Índice derivado exclusivo deste desenho; descartado junto com a aba.
    connectivity: std::rc::Rc<std::cell::RefCell<live::ConnectivityState>>,
    /// Profundidade de aninhamento do pedido em execução.
    depth: u32,
    /// O pedido em execução já abriu seu passo de desfazer.
    step_open: bool,
    /// O estado da paleta Componentes elétricos deste desenho.
    pub(in crate::app) panel: panel::PanelTab,
}

/// Executa o que cada documento enfileirou, cada um no seu documento: a guia
/// em que o despacho chega não precisa ser a que enfileirou.
pub(super) fn apply_queued(app: &mut OpenCADStudio) {
    for j in 0..app.tabs.len() {
        for q in app.tabs[j].electrical.queue.take() {
            // A execução da última alteração do comando, ainda no topo.
            let run = if q.follows { app.tabs[j].history.undo_stack.top_run() } else { None };
            match q.job {
                Job::Electrical(r) => app.electrical(j, r),
                Job::Signal(r) => app.signal(j, r),
            }
            if let Some(run) = run {
                app.finish_pending_history(j);
                app.tabs[j].history.join_run(run);
            }
        }
    }
}

fn start_apply(app: &mut OpenCADStudio, _text: &str, _i: usize) -> Option<Task<Message>> {
    apply_queued(app);
    Some(fit_report_window(app))
}

/// Largura da janela própria de um relatório aberto: o relatório substitui a
/// caixa de opções na mesma janela, que guardaria a largura dela (560 px) e
/// apertaria as colunas umas sobre as outras. A janela cresce até a largura que
/// o relatório pede, sem passar da janela principal; em tela, nada muda.
fn fit_report_window(app: &mut OpenCADStudio) -> Task<Message> {
    let Some(def) = app.plugins.plugin_dialog_state.as_ref().map(|s| &s.def) else { return Task::none() };
    let (Some(width), true) = (def.width, def.column_widths.contains_key(commands::REPORT_TABLE)) else { return Task::none() };
    let (main_w, _) = app.win_size;
    // Folga para o preenchimento e a barra de rolagem da janela.
    let mut want = width + 40.0;
    if main_w > 0.0 {
        want = want.min(main_w * 0.95);
    }
    app.fit_tool_window_page(crate::app::ModalKind::PluginDialog, Some(iced::Size::new(want, 0.0)))
}

inventory::submit!(crate::app::commands::AppCommandStart::internal(&["_AEAPPLY"], start_apply));

fn h(key: u64) -> Handle {
    Handle::new(key)
}

fn v3(q: P2) -> Vector3 {
    Vector3::new(q.x, q.y, 0.0)
}

impl OpenCADStudio {
    /// A fila de pedidos da guia de documento `i`, para um comando iniciado nela.
    pub(in crate::app::electrical) fn el_queue(&self, i: usize) -> DocQueue {
        self.tabs[i].electrical.queue.clone()
    }

    /// Executa `f` como um só pedido elétrico na guia `i`: quantas alterações ele
    /// fizer, também por pedidos aninhados, elas formam um só passo de desfazer.
    fn el_request(&mut self, i: usize, f: impl FnOnce(&mut Self)) {
        let outer = self.tabs[i].electrical.depth == 0;
        if outer {
            self.tabs[i].electrical.step_open = false;
        }
        self.tabs[i].electrical.depth += 1;
        f(self);
        // `f` pode ter fechado a guia.
        if let Some(tab) = self.tabs.get_mut(i) {
            tab.electrical.depth = tab.electrical.depth.saturating_sub(1);
            if outer {
                tab.electrical.step_open = false;
            }
        }
    }

    /// Abre o passo de desfazer do pedido em execução, chamado `label`,
    /// a menos que uma alteração anterior do pedido já o tenha aberto.
    pub(in crate::app::electrical) fn el_undo(&mut self, i: usize, label: &'static str) {
        if self.tabs[i].electrical.step_open && self.tabs[i].history.pending.is_some() {
            return;
        }
        self.push_undo_snapshot(i, label);
        self.tabs[i].electrical.step_open = true;
    }

    pub(in crate::app::electrical) fn electrical_snapshot(&self, i: usize) -> drawing::Snapshot {
        // A seção dos fios segue o idioma da interface: vírgula em pt-BR, ponto nos demais.
        let comma = ocs_base::i18n::loader().current_languages().first().is_some_and(|l| l.language.as_str() == "pt");
        el::settings::set_decimal_comma(comma);
        live::snapshot(&self.tabs[i])
    }

    /// Cria as camadas elétricas e os blocos de anotação que faltam no desenho.
    fn electrical_prepare(&mut self, i: usize) {
        let text_h = self.electrical_snapshot(i).schematic.settings.text_height;
        if drawing::ensure_layers(&mut self.tabs[i].scene.session.document) {
            self.sync_layer_panel(i);
        }
        drawing::ensure_annotation_blocks(&mut self.tabs[i].scene, text_h);
    }

    /// Navegar até um componente é estado de sessão: atualiza seleção, vista
    /// e paleta sem transformar a aproximação em alteração pendente de salvar.
    fn electrical_focus_entities(&mut self, i: usize, handles: &[Handle]) {
        let tab = &mut self.tabs[i];
        // Não absorve um ZOOM/PAN genérico anterior que ainda aguarda o pulso:
        // ele mantém a semântica do programa, assim como uma edição já pendente.
        if tab.scene.epochs.camera_generation != tab.last_synced_camera_gen
            && tab.active_block_edit.is_none()
            && (tab.scene.session.active_viewport.is_some() || tab.scene.sync_camera_to_document())
        {
            tab.dirty = true;
        }
        tab.scene.session.deselect_all();
        tab.scene.select_entities(handles);
        if tab.scene.zoom_to_entities(handles) {
            // Consome somente a geração desta aproximação elétrica. O pulso
            // não deve gravá-la no documento nem marcar a aba como modificada.
            // A câmera segue disponível para um salvamento explícito posterior.
            tab.last_synced_camera_gen = tab.scene.epochs.camera_generation;
            if tab.active_block_edit.is_some() {
                let camera = tab.scene.view_state.camera.borrow().clone();
                if let Some(session) = tab.active_block_edit_session_mut() {
                    session.editor_camera = camera;
                }
            }
        }
        if i == self.active_tab {
            self.traverse_rescaled(i);
            self.refresh_selected_grips();
            self.refresh_properties();
        }
    }

    fn el_add(&mut self, i: usize, mut entities: Vec<EntityType>) -> Vec<Handle> {
        if entities.is_empty() {
            return Vec::new();
        }
        // Todo objeto elétrico nasce com seu ID estável (F0.2).
        entities.iter_mut().for_each(drawing::stamp_added);
        self.tabs[i].dirty = true;
        self.tabs[i].scene.add_entities(entities)
    }

    fn el_erase(&mut self, i: usize, handles: &[Handle]) {
        if handles.is_empty() {
            return;
        }
        self.tabs[i].dirty = true;
        self.tabs[i].scene.erase_entities(handles);
    }

    fn el_update(&mut self, i: usize, e: EntityType) {
        self.tabs[i].dirty = true;
        self.tabs[i].scene.update_entity(e);
    }

    fn el_insert(&self, i: usize, key: u64) -> Option<Insert> {
        match self.tabs[i].scene.session.document.get_entity(h(key)) {
            Some(EntityType::Insert(ins)) => Some(ins.clone()),
            _ => None,
        }
    }

    fn el_say(&mut self, text: impl AsRef<str>) {
        self.command_line.push_output(text.as_ref());
    }

    fn el_error(&mut self, text: impl AsRef<str>) {
        // As crates do projeto devolvem mensagens em inglês: traduzidas aqui.
        self.command_line.push_error(&messages::localize(text.as_ref()));
    }

    /// Executa um pedido: um passo de desfazer.
    pub(super) fn electrical(&mut self, i: usize, r: Request) {
        self.el_request(i, |app| app.electrical_one(i, r));
    }

    fn electrical_one(&mut self, i: usize, r: Request) {
        match r {
            Request::Graphics(action) => {
                if let Err(error) = self.el_graphics(i, action) { self.el_error(error); }
            }
            Request::ReviseDialog(key) => commands::reference_commands::revise(self, i, key),
            Request::Settings(s) => {
                let snap = self.electrical_snapshot(i);
                let old = &snap.schematic.settings;
                let iec_changed = old.combined_iec != s.combined_iec || (s.combined_iec && (old.installation != s.installation || old.location != s.location));
                if iec_changed {
                    if let Err(error) = graphics::check_settings(&snap.schematic, &s) { self.el_error(error); return; }
                }
                if old.grid != s.grid && s.tag_mode == el::settings::TagMode::LineRef {
                    let mut planned = snap.clone();
                    planned.schematic.settings = s.clone();
                    if let Err(error) = self.retag_guard(i, &planned) { self.el_error(error); return; }
                }
                self.el_undo(i, "AEPROPERTIES");
                self.electrical_prepare(i);
                // Mudar "Desenhar degraus" nas propriedades também é a última escolha da sessão.
                if snap.schematic.settings.draw_rungs != s.draw_rungs {
                    self.palettes.electrical.ladder_draw_rungs = Some(s.draw_rungs);
                }
                let e = drawing::settings_insert(&self.tabs[i].scene.session.document, snap.settings_insert, &s);
                if snap.settings_insert.is_some() {
                    self.el_update(i, e);
                } else {
                    self.el_add(i, vec![e]);
                }
                if iec_changed {
                    if let Err(error) = self.el_graphics(i, graphics::Action::Update) { self.el_error(error); }
                }
                if old.grid != s.grid {
                    self.el_grid_marks(i, &s);
                    self.el_references_changed(i);
                    // F2-06: a grade do desenho passa também ao manifesto.
                    #[cfg(feature = "electrical-project")]
                    self.mirror_reference(i);
                }
                // F2-06: numa folha de projeto, as referências entre folhas
                // (desta e das abas abertas que apontam para ela) seguem o
                // novo sistema de referência no mesmo passo; a atualização
                // local acima só conhece os pares da própria folha.
                #[cfg(feature = "electrical-project")]
                if old.grid != s.grid || old.xref_format != s.xref_format || iec_changed {
                    self.refresh_project_refs(i);
                }
                self.el_say(crate::t!("Drawing properties saved: %{summary}", summary = s.describe()));
            }
            Request::InsertLadder(l) => self.el_insert_ladder(i, l),
            Request::ComponentDialog { symbol, at } => {
                let snap = self.electrical_snapshot(i);
                // F2-10: a tag sugerida é única no projeto, como no ACADE.
                let external = self.external_parent_tags(i);
                let cmd = commands::ComponentDialog::insert(self.el_queue(i), &snap, &symbol, at, &external);
                self.set_active_command(i, Box::new(cmd));
            }
            Request::InsertComponent { symbol, at, values } => self.el_insert_component(i, &symbol, at, values),
            Request::EditDialog(key) => {
                let snap = self.electrical_snapshot(i);
                match commands::ComponentDialog::edit(self.el_queue(i), &snap, key) {
                    Some(cmd) => self.set_active_command(i, Box::new(cmd)),
                    None => self.el_error(crate::t!("That is not an electrical component.")),
                }
            }
            Request::EditComponent { key, mut values } => {
                if let Err(error) = graphics::prepare_values(&self.electrical_snapshot(i).schematic, Some(key), &mut values) {
                    self.el_error(error); return;
                }
                let Some(mut ins) = self.el_insert(i, key) else { return };
                self.el_undo(i, "AEEDITCOMPONENT");
                // Uma tag fixa mantém o nome do seu atributo (TAG1F).
                let fixed = ins.attributes.iter().any(|a| a.tag.eq_ignore_ascii_case("TAG1F"));
                let vals: Vec<(&str, String)> =
                    values.iter().map(|(k, v)| (if fixed && k == "TAG1" { "TAG1F" } else { k.as_str() }, v.clone())).collect();
                if drawing::set_attributes(&mut ins, &vals) {
                    self.el_update(i, EntityType::Insert(ins));
                }
                self.el_update_xrefs(i);
            }
            Request::EraseComponents(keys) => self.el_erase_components(i, &keys),
            Request::Retag => {
                let snap = self.electrical_snapshot(i);
                match self.retag_guard(i, &snap) {
                    Ok(()) => self.el_retag(i),
                    Err(error) => self.el_error(error),
                }
            }
            Request::ToggleNoNc(key) => self.el_toggle_nonc(i, key),
            Request::FixTag(key) => {
                let Some(mut ins) = self.el_insert(i, key) else { return };
                if drawing::normalize_parent_tag(&mut ins).is_err(){
                    self.el_error(crate::t!("Conflicting parent tag attributes; repair the drawing before updating."));return;
                }
                let Some(a) = ins.attributes.iter_mut().find(|a| ["TAG1", "TAG1F"].iter().any(|t| a.tag.eq_ignore_ascii_case(t))) else {
                    self.el_error(crate::t!("Only a parent component's tag can be fixed."));
                    return;
                };
                self.el_undo(i, "AEFIXTAG");
                let fixed = a.tag.eq_ignore_ascii_case("TAG1");
                a.tag = if fixed { "TAG1F".into() } else { "TAG1".into() };
                let tag = a.value.clone();
                self.el_update(i, EntityType::Insert(ins));
                self.el_say(if fixed { crate::t!("%{tag}: tag fixed; retagging keeps it.", tag = tag) } else { crate::t!("%{tag}: tag released.", tag = tag) });
            }
            Request::Xref => {
                self.el_undo(i, "AEXREF");
                let n = self.el_update_xrefs(i);
                self.el_say(crate::t!("Cross-references updated on %{count} component(s).", count = n));
            }
            Request::WireNumbers { all, fixed } => {
                self.el_wire_numbers(i, all, fixed);
                // Setas de sinal mostram o número do fio que carregam.
                self.signal(i, signals::SigRequest::Update { report: false });
            }
            Request::EditWireNumberDialog(key) => {
                let snap = self.electrical_snapshot(i);
                match snap.wire_numbers.iter().find(|n| n.handle.value() == key) {
                    Some(n) => self.set_active_command(i, Box::new(commands::WireNumberDialog::new(self.el_queue(i), key, &n.text, n.fixed))),
                    None => self.el_error(crate::t!("That is not a wire number.")),
                }
            }
            Request::EditWireNumber { key, text, fixed } => {
                let Some(mut ins) = self.el_insert(i, key) else { return };
                self.el_undo(i, "AEEDITWIRENO");
                self.electrical_prepare(i);
                drawing::set_attributes(&mut ins, &[("WIRENO", text)]);
                ins.common.layer = if fixed { "WIREFIXED".into() } else { "WIRENO".into() };
                self.el_update(i, EntityType::Insert(ins));
            }
            Request::EraseWireNumbers(keys) => {
                let snap = self.electrical_snapshot(i);
                let handles: Vec<Handle> = snap
                    .wire_numbers
                    .iter()
                    .filter(|n| keys.as_ref().is_none_or(|k| k.contains(&n.handle.value())))
                    .map(|n| n.handle)
                    .collect();
                if handles.is_empty() {
                    self.el_say(crate::t!("No wire numbers to erase."));
                    return;
                }
                self.el_undo(i, "AEERASEWIRENUM");
                self.el_erase(i, &handles);
                self.el_say(crate::t!("%{count} wire number(s) erased.", count = handles.len()));
            }
            Request::FixWireNumber(key) => {
                let Some(mut ins) = self.el_insert(i, key) else { return };
                if !ins.block_name.to_ascii_uppercase().starts_with("WD_WN") {
                    self.el_error(crate::t!("That is not a wire number."));
                    return;
                }
                self.el_undo(i, "AEFIXWIRENO");
                self.electrical_prepare(i);
                let fixed = !ins.common.layer.eq_ignore_ascii_case("WIREFIXED");
                ins.common.layer = if fixed { "WIREFIXED".into() } else { "WIRENO".into() };
                self.el_update(i, EntityType::Insert(ins));
                self.el_say(if fixed { crate::t!("Wire number fixed.") } else { crate::t!("Wire number released.") });
            }
            Request::AddRung(at) => self.el_add_rung(i, at),
            Request::DotTees => self.el_dot_tees(i, true),
            Request::Report { kind, csv } => {
                let snap = self.electrical_snapshot(i);
                let report = el::reports::Report::build_with_networks(kind, &snap.schematic, &snap.networks());
                if let Some(path) = csv.filter(|p| !p.trim().is_empty()) {
                    match std::fs::write(&path, report.to_csv_file()) {
                        Ok(()) => self.el_say(crate::t!("%{report}: %{count} row(s) written to %{path}", report = commands::report_title(kind), count = report.rows.len(), path = path)),
                        Err(e) => self.el_error(format!("{path}: {e}")),
                    }
                }
                self.set_active_command(i, Box::new(commands::ReportView::report(self.el_queue(i), &report)));
            }
            Request::Audit => {
                let snap = self.electrical_snapshot(i);
                #[allow(unused_mut)]
                let mut issues = el::audit::run_with_networks(&snap.schematic, &snap.networks());
                #[cfg(feature = "electrical-project")]
                self.project_orphans(i, &snap, &mut issues);
                self.el_say(crate::t!("Electrical audit: %{count} issue(s).", count = issues.len()));
                self.set_active_command(i, Box::new(commands::ReportView::audit(self.el_queue(i), &issues)));
            }
            Request::ZoomTo(key) => {
                self.electrical_focus_entities(i, &[h(key)]);
            }
            Request::SyncWireTypes { signals, layers } => self.sync_wire_types(i, signals, &layers),
            Request::UpdateLive => self.apply_live_pending(i),
            Request::WireTypes(s) => {
                self.el_undo(i, "AEWIRETYPE");
                self.electrical_prepare(i);
                let snap = self.electrical_snapshot(i);
                let doc = &mut self.tabs[i].scene.session.document;
                let mut changed = drawing::ensure_wire_type_layers(doc, &s);
                for t in &s.wire_types {
                    if snap.schematic.settings.wire_type(&t.layer).is_some_and(|old|old.color!=t.color) {
                        if let Some(layer)=doc.layers.get_mut(&t.layer) {
                            layer.color=document::types::Color::from_index(el::settings::wire_color_aci(&t.color));
                            changed=true;
                        }
                    }
                }
                if changed { self.sync_layer_panel(i); }
                let e = drawing::settings_insert(&self.tabs[i].scene.session.document, snap.settings_insert, &s);
                if snap.settings_insert.is_some() {
                    self.el_update(i, e);
                } else {
                    self.el_add(i, vec![e]);
                }
                self.el_refresh_wire_labels(i);
                self.el_say(crate::t!("Wire types saved: %{count} type(s); default %{type}.", count = commands::wire_type_choices(&s).len(), type = s.default_wire_layer()));
            }
            Request::ConvertWireType { keys, layer } => self.el_convert_wire_type(i, &keys, &layer),
        }
    }

    /// Passa os fios `keys` para o tipo de fio de `layer`, num passo de desfazer,
    /// e atualiza as etiquetas de cor/seção que apontam para eles.
    fn el_convert_wire_type(&mut self, i: usize, keys: &[u64], layer: &str) {
        let snap = self.electrical_snapshot(i);
        let s = &snap.schematic;
        let wires: Vec<u64> = s.wires.iter().filter(|w| keys.contains(&w.key) && !w.layer.eq_ignore_ascii_case(layer)).map(|w| w.key).collect();
        if !s.settings.is_wire_layer(layer) {
            self.el_error(crate::t!("%{layer} is not a wire type.", layer = layer));
            return;
        }
        if wires.is_empty() {
            self.el_say(crate::t!("No wires to change."));
            return;
        }
        self.el_undo(i, "AECONVERTWIRETYPE");
        self.electrical_prepare(i);
        let doc = &mut self.tabs[i].scene.session.document;
        let aci = s.settings.wire_type(layer).map_or(7, |t| el::settings::wire_color_aci(&t.color));
        if drawing::ensure_layer(doc, layer, aci) {
            self.sync_layer_panel(i);
        }
        for key in &wires {
            if let Some(EntityType::Line(mut l)) = self.tabs[i].scene.session.document.get_entity(h(*key)).cloned() {
                l.common.layer = layer.to_string();
                self.el_update(i, EntityType::Line(l));
            }
        }
        let labels = self.el_refresh_wire_labels(i);
        self.el_say(crate::t!("%{count} wire(s) changed to %{type}; %{labels} label(s) updated.", count = wires.len(), type = s.settings.wire_type_label(layer), labels = labels));
    }

    /// Reescreve cada etiqueta de cor/seção com o tipo do fio sob a sua ponta;
    /// devolve quantas mudaram.
    pub(super) fn el_refresh_wire_labels(&mut self, i: usize) -> usize {
        let snap = self.electrical_snapshot(i);
        let s = &snap.schematic;
        let mut changed = 0;
        let tips: Vec<_> = snap.wire_labels.iter().chain(&snap.wire_size_marks).map(|l| l.tip).collect();
        let owners = el::connectivity::marker_owners(s, &tips, 1.);
        for (label, &owner) in snap.wire_labels.iter().zip(&owners) {
            let (Some(handle), Some(w)) = (label.text, owner) else { continue };
            let text = s.settings.wire_type_label(&s.wires[w].layer);
            if text == label.value {
                continue;
            }
            if let Some(EntityType::Text(mut t)) = self.tabs[i].scene.session.document.get_entity(handle).cloned() {
                t.value = text;
                self.el_update(i, EntityType::Text(t));
                changed += 1;
            }
        }
        // As marcas de seção: só a seção do tipo do fio ("—" num tipo sem seção).
        for (mark, &owner) in snap.wire_size_marks.iter().zip(&owners[snap.wire_labels.len()..]) {
            let (Some(handle), Some(w)) = (mark.text, owner) else { continue };
            let text = Some(s.settings.wire_size_label(&s.wires[w].layer)).filter(|t| !t.is_empty()).unwrap_or_else(|| "—".into());
            if text == mark.value {
                continue;
            }
            if let Some(EntityType::Text(mut t)) = self.tabs[i].scene.session.document.get_entity(handle).cloned() {
                t.value = text;
                self.el_update(i, EntityType::Text(t));
                changed += 1;
            }
        }
        changed
    }

    fn el_insert_ladder(&mut self, i: usize, mut l: el::ladder::Ladder) {
        // O próximo AELADDER da sessão começa com a mesma escolha (como no ACADE).
        self.palettes.electrical.ladder_draw_rungs = Some(l.draw_rungs);
        let snap = self.electrical_snapshot(i);
        if let Some(r) = el::ladder::overlapping_refs(&snap.schematic.ladders, &l) {
            let next = el::ladder::next_first_ref(&snap.schematic.ladders, l.first_ref);
            self.el_say(crate::t!("Reference %{reference} is already used by another ladder; the new ladder starts at %{next}.", reference = r, next = next));
            l.first_ref = next;
        }
        self.el_undo(i, "AELADDER");
        self.electrical_prepare(i);
        // Um GUID identifica a escada; o nome curto é para as pessoas.
        let id = el::record::next_id("L", snap.ladder_ids.iter().map(String::as_str));
        let rec = l.to_record(&drawing::new_guid().to_string()).with(el::record::NAME, id.clone());
        let text_h = snap.schematic.settings.text_height;
        let ents: Vec<EntityType> = l
            .geometry(text_h)
            .iter()
            .map(|(part, prim)| {
                let layer = match part {
                    el::ladder::LadderPart::Reference => "LINEREF",
                    _ => "WIRES",
                };
                let mut e = drawing::entity(prim, layer);
                if !matches!(part, el::ladder::LadderPart::Rung) {
                    drawing::set_record(&mut e, &rec);
                }
                e
            })
            .collect();
        self.el_add(i, ents);
        self.el_say(crate::t!("Ladder %{id}: references %{first} to %{last}.", id = id, first = l.first_ref, last = l.last_ref()));
    }

    fn el_insert_component(&mut self, i: usize, symbol: &str, at: P2, values: Vec<(String, String)>) {
        let Some((sym, vertical)) = el::symbols::find(symbol) else {
            self.el_error(crate::t!("Unknown symbol %{symbol}.", symbol = symbol));
            return;
        };
        let snap = self.electrical_snapshot(i);
        let mut values = values;
        if sym.category != el::symbols::Category::Terminals {
            if let Err(error) = graphics::prepare_values(&snap.schematic, None, &mut values) {
                self.el_error(error); return;
            }
        }
        let scale = snap.schematic.settings.symbol_scale;
        let o = sym.oriented(vertical);
        self.el_undo(i, "AECOMPONENT");
        self.electrical_prepare(i);
        drawing::ensure_symbol_block(&mut self.tabs[i].scene, &o);
        // Quebra o fio sobre o qual o símbolo está.
        let p1 = at.add(o.pins[0].scale(scale));
        let p2 = at.add(o.pins[1].scale(scale));
        // Um número de fio entre os pinos ficaria sobre o símbolo.
        let covered: Vec<Handle> =
            snap.wire_numbers.iter().filter(|n| !n.fixed && el::geom::on_segment(n.at, p1, p2, 0.05)).map(|n| n.handle).collect();
        self.el_erase(i, &covered);
        if let Some((key, pieces, layer)) = drawing::break_wire(&snap.schematic, p1, p2) {
            // O primeiro pedaço mantém a identidade do fio quebrado.
            let mut rec = self.tabs[i].scene.session.document.get_entity(h(key)).and_then(drawing::record_of);
            self.el_erase(i, &[h(key)]);
            let lines: Vec<EntityType> = pieces
                .into_iter()
                .map(|(a, b)| {
                    let mut l = EntityType::Line(Line::from_points(v3(a), v3(b)));
                    l.common_mut().layer = layer.clone();
                    if let Some(r) = rec.take() {
                        drawing::set_record(&mut l, &r);
                    }
                    l
                })
                .collect();
            self.el_add(i, lines);
        }
        let map: HashMap<String, String> = values.into_iter().map(|(k, v)| (k.to_ascii_uppercase(), v)).collect();
        let ins = drawing::make_insert(&self.tabs[i].scene.session.document, &o.block, at, scale, "SYMS", &map);
        let handles = self.el_add(i, vec![EntityType::Insert(ins)]);
        let tag = map.get(sym.tag_attr()).cloned().unwrap_or_default();
        self.el_say(crate::t!("%{symbol} %{tag} inserted.", symbol = commands::symbol_title(sym.title), tag = tag));
        self.el_update_xrefs(i);
        self.tabs[i].scene.select_entities(&handles);
    }

    fn el_erase_components(&mut self, i: usize, keys: &[u64]) {
        let snap = self.electrical_snapshot(i);
        let comps: Vec<&el::model::Component> = snap.schematic.components.iter().filter(|c| keys.contains(&c.key)).collect();
        if comps.is_empty() {
            self.el_say(crate::t!("No components selected."));
            return;
        }
        self.el_undo(i, "AEERASECOMP");
        let mut erase: Vec<Handle> = comps.iter().map(|c| h(c.key)).collect();
        // Fios reparados ainda não presentes no desenho, sob chaves substitutas acima
        // de todo identificador: o próximo componente da mesma sequência se repara sobre eles,
        // de modo que uma série de componentes apagados deixa um só fio contínuo.
        let mut add: Vec<(u64, EntityType)> = Vec::new();
        let mut next_pending = u64::MAX;
        // Repara o fio que cada componente removido quebrou.
        let mut s = snap.schematic.clone();
        for c in &comps {
            if let Some((w1, w2, line)) = drawing::heal_wire(&s, &c.pins) {
                // O fio reparado mantém a identidade do primeiro pedaço.
                let record = match add.iter().find(|(k, _)| *k == w1) {
                    Some((_, pending)) => drawing::record_of(pending),
                    None => self.tabs[i].scene.session.document.get_entity(h(w1)).and_then(drawing::record_of),
                };
                for w in [w1, w2] {
                    if let Some(at) = add.iter().position(|(k, _)| *k == w) {
                        add.remove(at);
                    } else {
                        erase.push(h(w));
                    }
                }
                let layer = s.wires.iter().find(|w| w.key == w1).map(|w| w.layer.clone()).unwrap_or_default();
                s.wires.retain(|w| w.key != w1 && w.key != w2);
                let key = next_pending;
                next_pending -= 1;
                let (a, b) = (P2 { x: line.start.x, y: line.start.y }, P2 { x: line.end.x, y: line.end.y });
                s.wires.push(el::model::Wire { key, a, b, rail: false, fixed: None, label: None, layer });
                let mut line = EntityType::Line(line);
                if let Some(r) = record {
                    drawing::set_record(&mut line, &r);
                }
                add.push((key, line));
            }
        }
        let n = comps.len();
        self.el_erase(i, &erase);
        self.el_add(i, add.into_iter().map(|(_, line)| line).collect());
        self.el_say(crate::t!("%{count} component(s) erased.", count = n));
        self.el_update_xrefs(i);
    }

    fn el_retag(&mut self, i: usize) {
        let snap = self.electrical_snapshot(i);
        let s = &snap.schematic;
        let external = self.external_parent_tags(i);
        let renames = retag_plan(&snap, &external);
        if renames.is_empty() {
            self.el_say(crate::t!("Every tag is already in order."));
            return;
        }
        self.el_undo(i, "AERETAG");
        let doc = &self.tabs[i].scene.session.document;
        let guid = |key: u64| {
            doc.get_entity(document::Handle::new(key)).and_then(drawing::record_of).map(|r| r.id).unwrap_or_default()
        };
        let link = |key: u64| doc.get_entity(document::Handle::new(key)).and_then(drawing::parent_link);
        // F2-10: o filho acompanha o pai do seu vínculo (GUID PARENT); a
        // tag em texto só vale para o filho sem vínculo.
        let follows: Vec<(u64, Vec<u64>)> = renames
            .iter()
            .map(|(key, old, _)| {
                let parent = guid(*key);
                let kids = s
                    .components
                    .iter()
                    .filter(|c| c.role == el::symbols::Role::Child)
                    .filter(|c| match link(c.key) {
                        Some(l) => !parent.is_empty() && l == parent,
                        None => !old.is_empty() && c.tag.eq_ignore_ascii_case(old),
                    })
                    .map(|c| c.key)
                    .collect();
                (*key, kids)
            })
            .collect();
        for (key, _, new) in &renames {
            if let Some(mut ins) = self.el_insert(i, *key) {
                drawing::set_attributes(&mut ins, &[("TAG1", new.clone())]);
                self.el_update(i, EntityType::Insert(ins));
            }
            // Os filhos acompanham a nova tag do pai.
            let kids = follows.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
            for c in s.components.iter().filter(|c| kids.contains(&c.key)) {
                if let Some(mut ins) = self.el_insert(i, c.key) {
                    drawing::set_attributes(&mut ins, &[("TAG2", new.clone())]);
                    self.el_update(i, EntityType::Insert(ins));
                }
            }
        }
        self.el_say(crate::t!("%{count} component(s) retagged.", count = renames.len()));
        self.el_update_xrefs(i);
    }

    /// Antes de um comando que pode trocar tags de pais (`planned` é a leitura
    /// do desenho como ficará), confere se os filhos das outras folhas do
    /// projeto podem acompanhar. Senão, nada é gravado (F2-01).
    pub(super) fn retag_guard(&mut self, i: usize, planned: &drawing::Snapshot) -> Result<(), String> {
        #[cfg(feature = "electrical-project")]
        return self.project_retag_guard(i, &retag_plan(planned, &self.external_parent_tags(i)));
        #[cfg(not(feature = "electrical-project"))]
        {
            let _ = (i, planned);
            Ok(())
        }
    }

    /// F2-10: as tags dos pais das outras folhas do projeto (abertas e
    /// fechadas, pela leitura compartilhada), em maiúsculas. Como no ACADE, a
    /// tag de pai é única no projeto; fora de projeto, vazio (por desenho).
    pub(super) fn external_parent_tags(&self, i: usize) -> std::collections::HashSet<String> {
        #[cfg(feature = "electrical-project")]
        return self.project_parent_tags(i);
        #[cfg(not(feature = "electrical-project"))]
        {
            let _ = i;
            Default::default()
        }
    }

    fn el_toggle_nonc(&mut self, i: usize, key: u64) {
        let Some(ins) = self.el_insert(i, key) else { return };
        let Some((sym, vertical)) = el::symbols::find(&ins.block_name) else {
            self.el_error(crate::t!("Only library contacts can be toggled."));
            return;
        };
        let target = match sym.contact {
            Some(el::symbols::Contact::No) => el::symbols::Contact::Nc,
            Some(el::symbols::Contact::Nc) => el::symbols::Contact::No,
            None => {
                self.el_error(crate::t!("That component has no NO/NC contact."));
                return;
            }
        };
        let Some(other) = el::symbols::library().iter().find(|s| {
            s.category == sym.category && s.role == sym.role && s.family_jic == sym.family_jic && s.contact == Some(target) && s.passthrough == sym.passthrough
        }) else {
            self.el_error(crate::t!("No opposite contact for this symbol."));
            return;
        };
        let o = other.oriented(vertical);
        self.el_undo(i, "AETOGGLENONC");
        drawing::ensure_symbol_block(&mut self.tabs[i].scene, &o);
        let values: HashMap<String, String> = ins.attributes.iter().map(|a| (a.tag.to_ascii_uppercase(), a.value.clone())).collect();
        let mut new = drawing::make_insert(&self.tabs[i].scene.session.document, &o.block, p(ins.insert_point.x, ins.insert_point.y), ins.x_scale(), &ins.common.layer, &values);
        new.common.handle = ins.common.handle;
        new.common.extended_data = ins.common.extended_data.clone();
        self.el_update(i, EntityType::Insert(new));
        self.el_say(if target == el::symbols::Contact::No { crate::t!("Contact changed to NO.") } else { crate::t!("Contact changed to NC.") });
        self.el_update_xrefs(i);
    }

    /// Grava os atributos de referência cruzada de todo componente. Devolve
    /// quantos componentes mudaram.
    fn el_update_xrefs(&mut self, i: usize) -> usize {
        let schematic = drawing::read_xrefs(&self.tabs[i].scene.session.document);
        let texts = el::xref::compute(&schematic);
        let mut changed = 0;
        for (c, x) in schematic.components.iter().zip(texts) {
            let Some(mut ins) = self.el_insert(i, c.key) else { continue };
            let has = |t: &str| ins.attributes.iter().any(|a| a.tag.eq_ignore_ascii_case(t));
            let mut vals: Vec<(&str, String)> = Vec::new();
            if has("XREF") || !x.xref.is_empty() {
                vals.push(("XREF", x.xref.clone()));
            }
            if has("XREFNO") || has("XREFNC") {
                vals.push(("XREFNO", x.xref_no.clone()));
                vals.push(("XREFNC", x.xref_nc.clone()));
            }
            if drawing::set_attributes(&mut ins, &vals) {
                self.el_update(i, EntityType::Insert(ins));
                changed += 1;
            }
        }
        changed
    }

    fn el_wire_numbers(&mut self, i: usize, all: bool, fixed: bool) {
        let mut snap = self.electrical_snapshot(i);
        let mut reserved = std::collections::HashSet::new();
        #[allow(unused_mut)]
        let mut remote: HashMap<String, String> = HashMap::new();
        #[cfg(feature = "electrical-project")]
        {
            self.apply_live_settings(i, &mut snap.schematic);
            if let Some(peers) = self.live_peers(i, &mut Default::default(), &mut reserved) {
                remote = self.remote_source_numbers(&peers);
            }
        }
        // F2-09: "somente novos" também acha a rede com vários números e a
        // consolida pela regra da união; os marcadores que saem são apagados
        // no mesmo passo.
        let surplus = if all { Vec::new() } else { association::surplus_numbers(&snap) };
        if !surplus.is_empty() {
            for m in snap.wire_numbers.iter().filter(|m| surplus.contains(&m.handle)) {
                if let Some(w) = snap.schematic.wires.iter_mut().find(|w| Some(w.key) == m.owner) {
                    if w.label.as_deref() == Some(m.text.as_str()) {
                        w.label = None;
                    }
                }
            }
            snap.wire_numbers.retain(|m| !surplus.contains(&m.handle));
        }
        let s = &snap.schematic;
        let nets = snap.networks();
        // Renumerar tudo dá números novos; numerar só os novos
        // mantém todo número já desenhado e nunca entrega um deles a
        // outra rede.
        let mut numbers = s.assign_wire_numbers(&nets, !all, None, reserved);
        // A rede de um destino cuja origem está em outra folha recebe o
        // número da origem, como no ACADE (o fixo do destino fica e a
        // auditoria aponta a diferença).
        if !remote.is_empty() {
            let index = sync::SignalIndex::new(&snap);
            let local: std::collections::HashSet<String> = snap
                .arrows
                .iter()
                .filter(|a| a.kind == el::signals::SignalKind::Source)
                .map(|a| a.code.trim().to_ascii_uppercase())
                .collect();
            for a in snap.arrows.iter().filter(|a| a.kind == el::signals::SignalKind::Destination) {
                let code = a.code.trim().to_ascii_uppercase();
                let (Some(number), false) = (remote.get(&code), local.contains(&code)) else {
                    continue;
                };
                let Some(w) = index.wire(a) else { continue };
                if let Some(k) = nets.iter().position(|n| n.wires.contains(&w)) {
                    if numbers[k].is_some() && !nets[k].wires.iter().any(|w| s.wires[*w].fixed.is_some()) {
                        numbers[k] = Some(number.clone());
                    }
                }
            }
        }
        // Redes que já têm um número o mantêm, a menos que `all`.
        let numbered = |net: &el::model::Network| -> Vec<Handle> {
            snap.wire_numbers
                .iter()
                .filter(|n| net.wires.iter().any(|w| el::geom::on_segment(n.at, s.wires[*w].a, s.wires[*w].b, 0.05)))
                .map(|n| n.handle)
                .collect()
        };
        // Renumerar tudo primeiro apaga todo número que não é
        // fixo, para que nenhum fique para trás num fio que entretanto se moveu.
        let mut erase: Vec<Handle> = if all { snap.wire_numbers.iter().filter(|n| !n.fixed).map(|n| n.handle).collect() } else { surplus.clone() };
        let mut add = Vec::new();
        let text_h = s.settings.text_height;
        // O motor decide quais redes recebem número
        // (`Schematic::numbered`): nem trilhos nem degraus vazios, mas um fio
        // ainda não ligado a um componente recebe. Todas elas são numeradas,
        // de modo que o desenho mostra os números que os relatórios listam e a
        // sequência não tem lacunas.
        let mut numberable = 0;
        for (net, number) in nets.iter().zip(&numbers) {
            let Some(number) = number else { continue };
            numberable += 1;
            let existing = numbered(net);
            let is_fixed = snap.wire_numbers.iter().any(|n| existing.contains(&n.handle) && n.fixed);
            if is_fixed || (!all && !existing.is_empty()) {
                continue;
            }
            for h in existing {
                if !erase.contains(&h) {
                    erase.push(h);
                }
            }
            let Some((_, rot, w)) = s.label_spot(net) else { continue };
            let wire = &s.wires[w];
            let mid = p((wire.a.x + wire.b.x) / 2.0, (wire.a.y + wire.b.y) / 2.0);
            let block = if rot == 0.0 { drawing::WIRENO_H } else { drawing::WIRENO_V };
            add.push((block, mid, number.clone()));
        }
        if add.is_empty() && erase.is_empty() {
            if numberable == 0 {
                self.el_say(crate::t!("No wire network to number: draw the wires on a wire layer first."));
            } else {
                self.el_say(crate::t!("Every wire network already has its number."));
            }
            return;
        }
        self.el_undo(i, "AEWIRENO");
        self.electrical_prepare(i);
        let _ = text_h;
        self.el_erase(i, &erase);
        let layer = if fixed { "WIREFIXED" } else { "WIRENO" };
        let ents: Vec<EntityType> = add
            .iter()
            .map(|(block, at, number)| {
                let values: HashMap<String, String> = [("WIRENO".to_string(), number.clone())].into_iter().collect();
                EntityType::Insert(drawing::make_insert(&self.tabs[i].scene.session.document, block, *at, 1.0, layer, &values))
            })
            .collect();
        let n = ents.len();
        self.el_add(i, ents);
        if !surplus.is_empty() {
            self.el_say(crate::t!("%{count} extra wire number(s) removed from joined networks.", count = surplus.len()));
        }
        self.el_say(crate::t!("%{count} wire number(s) placed.", count = n));
    }

    fn el_add_rung(&mut self, i: usize, at: P2) {
        let snap = self.electrical_snapshot(i);
        let Some(l) = snap.schematic.ladders.iter().find(|l| l.rung_at(at).is_some()) else {
            self.el_error(crate::t!("Pick inside a ladder."));
            return;
        };
        let r = l.rung_at(at).unwrap_or(0);
        let y = l.rung_y(r);
        let (x0, x1) = (l.origin.x, l.origin.x + l.width);
        if snap.schematic.wires.iter().any(|w| !w.rail && (w.a.y - y).abs() < 1e-6 && (w.b.y - y).abs() < 1e-6 && w.a.x.min(w.b.x) <= x0 + 1e-6 && w.a.x.max(w.b.x) >= x1 - 1e-6) {
            self.el_say(crate::t!("That rung is already drawn."));
            return;
        }
        self.el_undo(i, "AERUNG");
        self.electrical_prepare(i);
        let mut line = Line::from_points(Vector3::new(x0, y, 0.0), Vector3::new(x1, y, 0.0));
        line.common.layer = "WIRES".into();
        self.el_add(i, vec![EntityType::Line(line)]);
        self.el_say(crate::t!("Rung %{reference} drawn.", reference = l.rung_ref(r)));
    }

    /// Põe um ponto em toda derivação em T que não tem um e remove pontos que
    /// já não estão sobre uma derivação em T.
    pub(super) fn el_dot_tees(&mut self, i: usize, report: bool) {
        let snap = self.electrical_snapshot(i);
        let tees = snap.schematic.tee_points();
        let missing: Vec<P2> = tees.iter().copied().filter(|t| !snap.dots.iter().any(|(_, d)| d.approx(*t, el::model::TOL))).collect();
        let stale: Vec<Handle> = snap.dots.iter().filter(|(_, d)| !tees.iter().any(|t| t.approx(*d, el::model::TOL))).map(|(h, _)| *h).collect();
        if missing.is_empty() && stale.is_empty() {
            if report {
                self.el_say(crate::t!("Every tee already has its dot."));
            }
            return;
        }
        self.el_undo(i, "AEDOTTEE");
        self.electrical_prepare(i);
        self.el_erase(i, &stale);
        let none = HashMap::new();
        let ents: Vec<EntityType> =
            missing.iter().map(|q| EntityType::Insert(drawing::make_insert(&self.tabs[i].scene.session.document, drawing::DOT, *q, 1.0, "WIRES", &none))).collect();
        self.el_add(i, ents);
        if report {
            self.el_say(crate::t!("%{added} dot(s) added, %{removed} removed.", added = missing.len(), removed = stale.len()));
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)] mod f2a_tests;

/// As novas tags dos pais de tag variável pela referência atual de cada um:
/// (identificador, tag atual, nova tag). Tags fixas ficam e são reservadas primeiro.
/// `external` são as tags dos pais das outras folhas do projeto (F2-10): em
/// colisão, o sufixo da lista TAG-RSUF (K102A, K102B…), como no ACADE.
pub(super) fn retag_plan(snap: &drawing::Snapshot, external: &std::collections::HashSet<String>) -> Vec<(u64, String, String)> {
    let s = &snap.schematic;
    let mut taken = external.clone();
    taken.extend(el::tags::taken(
        s.components
            .iter()
            .filter(|c| c.role == el::symbols::Role::Parent && (snap.fixed_tags.get(&c.key) == Some(&true) || c.is_terminal()))
            .map(|c| c.tag.as_str()),
    ));
    let mut parents: Vec<&el::model::Component> = s
        .components
        .iter()
        .filter(|c| c.role == el::symbols::Role::Parent && snap.fixed_tags.get(&c.key) != Some(&true) && !c.is_terminal())
        .collect();
    parents.sort_by(|a, b| s.component_ref(a).cmp(&s.component_ref(b)).then(a.at.x.total_cmp(&b.at.x)));
    let mut renames: Vec<(u64, String, String)> = Vec::new();
    for c in parents {
        let tag = el::tags::allocate(&s.settings.for_component(c), &c.family, s.component_ref(c), &taken);
        taken.insert(tag.to_ascii_uppercase());
        if tag != c.tag {
            renames.push((c.key, c.tag.clone(), tag));
        }
    }
    renames
}
