//! Alterações de referência e localização de uma folha. Cada pedido prepara
//! as mudanças antes de publicar a geometria no passo de histórico do comando.
use super::*;
use el::geom::{HAlign, Prim};
use el::ladder::{Ladder, LadderPart};
use el::record::Record;
use el::reference::{Grid, Mode};
use el::symbols::Role;

#[derive(Debug, Clone)]
pub(in crate::app) enum Action {
    Grid(Grid),
    Revise { part: u64, first: u32, spacing: f64, rungs: u32 },
    Renumber { first: u32, increment: u32 },
    Box { a: P2, b: P2, inst: String, loc: String },
    Symbol(u64),
    Copy(u64, u64),
    Update,
    Link(u64, u64),
    Arrow { key: u64, tip: P2, from: bool },
}

impl Action {
    fn name(&self) -> &'static str {
        match self {
            Self::Grid(g) if g.mode == Mode::X => "AEXZONE",
            Self::Grid(_) => "AEXYGRID",
            Self::Revise { .. } => "AEREVISELADDER",
            Self::Renumber { .. } => "AERENUMBERLADDER",
            Self::Box { .. } => "AELOCATIONBOX",
            Self::Symbol(_) => "AELOCATIONSYMBOL",
            Self::Copy(..) => "AECOPYINSTLOC",
            Self::Update => "AEUPDATEIECTAG",
            Self::Link(..) => "AELINK",
            Self::Arrow { from: true, .. } => "AEREFARROWFROM",
            Self::Arrow { .. } => "AEREFARROWTO",
        }
    }
}

fn mark(prim: &Prim, kind: &str, layer: &str) -> EntityType {
    let mut e = drawing::entity(prim, layer);
    drawing::set_record(&mut e, &Record::new(kind, &drawing::new_guid().to_string()));
    e
}

/// Traços explícitos conservam o aspecto em arquivos sem definição DASHED.
fn dashed(out: &mut Vec<Prim>, a: P2, b: P2, h: f64) {
    let n = (a.dist(b) / (h * 2.)).ceil().clamp(2., 512.) as u32;
    let step = b.sub(a).scale(1. / (n as f64 - 0.35));
    for i in 0..n {
        let start = a.add(step.scale(i as f64));
        out.push(Prim::Line {
            a: start,
            b: start.add(step.scale(0.65)),
        });
    }
}

fn label(at: P2, h: f64, text: String) -> Prim {
    Prim::Text {
        at,
        h,
        text,
        align: HAlign::Left,
        rot: 0.,
    }
}

fn tag_key(c: &el::model::Component) -> &'static str {
    if c.role == Role::Parent {
        "TAG1"
    } else {
        "TAG2"
    }
}

fn duplicate() -> String {
    crate::t!("Duplicate IEC tag in this installation and location.").into_owned()
}
fn invalid() -> String {
    crate::t!("Invalid reference or location parameters.").into_owned()
}

/// Normaliza a entrada do diálogo e também a chamada sem interface. Ao escolher
/// um pai combinado, o contato herda a estrutura dele.
pub(super) fn prepare_values(s: &el::model::Schematic, key: Option<u64>, values: &mut Vec<(String, String)>) -> Result<(), String> {
    if !s.settings.combined_iec {
        return Ok(());
    }
    let old = s.components.iter().find(|c| Some(c.key) == key);
    if old.is_some_and(|c| c.is_terminal()) {
        return Ok(());
    }
    if let Some(c) = old {
        if !values
            .iter()
            .any(|(k, _)| matches!(k.to_ascii_uppercase().as_str(), "TAG1" | "TAG1F" | "TAG2"))
        {
            values.push((tag_key(c).into(), c.tag.clone()));
        }
    }
    let Some(index) = values
        .iter()
        .position(|(k, _)| matches!(k.to_ascii_uppercase().as_str(), "TAG1" | "TAG1F" | "TAG2"))
    else {
        return Ok(());
    };
    let raw = &values[index].1;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let child = values[index].0.eq_ignore_ascii_case("TAG2");
    let mut inst = old.map(|c| c.inst.clone()).unwrap_or_default();
    let mut loc = old.map(|c| c.loc.clone()).unwrap_or_default();
    for (k, v) in values.iter() {
        if k.eq_ignore_ascii_case("INST") {
            inst = v.clone();
        }
        if k.eq_ignore_ascii_case("LOC") {
            loc = v.clone();
        }
    }
    if child && old.is_none_or(|c| c.tag != *raw) {
        if let Some(parent) = s
            .components
            .iter()
            .find(|c| c.role == Role::Parent && c.tag.eq_ignore_ascii_case(raw))
        {
            inst.clone_from(&parent.inst);
            loc.clone_from(&parent.loc);
        }
    }
    let body = old.filter(|c| c.tag == *raw).map(|c| s.settings.product_of(c)).unwrap_or(raw);
    let full = s.settings.designation(&inst, &loc, body);
    if !child
        && s.components
            .iter()
            .any(|c| Some(c.key) != key && c.role == Role::Parent && !c.is_terminal() && c.tag.eq_ignore_ascii_case(&full))
    {
        return Err(duplicate());
    }
    values[index].1 = full;
    values.retain(|(k, _)| !k.eq_ignore_ascii_case("INST") && !k.eq_ignore_ascii_case("LOC"));
    values.extend([("INST".into(), inst), ("LOC".into(), loc)]);
    Ok(())
}

