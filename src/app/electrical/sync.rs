//! Tipos de fio. Um destino recebe a rede física da seta, sem atravessar
//! virtualmente o sinal na direção contrária.
use super::{drawing, h, OpenCADStudio};
use crate::app::layer_import::{self, ImportRow, LayerImportState, OnConflict};
use document::{Document, EntityType};
use ocs_electrical::{
    model::Network,
    settings::{Settings, WireType},
    signals::{Arrow, SignalKind},
};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub(super) struct Definition {
    pub name: String,
    kind: Option<WireType>,
    source: LayerImportState,
}

impl Definition {
    pub fn read(doc: &Document, s: &Settings, name: &str) -> Option<Self> {
        let layer = doc.layers.get(name)?.clone();
        Some(Self {
            name: name.into(),
            kind: s.wire_type(name).cloned(),
            source: LayerImportState {
                source: String::new(),
                rows: vec![ImportRow {
                    layer,
                    ticked: true,
                    exists: false,
                    differs: vec![],
                }],
                linetypes: doc.line_types.iter().cloned().collect(),
                linetype_styles: doc.text_styles.iter().cloned().collect(),
                on_conflict: OnConflict::Overwrite,
                search: String::new(),
                bring_groups: false,
                groups: vec![],
                filters: vec![],
            },
        })
    }
    pub fn differs(&self, doc: &Document, s: &Settings) -> bool {
        let a = &self.source.rows[0].layer;
        !s.is_wire_layer(&self.name)
            || s.wire_type(&self.name) != self.kind.as_ref()
            || doc
                .layers
                .get(&self.name)
                .is_none_or(|b| a.color != b.color || a.line_type != b.line_type || a.line_weight != b.line_weight)
    }
}

/// Chave do manifesto com o estilo gráfico das camadas publicadas (F2-04).
pub(super) const PROJECT_WIRE_LAYERS: &str = "OCS_PROJECT_WIRELAYERS";

impl Definition {
    /// O estilo gráfico da camada (cor, tipo e espessura de linha, descrição,
    /// plotagem e transparência) e o padrão do tipo de linha usado, em JSON,
    /// para que uma folha nova sem modelo receba a mesma camada publicada.
    /// Um tipo de linha complexo (com texto ou forma) não é levado: a folha
    /// nova usa o seu, se já o tiver.
    pub fn style(&self) -> serde_json::Value {
        let layer = &self.source.rows[0].layer;
        let color = match layer.color {
            document::types::Color::Index(n) => serde_json::json!({ "aci": n }),
            document::types::Color::Rgb { r, g, b } => serde_json::json!({ "rgb": [r, g, b] }),
            _ => serde_json::Value::Null,
        };
        let linetype = self
            .source
            .linetypes
            .iter()
            .find(|lt| lt.name.eq_ignore_ascii_case(&layer.line_type))
            .filter(|lt| lt.elements.iter().all(|e| e.complex.is_none()))
            .map(|lt| {
                serde_json::json!({
                    "name": lt.name,
                    "description": lt.description,
                    "elements": lt.elements.iter().map(|e| e.length).collect::<Vec<_>>(),
                    "pattern_length": lt.pattern_length,
                })
            });
        let transparency = match layer.transparency {
            document::types::Transparency::Explicit(n) => serde_json::json!(n),
            _ => serde_json::Value::Null,
        };
        serde_json::json!({
            "name": self.name,
            "color": color,
            "line_type": layer.line_type,
            "line_weight": layer.line_weight.value(),
            "description": layer.description,
            "plottable": layer.is_plottable,
            "transparency": transparency,
            "linetype": linetype,
        })
    }
}

/// Junta os estilos publicados ao valor atual do manifesto, substituindo as
/// camadas de mesmo nome (sem distinção de maiúsculas).
pub(super) fn merge_layer_styles(current: Option<&str>, styles: Vec<serde_json::Value>) -> String {
    let mut list: Vec<serde_json::Value> =
        current.and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default();
    let name = |v: &serde_json::Value| v["name"].as_str().unwrap_or_default().to_ascii_uppercase();
    for style in styles {
        list.retain(|v| name(v) != name(&style));
        list.push(style);
    }
    serde_json::Value::Array(list).to_string()
}

