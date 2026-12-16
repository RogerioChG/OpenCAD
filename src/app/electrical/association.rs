//! Regras da F2.1. O gancho funde as alterações locais com a edição que as causou.
//! O instantâneo anterior decide a qual fio pertencia uma anotação deslocada.
use super::{drawing, h, v3, OpenCADStudio};
use crate::app::history::commit_hook::CommitDelta;
use document::EntityType;
use el::{
    geom::{on_segment, P2},
    model::{Network, Schematic, TOL},
    settings::{LiveMode, Settings},
    symbols::Role,
};
use ocs_electrical as el;
use std::collections::{HashMap, HashSet};

pub(super) struct Changes {
    previous: drawing::Snapshot,
    touched: HashSet<u64>,
    added: HashSet<u64>,
    generic: bool,
    generation: u64,
}

impl Changes {
    fn extend(&mut self, delta: &CommitDelta, generic: bool) {
        self.touched.extend(delta.touched().map(|h| h.value()));
        if generic {
            self.added.extend(delta.added.iter().map(|h| h.value()));
        }
        self.generic |= generic;
    }
}

/// Inclui ambos os lados de uma divisão e os dois grupos de uma união.
fn expand(s: &Schematic, nets: &[Network], keys: &mut HashSet<u64>) {
    for n in nets {
        if n.wires.iter().any(|w| keys.contains(&s.wires[*w].key))
            || n.pins.iter().any(|(c, _)| keys.contains(&s.components[*c].key))
        {
            keys.extend(n.wires.iter().map(|w| s.wires[*w].key));
        }
    }
}

/// F2-09: a ordem de preferência entre os marcadores de uma rede com vários
/// números; o primeiro fica. Vem antes o número da rede de origem de sinal
/// (o que a seta da rede já carrega em WIRENO, decisão do usuário) e depois a
/// ordem da numeração: na sequencial o menor valor, na por referência a menor
/// referência (do fio do marcador), com o texto como desempate.
pub(super) fn union_key(
    s: &Schematic,
    arrows: &[el::signals::Arrow],
    net: &Network,
    marker: &drawing::WireNumberRef,
) -> (bool, u32, u64, String) {
    let on_net = |q: P2| net.wires.iter().any(|w| on_segment(q, s.wires[*w].a, s.wires[*w].b, TOL));
    let signal: Vec<&str> = arrows
        .iter()
        .filter(|a| !a.wireno.trim().is_empty() && on_net(a.at))
        .map(|a| a.wireno.trim())
        .collect();
    let foreign = !signal.is_empty() && !signal.iter().any(|t| t.eq_ignore_ascii_case(marker.text.trim()));
    let reference = match s.settings.wire_mode {
        el::settings::WireMode::Sequential => 0,
        el::settings::WireMode::LineRef => marker
            .owner
            .and_then(|k| s.wires.iter().find(|w| w.key == k))
            .and_then(|w| [w.a, w.b].into_iter().filter_map(|q| s.line_ref(q)).min())
            .or_else(|| s.line_ref(marker.at))
            .unwrap_or(u32::MAX),
    };
    let digits: String = marker.text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    let value = digits.parse().unwrap_or(u64::MAX);
    (foreign, reference, value, marker.text.to_ascii_uppercase())
}