/// A troca de modo não pode fundir dois pais ao retirar os prefixos.
pub(super) fn check_settings(s: &el::model::Schematic, next: &el::settings::Settings) -> Result<(), String> {
    let mut used = std::collections::HashSet::new();
    for c in &s.components {
        if c.is_terminal() || c.role != Role::Parent || c.tag.trim().is_empty() {
            continue;
        }
        let new = if next.combined_iec {
            next.component_tag(c)
        } else {
            s.settings.product_of(c).to_string()
        };
        if !used.insert(new.to_ascii_uppercase()) {
            return Err(duplicate());
        }
    }
    Ok(())
}

/// Só remove anotações assinadas pelo comando, nunca o texto do autor em LINEREF.
pub(super) fn grid_marks(doc: &document::Document, settings: &el::settings::Settings) -> (Vec<Handle>, Vec<EntityType>) {
    let stale = doc
        .entities()
        .filter(|e| drawing::record_of(e).is_some_and(|r| r.kind == "REFGRID"))
        .map(|e| e.common().handle)
        .collect();
    let fresh = settings
        .grid
        .marks(settings.text_height)
        .iter()
        .map(|q| mark(q, "REFGRID", "LINEREF"))
        .collect();
    (stale, fresh)
}

impl OpenCADStudio {
    pub(super) fn el_grid_marks(&mut self, i: usize, settings: &el::settings::Settings) {
        let (stale, fresh) = grid_marks(&self.tabs[i].scene.session.document, settings);
        self.el_erase(i, &stale);
        self.el_add(i, fresh);
    }

    pub(super) fn el_references_changed(&mut self, i: usize) {
        let snap = self.electrical_snapshot(i);
        if snap.schematic.settings.tag_mode == el::settings::TagMode::LineRef {
            self.el_retag(i);
        }
        if snap.schematic.settings.wire_mode == el::settings::WireMode::LineRef && !snap.wire_numbers.is_empty() {
            self.el_wire_numbers(i, true, false);
        }
        self.el_update_xrefs(i);
        self.signal(i, signals::SigRequest::Update { report: false });
    }

