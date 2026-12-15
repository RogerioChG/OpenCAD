//! A fila registra a intenção e os GUIDs das folhas. Ao executá-la, recalculamos
//! sobre as fontes correntes. Nunca publicamos uma cópia antiga do DWG.
use super::super::{
    drawing,
    sync::{Definition, SignalIndex},
};
use super::*;
use document::{Document, EntityType};
use ocs_electrical::{
    model::Schematic,
    settings::LiveMode,
    signals::{Arrow, SignalKind},
    symbols::{Contact, Role},
};
use std::collections::{HashMap, HashSet};

const LIVE: &str = "electrical_live";

#[derive(Debug, Clone)]
pub(super) struct LinkedStep {
    tab: u64,
    generation: u64,
    before: u64,
    after: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Intent {
    tags: Vec<String>,
    codes: Vec<String>,
    layers: Vec<String>,
    types: bool,
    #[serde(default)]
    explicit: bool,
    /// Pais da folha de origem cuja tag mudou (F2-01). Os filhos das outras
    /// folhas acompanham a tag atual do pai, lida na origem ao aplicar.
    #[serde(default)]
    renames: Vec<Rename>,
}

/// Uma troca de tag de pai: a tag antiga (designação efetiva) e a
/// identidade do pai na folha de origem, pelo GUID quando houver e pelo
/// identificador CAD como reserva.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct Rename {
    old: String,
    #[serde(default)]
    guid: String,
    key: u64,
}
impl Intent {
    fn relevant(&self, s: &drawing::Snapshot) -> bool {
        !self.layers.is_empty()
            || s.schematic
                .components
                .iter()
                .any(|c| self.tags.contains(&c.tag.to_ascii_uppercase()))
            || s.arrows.iter().any(|a| self.codes.contains(&code(a)))
    }
}

use std::rc::Rc;

#[derive(Debug, Default)]
pub(super) struct Cache {
    closed: std::cell::RefCell<HashMap<String, Cached>>,
    #[cfg(test)]
    pub(super) reads: std::cell::Cell<usize>,
}

#[derive(Debug)]
struct Cached {
    stamp: (std::time::SystemTime, u64),
    manifest: String,
    view: Rc<View>,
}

#[derive(Debug, Clone)]
pub(in crate::app::electrical) struct View {
    sheet: project::Sheet,
    tab: Option<usize>,
    snap: drawing::Snapshot,
    signals: SignalIndex,
    definitions: HashMap<String, Definition>,
    /// GUID → identificador CAD dos pais desta folha.
    guids: HashMap<String, u64>,
    /// Filhos desta folha que passam a seguir a nova tag do pai (F2-01): o
    /// identificador e o novo valor bruto de TAG2. O instantâneo já traz a
    /// nova tag, para as referências serem calculadas com ela.
    retagged: Vec<(u64, String)>,
}

/// GUID do registro elétrico da entidade `key`, vazio se não houver.
fn guid_of(doc: &Document, key: u64) -> String {
    doc.get_entity(document::Handle::new(key))
        .and_then(drawing::record_of)
        .map(|r| r.id)
        .filter(|id| !id.is_empty())
        .unwrap_or_default()
}

/// Trocas de tag dos pais `keys` entre duas leituras da mesma folha.
fn parent_renames(doc: &Document, old: &Schematic, now: &Schematic, keys: &HashSet<u64>) -> Vec<Rename> {
    now.components
        .iter()
        .filter(|c| c.role == Role::Parent && !c.is_terminal() && !c.tag.is_empty() && keys.contains(&c.key))
        .filter_map(|c| {
            let before = old.components.iter().find(|o| o.key == c.key && o.role == Role::Parent)?;
            (!before.tag.is_empty() && !before.tag.eq_ignore_ascii_case(&c.tag)).then(|| Rename {
                old: before.tag.clone(),
                guid: guid_of(doc, c.key),
                key: c.key,
            })
        })
        .collect()
}

/// A tag atual de cada pai trocado, lida na origem: (antiga, atual). Uma
/// troca desfeita (UNDO) ou um pai que já não existe não renomeia nada.
fn resolve_renames(src: &View, renames: &[Rename]) -> Vec<(String, String)> {
    renames
        .iter()
        .filter_map(|r| {
            let key = src.guids.get(&r.guid).copied().unwrap_or(r.key);
            let parent = src
                .snap
                .schematic
                .components
                .iter()
                .find(|c| c.key == key && c.role == Role::Parent && !c.is_terminal())?;
            (!parent.tag.is_empty() && !parent.tag.eq_ignore_ascii_case(&r.old))
                .then(|| (r.old.clone(), parent.tag.clone()))
        })
        .collect()
}