/// F2-09: os marcadores a apagar para que cada rede física fique com um só
/// número. Um fixo prevalece sobre os demais; dois fixos diferentes ficam os
/// dois (AEAUDIT aponta MIXED_WIRENO). Marcadores repetidos com o mesmo texto
/// não são mexidos.
pub(super) fn surplus_numbers(snap: &drawing::Snapshot) -> Vec<document::Handle> {
    if snap.wire_numbers.len() < 2 {
        return vec![];
    }
    let s = &snap.schematic;
    let mut local = s.clone();
    local.links.clear();
    let mut erase = vec![];
    for net in local.networks() {
        let keys: HashSet<u64> = net.wires.iter().map(|w| s.wires[*w].key).collect();
        let mut markers: Vec<&drawing::WireNumberRef> = snap
            .wire_numbers
            .iter()
            .filter(|m| {
                m.owner.is_some_and(|k| keys.contains(&k))
                    || (m.owner.is_none()
                        && net.wires.iter().any(|w| on_segment(m.at, s.wires[*w].a, s.wires[*w].b, 0.05)))
            })
            .collect();
        let mut texts: Vec<String> = markers.iter().map(|m| m.text.trim().to_ascii_uppercase()).collect();
        texts.sort();
        texts.dedup();
        if texts.len() < 2 {
            continue;
        }
        if markers.iter().any(|m| m.fixed) {
            erase.extend(markers.iter().filter(|m| !m.fixed).map(|m| m.handle));
            continue;
        }
        markers.sort_by_cached_key(|m| union_key(s, &snap.arrows, &net, m));
        erase.extend(markers.iter().skip(1).map(|m| m.handle));
    }
    erase
}

impl OpenCADStudio {
    pub(super) fn live_settings(&self, i: usize, mut local: Settings) -> Settings {
        #[cfg(feature = "electrical-project")]
        if let Some((session, sheet)) = self.live_project_sheet(i) {
            local.live_mode = LiveMode::Online;
            for (k, v) in session.manifest.effective(sheet) {
                let _ = local.set(&k, &v);
            }
        }
        local
    }

    pub(super) fn electrical_changed(&mut self, delta: &CommitDelta, settings: Settings) {
        let i = delta.tab;
        let mode = self.live_settings(i, settings).live_mode;
        if self.lifecycle.read_only || self.tabs[i].edit_lock_conflict {
            return;
        }
        let label = self.tabs[i].history.last_undo().map(|s| s.label()).unwrap_or("").to_owned();
        let skipped = matches!(
            label.as_str(),
            "AEPROPERTIES" | "AELIVEUPDATE" | "AESYNCWIRETYPE" | "AEASSIGNIDS" | "AEERASEWIRENUM" | "AEFIXWIRENO"
        );
        // F2-01: a troca de tag de um pai leva os filhos das outras folhas em
        // qualquer modo, como os componentes relacionados no ACADE. Online,
        // fora dos comandos ignorados, a reconciliação abaixo já faz isso.
        #[cfg(feature = "electrical-project")]
        if (mode != LiveMode::Online || skipped)
            && label != "AELIVEUPDATE"
            && delta.touched().any(|k| {
                matches!(self.tabs[i].scene.session.document.get_entity(k), Some(EntityType::Insert(_)))
            })
            && self.live_project_sheet(i).is_some()
        {
            let previous = drawing::previous(&self.tabs[i].scene.session.document, delta);
            self.el_request(i, |app| app.live_renames(i, previous));
        }
        // F2-14: como no ACADE, a TAG2 digitada pelo usuário num filho fica:
        // a edição explícita (Propriedades, ATTEDIT, AEEDITCOMPONENT) desfaz o
        // vínculo com o pai antigo, no mesmo passo e em qualquer modo, para o
        // reparo pelo vínculo nunca voltar a tag. Se a tag nova for de um pai
        // existente, a associação abaixo grava o vínculo com ele.
        if !label.starts_with("AE") || label == "AEEDITCOMPONENT" {
            let unlinked: Vec<EntityType> = delta
                .touched()
                .filter_map(|k| {
                    let now = self.tabs[i].scene.session.document.get_entity(k)?;
                    let before = delta.before(k)?;
                    (drawing::parent_link(now).is_some() && drawing::child_tag_changed(before, now)).then(|| {
                        let mut e = now.clone();
                        drawing::clear_parent_link(&mut e);
                        e
                    })
                })
                .collect();
            if !unlinked.is_empty() {
                self.el_request(i, |app| {
                    for e in unlinked {
                        app.el_undo(i, "AELIVEUPDATE");
                        app.el_update(i, e);
                    }
                });
            }
        }
        if mode == LiveMode::Off || skipped {
            return;
        }
        let generic = !label.starts_with("AE");
        let generation = self.tabs[i].document_generation;
        let mut change = self.tabs[i]
            .electrical
            .pending_live
            .take()
            .filter(|c| c.generation == generation)
            .map(|c| *c)
            .unwrap_or_else(|| Changes {
                previous: drawing::previous(&self.tabs[i].scene.session.document, delta),
                touched: HashSet::new(),
                added: HashSet::new(),
                generic: false,
                generation,
            });
        change.extend(delta, generic);
        // Uma seleção mista pode conter blocos comuns com atributos TAG1.
        change.added.retain(|key| {
            self.tabs[i]
                .scene
                .session
                .document
                .get_entity(h(*key))
                .is_some_and(|e| matches!(e, EntityType::Line(_)) || super::live::is_electrical(e))
        });
        #[cfg(feature = "electrical-project")]
        let project_busy = self.palettes.electrical.project.busy && self.live_project_sheet(i).is_some();
        #[cfg(not(feature = "electrical-project"))]
        let project_busy = false;
        if mode == LiveMode::Offline || project_busy {
            self.tabs[i].electrical.pending_live = Some(Box::new(change));
            self.el_say(crate::t!("Electrical updates pending. Run AELIVEUPDATE."));
            return;
        }
        self.el_request(i, |app| app.reconcile_live(i, change, false));
    }