    pub(super) fn el_graphics(&mut self, i: usize, action: Action) -> Result<(), String> {
        let name = action.name();
        let snap = self.electrical_snapshot(i);
        let s = &snap.schematic;
        let settings = &s.settings;
        let height = settings.text_height;
        let find = |key: u64| {
            s.components
                .iter()
                .find(|c| c.key == key)
                .ok_or_else(|| crate::t!("That is not an electrical component.").into_owned())
        };
        let codes = |c: &el::model::Component| {
            (
                if c.inst.trim().is_empty() {
                    settings.installation.clone()
                } else {
                    c.inst.clone()
                },
                if c.loc.trim().is_empty() {
                    settings.location.clone()
                } else {
                    c.loc.clone()
                },
            )
        };
        let title = |inst: &str, loc: &str| el::designation::RefDesignation::new(inst, loc, "").to_string();
        let mut prims = vec![];
        let mut changes = HashMap::new();
        let update = matches!(action, Action::Update);
        match action {
            Action::Grid(grid) => {
                if !grid.valid() || grid.mode == Mode::Ladder {
                    return Err(invalid());
                }
                if settings.tag_mode == el::settings::TagMode::LineRef && grid != settings.grid {
                    let mut planned = snap.clone();
                    planned.schematic.settings.grid = grid.clone();
                    self.retag_guard(i, &planned)?;
                }
                self.el_undo(i, name);
                if grid == settings.grid {
                    // Repor marcações apagadas mesmo quando os parâmetros não mudaram.
                    self.electrical_prepare(i);
                    self.el_grid_marks(i, settings);
                }
                self.electrical_one(i, Request::Settings(el::settings::Settings { grid, ..settings.clone() }));
                return Ok(());
            }
            Action::Renumber { .. } | Action::Revise { .. } => {
                let plan = ladder_changes(&self.tabs[i].scene.session.document, s, &action)?;
                if settings.tag_mode == el::settings::TagMode::LineRef {
                    // A leitura do desenho como ficará, para conferir as tags novas.
                    let mut doc = self.tabs[i].scene.session.document.clone();
                    for h in &plan.erase {
                        doc.remove_entity(*h);
                    }
                    for e in &plan.update {
                        if let Some(slot) = doc.get_entity_mut(e.common().handle) {
                            *slot = e.clone();
                        }
                    }
                    for e in &plan.add {
                        let _ = doc.add_entity(e.clone());
                    }
                    self.retag_guard(i, &drawing::read(&doc))?;
                }
                self.el_undo(i, name);
                self.el_erase(i, &plan.erase);
                for e in plan.update {
                    self.el_update(i, e);
                }
                self.el_add(i, plan.add);
                self.el_references_changed(i);
                return Ok(());
            }
            Action::Box { a, b, inst, loc } => {
                let text = title(&inst, &loc);
                if text.is_empty() || a.x == b.x || a.y == b.y {
                    return Err(invalid());
                }
                let (lo, hi) = (p(a.x.min(b.x), a.y.min(b.y)), p(a.x.max(b.x), a.y.max(b.y)));
                for c in &s.components {
                    if (lo.x..=hi.x).contains(&c.at.x) && (lo.y..=hi.y).contains(&c.at.y) {
                        changes.insert(c.key, (inst.clone(), loc.clone()));
                    }
                }
                let corners = [a, p(b.x, a.y), b, p(a.x, b.y), a];
                for edge in corners.windows(2) {
                    dashed(&mut prims, edge[0], edge[1], height);
                }
                prims.push(label(p(lo.x, hi.y + height * 0.5), height, text));
            }
            Action::Symbol(key) => {
                let c = find(key)?;
                let (inst, loc) = codes(c);
                let text = title(&inst, &loc);
                if text.is_empty() {
                    return Err(invalid());
                }
                let at = c.at.add(p(0., -height * 4.));
                prims.push(Prim::rect(
                    at.x - height * 0.5,
                    at.y - height * 0.4,
                    at.x + height * (text.chars().count() as f64 + 0.5),
                    at.y + 1.4 * height,
                ));
                prims.push(label(at, height, text));
            }
            Action::Copy(source, target) => {
                find(target)?;
                changes.insert(target, codes(find(source)?));
            }
            Action::Update => {}
            Action::Link(source, target) => {
                let a = find(source)?.at;
                let b = find(target)?.at;
                if a == b {
                    return Err(invalid());
                }
                dashed(&mut prims, a, b, height);
            }
            Action::Arrow { key, tip, from } => {
                let c = find(key)?;
                let d = c.at.dist(tip);
                if d <= el::model::TOL || !d.is_finite() {
                    return Err(invalid());
                }
                let dir = tip.sub(c.at).scale(1. / d);
                let size = (height * 1.5).min(d * 0.4);
                let base = tip.sub(dir.scale(size));
                dashed(&mut prims, c.at, base, height);
                let (end, start) = if from { (base, tip) } else { (tip, base) };
                let side = p(-dir.y, dir.x).scale(size * 0.45);
                for q in [start.add(side), start.sub(side)] {
                    prims.push(Prim::Line { a: q, b: end });
                }
                prims.push(label(tip.add(p(height, height)), height, c.tag.clone()));
            }
        }
        let mut updates = vec![];
        if !changes.is_empty() || update {
            let mut used = std::collections::HashSet::new();
            for c in &s.components {
                let changed = changes.get(&c.key);
                let (inst, loc) = changed.map(|(a, b)| (a.as_str(), b.as_str())).unwrap_or((&c.inst, &c.loc));
                let tag = if c.is_terminal() {
                    c.tag.clone()
                } else if settings.combined_iec {
                    settings.designation(inst, loc, settings.product_of(c))
                } else if update {
                    s.settings.product_of(c).to_string()
                } else {
                    c.tag.clone()
                };
                if (settings.combined_iec || update)
                    && !c.is_terminal()
                    && c.role == Role::Parent
                    && !tag.is_empty()
                    && !used.insert(tag.to_ascii_uppercase())
                {
                    return Err(duplicate());
                }
                if changed.is_none() && !update {
                    continue;
                }
                let Some(mut ins) = self.el_insert(i, c.key) else { continue };
                let mut values = vec![];
                if changed.is_some() {
                    values.extend([("INST", inst.into()), ("LOC", loc.into())]);
                }
                if !c.is_terminal() {
                    values.push((tag_key(c), tag));
                }
                if drawing::set_attributes(&mut ins, &values) {
                    updates.push(EntityType::Insert(ins));
                }
            }
        }
        self.el_undo(i, name);
        self.electrical_prepare(i);
        for e in updates {
            self.el_update(i, e);
        }
        self.el_add(i, prims.iter().map(|q| mark(q, name, "XREF")).collect());
        // Um traço puramente gráfico não deve substituir referências multifolha.
        if !changes.is_empty() || update {
            self.el_update_xrefs(i);
        }
        Ok(())
    }
}