/// Os filhos de `v` (outra folha que não a origem) com uma tag antiga passam
/// à tag atual do pai, numa única passagem (uma permuta K1→K2, K2→K3 não
/// encadeia). Devolve a leitura ajustada, ou `None` se nada mudou.
fn retag_view(v: &View, doc: Option<&Document>, map: &[(String, String)]) -> Option<View> {
    let mut out = v.clone();
    for c in out.snap.schematic.components.iter_mut().filter(|c| c.role == Role::Child && !c.is_terminal()) {
        let Some((_, new)) = map.iter().find(|(old, _)| old.eq_ignore_ascii_case(&c.tag)) else {
            continue;
        };
        // O valor bruto mantém a forma do atributo: designação completa
        // (=U+P-K1) ou só o produto, conforme o filho já guardava.
        let raw = doc
            .and_then(|d| d.get_entity(document::Handle::new(c.key)))
            .and_then(|e| match e {
                EntityType::Insert(ins) => ins
                    .attributes
                    .iter()
                    .find(|a| a.tag.eq_ignore_ascii_case("TAG2"))
                    .map(|a| a.value.clone()),
                _ => None,
            })
            .unwrap_or_else(|| c.tag.clone());
        let value = if raw.trim_start().starts_with(['=', '+']) || !v.snap.schematic.settings.combined_iec {
            new.clone()
        } else {
            ocs_electrical::designation::product(new).to_string()
        };
        out.retagged.push((c.key, value));
        c.tag = new.clone();
    }
    (!out.retagged.is_empty()).then_some(out)
}

fn code(a: &Arrow) -> String {
    a.code.trim().to_ascii_uppercase()
}
/// Projeta os códigos herdados sem gravar o manifesto em WD_M nem perder a
/// geometria da grade. A mesma identidade vale para a reserva e para a fila.
fn effective(session: &Session, sheet: &project::Sheet, s: &mut Schematic) {
    let previous = &s.settings;
    let mut settings = previous.clone();
    settings.live_mode = LiveMode::Online;
    for (k, v) in session.manifest.effective(sheet) {
        let _ = settings.set(&k, &v);
    }
    if previous.combined_iec || settings.combined_iec {
        for c in s.components.iter_mut().filter(|c| !c.is_terminal()) {
            c.tag = settings.designation(&c.inst, &c.loc, previous.product_of(c));
        }
    }
    s.settings = settings;
}

#[cfg(test)]
pub(super) fn effective_for_test(session: &Session, sheet: &project::Sheet, s: &mut Schematic) {
    effective(session, sheet, s);
}

fn capture(session: &Session, sheet: &project::Sheet, tab: Option<usize>, doc: &Document) -> View {
    let mut snap = drawing::read(doc);
    let s = &mut snap.schematic;
    effective(session, sheet, s);
    let definitions = s
        .settings
        .wire_layers
        .iter()
        .chain(s.wires.iter().map(|w| &w.layer))
        .collect::<HashSet<_>>()
        .into_iter()
        .filter_map(|l| Some((l.clone(), Definition::read(doc, &s.settings, l)?)))
        .collect();
    let guids = s
        .components
        .iter()
        .filter(|c| c.role == Role::Parent)
        .map(|c| (guid_of(doc, c.key), c.key))
        .filter(|(g, _)| !g.is_empty())
        .collect();
    View {
        sheet: sheet.clone(),
        tab,
        signals: SignalIndex::new(&snap),
        snap,
        definitions,
        guids,
        retagged: vec![],
    }
}

impl OpenCADStudio {
    pub(in crate::app::electrical) fn live_project_sheet(&self, i: usize) -> Option<(&Session, &project::Sheet)> {
        let session = self.palettes.electrical.project.session.as_ref()?;
        let path = self.tabs[i].current_path.as_ref()?.to_string_lossy();
        Some((
            session,
            session
                .manifest
                .sheets
                .iter()
                .find(|s| drawings::source(session, s) == path)?,
        ))
    }

    pub(super) fn live_tab(&self, session: &Session, id: &db::Guid) -> Option<usize> {
        let sheet = session.manifest.sheets.iter().find(|s| s.id == *id)?;
        let path = drawings::source(session, sheet);
        self.tabs
            .iter()
            .position(|t| t.current_path.as_ref().is_some_and(|p| p.to_string_lossy() == path))
    }