    pub(super) fn apply_live_pending(&mut self, i: usize) {
        if self.lifecycle.read_only || self.tabs[i].edit_lock_conflict {
            self.el_error(crate::t!("Read-only session (--read-only): saving is disabled."));
            return;
        }
        #[cfg(feature = "electrical-project")]
        if self.palettes.electrical.project.busy && self.live_project_sheet(i).is_some() {
            self.el_error(crate::t!("Project operation in progress"));
            return;
        }
        let tab = &self.tabs[i];
        if self
            .live_settings(i, drawing::settings(&tab.scene.session.document).unwrap_or_default())
            .live_mode
            == LiveMode::Off
        {
            self.el_say(crate::t!("Live updates are off."));
            return;
        }
        let generation = tab.document_generation;
        if let Some(changes) = self.tabs[i]
            .electrical
            .pending_live
            .take()
            .filter(|c| c.generation == generation)
        {
            self.reconcile_live(i, *changes, true);
        } else {
            // Reconciliação explícita após reabrir um desenho avulso.
            let previous = drawing::read(&self.tabs[i].scene.session.document);
            let touched = previous
                .schematic
                .wires
                .iter()
                .map(|w| w.key)
                .chain(previous.schematic.components.iter().map(|c| c.key))
                .collect();
            self.reconcile_live(
                i,
                Changes {
                    previous,
                    touched,
                    added: HashSet::new(),
                    generic: true,
                    generation,
                },
                true,
            );
        }
        #[cfg(feature = "electrical-project")]
        self.apply_live_tasks_for(Some(i));
        self.el_say(crate::t!("Electrical updates applied."));
    }

