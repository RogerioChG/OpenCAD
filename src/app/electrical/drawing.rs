//! The drawing as the electrical engine sees it, and back.
//!
//! Reading follows AutoCAD Electrical's conventions so its drawings work
//! here too: settings from the `WD_M` block's attributes, components from
//! block references carrying `TAG1`/`TAG2` with `X?TERMnn` connection
//! points, wires from lines on the wire layers, wire numbers from `WD_WN*`
//! blocks. Ladders carry an `OCS_ELECTRICAL` XDATA record.

use std::collections::HashMap;

use document::entities::{
    Arc as DArc, AttributeDefinition, AttributeEntity, Circle, Insert, Line, LwPolyline, LwVertex, Text,
};
use document::types::{Color, Vector2, Vector3};
use document::xdata::{ExtendedDataRecord, XDataValue};
use document::{EntityType, Handle};
use ocs_electrical as el;
use el::geom::{p, HAlign, Prim, P2};
use el::model::{Component, Schematic, Wire};
use el::record::{Record, APP};
use el::settings::Settings;
use el::symbols::{AttrDef, Oriented};

/// Block names of the annotations.
pub(super) const WD_M: &str = "WD_M";
pub(super) const WIRENO_H: &str = "WD_WNH";
pub(super) const WIRENO_V: &str = "WD_WNV";
pub(super) const DOT: &str = "WDDOT";

/// The category layers, with their colour (ACI).
pub(super) const LAYERS: &[(&str, i16)] = &[
    ("WIRES", 7),
    ("LADDER", 7),
    ("LINEREF", 8),
    ("SYMS", 7),
    ("TAGS", 2),
    ("DESC", 3),
    ("XREF", 6),
    ("TERMS", 4),
    ("MISC", 8),
    ("WIRENO", 1),
    ("WIREFIXED", 1),
    ("REPORTS", 7),
];

/// A wire number block in the drawing.
#[derive(Debug, Clone)]
pub(super) struct WireNumberRef {
    pub handle: Handle,
    pub at: P2,
    pub text: String,
    pub fixed: bool,
}

/// What a read of the drawing found.
#[derive(Debug, Default)]
pub(super) struct Snapshot {
    pub schematic: Schematic,
    /// Every entity of each ladder, by ladder id.
    pub ladder_parts: HashMap<String, Vec<Handle>>,
    pub ladder_ids: Vec<String>,
    pub wire_numbers: Vec<WireNumberRef>,
    pub dots: Vec<(Handle, P2)>,
    pub settings_insert: Option<Handle>,
    /// Component handle → whether its tag is fixed (`TAG1F`).
    pub fixed_tags: HashMap<u64, bool>,
}

fn pt(v: &Vector3) -> P2 {
    p(v.x, v.y)
}