    pub(in crate::app::electrical) fn apply_live_settings(&self, i: usize, s: &mut Schematic) {
        if let Some((session, sheet)) = self.live_project_sheet(i) {
            effective(session, sheet, s);
        }
    }

    /// As abas são lidas a cada edição. Só folhas fechadas com a mesma
    /// revisão do manifesto e a mesma data e tamanho podem ser reutilizadas.
    fn live_views(&self, session: &Session, skip: Option<usize>) -> Result<Vec<Rc<View>>, String> {
        let cache = &self.palettes.electrical.project.live_cache;
        let mut closed = cache.closed.borrow_mut();
        let mut views = Vec::new();
        let mut keep = HashSet::new();
        for sheet in &session.manifest.sheets {
            if let Some(i) = self.live_tab(session, &sheet.id) {
                if skip != Some(i) {
                    views.push(Rc::new(capture(
                        session,
                        sheet,
                        Some(i),
                        &self.tabs[i].scene.session.document,
                    )));
                }
                continue;
            }
            let path = drawings::source(session, sheet);
            let stamp = || {
                let meta = std::fs::metadata(&path).ok()?;
                Some((meta.modified().ok()?, meta.len()))
            };
            let before = stamp();
            keep.insert(path.clone());
            if let Some(hit) = closed.get(&path).filter(|hit| {
                Some(hit.stamp) == before && hit.manifest == session.manifest_hash && hit.view.sheet == *sheet
            }) {
                views.push(hit.view.clone());
                continue;
            }
            #[cfg(test)]
            cache.reads.set(cache.reads.get() + 1);
            let bytes =
                pollster::block_on(session.repo.read(&sheet.path)).map_err(|e| format!("{} — {e}", sheet.path))?;
            let doc = crate::io::load_bytes(&sheet.path, bytes).map_err(|e| format!("{} — {e}", sheet.path))?;
            let view = Rc::new(capture(session, sheet, None, &doc));
            if let Some(stamp) = before.filter(|_| before == stamp()) {
                closed.insert(
                    path,
                    Cached {
                        stamp,
                        manifest: session.manifest_hash.clone(),
                        view: view.clone(),
                    },
                );
            }
            views.push(view);
        }
        closed.retain(|path, _| keep.contains(path));
        Ok(views)
    }

    /// Uma única leitura para as duas reservas e a propagação. A própria
    /// folha só entra depois de as cópias e os números estarem atualizados.
    pub(in crate::app::electrical) fn live_peers(
        &mut self,
        i: usize,
        tags: &mut HashSet<String>,
        numbers: &mut HashSet<String>,
    ) -> Option<Vec<Rc<View>>> {
        let (session, _) = self.live_project_sheet(i)?;
        let views = match self.live_views(session, Some(i)) {
            Ok(views) => views,
            Err(e) => {
                self.el_error(e);
                return None;
            }
        };
        for view in &views {
            tags.extend(
                view.snap
                    .schematic
                    .components
                    .iter()
                    .map(|c| c.tag.to_ascii_uppercase()),
            );
            numbers.extend(view.snap.wire_numbers.iter().map(|n| n.text.to_ascii_uppercase()));
        }
        Some(views)
    }

    /// O número da rede de origem de cada código de sinal nas outras folhas,
    /// quando o projeto tem uma única origem para o código.
    pub(in crate::app::electrical) fn remote_source_numbers(&self, peers: &[Rc<View>]) -> HashMap<String, String> {
        let mut found: HashMap<String, Vec<String>> = HashMap::new();
        for v in peers {
            for a in v.snap.arrows.iter().filter(|a| a.kind == SignalKind::Source && !code(a).is_empty()) {
                found.entry(code(a)).or_default().push(v.signals.number(a));
            }
        }
        found
            .into_iter()
            .filter_map(|(c, n)| match n.as_slice() {
                [one] if !one.is_empty() => Some((c, one.clone())),
                _ => None,
            })
            .collect()
    }