    /// `repair`: pedido explícito do AELIVEUPDATE, o único (com o
    /// AEPROJUPDATE) que refaz um par quebrado pelo vínculo de GUID (F2-14).
    fn reconcile_live(&mut self, i: usize, mut changes: Changes, repair: bool) {
        let mut now = self.electrical_snapshot(i);
        #[cfg(feature = "electrical-project")]
        {
            self.apply_live_settings(i, &mut now.schematic);
            self.apply_live_settings(i, &mut changes.previous.schematic);
        }
        changes.previous.live_state = now.live_state.clone();
        let old = &changes.previous.schematic;
        let components = old
            .components
            .iter()
            .chain(&now.schematic.components)
            .any(|c| changes.touched.contains(&c.key));
        let wires = old
            .wires
            .iter()
            .chain(&now.schematic.wires)
            .any(|w| changes.touched.contains(&w.key));
        let signals_changed = old.links != now.schematic.links;
        let settings_changed = old.settings.wire_types != now.schematic.settings.wire_types;
        let (mut tags, mut numbers) = (HashSet::new(), HashSet::new());
        #[cfg(feature = "electrical-project")]
        let peers = if components || wires || !now.arrows.is_empty() || !changes.previous.arrows.is_empty() {
            self.live_peers(i, &mut tags, &mut numbers)
        } else {
            None
        };
        if !changes.added.is_empty() {
            self.copy_identifiers(i, &mut now, &changes.added, tags);
        }
        // Só comandos AE abrem ou reparam trechos. Uma edição CAD comum
        // atualiza os atributos, sem mudar a continuidade física do circuito.
        let mut affected = changes.touched.clone();
        if wires || components || signals_changed {
            let old_nets = changes.previous.networks();
            let nets = now.networks();
            if signals_changed {
                for (s, links) in [(old, &old.links), (&now.schematic, &now.schematic.links)] {
                    for &(a, b) in links {
                        for p in [a, b] {
                            affected.extend(s.wires_at(p).iter().map(|w| s.wires[*w].key));
                        }
                    }
                }
            }
            expand(old, &old_nets, &mut affected);
            expand(&now.schematic, &nets, &mut affected);
            // Os comandos de inserção AE mantêm a escolha de iniciar a numeração com AEWIRENO.
            // F2-13: a edição genérica e o AELIVEUPDATE também: numa folha sem
            // nenhum número de fio (a numeração nunca foi iniciada), nenhuma
            // rede ganha número; os pontos T continuam abaixo.
            let started = !changes.previous.wire_numbers.is_empty() || !now.wire_numbers.is_empty();
            if started && (changes.generic || signals_changed) {
                self.live_numbers(i, &mut now, &changes.previous, &nets, &old_nets, &affected, numbers);
            } else if wires {
                // F2-09: um comando AE que une duas redes numeradas não numera
                // fios novos, mas a rede unida fica com um só número.
                let erase = surplus_numbers(&now);
                if !erase.is_empty() {
                    self.el_undo(i, "AELIVEUPDATE");
                    self.el_erase(i, &erase);
                }
            }
            if changes.generic && wires {
                self.live_dots(i, &now, old, &changes.touched);
                // F2.3: aplicar os ponteiros de interrupção aqui usando old, now e affected.
            }
        }
        if (wires || settings_changed) && (!now.wire_labels.is_empty() || !now.wire_size_marks.is_empty()) {
            self.el_undo(i, "AELIVEUPDATE");
            self.move_labels(i, &changes, &now.schematic);
            self.el_refresh_wire_labels(i);
        }
        let has_signals = !now.arrows.is_empty();
        #[cfg(feature = "electrical-project")]
        if let Some(peers) = peers {
            if components || has_signals || !changes.previous.arrows.is_empty() {
                self.live_project(
                    i,
                    peers,
                    &changes.previous,
                    &affected,
                    has_signals && (wires || settings_changed),
                    repair,
                );
            }
            return;
        }
        if components && changes.generic {
            self.el_undo(i, "AELIVEUPDATE");
            self.el_update_xrefs(i);
        }
        if has_signals {
            if wires || settings_changed {
                self.sync_local_signals(i);
            }
            for e in self.signal_changes(i) {
                self.el_undo(i, "AELIVEUPDATE");
                self.el_update(i, e);
            }
        }
    }