/// The electrical record an entity carries.
pub(super) fn record_of(e: &EntityType) -> Option<Record> {
    let rec = e.common().extended_data.get_record(APP)?;
    let strings: Vec<&str> = rec
        .values
        .iter()
        .filter_map(|v| match v {
            XDataValue::String(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    Record::decode(strings)
}

pub(super) fn set_record(e: &mut EntityType, r: &Record) {
    let mut rec = ExtendedDataRecord::new(APP);
    for s in r.encode() {
        rec.add_value(XDataValue::String(s));
    }
    e.common_mut().extended_data.upsert_record(rec);
}

/// Upper-cased attribute tag → (value, position) of an insert.
pub(super) fn attributes(ins: &Insert) -> Vec<(String, String, P2)> {
    ins.attributes
        .iter()
        .map(|a| {
            // An aligned attribute sits at its alignment point (connection
            // points of blocks saved centre-aligned included).
            let at = if a.horizontal_alignment == document::entities::HorizontalAlignment::Left { &a.insertion_point } else { &a.alignment_point };
            (a.tag.to_ascii_uppercase(), a.value.clone(), pt(at))
        })
        .collect()
}

fn attr<'a>(attrs: &'a [(String, String, P2)], tag: &str) -> Option<&'a str> {
    attrs.iter().find(|(t, _, _)| t == tag).map(|(_, v, _)| v.as_str())
}

/// `X?TERMnn` → `nn`.
fn connection_index(tag: &str) -> Option<&str> {
    let b = tag.as_bytes();
    (b.len() >= 7 && b[0] == b'X' && b[1].is_ascii_digit() && &tag[2..6] == "TERM").then(|| &tag[6..])
}

/// Read the drawing.
pub(super) fn read(doc: &document::Document) -> Snapshot {
    let mut snap = Snapshot::default();
    let mut settings = Settings::default();
    // Settings first: the wire layers decide what a line is.
    for e in doc.entities() {
        if let EntityType::Insert(ins) = e {
            if ins.block_name.eq_ignore_ascii_case(WD_M) {
                let a = attributes(ins);
                settings = Settings::from_pairs(a.iter().map(|(t, v, _)| (t.as_str(), v.as_str())));
                snap.settings_insert = Some(ins.common.handle);
                break;
            }
        }
    }
    let mut ladders: Vec<(String, el::ladder::Ladder)> = Vec::new();
    for e in doc.entities() {
        let rec = record_of(e);
        if let Some(r) = &rec {
            if r.kind == "LADDER" {
                snap.ladder_parts.entry(r.id.clone()).or_default().push(e.common().handle);
                if !ladders.iter().any(|(id, _)| *id == r.id) {
                    if let Some(l) = el::ladder::Ladder::from_record(r) {
                        ladders.push((r.id.clone(), l));
                    }
                }
            }
        }
        match e {
            EntityType::Line(l) if settings.is_wire_layer(&l.common.layer) => {
                snap.schematic.wires.push(Wire {
                    key: l.common.handle.value(),
                    a: pt(&l.start),
                    b: pt(&l.end),
                    rail: rec.as_ref().is_some_and(|r| r.kind == "LADDER"),
                    fixed: None,
                    layer: l.common.layer.clone(),
                });
            }
            EntityType::Insert(ins) => {
                let name = ins.block_name.to_ascii_uppercase();
                if name == WD_M {
                    continue;
                }
                if name.starts_with("WD_WN") {
                    let a = attributes(ins);
                    snap.wire_numbers.push(WireNumberRef {
                        handle: ins.common.handle,
                        at: pt(&ins.insert_point),
                        text: attr(&a, "WIRENO").unwrap_or("").to_string(),
                        fixed: ins.common.layer.eq_ignore_ascii_case("WIREFIXED"),
                    });
                    continue;
                }
                if name == DOT {
                    snap.dots.push((ins.common.handle, pt(&ins.insert_point)));
                    continue;
                }
                if let Some(c) = component(ins, &settings) {
                    let fixed = ins.attributes.iter().any(|a| a.tag.eq_ignore_ascii_case("TAG1F"));
                    snap.fixed_tags.insert(c.key, fixed);
                    snap.schematic.components.push(c);
                }
            }
            _ => {}
        }
    }
    snap.ladder_ids = ladders.iter().map(|(id, _)| id.clone()).collect();
    snap.schematic.ladders = ladders.into_iter().map(|(_, l)| l).collect();
    snap.schematic.settings = settings;
    // A fixed wire number pins its wire's network.
    for n in &snap.wire_numbers {
        if n.fixed {
            if let Some(w) = snap.schematic.wire_near(n.at, el::model::TOL * 10.0) {
                snap.schematic.wires[w].fixed = Some(n.text.clone());
            }
        }
    }
    // Signal arrows carry networks from a source to its destinations.
    super::signals::augment(doc, &mut snap);
    snap
}

/// A block reference as a component, when it is one.
fn component(ins: &Insert, settings: &Settings) -> Option<Component> {
    let a = attributes(ins);
    let tag_attr = ["TAG1", "TAG1F", "TAG2"].into_iter().find(|t| attr(&a, t).is_some());
    let info = el::symbols::classify(&ins.block_name);
    let mut pins: Vec<(String, P2)> = a.iter().filter_map(|(t, _, at)| connection_index(t).map(|n| (n.to_string(), *at))).collect();
    if tag_attr.is_none() && !(info.is_some() && !pins.is_empty()) {
        return None;
    }
    let info = info.unwrap_or(el::symbols::BlockInfo {
        vertical: false,
        role: if tag_attr == Some("TAG2") { el::symbols::Role::Child } else { el::symbols::Role::Parent },
        contact: None,
        passthrough: false,
        type_code: String::new(),
    });
    pins.sort_by(|x, y| x.0.cmp(&y.0));
    let pin_numbers = pins.iter().map(|(n, _)| attr(&a, &format!("TERM{n}")).unwrap_or("").to_string()).collect();
    let tag = tag_attr.and_then(|t| attr(&a, t)).unwrap_or("").to_string();
    let lib = el::symbols::find(&ins.block_name).map(|(s, _)| s);
    let family = attr(&a, "FAMILY")
        .filter(|f| !f.is_empty())
        .map(String::from)
        .or_else(|| lib.map(|s| s.family(settings.standard == el::settings::Standard::Iec).to_string()))
        .unwrap_or_else(|| tag.chars().take_while(|c| c.is_ascii_alphabetic()).collect());
    let contact = match attr(&a, "CONTACT").map(|c| c.to_ascii_uppercase()) {
        Some(c) if c.contains("NC") => Some(el::symbols::Contact::Nc),
        Some(c) if c.contains("NO") => Some(el::symbols::Contact::No),
        Some(c) if c == "NULL" => None,
        _ => info.contact,
    };
    let d = |t: &str| attr(&a, t).unwrap_or("").to_string();
    Some(Component {
        key: ins.common.handle.value(),
        symbol: ins.block_name.clone(),
        family,
        role: info.role,
        contact,
        passthrough: info.passthrough,
        tag,
        at: pt(&ins.insert_point),
        pins: pins.iter().map(|(_, at)| *at).collect(),
        pin_numbers,
        desc: [d("DESC1"), d("DESC2"), d("DESC3")],
        mfg: d("MFG"),
        cat: d("CAT"),
        loc: d("LOC"),
        inst: d("INST"),
        rating: d("RATING1"),
        xref: d("XREF"),
        strip: d("TAGSTRIP"),
    })
}

// ── Writing ──────────────────────────────────────────────────────────────

/// Make the category layers that are missing. Returns whether any was made.
pub(super) fn ensure_layers(doc: &mut document::Document) -> bool {
    let mut made = false;
    for (name, color) in LAYERS {
        if !doc.layers.contains(name) {
            let mut layer = document::tables::Layer::new(*name);
            layer.handle = doc.allocate_handle();
            layer.color = Color::from_index(*color);
            layer.line_type = "Continuous".into();
            made |= doc.layers.add(layer).is_ok();
        }
    }
    made
}

fn v3(q: P2) -> Vector3 {
    Vector3::new(q.x, q.y, 0.0)
}

/// One primitive as a drawing entity on `layer`.
pub(super) fn entity(prim: &Prim, layer: &str) -> EntityType {
    let mut e = match prim {
        Prim::Line { a, b } => EntityType::Line(Line::from_points(v3(*a), v3(*b))),
        Prim::Circle { c, r } => EntityType::Circle(Circle::from_center_radius(v3(*c), *r)),
        Prim::Arc { c, r, start, end } => {
            let mut arc = DArc::new();
            arc.center = v3(*c);
            arc.radius = *r;
            arc.start_angle = start.to_radians();
            arc.end_angle = end.to_radians();
            EntityType::Arc(arc)
        }
        Prim::Poly { pts, filled } => {
            let mut pl = LwPolyline::new();
            pl.is_closed = true;
            pl.vertices = pts.iter().map(|q| LwVertex::new(Vector2::new(q.x, q.y))).collect();
            if *filled {
                // A filled polygon reads as a solid; polylines carry no fill.
                pl.constant_width = 0.0;
            }
            EntityType::LwPolyline(pl)
        }
        Prim::Text { at, h, text, align, rot } => EntityType::Text(text_entity(*at, *h, text, *align, *rot)),
    };
    e.common_mut().layer = layer.to_string();
    e
}

pub(super) fn text_entity(at: P2, h: f64, value: &str, align: HAlign, rot_deg: f64) -> Text {
    let mut t = Text::with_value(value, v3(at)).with_height(h);
    t.rotation = rot_deg.to_radians();
    t.horizontal_alignment = match align {
        HAlign::Left => document::entities::TextHorizontalAlignment::Left,
        HAlign::Center => document::entities::TextHorizontalAlignment::Center,
        HAlign::Right => document::entities::TextHorizontalAlignment::Right,
    };
    if align != HAlign::Left {
        t.alignment_point = Some(v3(at));
    }
    t
}

/// The layer an attribute of a symbol is drawn on.
fn attr_layer(tag: &str) -> &'static str {
    match tag {
        "TAG1" | "TAG2" | "TAG1F" => "TAGS",
        "DESC1" | "DESC2" | "DESC3" => "DESC",
        "XREF" | "XREFNO" | "XREFNC" => "XREF",
        t if t.starts_with("TERM") => "TERMS",
        _ => "MISC",
    }
}