    /// F2-01: recusa, antes de gravar, uma troca de tag de pai cujos filhos
    /// em outra folha não possam acompanhar: folha ilegível, aba somente
    /// leitura ou operação de projeto em andamento.
    pub(in crate::app::electrical) fn project_retag_guard(
        &mut self,
        i: usize,
        renames: &[(u64, String, String)],
    ) -> Result<(), String> {
        if renames.is_empty() {
            return Ok(());
        }
        let Some((session, _)) = self.live_project_sheet(i) else {
            return Ok(());
        };
        let mut now = self.electrical_snapshot(i);
        self.apply_live_settings(i, &mut now.schematic);
        let olds: Vec<String> = renames
            .iter()
            .filter_map(|(key, _, _)| now.schematic.components.iter().find(|c| c.key == *key))
            .map(|c| c.tag.clone())
            .filter(|t| !t.is_empty())
            .collect();
        if olds.is_empty() {
            return Ok(());
        }
        let refuse = |why: &str| {
            crate::tf!(
                "Tag change refused: the related components of {} in other drawings cannot be updated ({}). Nothing was changed.",
                olds.join(", "),
                why
            )
            .into_owned()
        };
        if self.palettes.electrical.project.busy {
            return Err(refuse(&crate::t!("Project operation in progress")));
        }
        let views = self.live_views(session, Some(i)).map_err(|e| refuse(&e))?;
        for v in &views {
            let children = v.snap.schematic.components.iter().any(|c| {
                c.role == Role::Child && !c.is_terminal() && olds.iter().any(|o| o.eq_ignore_ascii_case(&c.tag))
            });
            if children && v.tab.is_some_and(|j| self.tabs[j].edit_lock_conflict) {
                return Err(refuse(&crate::tf!("drawing {} is read-only", v.sheet.number)));
            }
        }
        Ok(())
    }

    /// Propaga só as trocas de tag de pais entre `old` e o desenho atual,
    /// quando a reconciliação automática não roda (Offline, Desativado ou
    /// propriedades do desenho).
    pub(in crate::app::electrical) fn live_renames(&mut self, i: usize, mut old: drawing::Snapshot) {
        let mut now = self.electrical_snapshot(i);
        self.apply_live_settings(i, &mut now.schematic);
        self.apply_live_settings(i, &mut old.schematic);
        let all = now.schematic.components.iter().map(|c| c.key).collect();
        let keys: HashSet<u64> = parent_renames(&self.tabs[i].scene.session.document, &old.schematic, &now.schematic, &all)
            .into_iter()
            .map(|r| r.key)
            .collect();
        if keys.is_empty() {
            return;
        }
        let (mut tags, mut numbers) = (HashSet::new(), HashSet::new());
        if let Some(peers) = self.live_peers(i, &mut tags, &mut numbers) {
            self.live_project(i, peers, &old, &keys, false);
        }
    }

    pub(in crate::app::electrical) fn live_project(
        &mut self,
        i: usize,
        peers: Vec<Rc<View>>,
        old: &drawing::Snapshot,
        keys: &HashSet<u64>,
        types: bool,
    ) {
        let mut now = self.electrical_snapshot(i);
        self.apply_live_settings(i, &mut now.schematic);
        let mut intent = Intent {
            types,
            ..Default::default()
        };
        for snap in [old, &now] {
            intent.tags.extend(
                snap.schematic
                    .components
                    .iter()
                    .filter(|c| keys.contains(&c.key) && !c.tag.is_empty() && !c.is_terminal())
                    .map(|c| c.tag.to_ascii_uppercase()),
            );
            intent
                .codes
                .extend(snap.arrows.iter().map(code).filter(|c| !c.is_empty()));
        }
        intent.renames = parent_renames(&self.tabs[i].scene.session.document, &old.schematic, &now.schematic, keys);
        if intent.tags.is_empty() && intent.codes.is_empty() {
            return;
        }
        intent.tags.sort();
        intent.tags.dedup();
        intent.codes.sort();
        intent.codes.dedup();
        if let Err(e) = self.propagate_live(i, intent, Some(peers)) {
            self.el_error(e);
        }
    }

    pub(in crate::app::electrical) fn sync_project_types(&mut self, i: usize, signals: bool, layers: &[String]) {
        let intent = Intent {
            types: signals,
            layers: layers.to_vec(),
            explicit: true,
            ..Default::default()
        };
        match self.propagate_live(i, intent, None) {
            Err(e) => self.el_error(e),
            Ok(()) => self.finish_wire_type_sync(signals),
        }
    }