    fn copy_identifiers(
        &mut self,
        i: usize,
        now: &mut drawing::Snapshot,
        added: &HashSet<u64>,
        mut tags: HashSet<String>,
    ) {
        let s = &now.schematic;
        tags.extend(s.components.iter().map(|c| c.tag.to_ascii_uppercase()));
        let mut rename = HashMap::new();
        for c in s
            .components
            .iter()
            .filter(|c| added.contains(&c.key) && c.role == Role::Parent && !c.is_terminal())
        {
            if now.fixed_tags.get(&c.key) == Some(&true) {
                continue;
            }
            let tag = el::tags::allocate(&s.settings.for_component(c), &c.family, s.component_ref(c), &tags);
            tags.insert(tag.to_ascii_uppercase());
            rename.insert(c.key, tag);
        }
        let parents: HashMap<_, _> = s
            .components
            .iter()
            .filter_map(|c| Some((c.tag.to_ascii_uppercase(), rename.get(&c.key)?.clone())))
            .collect();
        for c in &mut now.schematic.components {
            if !added.contains(&c.key) {
                continue;
            }
            let new = if c.role == Role::Child {
                parents.get(&c.tag.to_ascii_uppercase())
            } else {
                rename.get(&c.key)
            };
            if let Some(tag) = new {
                c.tag = tag.clone();
                rename.insert(c.key, tag.clone());
            }
        }
        for &key in added {
            let Some(mut e) = self.tabs[i].scene.session.document.get_entity(h(key)).cloned() else {
                continue;
            };
            let Some(kind) = drawing::electrical_kind(&e, &now.schematic.settings) else {
                continue;
            };
            if drawing::record_of(&e).is_some_and(|r| r.kind == "LADDER") {
                continue;
            }
            if let (EntityType::Insert(ins), Some(tag)) = (&mut e, rename.get(&key)) {
                let attr = if ins.attributes.iter().any(|a| a.tag.eq_ignore_ascii_case("TAG2")) {
                    "TAG2"
                } else {
                    "TAG1"
                };
                drawing::set_attributes(ins, &[(attr, tag.clone())]);
            }
            drawing::set_record(&mut e, &el::record::Record::new(kind, &drawing::new_guid().to_string()));
            self.el_undo(i, "AELIVEUPDATE");
            self.el_update(i, e);
        }
    }