#[derive(Default)]
struct Plan {
    erase: Vec<Handle>,
    update: Vec<EntityType>,
    add: Vec<EntityType>,
}

/// Consolida as cópias pelo registro e pela instância reconhecida pelo leitor.
/// Uma revisão muda os trilhos e as referências. Degraus já ligados pertencem
/// ao circuito e nunca são apagados ou movidos com os números.
fn ladder_changes(doc: &document::Document, s: &el::model::Schematic, action: &Action) -> Result<Plan, String> {
    let (slots, handles, doubt) = drawing::id_slots_checked(doc, &s.settings);
    if !doubt.is_empty() {
        return Err(crate::t!("Ambiguous ladder parts must be repaired before project renumbering").into_owned());
    }
    let mut groups: Vec<(Record, u32, P2, Vec<Handle>)> = vec![];
    for (slot, handle) in slots.into_iter().zip(handles) {
        let Some(record) = slot.record.filter(|r| r.kind == "LADDER") else {
            continue;
        };
        if let Some(group) = groups.iter_mut().find(|(r, n, _, _)| *n == slot.instance && *r == record) {
            group.3.push(handle);
        } else {
            groups.push((record, slot.instance, slot.offset.unwrap_or(p(0., 0.)), vec![handle]));
        }
    }
    groups.sort_by_key(|g| g.3.iter().map(|h| h.value()).min());
    let overflow = || crate::t!("Ladder reference numbering overflow").into_owned();
    let mut next = if let Action::Renumber { first, .. } = action {
        Some(*first)
    } else {
        None
    };
    let mut plan = Plan::default();
    for (mut rec, _, offset, parts) in groups {
        let mut old = Ladder::from_record(&rec).ok_or_else(invalid)?;
        old.origin = old.origin.add(offset);
        let mut new = old.clone();
        match *action {
            Action::Revise {
                part,
                first,
                spacing,
                rungs,
            } => {
                if !parts.contains(&h(part)) {
                    continue;
                }
                new.first_ref = first;
                new.spacing = spacing;
                new.rungs = rungs;
            }
            Action::Renumber { increment, .. } => {
                new.first_ref = next.ok_or_else(overflow)?;
                new.increment = increment;
            }
            _ => return Err(invalid()),
        }
        if !(1..=10000).contains(&new.rungs) || new.increment == 0 || new.spacing <= 0. || !new.bottom_y().is_finite() {
            return Err(invalid());
        }
        let last = new
            .increment
            .checked_mul(new.rungs - 1)
            .and_then(|n| new.first_ref.checked_add(n))
            .ok_or_else(overflow)?;
        next = last.checked_add(new.increment);
        let resize = old.spacing != new.spacing || old.rungs != new.rungs;
        for (key, val) in new.to_record(&rec.id).fields {
            rec.set(&key, val);
        }
        for handle in parts {
            let mut e = doc.get_entity(handle).cloned().ok_or_else(invalid)?;
            match &mut e {
                EntityType::Text(t) => {
                    if resize {
                        plan.erase.push(handle);
                        continue;
                    }
                    let n = t
                        .value
                        .parse::<u32>()
                        .ok()
                        .and_then(|r| r.checked_sub(old.first_ref))
                        .filter(|n| n % old.increment == 0)
                        .ok_or_else(invalid)?
                        / old.increment;
                    if n >= new.rungs {
                        return Err(invalid());
                    }
                    t.value = new.rung_ref(n).to_string();
                }
                EntityType::Line(l) if resize => {
                    let (top, bottom) = if l.start.y > l.end.y {
                        (&mut l.start, &mut l.end)
                    } else {
                        (&mut l.end, &mut l.start)
                    };
                    if (top.y - old.origin.y - old.spacing / 2.).abs() > el::model::TOL
                        || (bottom.y - old.bottom_y() + old.spacing / 2.).abs() > el::model::TOL
                    {
                        return Err(crate::t!("Cannot resize a ladder with a split rail.").into_owned());
                    }
                    if new.phases >= 3 {
                        let x = new.origin.x + ((top.x - old.origin.x) / old.spacing).round() * new.spacing;
                        top.x = x;
                        bottom.x = x;
                    }
                    top.y = new.origin.y + new.spacing / 2.;
                    bottom.y = new.bottom_y() - new.spacing / 2.;
                }
                EntityType::Line(_) => {}
                _ => return Err(invalid()),
            }
            drawing::set_record(&mut e, &rec);
            plan.update.push(e);
        }
        if resize {
            // Um degrau sem derivações nem número fixo pode acompanhar a revisão.
            let mut empty = std::collections::HashSet::new();
            let tol = el::model::TOL;
            if old.draw_rungs && old.phases < 3 {
                for w in s.wires.iter().filter(|w| !w.rail && w.fixed.is_none() && w.layer == "WIRES") {
                    let Some(n) = old.rung_at(w.a) else { continue };
                    if !w.a.approx(p(old.origin.x, old.rung_y(n)), tol) || !w.b.approx(p(old.origin.x + old.width, old.rung_y(n)), tol)
                    {
                        continue;
                    }
                    let touches = |q| el::geom::on_segment(q, w.a, w.b, tol);
                    if s.wires.iter().any(|o| !o.rail && o.key != w.key && (touches(o.a) || touches(o.b)))
                        || s.components.iter().any(|c| c.pins.iter().copied().any(touches))
                    {
                        continue;
                    }
                    empty.insert(w.key);
                }
                plan.erase.extend(empty.iter().copied().map(h));
            }
            // Não encurte um trilho além de uma conexão existente.
            let cut = |q: P2| {
                let on = |l: &Ladder| {
                    let dx = q.x - l.origin.x;
                    let rail = if l.phases >= 3 {
                        (0..3).any(|j| (dx - j as f64 * l.spacing).abs() <= tol)
                    } else {
                        dx.abs() <= tol || (dx - l.width).abs() <= tol
                    };
                    rail && q.y <= l.origin.y + l.spacing / 2. + tol && q.y >= l.bottom_y() - l.spacing / 2. - tol
                };
                on(&old) && !on(&new)
            };
            if s.wires.iter().any(|w| !w.rail && !empty.contains(&w.key) && (cut(w.a) || cut(w.b)))
                || s.components.iter().any(|c| c.pins.iter().copied().any(cut))
            {
                return Err(crate::t!("Resizing would disconnect a ladder rail.").into_owned());
            }
            for (part, q) in new.geometry(s.settings.text_height) {
                match part {
                    LadderPart::Reference => {
                        let mut e = drawing::entity(&q, "LINEREF");
                        drawing::set_record(&mut e, &rec);
                        plan.add.push(e);
                    }
                    LadderPart::Rung => {
                        let Prim::Line { a, b } = q else { continue };
                        let occupied = |q| el::geom::on_segment(q, a, b, tol);
                        if s.wires
                            .iter()
                            .any(|w| !w.rail && !empty.contains(&w.key) && (occupied(w.a) || occupied(w.b)))
                            || s.components.iter().any(|c| occupied(c.at) || c.pins.iter().copied().any(occupied))
                        {
                            continue;
                        }
                        plan.add.push(drawing::entity(&q, "WIRES"));
                    }
                    LadderPart::Rail => {}
                }
            }
        }
    }
    if plan.update.is_empty() {
        return Err(crate::t!("Select a ladder rail or reference number.").into_owned());
    }
    Ok(plan)
}