fn attdef(a: &AttrDef) -> AttributeDefinition {
    let mut d = AttributeDefinition::new(a.tag.clone(), a.tag.clone(), a.default.clone());
    d.insertion_point = v3(a.at);
    d.alignment_point = v3(a.at);
    d.height = a.h;
    d.horizontal_alignment = match a.align {
        HAlign::Left => document::entities::HorizontalAlignment::Left,
        HAlign::Center => document::entities::HorizontalAlignment::Center,
        HAlign::Right => document::entities::HorizontalAlignment::Right,
    };
    d.flags.invisible = !a.visible;
    d.common.layer = attr_layer(&a.tag).to_string();
    d
}

/// Define the block of a library symbol when the drawing lacks it.
pub(super) fn ensure_symbol_block(scene: &mut crate::scene::Scene, sym: &Oriented) {
    if scene.session.document.block_records.get(&sym.block).is_some() {
        return;
    }
    let mut ents: Vec<EntityType> = sym.prims.iter().map(|q| entity(q, "0")).collect();
    ents.extend(sym.attrs.iter().map(|a| EntityType::AttributeDefinition(attdef(a))));
    scene.define_block_raw(&sym.block, Vector3::ZERO, ents);
}

/// Define the annotation blocks (`WD_M`, wire numbers, tee dot).
pub(super) fn ensure_annotation_blocks(scene: &mut crate::scene::Scene, text_h: f64) {
    let doc = &scene.session.document;
    let need_wd_m = doc.block_records.get(WD_M).is_none();
    let need_h = doc.block_records.get(WIRENO_H).is_none();
    let need_v = doc.block_records.get(WIRENO_V).is_none();
    let need_dot = doc.block_records.get(DOT).is_none();
    if need_wd_m {
        let defs: Vec<EntityType> = Settings::default()
            .to_pairs()
            .into_iter()
            .map(|(k, v)| {
                let mut d = AttributeDefinition::invisible(k, v);
                d.height = 1.0;
                EntityType::AttributeDefinition(d)
            })
            .collect();
        scene.define_block_raw(WD_M, Vector3::ZERO, defs);
    }
    if need_h {
        let mut d = AttributeDefinition::new("WIRENO".into(), "Wire number".into(), String::new());
        d.height = text_h;
        d.horizontal_alignment = document::entities::HorizontalAlignment::Center;
        d.insertion_point = Vector3::new(0.0, text_h * 0.4, 0.0);
        d.alignment_point = d.insertion_point;
        // The origin sits on the wire: a short invisible tick keeps the block
        // from being empty of geometry.
        let mut tick = Line::from_points(Vector3::ZERO, Vector3::new(0.0, 0.01, 0.0));
        tick.common.invisible = true;
        scene.define_block_raw(WIRENO_H, Vector3::ZERO, vec![EntityType::Line(tick), EntityType::AttributeDefinition(d)]);
    }
    if need_v {
        let mut d = AttributeDefinition::new("WIRENO".into(), "Wire number".into(), String::new());
        d.height = text_h;
        d.horizontal_alignment = document::entities::HorizontalAlignment::Center;
        d.rotation = std::f64::consts::FRAC_PI_2;
        d.insertion_point = Vector3::new(-text_h * 0.4, 0.0, 0.0);
        d.alignment_point = d.insertion_point;
        let mut tick = Line::from_points(Vector3::ZERO, Vector3::new(0.01, 0.0, 0.0));
        tick.common.invisible = true;
        scene.define_block_raw(WIRENO_V, Vector3::ZERO, vec![EntityType::Line(tick), EntityType::AttributeDefinition(d)]);
    }
    if need_dot {
        // A filled dot: a closed polyline of two half-circles whose width
        // fills it to the centre.
        let r = 0.6;
        let mut pl = LwPolyline::new();
        pl.is_closed = true;
        pl.constant_width = r;
        let mut a = LwVertex::new(Vector2::new(-r / 2.0, 0.0));
        a.bulge = 1.0;
        let mut b = LwVertex::new(Vector2::new(r / 2.0, 0.0));
        b.bulge = 1.0;
        pl.vertices = vec![a, b];
        pl.common.layer = "0".into();
        scene.define_block_raw(DOT, Vector3::ZERO, vec![EntityType::LwPolyline(pl)]);
    }
}