    fn live_numbers(
        &mut self,
        i: usize,
        now: &mut drawing::Snapshot,
        previous: &drawing::Snapshot,
        nets: &[Network],
        old_nets: &[Network],
        keys: &HashSet<u64>,
        reserved: HashSet<String>,
    ) {
        let s = &mut now.schematic;
        let mut groups = HashMap::new();
        let mut affected = HashSet::new();
        for (n, net) in nets.iter().enumerate() {
            for &w in &net.wires {
                let wire = &mut s.wires[w];
                groups.insert(wire.key, n);
                if keys.contains(&wire.key) {
                    affected.insert(n);
                }
                wire.fixed = None;
                wire.label = None;
            }
        }
        let old = &previous.schematic;
        let old_groups: HashMap<_, _> = old_nets
            .iter()
            .enumerate()
            .flat_map(|(n, net)| net.wires.iter().map(move |w| (old.wires[*w].key, n)))
            .collect();
        let owners: HashMap<_, _> = previous.wire_numbers.iter().map(|n| (n.handle, n.owner)).collect();
        let mut markers = vec![Vec::new(); nets.len()];
        let mut erase = vec![];
        for marker in &now.wire_numbers {
            let former = owners.get(&marker.handle).copied().flatten();
            // Na divisão, o trecho que ainda passa pelo marcador tem prioridade
            // entre os herdeiros da mesma rede. Cruzamentos alheios não o capturam.
            let owner = marker
                .owner
                .filter(|w| former.is_some_and(|f| old_groups.get(&f) == old_groups.get(w)))
                .or(former)
                .or(marker.owner);
            let Some(&n) = owner.and_then(|k| {
                groups.get(&k).or_else(|| {
                    // Se um trecho foi apagado, os demais fios da rede retêm o número.
                    let net = &old_nets[*old_groups.get(&k)?];
                    net.wires.iter().find_map(|w| groups.get(&old.wires[*w].key))
                })
            }) else {
                if former.is_some_and(|w| keys.contains(&w)) {
                    erase.push(marker.handle);
                }
                continue;
            };
            markers[n].push(marker);
            let w = &mut s.wires[nets[n].wires[0]];
            if marker.fixed {
                w.fixed = Some(marker.text.clone());
            } else if !affected.contains(&n) {
                w.label = Some(marker.text.clone());
            }
        }
        // A âncora de uma rede ligada por seta é a do lado da origem.
        let (old_dest, now_dest) = (old.destination_side(), s.destination_side());
        for &n in &affected {
            let net = &nets[n];
            // Na união conserva o marcador que continua sobre o próprio fio.
            // Um número fixo tem precedência no alocador e na escrita abaixo.
            // F2-09: entre marcadores que continuam no próprio fio, a ordem da
            // união (origem de sinal, depois a ordem da numeração).
            markers[n].sort_by_cached_key(|m| {
                (
                    m.owner.is_none() || Some(m.owner) != owners.get(&m.handle).copied(),
                    union_key(s, &now.arrows, net, m),
                )
            });
            let Some(marker) = markers[n].first() else { continue };
            let prior = owners
                .get(&marker.handle)
                .copied()
                .flatten()
                .and_then(|w| old_groups.get(&w));
            let moved = prior.is_some_and(|&k| {
                if s.settings.wire_mode == el::settings::WireMode::Sequential
                    || old_nets[k].wires.len() != net.wires.len()
                    || net.wires.iter().any(|w| old_groups.get(&s.wires[*w].key) != Some(&k))
                {
                    return false;
                }
                let before = old.anchor_in(&old_nets[k], &old_dest).0.map(|r| old.settings.grid.text(r));
                let after = s.anchor_in(net, &now_dest).0.map(|r| s.settings.grid.text(r));
                before != after
            });
            // Acrescentar ou retirar trechos não equivale a mover toda a rede
            // para outra referência. A parte sem marcador recebe um número livre.
            if (prior.is_some() && !moved) || !s.numbered(net) {
                s.wires[net.wires[0]].label = Some(marker.text.clone());
            }
        }
        // A união por seta conserva o número de origem, mesmo quando o
        // destino tinha número e precede a origem na ordem gráfica.
        for a in now.arrows.iter().filter(|a| a.kind == el::signals::SignalKind::Source) {
            let Some(&w) = s.wires_at(a.at).first() else {
                continue;
            };
            let Some(&n) = groups.get(&s.wires[w].key) else {
                continue;
            };
            if !affected.contains(&n) || markers[n].len() < 2 {
                continue;
            }
            if let Some(old_net) = old_groups.get(&s.wires[w].key) {
                if let Some(marker) = markers[n].iter().find(|m| {
                    owners
                        .get(&m.handle)
                        .copied()
                        .flatten()
                        .and_then(|k| old_groups.get(&k))
                        == Some(old_net)
                }) {
                    s.wires[nets[n].wires[0]].label = Some(marker.text.clone());
                }
            }
        }
        let numbers = s.affected_numbers(nets, &affected, reserved);
        for (n, net) in nets.iter().enumerate().filter(|(n, _)| affected.contains(n)) {
            let mut fixed = false;
            for marker in markers[n].iter().filter(|m| m.fixed) {
                fixed = true;
                if let Some(&w) = net
                    .wires
                    .iter()
                    .find(|w| Some(s.wires[**w].key) == owners.get(&marker.handle).copied().flatten())
                {
                    let wire = &s.wires[w];
                    if on_segment(marker.at, wire.a, wire.b, TOL) {
                        continue;
                    }
                }
                self.place_number(i, s, net, &marker.text, Some(marker));
            }
            let mut existing = markers[n].iter().filter(|m| !m.fixed);
            if !fixed {
                if let Some(text) = &numbers[n] {
                    self.place_number(i, s, net, text, existing.next().copied());
                }
            }
            erase.extend(existing.map(|m| m.handle));
        }
        if !erase.is_empty() {
            self.el_undo(i, "AELIVEUPDATE");
            self.el_erase(i, &erase);
        }
    }

