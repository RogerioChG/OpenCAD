//! Tipos de fio. Um destino recebe a rede física da seta, sem atravessar
//! virtualmente o sinal na direção contrária.
use super::{drawing, h, signals, OpenCADStudio};
use crate::app::layer_import::{self, ImportRow, LayerImportState, OnConflict};
use document::{Document, EntityType};
use ocs_electrical::{
    model::Network,
    settings::{Settings, WireType},
    signals::{Arrow, SignalKind},
};

#[derive(Debug)]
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

pub(super) fn physical(s: &el::model::Schematic, a: &Arrow) -> Option<Network> {
    let w = s.wires_at(a.at).first().copied()?;
    let mut local = s.clone();
    local.links.clear();
    local.networks().into_iter().find(|n| n.wires.contains(&w))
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

    pub(super) fn set_network_type(&mut self, i: usize, s: &el::model::Schematic, net: &Network, layer: &str) {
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
        if changed {
            self.el_refresh_wire_labels(i);
        }
    }

    pub(super) fn sync_local_signals(&mut self, i: usize) {
        let arrows = signals::read_arrows(&self.tabs[i].scene.session.document);
        let s = self.electrical_snapshot(i).schematic;
        for a in arrows.iter().filter(|a| a.kind == SignalKind::Destination) {
            let Some(source) = el::signals::source_of(&arrows, a) else {
                continue;
            };
            if arrows
                .iter()
                .filter(|x| x.kind == SignalKind::Source && x.code.trim().eq_ignore_ascii_case(a.code.trim()))
                .count()
                != 1
            {
                self.el_error(crate::tf!("Multiple signal sources for {}", a.code));
                continue;
            }
            if let (Some(&w), Some(net)) = (s.wires_at(source.at).first(), physical(&s, a)) {
                self.set_network_type(i, &s, &net, &s.wires[w].layer);
            }
        }
    }

    pub(super) fn sync_wire_types(&mut self, i: usize, signals: bool, layers: &[String]) {
        if self.lifecycle.read_only || self.tabs[i].edit_lock_conflict {
            self.el_error(crate::t!("Read-only session (--read-only): saving is disabled."));
            return;
        }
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
            self.el_say(crate::t!("Wire types synchronized."));
        }
    }
}