    fn propagate_live(&mut self, i: usize, mut intent: Intent, peers: Option<Vec<Rc<View>>>) -> Result<(), String> {
        let explicit = intent.explicit;
        let Some((session, sheet)) = self.live_project_sheet(i) else {
            return Ok(());
        };
        if self.palettes.electrical.project.busy {
            return Err(crate::t!("Project operation in progress").into_owned());
        }
        let source = sheet.id.clone();
        let views = if let Some(mut peers) = peers {
            let index = session.manifest.sheets.iter().position(|s| s.id == source).unwrap();
            peers.insert(
                index,
                Rc::new(capture(session, sheet, Some(i), &self.tabs[i].scene.session.document)),
            );
            peers
        } else {
            self.live_views(session, None)?
        };
        // F2-01: os filhos das outras folhas passam à nova tag do pai antes de
        // qualquer referência ser calculada, nas abas e nas folhas fechadas.
        let views = self.retag_views(views, &source, &intent);
        let src = views.iter().find(|v| v.sheet.id == source).unwrap();
        if explicit && intent.types {
            intent.codes = views
                .iter()
                .flat_map(|v| v.snap.arrows.iter().map(code))
                .filter(|c| !c.is_empty())
                .collect();
            intent.codes.sort();
            intent.codes.dedup();
        }
        let mut ops = vec![];
        for v in &views {
            if !intent.relevant(&v.snap) {
                continue;
            }
            // A troca de tag do pai vale em qualquer modo do destino: o filho
            // não pode ficar com a tag antiga (F2-01).
            let forced = explicit || !v.retagged.is_empty();
            if v.snap.schematic.settings.live_mode == LiveMode::Off && !forced {
                continue;
            }
            let pending = v.tab.is_none()
                || v.tab.is_some_and(|j| {
                    j != i
                        && (self.tabs[j].edit_lock_conflict
                            || self.tabs[j].history.pending.is_some()
                            || self.tabs[j].history.commit_hook.has_queued_edit()
                            || (v.snap.schematic.settings.live_mode == LiveMode::Offline && !forced))
                });
            if pending {
                let payload = serde_json::to_string(&intent).map_err(|e| e.to_string())?;
                let objects = vec![v.sheet.id.clone(), source.clone()];
                if !session.tasks.iter().any(|t| {
                    t.kind == LIVE && t.state == db::TaskState::Pending && t.objects == objects && t.payload == payload
                }) {
                    ops.push(db::LogicalOp::PutTask(db::PendingTask {
                        op_id: project::guid()?,
                        kind: LIVE.into(),
                        state: db::TaskState::Pending,
                        objects,
                        expected_revisions: BTreeMap::from([("manifest".into(), session.manifest_hash.clone())]),
                        payload,
                    }));
                }
            }
        }
        if explicit && !intent.layers.is_empty() {
            // O catálogo padrão só muda na publicação explícita. Uma edição
            // local de WD_M ou um UNDO da folha não reescreve o manifesto.
            let mut next = session.manifest.clone();
            let mut defaults = ocs_electrical::settings::Settings::default();
            if let Some(value) = next.defaults.get("OCS_PROJECT_WIRETYPES") {
                defaults.set("OCS_WIRETYPES", value)?;
            }
            for name in &intent.layers {
                defaults.wire_types.retain(|t| !t.layer.eq_ignore_ascii_case(name));
                if let Some(t) = src.snap.schematic.settings.wire_type(name) {
                    defaults.wire_types.push(t.clone());
                }
            }
            let types = defaults
                .wire_types
                .iter()
                .map(|t| t.encode())
                .collect::<Vec<_>>()
                .join(";");
            next.defaults.insert("OCS_PROJECT_WIRETYPES".into(), types);
            // O estilo gráfico completo acompanha o cadastro, para a folha nova
            // sem modelo ficar igual às existentes (F2-04).
            let styles = intent
                .layers
                .iter()
                .filter_map(|name| src.definitions.get(name).map(|d| d.style()))
                .collect();
            let merged = super::super::sync::merge_layer_styles(
                next.defaults.get(super::super::sync::PROJECT_WIRE_LAYERS).map(String::as_str),
                styles,
            );
            next.defaults.insert(super::super::sync::PROJECT_WIRE_LAYERS.into(), merged);
            let host = &mut self.palettes.electrical.project;
            let active = host.session.as_mut().unwrap();
            if next != active.manifest {
                pollster::block_on(active.save_manifest(next))?;
                host.source_key = None;
            }
        }
        if !ops.is_empty() {
            let host = &mut self.palettes.electrical.project;
            pollster::block_on(host.session.as_mut().unwrap().apply(ops))?;
            host.source_key = None;
            self.el_say(crate::t!("Electrical updates queued for other drawings."));
        }
        let mut linked = vec![];
        for v in &views {
            let Some(j) = v.tab else {
                continue;
            };
            if !intent.relevant(&v.snap) || self.tabs[j].edit_lock_conflict {
                continue;
            }
            if j != i
                && (self.tabs[j].history.pending.is_some()
                    || self.tabs[j].history.commit_hook.has_queued_edit()
                    || (!explicit && v.retagged.is_empty() && v.snap.schematic.settings.live_mode != LiveMode::Online))
            {
                continue;
            }
            let before = self.tabs[j].history.checkpoint.current_token();
            self.el_request(j, |app| app.refresh_target(j, v, src, &views, &intent));
            if j != i {
                self.finish_pending_history(j);
                let tab = &self.tabs[j];
                let after = tab.history.checkpoint.current_token();
                if before != after {
                    linked.push(LinkedStep {
                        tab: tab.id,
                        generation: tab.document_generation,
                        before,
                        after,
                    });
                }
            }
        }
        if !explicit && !linked.is_empty() {
            self.finish_pending_history(i);
            let tab = &self.tabs[i];
            self.palettes
                .electrical
                .project
                .live_steps
                .insert((tab.id, tab.history.checkpoint.current_token()), linked);
        }
        Ok(())
    }