    pub(super) fn place_number(
        &mut self,
        i: usize,
        s: &Schematic,
        net: &Network,
        text: &str,
        existing: Option<&drawing::WireNumberRef>,
    ) {
        let Some((spot, rot, w)) = s.label_spot(net) else {
            return;
        };
        let wire = &s.wires[w];
        let mid = wire.a.add(wire.b).scale(0.5);
        let block = if rot == 0.0 {
            drawing::WIRENO_H
        } else {
            drawing::WIRENO_V
        };
        let layer = if existing.is_some_and(|m| m.fixed) {
            "WIREFIXED"
        } else {
            "WIRENO"
        };
        let old = existing.and_then(|n| self.el_insert(i, n.handle.value()));
        if old.as_ref().is_some_and(|ins| {
            ins.block_name == block
                && ins.insert_point == v3(mid)
                && ins
                    .attributes
                    .iter()
                    .any(|a| a.tag.eq_ignore_ascii_case("WIRENO") && a.value == text && a.alignment_point == v3(spot))
        }) {
            return;
        }
        self.el_undo(i, "AELIVEUPDATE");
        if self.tabs[i].scene.session.document.block_records.get(block).is_none() {
            self.electrical_prepare(i);
        }
        let mut ins = drawing::make_insert(
            &self.tabs[i].scene.session.document,
            block,
            mid,
            1.0,
            layer,
            &HashMap::from([("WIRENO".into(), text.into())]),
        );
        drawing::set_attributes(&mut ins, &[("WIRENO", text.into())]);
        for a in &mut ins.attributes {
            if a.tag.eq_ignore_ascii_case("WIRENO") {
                a.insertion_point = v3(spot);
                a.alignment_point = v3(spot);
            }
        }
        if let Some(old) = old {
            ins.common = old.common;
            self.el_update(i, EntityType::Insert(ins));
        } else {
            self.el_add(i, vec![EntityType::Insert(ins)]);
        }
    }