/// Cria ou sobrescreve as camadas descritas por [`PROJECT_WIRE_LAYERS`] no
/// desenho, trazendo o tipo de linha que faltar. Um valor ilegível é erro.
pub(super) fn apply_layer_styles(doc: &mut Document, value: &str) -> Result<(), String> {
    use document::tables::{Layer, LineType, LineTypeElement};
    use document::types::{Color, LineWeight, Transparency};
    let list: Vec<serde_json::Value> = serde_json::from_str(value).map_err(|e| e.to_string())?;
    let mut rows = vec![];
    let mut linetypes = vec![];
    for v in &list {
        let Some(name) = v["name"].as_str().filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        let mut layer = Layer::new(name);
        if let Some(n) = v["color"]["aci"].as_u64() {
            layer.color = Color::from_index(n as i16);
        } else if let Some([r, g, b]) = v["color"]["rgb"].as_array().map(|a| a.as_slice()) {
            let c = |x: &serde_json::Value| x.as_u64().unwrap_or(0) as u8;
            layer.color = Color::Rgb { r: c(r), g: c(g), b: c(b) };
        }
        if let Some(lt) = v["linetype"].as_object() {
            let mut t = LineType::new(lt["name"].as_str().unwrap_or_default());
            t.description = lt["description"].as_str().unwrap_or_default().into();
            t.elements = lt["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_f64())
                .map(|length| LineTypeElement { length, complex: None })
                .collect();
            t.pattern_length = lt["pattern_length"].as_f64().unwrap_or_default();
            if !t.name.is_empty() {
                linetypes.push(t);
            }
        }
        let line_type = v["line_type"].as_str().unwrap_or("Continuous");
        // Sem a definição do tipo de linha, a camada fica contínua.
        layer.line_type = if doc.line_types.contains(line_type)
            || linetypes.iter().any(|t| t.name.eq_ignore_ascii_case(line_type))
        {
            line_type.into()
        } else {
            "Continuous".into()
        };
        layer.line_weight = LineWeight::from_value(v["line_weight"].as_i64().unwrap_or(-3) as i16);
        layer.description = v["description"].as_str().unwrap_or_default().into();
        layer.is_plottable = v["plottable"].as_bool().unwrap_or(true);
        if let Some(n) = v["transparency"].as_u64() {
            layer.transparency = Transparency::Explicit(n as u8);
        }
        rows.push(ImportRow {
            layer,
            ticked: true,
            exists: false,
            differs: vec![],
        });
    }
    let state = LayerImportState {
        source: String::new(),
        rows,
        linetypes,
        linetype_styles: vec![],
        on_conflict: OnConflict::Overwrite,
        search: String::new(),
        bring_groups: false,
        groups: vec![],
        filters: vec![],
    };
    layer_import::import_layers(doc, &state);
    Ok(())
}

/// Índices compartilhados por todas as setas desta leitura. A rede lógica
/// fornece o número e a física limita a alteração de camada ao lado de destino.
#[derive(Debug, Default, Clone)]
pub(super) struct SignalIndex {
    wires: HashMap<u64, usize>,
    physical: Vec<Network>,
    group: Vec<usize>,
    numbers: HashMap<usize, String>,
}

impl SignalIndex {
    pub fn new(snap: &drawing::Snapshot) -> Self {
        if snap.arrows.is_empty() {
            return Self::default();
        }
        let s = &snap.schematic;
        let points: Vec<_> = snap.arrows.iter().map(|a| a.at).collect();
        let owners = el::connectivity::marker_owners(s, &points, el::model::TOL);
        let wires = snap
            .arrows
            .iter()
            .zip(owners)
            .filter_map(|(a, w)| Some((a.key, w?)))
            .collect();
        let logical = snap.networks();
        let mut numbers = HashMap::new();
        // O número herdado é o do lado da origem (fixo, senão o desenhado).
        let dest = s.destination_side();
        for net in &logical {
            let text = s
                .source_wires(net, &dest)
                .find_map(|w| s.wires[w].fixed.as_ref())
                .or_else(|| s.source_wires(net, &dest).find_map(|w| s.wires[w].label.as_ref()))
                .or_else(|| net.wires.iter().find_map(|w| s.wires[*w].label.as_ref()));
            if let Some(text) = text {
                for &w in &net.wires {
                    numbers.insert(w, text.clone());
                }
            }
        }
        let physical = if s.links.is_empty() {
            logical
        } else {
            let mut local = s.clone();
            local.links.clear();
            local.networks()
        };
        let mut group = vec![0; s.wires.len()];
        for (n, net) in physical.iter().enumerate() {
            for &w in &net.wires {
                group[w] = n;
            }
        }
        Self {
            wires,
            physical,
            group,
            numbers,
        }
    }

    pub fn wire(&self, a: &Arrow) -> Option<usize> {
        self.wires.get(&a.key).copied()
    }

    pub fn physical(&self, a: &Arrow) -> Option<&Network> {
        self.physical.get(self.group[self.wire(a)?])
    }

    pub fn number(&self, a: &Arrow) -> String {
        self.wire(a)
            .and_then(|w| self.numbers.get(&w))
            .cloned()
            .unwrap_or_default()
    }
}

use ocs_electrical as el;
impl OpenCADStudio {
    pub(super) fn install_definition(&mut self, i: usize, definition: &Definition) {
        let snap = self.electrical_snapshot(i);
        let mut s = snap.schematic.settings;
        if !definition.differs(&self.tabs[i].scene.session.document, &s) {
            return;
        }
        self.el_undo(i, "AESYNCWIRETYPE");
        self.electrical_prepare(i);
        let doc = &mut self.tabs[i].scene.session.document;
        layer_import::import_layers(doc, &definition.source);
        if !s.is_wire_layer(&definition.name) {
            s.wire_layers.push(definition.name.clone());
        }
        s.wire_types.retain(|t| !t.layer.eq_ignore_ascii_case(&definition.name));
        if let Some(t) = &definition.kind {
            s.wire_types.push(t.clone());
        }
        let e = drawing::settings_insert(doc, snap.settings_insert, &s);
        if snap.settings_insert.is_some() {
            self.el_update(i, e);
        } else {
            self.el_add(i, vec![e]);
        }
        self.sync_layer_panel(i);
        self.el_refresh_wire_labels(i);
    }

    pub(super) fn set_network_type(&mut self, i: usize, s: &el::model::Schematic, net: &Network, layer: &str) -> bool {
        let mut changed = false;
        for &w in &net.wires {
            let wire = &s.wires[w];
            if wire.rail || wire.layer.eq_ignore_ascii_case(layer) {
                continue;
            }
            if let Some(EntityType::Line(mut line)) =
                self.tabs[i].scene.session.document.get_entity(h(wire.key)).cloned()
            {
                self.el_undo(i, "AESYNCWIRETYPE");
                line.common.layer = layer.into();
                self.el_update(i, EntityType::Line(line));
                changed = true;
            }
        }
        changed
    }

    pub(super) fn sync_local_signals(&mut self, i: usize) {
        let snap = self.electrical_snapshot(i);
        let s = &snap.schematic;
        let index = SignalIndex::new(&snap);
        let mut sources: HashMap<String, Vec<&Arrow>> = HashMap::new();
        for a in snap
            .arrows
            .iter()
            .filter(|a| a.kind == SignalKind::Source && !a.code.trim().is_empty())
        {
            sources.entry(a.code.trim().to_ascii_uppercase()).or_default().push(a);
        }
        let mut changed = false;
        for a in snap.arrows.iter().filter(|a| a.kind == SignalKind::Destination) {
            let Some(found) = sources.get(&a.code.trim().to_ascii_uppercase()) else {
                continue;
            };
            let [source] = found.as_slice() else {
                self.el_error(crate::tf!("Multiple signal sources for {}", a.code));
                self.note_unsynced_signal(&a.code, found.len());
                continue;
            };
            if let (Some(w), Some(net)) = (index.wire(source), index.physical(a)) {
                changed |= self.set_network_type(i, s, net, &s.wires[w].layer);
            }
        }
        if changed {
            self.el_refresh_wire_labels(i);
        }
    }

    pub(super) fn sync_wire_types(&mut self, i: usize, signals: bool, layers: &[String]) {
        if self.lifecycle.read_only || self.tabs[i].edit_lock_conflict {
            self.el_error(crate::t!("Read-only session (--read-only): saving is disabled."));
            return;
        }
        // F2-08: a lista de códigos sem sincronizar é desta execução. Uma
        // análise anterior (edição ao vivo) não pode vazar para o relatório.
        self.palettes.electrical.unsynced_signals.clear();
        #[cfg(feature = "electrical-project")]
        if self.live_project_sheet(i).is_some() {
            self.sync_project_types(i, signals, layers);
            return;
        }
        if signals {
            self.sync_local_signals(i);
            for e in self.signal_changes(i) {
                self.el_undo(i, "AESYNCWIRETYPE");
                self.el_update(i, e);
            }
        }
        if !layers.is_empty() {
            self.el_error(crate::t!("Create or open an electrical project."));
        } else {
            self.finish_wire_type_sync(signals);
        }
    }

    /// Registra um código de sinal que ficou sem sincronizar.
    pub(super) fn note_unsynced_signal(&mut self, code: &str, sources: usize) {
        let entry = self
            .palettes
            .electrical
            .unsynced_signals
            .entry(code.trim().to_ascii_uppercase())
            .or_default();
        *entry = (*entry).max(sources);
    }

    /// Mensagem final de AESYNCWIRETYPE: o êxito só aparece quando nenhum
    /// código ficou de fora; senão, um resumo por código (F2-03). Sem a
    /// opção dos sinais (`signals` falso), nada sobre sinais entra no
    /// relatório (F2-08).
    pub(super) fn finish_wire_type_sync(&mut self, signals: bool) {
        let skipped = std::mem::take(&mut self.palettes.electrical.unsynced_signals);
        if skipped.is_empty() || !signals {
            self.el_say(crate::t!("Wire types synchronized."));
            return;
        }
        for (code, sources) in &skipped {
            self.el_error(crate::tf!("{} was not synchronized: there are {} sources.", code, sources));
        }
        self.el_error(crate::tf!(
            "Wire types synchronized only in part: {} signal code(s) left out.",
            skipped.len()
        ));
    }
}