/// A reference to `block` at `at` with attribute values from `values`
/// (upper-case tags); attributes missing from `values` keep their defaults.
pub(super) fn make_insert(doc: &document::Document, block: &str, at: P2, scale: f64, layer: &str, values: &HashMap<String, String>) -> Insert {
    let mut ins = Insert::new(block.to_string(), v3(at)).with_uniform_scale(scale);
    ins.common.layer = layer.to_string();
    ins.attributes = crate::scene::Scene::attributes_from_definitions(doc, &ins, |def| values.get(&def.tag.to_ascii_uppercase()).cloned());
    ins
}

/// Set attribute values on an insert (adding the attribute, invisible, when
/// the block lacks it). Returns whether anything changed.
pub(super) fn set_attributes(ins: &mut Insert, values: &[(&str, String)]) -> bool {
    let mut changed = false;
    for (tag, value) in values {
        match ins.attributes.iter_mut().find(|a| a.tag.eq_ignore_ascii_case(tag)) {
            Some(a) => {
                if a.value != *value {
                    a.value = value.clone();
                    changed = true;
                }
            }
            None if !value.is_empty() => {
                let mut a = AttributeEntity::new(tag.to_string(), value.clone());
                a.flags.invisible = true;
                a.insertion_point = ins.insert_point;
                a.common.layer = "MISC".into();
                ins.attributes.push(a);
                changed = true;
            }
            None => {}
        }
    }
    changed
}