    /// Reaplica as entradas originais da outra aba sem derivar novas alterações.
    /// Uma edição independente posterior nunca pode ser desfeita por engano.
    pub(in crate::app) fn replay_live_steps(&mut self, i: usize, token: u64, undo: bool) {
        let Some(steps) = self
            .palettes
            .electrical
            .project
            .live_steps
            .get(&(self.tabs[i].id, token))
            .cloned()
        else {
            return;
        };
        for step in steps {
            let Some(j) = self
                .tabs
                .iter()
                .position(|t| t.id == step.tab && t.document_generation == step.generation)
            else {
                continue;
            };
            let tab = &self.tabs[j];
            let expected = if undo { step.after } else { step.before };
            let next = if undo {
                tab.history.undo_stack.last()
            } else {
                tab.history.redo_stack.last()
            };
            if tab.history.pending.is_some()
                || tab.active_cmd.is_some()
                || tab.history.checkpoint.current_token() != expected
                || !matches!(next.map(|s| s.label()), Some("AELIVEUPDATE" | "AESYNCWIRETYPE"))
            {
                self.el_error(crate::t!("A related drawing has changed. Run AELIVEUPDATE."));
                continue;
            }
            self.active_tab = j;
            if undo {
                self.undo_steps_reported(1, false);
            } else {
                self.redo_steps(1);
            }
            self.active_tab = i;
        }
    }

    /// Aplica as trocas de tag de `intent` às leituras das outras folhas.
    fn retag_views(&self, views: Vec<Rc<View>>, source: &db::Guid, intent: &Intent) -> Vec<Rc<View>> {
        if intent.renames.is_empty() {
            return views;
        }
        let Some(src) = views.iter().find(|v| v.sheet.id == *source) else {
            return views;
        };
        let map = resolve_renames(src, &intent.renames);
        if map.is_empty() {
            return views;
        }
        views
            .iter()
            .map(|v| {
                if v.sheet.id == *source {
                    return v.clone();
                }
                let doc = v.tab.map(|j| &self.tabs[j].scene.session.document);
                retag_view(v, doc, &map).map_or_else(|| v.clone(), Rc::new)
            })
            .collect()
    }