    fn move_labels(&mut self, i: usize, changes: &Changes, now: &Schematic) {
        let old = &changes.previous;
        let labels: Vec<_> = old.wire_labels.iter().chain(&old.wire_size_marks).collect();
        let tips: Vec<_> = labels.iter().map(|label| label.tip).collect();
        let owners = el::connectivity::marker_owners(&old.schematic, &tips, 1.);
        let wires: HashMap<_, _> = now.wires.iter().map(|w| (w.key, w)).collect();
        let cell = |q: P2| ((q.x / TOL).floor() as i64, (q.y / TOL).floor() as i64);
        let mut shifts = HashMap::new();
        let mut tips_by_cell = HashMap::new();
        for (label, index) in labels.into_iter().zip(owners) {
            let Some(index) = index else { continue };
            let wire = &old.schematic.wires[index];
            if !changes.touched.contains(&wire.key) {
                continue;
            }
            let Some(new) = wires.get(&wire.key) else { continue };
            let fraction = el::geom::seg_dist(label.tip, wire.a, wire.b).1;
            let shift = new.a.add(new.b.sub(new.a).scale(fraction)).sub(label.tip);
            if shift.x.abs() + shift.y.abs() < TOL {
                continue;
            }
            if let Some(key) = label.text {
                shifts.insert(key, shift);
            }
            tips_by_cell
                .entry(cell(label.tip))
                .or_insert_with(Vec::new)
                .push((label.tip, shift));
        }
        if tips_by_cell.is_empty() {
            return;
        }
        let shift_at = |q: P2| {
            let (x, y) = cell(q);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let key = (x.saturating_add(dx), y.saturating_add(dy));
                    if let Some(items) = tips_by_cell.get(&key) {
                        if let Some((_, shift)) = items.iter().find(|(tip, _)| tip.approx(q, TOL)) {
                            return Some(*shift);
                        }
                    }
                }
            }
            None
        };
        // Uma passagem pelo desenho. Só clonamos as partes que vão se mover.
        let parts: Vec<_> = self.tabs[i]
            .scene
            .session
            .document
            .entities()
            .filter_map(|e| {
                let key = e.common().handle;
                if changes.touched.contains(&key.value()) {
                    return None;
                }
                let at = |v: document::types::Vector3| el::geom::p(v.x, v.y);
                let shift = match e {
                    EntityType::Text(_) => *shifts.get(&key)?,
                    EntityType::Line(l) => match drawing::record_of(e)?.kind.as_str() {
                        drawing::WIRE_LABEL => shift_at(at(l.start))?,
                        drawing::WIRE_SIZE_MARK => shift_at(at(l.start).add(at(l.end)).scale(0.5))?,
                        _ => return None,
                    },
                    EntityType::LwPolyline(pl) if drawing::record_of(e)?.kind == drawing::WIRE_LABEL => {
                        let v = pl.vertices.first()?;
                        shift_at(el::geom::p(v.location.x, v.location.y))?
                    }
                    _ => return None,
                };
                let vector = v3(shift);
                let mut e = e.clone();
                match &mut e {
                    EntityType::Text(t) => {
                        t.insertion_point = t.insertion_point + vector;
                        if let Some(pos) = &mut t.alignment_point {
                            *pos = *pos + vector;
                        }
                    }
                    EntityType::Line(l) => {
                        l.start = l.start + vector;
                        l.end = l.end + vector;
                    }
                    EntityType::LwPolyline(pl) => {
                        for vertex in &mut pl.vertices {
                            vertex.location.x += shift.x;
                            vertex.location.y += shift.y;
                        }
                    }
                    _ => unreachable!(),
                }
                Some(e)
            })
            .collect();
        for e in parts {
            self.el_update(i, e);
        }
    }

    fn live_dots(&mut self, i: usize, now: &drawing::Snapshot, old: &Schematic, affected: &HashSet<u64>) {
        let s = &now.schematic;
        let region: Vec<_> = old
            .wires
            .iter()
            .chain(&s.wires)
            .filter(|w| affected.contains(&w.key))
            .collect();
        if region.is_empty() {
            return;
        }
        let near = |q| region.iter().any(|w| on_segment(q, w.a, w.b, TOL));
        let mut tees = vec![];
        for wire in &s.wires {
            for q in [wire.a, wire.b] {
                if !near(q) || tees.iter().any(|p: &P2| p.approx(q, TOL)) {
                    continue;
                }
                if s.wires
                    .iter()
                    .map(|w| {
                        if w.a.approx(q, TOL) || w.b.approx(q, TOL) {
                            1
                        } else if on_segment(q, w.a, w.b, TOL) {
                            2
                        } else {
                            0
                        }
                    })
                    .sum::<usize>()
                    >= 3
                {
                    tees.push(q);
                }
            }
        }
        let mut remove = vec![];
        for (h, p) in &now.dots {
            if !near(*p) {
                continue;
            }
            if let Some(pos) = tees.iter().position(|q| q.approx(*p, TOL)) {
                tees.swap_remove(pos);
            } else {
                remove.push(*h);
            }
        }
        if !tees.is_empty() || !remove.is_empty() {
            self.el_undo(i, "AELIVEUPDATE");
            if self.tabs[i]
                .scene
                .session
                .document
                .block_records
                .get(drawing::DOT)
                .is_none()
            {
                self.electrical_prepare(i);
            }
            self.el_erase(i, &remove);
            let dots = tees
                .iter()
                .map(|q| {
                    EntityType::Insert(drawing::make_insert(
                        &self.tabs[i].scene.session.document,
                        drawing::DOT,
                        *q,
                        1.0,
                        "WIRES",
                        &HashMap::new(),
                    ))
                })
                .collect();
            self.el_add(i, dots);
        }
    }
}