/// The `WD_M` insert holding `settings`, new or updated.
pub(super) fn settings_insert(doc: &document::Document, existing: Option<Handle>, settings: &Settings) -> EntityType {
    let pairs = settings.to_pairs();
    let mut ins = match existing.and_then(|h| doc.get_entity(h)) {
        Some(EntityType::Insert(i)) => i.clone(),
        _ => {
            let values: HashMap<String, String> = pairs.iter().cloned().collect();
            make_insert(doc, WD_M, p(0.0, 0.0), 1.0, "0", &values)
        }
    };
    let values: Vec<(&str, String)> = pairs.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    set_attributes(&mut ins, &values);
    EntityType::Insert(ins)
}

/// The wires to replace so a symbol whose pins are `p1`, `p2` sits on them:
/// the wire under both pins is cut around the symbol (AutoCAD Electrical
/// breaks the wire a component is dropped on).
pub(super) fn break_wire(s: &Schematic, p1: P2, p2: P2) -> Option<(u64, Vec<(P2, P2)>, String)> {
    let w = s.wires.iter().find(|w| el::geom::on_segment(p1, w.a, w.b, el::model::TOL) && el::geom::on_segment(p2, w.a, w.b, el::model::TOL))?;
    Some((w.key, el::model::split_around(w.a, w.b, p1, p2), w.layer.clone()))
}

/// The wire that heals the gap a removed symbol leaves: the two wires that
/// end on its pins, joined when they run along one line.
pub(super) fn heal_wire(s: &Schematic, pins: &[P2]) -> Option<(u64, u64, Line)> {
    if pins.len() != 2 {
        return None;
    }
    let ends_at = |q: P2| s.wires.iter().find(|w| w.a.approx(q, el::model::TOL) || w.b.approx(q, el::model::TOL));
    let (w1, w2) = (ends_at(pins[0])?, ends_at(pins[1])?);
    if w1.key == w2.key {
        return None;
    }
    let far = |w: &Wire, q: P2| if w.a.approx(q, el::model::TOL) { w.b } else { w.a };
    let (a, b) = (far(w1, pins[0]), far(w2, pins[1]));
    // Colinear: the joined line passes through both pins.
    if !(el::geom::on_segment(pins[0], a, b, 1e-6) && el::geom::on_segment(pins[1], a, b, 1e-6)) {
        return None;
    }
    let mut line = Line::from_points(v3(a), v3(b));
    line.common.layer = w1.layer.clone();
    Some((w1.key, w2.key, line))
}