    fn refresh_target(&mut self, i: usize, v: &View, src: &View, views: &[Rc<View>], intent: &Intent) {
        if v.sheet.id != src.sheet.id {
            for (key, tag) in &v.retagged {
                self.live_attributes(i, *key, &[("TAG2", tag.clone())]);
            }
            for layer in &intent.layers {
                if let Some(def) = src.definitions.get(layer) {
                    self.install_definition(i, def);
                }
            }
        }
        let s = &v.snap.schematic;
        for c in s.components.iter().filter(|c| {
            !c.is_terminal()
                && (intent.tags.contains(&c.tag.to_ascii_uppercase()) || v.retagged.iter().any(|(k, _)| *k == c.key))
        }) {
            let mut locations = vec![];
            for other in views {
                let peer = &other.snap.schematic;
                for p in peer
                    .components
                    .iter()
                    .filter(|p| !p.is_terminal() && p.role != c.role && p.tag.eq_ignore_ascii_case(&c.tag))
                {
                    let reference = peer.component_ref(p).map(|r| peer.settings.grid.text(r));
                    let text =
                        peer.settings
                            .xref_text(&p.tag, reference.as_deref().unwrap_or("?"), &other.sheet.number);
                    locations.push((p.contact, text));
                }
            }
            let list = |contact| {
                locations
                    .iter()
                    .filter(|(k, _)| *k == contact)
                    .map(|(_, v)| v.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let attrs = if c.role == Role::Child {
                vec![("XREF", locations.first().map(|p| p.1.clone()).unwrap_or_default())]
            } else {
                vec![
                    ("XREF", list(None)),
                    ("XREFNO", list(Some(Contact::No))),
                    ("XREFNC", list(Some(Contact::Nc))),
                ]
            };
            self.live_attributes(i, c.key, &attrs);
        }
        let mut changed = false;
        for arrow in v.snap.arrows.iter().filter(|a| intent.codes.contains(&code(a))) {
            let peers: Vec<_> = views
                .iter()
                .flat_map(|view| view.snap.arrows.iter().map(move |a| (view, a)))
                .filter(|(_, a)| a.kind != arrow.kind && code(a) == code(arrow))
                .collect();
            let xref = peers
                .iter()
                .map(|(peer, a)| {
                    let s = &peer.snap.schematic;
                    let reference = s.reference_text(a.at);
                    s.settings
                        .xref_text("", reference.as_deref().unwrap_or("?"), &peer.sheet.number)
                })
                .collect::<Vec<_>>()
                .join(",");
            let mut number = v.signals.number(arrow);
            if arrow.kind == SignalKind::Destination {
                if peers.len() > 1 {
                    self.el_error(crate::tf!("Multiple signal sources for {}", arrow.code));
                    self.note_unsynced_signal(&arrow.code, peers.len());
                    continue;
                }
                if let Some(&(peer, origin)) = peers.first() {
                    let source = &peer.snap.schematic;
                    number = peer.signals.number(origin);
                    if let Some(net) = v.signals.physical(arrow) {
                        if intent.types {
                            if let Some(w) = peer.signals.wire(origin) {
                                let layer = &source.wires[w].layer;
                                if let Some(def) = peer.definitions.get(layer) {
                                    self.install_definition(i, def);
                                    changed |= self.set_network_type(i, s, net, layer);
                                }
                            }
                        }
                        if peer.sheet.id != v.sheet.id && !number.is_empty() {
                            let existing = v
                                .snap
                                .wire_numbers
                                .iter()
                                .find(|m| net.wires.iter().any(|w| m.owner == Some(s.wires[*w].key)));
                            if net.wires.iter().any(|w| s.wires[*w].fixed.is_some()) {
                                number = v.signals.number(arrow);
                            } else if existing.is_some() || s.numbered(&net) {
                                self.place_number(i, s, &net, &number, existing);
                            }
                        }
                    }
                }
            }
            self.live_attributes(i, arrow.key, &[("XREF", xref), ("WIRENO", number)]);
        }
        if changed {
            self.el_refresh_wire_labels(i);
        }
    }

    fn live_attributes(&mut self, i: usize, key: u64, attrs: &[(&str, String)]) {
        if let Some(mut ins) = self.el_insert(i, key) {
            if drawing::set_attributes(&mut ins, attrs) {
                self.el_undo(i, "AELIVEUPDATE");
                self.el_update(i, EntityType::Insert(ins));
            }
        }
    }

    pub(super) fn apply_open_live_tasks(&mut self) {
        self.apply_live_tasks_for(None);
    }

    pub(in crate::app::electrical) fn apply_live_tasks_for(&mut self, manual: Option<usize>) {
        let host = &self.palettes.electrical.project;
        if self.lifecycle.read_only || host.busy {
            return;
        }
        let Some(session) = host.session.as_ref() else {
            return;
        };
        // Valida os identificadores e o pedido antes de abrir qualquer DWG.
        // Uma tarefa corrompida fica visível como falha até a intervenção do autor.
        let mut failures = vec![];
        let mut messages = vec![];
        for task in session
            .tasks
            .iter()
            .filter(|t| t.kind == LIVE && t.state == db::TaskState::Pending)
        {
            let problem = if task.objects.len() != 2
                || task
                    .objects
                    .iter()
                    .any(|id| !session.manifest.sheets.iter().any(|s| s.id == *id))
            {
                crate::t!("Sheet no longer exists").into_owned()
            } else if let Err(e) = serde_json::from_str::<Intent>(&task.payload) {
                crate::tf!("Invalid project update: {e}").to_string()
            } else {
                continue;
            };
            let mut failed = task.clone();
            failed.state = db::TaskState::Failed;
            failures.push(db::LogicalOp::PutTask(failed));
            messages.push(format!("{} — {problem}", task.op_id));
        }
        if !failures.is_empty() {
            let host = &mut self.palettes.electrical.project;
            host.source_key = None;
            if let Err(e) = pollster::block_on(host.session.as_mut().unwrap().apply(failures)) {
                self.el_error(e);
                return;
            }
            self.el_error(messages.join("\n"));
        }
        let host = &self.palettes.electrical.project;
        let Some(session) = host.session.as_ref() else { return };
        let tasks: Vec<_> = session
            .tasks
            .iter()
            .filter(|t| t.kind == LIVE && t.state == db::TaskState::Pending)
            .filter_map(|t| {
                let i = self.live_tab(session, t.objects.first()?)?;
                let tab = &self.tabs[i];
                if manual.is_some_and(|j| j != i) {
                    return None;
                }
                let (_, sheet) = self.live_project_sheet(i)?;
                let mode = session
                    .manifest
                    .effective(sheet)
                    .get("OCS_LIVE")
                    .cloned()
                    .unwrap_or_default();
                if (mode == "OFF" || (mode == "OFFLINE" && manual.is_none()))
                    && !serde_json::from_str::<Intent>(&t.payload)
                        .is_ok_and(|intent| intent.explicit || !intent.renames.is_empty())
                {
                    return None;
                }
                if tab.edit_lock_conflict
                    || tab.history.commit_hook.has_queued_edit()
                    || tab.history.pending.is_some()
                    || host
                        .live_applied
                        .get(&t.op_id)
                        .is_some_and(|(id, g, _)| *id == tab.id && *g == tab.document_generation)
                {
                    return None;
                }
                Some((i, t.clone()))
            })
            .collect();
        if tasks.is_empty() {
            return;
        }
        let views = match self.live_views(session, None) {
            Ok(v) => v,
            Err(e) => {
                self.el_error(e);
                return;
            }
        };
        let mut applied = vec![];
        for (i, task) in tasks {
            let Some((session, sheet)) = self.live_project_sheet(i) else {
                continue;
            };
            let target = capture(session, sheet, Some(i), &self.tabs[i].scene.session.document);
            let Some(source) = task.objects.get(1).cloned() else {
                continue;
            };
            let Ok(intent) = serde_json::from_str::<Intent>(&task.payload) else {
                continue;
            };
            // A fila guarda o par (tag antiga, pai); a tag atual vem da origem.
            // O destino entra com a leitura atual, já com as tarefas anteriores.
            let fresh: Vec<Rc<View>> = views
                .iter()
                .map(|v| if v.sheet.id == target.sheet.id { Rc::new(target.clone()) } else { v.clone() })
                .collect();
            let views = self.retag_views(fresh, &source, &intent);
            let Some(src) = views.iter().find(|v| v.sheet.id == source) else {
                continue;
            };
            let target = views
                .iter()
                .find(|v| v.sheet.id == target.sheet.id)
                .map_or(target, |v| (**v).clone());
            self.el_request(i, |app| app.refresh_target(i, &target, src, &views, &intent));
            self.finish_pending_history(i);
            applied.push((i, task.op_id));
        }
        for (i, op) in applied {
            let tab = &self.tabs[i];
            self.palettes.electrical.project.live_applied.insert(
                op,
                (tab.id, tab.document_generation, tab.history.checkpoint.current_token()),
            );
        }
        self.el_say(crate::t!("Save the project to complete the pending updates."));
    }

    /// Só o salvamento confirmado pode encerrar a tarefa do rascunho aplicado.
    pub(super) fn applied_live_tasks(&self, session: &Session) -> Vec<db::LogicalOp> {
        session
            .tasks
            .iter()
            .filter_map(|task| {
                let &(id, generation, token) = self.palettes.electrical.project.live_applied.get(&task.op_id)?;
                let tab = &self.tabs[self.live_tab(session, task.objects.first()?)?];
                if task.state != db::TaskState::Pending
                    || id != tab.id
                    || generation != tab.document_generation
                    || token != tab.history.checkpoint.current_token()
                {
                    return None;
                }
                let mut done = task.clone();
                done.state = db::TaskState::Done;
                Some(db::LogicalOp::PutTask(done))
            })
            .collect()
    }
}
