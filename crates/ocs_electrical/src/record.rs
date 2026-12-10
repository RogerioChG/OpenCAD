//! The electrical record an entity carries as XDATA: a kind, an id shared by
//! every entity of one object, and ordered `KEY=VALUE` fields. Kept as plain
//! strings so it round-trips DWG/DXF untouched and reads in any XDATA viewer.
//!
//! ## Stable identity
//!
//! Every electrical object carries `ID=<GUID>` ([`Guid`], a random UUID
//! version 4 written upper-case with hyphens). The id survives saving and
//! reopening (it is plain XDATA), moving and editing; handles and tags are
//! never identities. The engine has no random source of its own: callers
//! pass one (`FnMut() -> Guid`), the application's backed by the operating
//! system (`getrandom`, which works on the web too) and tests' by [`Seeded`].
//!
//! Drawings made before stable ids carry local ids (`L1` for a ladder) or
//! no record at all; [`assign_ids`] plans the migration (`AEASSIGNIDS`):
//! objects without a GUID get one and a GUID found on more than one object
//! (left by a plain COPY, which copies XDATA) is kept by the oldest object
//! (lowest handle) and renewed on the others.

use crate::geom::P2;

/// The XDATA application name every electrical record is stored under.
pub const APP: &str = "OCS_ELECTRICAL";

/// The first string of a record: `EL:<kind>`.
const KIND_PREFIX: &str = "EL:";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Record {
    /// `LADDER`, `COMP`, `WIRE`, `WIRENO`, `XREF`, `SETTINGS`, `DOT`, ...
    pub kind: String,
    /// Shared by every entity of one object (a ladder's rails and numbers).
    pub id: String,
    pub fields: Vec<(String, String)>,
}

impl Record {
    pub fn new(kind: &str, id: &str) -> Record {
        Record { kind: kind.to_string(), id: id.to_string(), fields: Vec::new() }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        match self.fields.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => self.fields.push((key.to_string(), value)),
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.fields.retain(|(k, _)| k != key);
    }

    pub fn with(mut self, key: &str, value: impl Into<String>) -> Record {
        self.set(key, value);
        self
    }

    /// The XDATA strings of the record.
    pub fn encode(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.fields.len() + 2);
        out.push(format!("{KIND_PREFIX}{}", self.kind));
        out.push(format!("ID={}", self.id));
        for (k, v) in &self.fields {
            out.push(format!("{k}={v}"));
        }
        out
    }

    /// A record read back from its XDATA strings; `None` when they are not
    /// an electrical record.
    pub fn decode<'a>(strings: impl IntoIterator<Item = &'a str>) -> Option<Record> {
        let mut it = strings.into_iter();
        let kind = it.next()?.strip_prefix(KIND_PREFIX)?.to_string();
        let mut r = Record { kind, ..Default::default() };
        for s in it {
            let Some((k, v)) = s.split_once('=') else { continue };
            if k == "ID" {
                r.id = v.to_string();
            } else {
                r.fields.push((k.to_string(), v.to_string()));
            }
        }
        Some(r)
    }
}

/// A stable object identity: a UUID, version 4 (random).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Guid(pub [u8; 16]);

impl Guid {
    /// The GUID of 16 random bytes (version 4, RFC 4122 variant bits set).
    pub fn from_random(mut bytes: [u8; 16]) -> Guid {
        bytes[6] = (bytes[6] & 0x0F) | 0x40;
        bytes[8] = (bytes[8] & 0x3F) | 0x80;
        Guid(bytes)
    }

    /// A GUID read back from text: 32 hex digits, hyphens optional, in any
    /// case, braces allowed (`{...}`, as Windows writes them).
    pub fn parse(text: &str) -> Option<Guid> {
        let t = text.trim();
        let t = t.strip_prefix('{').and_then(|x| x.strip_suffix('}')).unwrap_or(t);
        let hex: Vec<u8> = t.bytes().filter(|b| *b != b'-').collect();
        if hex.len() != 32 || t.len() != 32 && t.len() != 36 {
            return None;
        }
        if t.len() == 36 && [8, 13, 18, 23].iter().any(|k| t.as_bytes()[*k] != b'-') {
            return None;
        }
        let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        let mut out = [0u8; 16];
        for (k, pair) in hex.chunks(2).enumerate() {
            out[k] = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Some(Guid(out))
    }
}

impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (k, b) in self.0.iter().enumerate() {
            if matches!(k, 4 | 6 | 8 | 10) {
                f.write_str("-")?;
            }
            write!(f, "{b:02X}")?;
        }
        Ok(())
    }
}

/// Whether `id` is a GUID (and not a legacy local id such as `L1`).
pub fn is_guid(id: &str) -> bool {
    Guid::parse(id).is_some()
}

/// A deterministic GUID source (SplitMix64) for tests and reproducible
/// runs. Never use it for ids written to real drawings.
#[derive(Debug, Clone)]
pub struct Seeded(pub u64);

impl Seeded {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_guid(&mut self) -> Guid {
        let mut b = [0u8; 16];
        b[..8].copy_from_slice(&self.next_u64().to_le_bytes());
        b[8..].copy_from_slice(&self.next_u64().to_le_bytes());
        Guid::from_random(b)
    }
}

impl Record {
    /// The record's id as a GUID (`None` for a legacy local id).
    pub fn guid(&self) -> Option<Guid> {
        Guid::parse(&self.id)
    }
}

/// Kinds whose object spans several entities sharing one record (a
/// ladder's rails and reference numbers). Every other kind is one entity
/// per object.
pub const SHARED_KINDS: [&str; 1] = ["LADDER"];

/// The field keeping a ladder's short display name (`L1`) once its id is a
/// GUID.
pub const NAME: &str = "NAME";

/// One entity that should carry an electrical record, as the id migration
/// sees it.
#[derive(Debug, Clone)]
pub struct IdSlot {
    /// The entity's handle: a lower handle is an older entity.
    pub key: u64,
    /// The record it carries, if any.
    pub record: Option<Record>,
    /// The kind a record made for it gets (`COMP`, `WIRE`, ...).
    pub kind: String,
    /// For a part of a shared-kind object: how far it sits from where its
    /// record places the object (see [`crate::ladder::Ladder::locate_parts`]).
    /// A plain COPY copies the record unchanged and moves only the
    /// geometry, so this is what tells a copy's parts from the original's.
    /// `None` counts as zero.
    pub offset: Option<P2>,
    /// For a part of a shared-kind object: which of the objects sharing its
    /// record and offset it belongs to (a copy made in place has the
    /// original's offset but another instance). 0 otherwise.
    pub instance: u32,
}

/// Why [`assign_ids`] changes an entity's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdReason {
    /// No electrical record yet (drawn before stable ids, or in AutoCAD
    /// Electrical).
    Missing,
    /// A record with a local id (`L1`) or none.
    Legacy,
    /// Its GUID is also on an older object (a copy).
    Duplicate,
    /// The identity stays; its spelling is normalized or the record's
    /// position fields follow geometry moved without them.
    Relocated,
}

/// A record [`assign_ids`] wants written on `slots[index]`.
#[derive(Debug, Clone, PartialEq)]
pub struct IdChange {
    pub index: usize,
    pub record: Record,
    pub reason: IdReason,
}

/// Displacements closer than this are the same (drawing units).
const OFFSET_STEP: f64 = 1e-4;

/// A displacement rounded to a hashable key.
pub fn offset_key(o: P2) -> (i64, i64) {
    ((o.x / OFFSET_STEP).round() as i64, (o.y / OFFSET_STEP).round() as i64)
}

/// The displacement a key stands for.
pub fn offset_of_key(k: (i64, i64)) -> P2 {
    P2 { x: k.0 as f64 * OFFSET_STEP, y: k.1 as f64 * OFFSET_STEP }
}

/// Plan the stable-id migration of a drawing (`AEASSIGNIDS`): which
/// entities get which record so that every electrical object carries a GUID
/// of its own.
///
/// - Objects keep a GUID they already own; legacy and missing ids get a
///   new one.
/// - A GUID on several objects stays with the oldest (lowest handle) and
///   is renewed on the others (the copies).
/// - Entities of a shared kind ([`SHARED_KINDS`]) are one object when they
///   have the same id and fields **and** the same [`IdSlot::offset`] and
///   [`IdSlot::instance`]; the
///   parts of one copy share one new GUID. A displaced object's `X`/`Y`
///   fields are moved by its offset, so its record describes where it is.
/// - A shared object's legacy id is kept as its [`NAME`]; a name already
///   used by an older object is replaced by the next free one (`L2`).
///
/// Other fields are kept. Running it again on its own result plans nothing.
pub fn assign_ids(slots: &[IdSlot], new_guid: &mut dyn FnMut() -> Guid) -> Vec<IdChange> {
    use std::collections::{HashMap, HashSet};
    type SharedKey = (String, String, Vec<(String, String)>, (i64, i64), u32);
    let shared_kind = |r: &Record| SHARED_KINDS.contains(&r.kind.as_str());
    // Group the entities into objects.
    let mut objects: Vec<Vec<usize>> = Vec::new();
    let mut shared: HashMap<SharedKey, usize> = HashMap::new();
    for (k, s) in slots.iter().enumerate() {
        match &s.record {
            Some(r) if shared_kind(r) => {
                let fields: Vec<(String, String)> = r.fields.iter().filter(|(f, _)| f != NAME).cloned().collect();
                // GUID spelling is not identity: case, braces and omitted
                // hyphens must not split the parts of the same object.
                let id = r.guid().map(|g| g.to_string()).unwrap_or_else(|| r.id.clone());
                let key = (r.kind.clone(), id, fields, offset_key(s.offset.unwrap_or(P2 { x: 0.0, y: 0.0 })), s.instance);
                match shared.get(&key) {
                    Some(o) => objects[*o].push(k),
                    None => {
                        shared.insert(key, objects.len());
                        objects.push(vec![k]);
                    }
                }
            }
            _ => objects.push(vec![k]),
        }
    }
    let oldest = |o: &Vec<usize>| o.iter().map(|k| slots[*k].key).min().unwrap_or(u64::MAX);
    objects.sort_by_key(oldest);
    // GUIDs already on an object are reserved first, so a new one never
    // repeats an existing id.
    let mut reserved: HashSet<Guid> = slots.iter().filter_map(|s| s.record.as_ref()?.guid()).collect();
    let mut fresh = || loop {
        let g = new_guid();
        if reserved.insert(g) {
            break g;
        }
    };
    let mut owned: HashSet<Guid> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for o in &objects {
        let first = &slots[o[0]];
        let current = first.record.as_ref().and_then(Record::guid);
        let shift = first.offset.filter(|d| offset_key(*d) != (0, 0)).filter(|_| first.record.as_ref().is_some_and(shared_kind));
        let reason = match (&first.record, current) {
            (None, _) => IdReason::Missing,
            (Some(_), None) => IdReason::Legacy,
            (Some(_), Some(g)) if owned.contains(&g) => IdReason::Duplicate,
            (Some(_), Some(_)) => IdReason::Relocated,
        };
        // The name a shared object goes by: its own, else its legacy id.
        let mut rename = None;
        if let Some(r) = first.record.as_ref().filter(|r| shared_kind(r)) {
            let name = r.get(NAME).map(str::to_string).or_else(|| (current.is_none() && !r.id.trim().is_empty()).then(|| r.id.clone()));
            if let Some(name) = name {
                if names.contains(&name.to_ascii_uppercase()) {
                    let prefix: String = name.chars().take_while(|c| !c.is_ascii_digit()).collect();
                    let taken: Vec<String> = names.iter().cloned().collect();
                    let next = next_id(&prefix.to_ascii_uppercase(), taken.iter().map(String::as_str));
                    names.insert(next.clone());
                    rename = Some(next);
                } else {
                    names.insert(name.to_ascii_uppercase());
                    if r.get(NAME).is_none() {
                        rename = Some(name);
                    }
                }
            }
        }
        let canonical = current.map(|g| g.to_string());
        let normalized = o.iter().all(|&k| slots[k].record.as_ref().map(|r| r.id.as_str()) == canonical.as_deref());
        if reason == IdReason::Relocated && shift.is_none() && rename.is_none() && normalized {
            owned.insert(current.expect("an owned GUID"));
            continue;
        }
        let id = match reason {
            IdReason::Relocated => current.expect("an owned GUID"),
            _ => fresh(),
        };
        owned.insert(id);
        for &k in o {
            let s = &slots[k];
            let mut r = s.record.clone().unwrap_or_else(|| Record::new(&s.kind, ""));
            if let Some(name) = &rename {
                r.set(NAME, name.clone());
            }
            if let Some(d) = shift {
                for (field, by) in [("X", d.x), ("Y", d.y)] {
                    if let Some(v) = r.get(field).and_then(|v| v.parse::<f64>().ok()) {
                        r.set(field, crate::settings::fmt_num(v + by));
                    }
                }
            }
            r.id = id.to_string();
            out.push(IdChange { index: k, record: r, reason });
        }
    }
    out.sort_by_key(|c| c.index);
    out
}

/// A fresh object id: `<prefix><n>` with `n` above every id in `taken`.
pub fn next_id<'a>(prefix: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let max = taken
        .into_iter()
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", max + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode() {
        let r = Record::new("COMP", "C7").with("SYMBOL", "HPB11").with("DESC=", "a=b");
        let enc = r.encode();
        assert_eq!(enc[0], "EL:COMP");
        let back = Record::decode(enc.iter().map(|s| s.as_str())).unwrap();
        assert_eq!(back.kind, "COMP");
        assert_eq!(back.id, "C7");
        assert_eq!(back.get("SYMBOL"), Some("HPB11"));
        assert!(Record::decode(["hello"]).is_none());
    }

    #[test]
    fn ids_increase() {
        assert_eq!(next_id("C", ["C1", "C9", "L3"]), "C10");
        assert_eq!(next_id("L", Vec::<&str>::new()), "L1");
    }

    #[test]
    fn guids_print_and_parse() {
        let g = Guid::from_random([0xAB; 16]);
        let text = g.to_string();
        assert_eq!(text, "ABABABAB-ABAB-4BAB-ABAB-ABABABABABAB");
        assert_eq!(text.len(), 36);
        assert_eq!(Guid::parse(&text), Some(g));
        assert_eq!(Guid::parse(&text.to_ascii_lowercase()), Some(g));
        assert_eq!(Guid::parse(&format!("{{{text}}}")), Some(g));
        assert_eq!(Guid::parse(&text.replace('-', "")), Some(g));
        for bad in ["", "L1", "C7", "ABABABAB-ABAB-4BAB-ABAB-ABABABABABA", "ABABABAB-ABAB-4BAB-ABAB-ABABABABABAG", "ABABABABA-BAB-4BAB-ABAB-ABABABABABAB"] {
            assert!(!is_guid(bad), "{bad}");
        }
        let mut rng = Seeded(7);
        let (a, b) = (rng.next_guid(), rng.next_guid());
        assert_ne!(a, b);
        assert_eq!(a.0[6] >> 4, 4, "version 4");
        assert_eq!(a.0[8] >> 6, 0b10, "RFC 4122 variant");
        // Records keep the id through XDATA strings.
        let r = Record::new("COMP", &a.to_string()).with("SYMBOL", "HCR1");
        let back = Record::decode(r.encode().iter().map(String::as_str)).unwrap();
        assert_eq!(back.guid(), Some(a));
        assert_eq!(Record::new("LADDER", "L1").guid(), None);
    }

    fn slot(key: u64, record: Option<Record>, kind: &str) -> IdSlot {
        IdSlot { key, record, kind: kind.into(), offset: None, instance: 0 }
    }

    #[test]
    fn the_id_migration_plan() {
        let mut rng = Seeded(1);
        let kept = rng.next_guid().to_string();
        let ladder = |id: &str, x: &str| Record::new("LADDER", id).with("X", x).with("REF", "100");
        let slots = vec![
            // 0, 1: an old ladder (two parts), 2: its copy, moved.
            slot(10, Some(ladder("L1", "0")), "WIRE"),
            slot(11, Some(ladder("L1", "0")), "WIRE"),
            slot(40, Some(ladder("L1", "300")), "WIRE"),
            // 3: a component that already has a GUID; 4: its COPY.
            slot(20, Some(Record::new("COMP", &kept)), "COMP"),
            slot(50, Some(Record::new("COMP", &kept)), "COMP"),
            // 5: a wire without a record.
            slot(30, None, "WIRE"),
        ];
        let plan = assign_ids(&slots, &mut || rng.next_guid());
        let of = |k: usize| plan.iter().find(|c| c.index == k);
        assert!(of(3).is_none(), "the original keeps its GUID");
        assert_eq!(of(4).unwrap().reason, IdReason::Duplicate);
        assert_ne!(of(4).unwrap().record.id, kept);
        assert_eq!(of(5).unwrap().reason, IdReason::Missing);
        assert_eq!(of(5).unwrap().record.kind, "WIRE");
        // The ladder's two parts share one new GUID and keep their name;
        // the copy gets another.
        let (a, b, c) = (of(0).unwrap(), of(1).unwrap(), of(2).unwrap());
        assert_eq!(a.reason, IdReason::Legacy);
        assert_eq!(a.record.id, b.record.id);
        assert_ne!(a.record.id, c.record.id);
        assert_eq!(a.record.get(NAME), Some("L1"));
        assert_eq!(a.record.get("X"), Some("0"));
        let ids: std::collections::HashSet<&str> = plan.iter().map(|c| c.record.id.as_str()).collect();
        assert!(ids.iter().all(|id| is_guid(id)));
        assert_eq!(ids.len(), 4, "ladder, ladder copy, component copy, wire");
        // Once applied, nothing more to do.
        let mut after = slots.clone();
        for ch in &plan {
            after[ch.index].record = Some(ch.record.clone());
        }
        assert!(assign_ids(&after, &mut || rng.next_guid()).is_empty());
    }

    /// The ladder parts carrying a record (rails and reference numbers) of
    /// `ladder`, moved by `d`.
    fn ladder_parts(ladder: &crate::ladder::Ladder, d: P2) -> Vec<crate::geom::Prim> {
        use crate::geom::Prim;
        ladder
            .geometry(2.5)
            .into_iter()
            .filter(|(k, _)| *k != crate::ladder::LadderPart::Rung)
            .map(|(_, q)| match q {
                Prim::Line { a, b } => Prim::Line { a: a.add(d), b: b.add(d) },
                Prim::Text { at, h, text, align, rot } => Prim::Text { at: at.add(d), h, text, align, rot },
                other => other,
            })
            .collect()
    }

    /// What the host does: group the parts by record (name aside), locate
    /// each group's parts, make the id slots.
    fn ladder_slots(found: &[(u64, crate::geom::Prim, Record)]) -> Vec<IdSlot> {
        let mut groups: Vec<(Record, Vec<usize>)> = Vec::new();
        for (k, (_, _, r)) in found.iter().enumerate() {
            let mut r = r.clone();
            r.remove(NAME);
            match groups.iter_mut().find(|(g, _)| *g == r) {
                Some((_, v)) => v.push(k),
                None => groups.push((r, vec![k])),
            }
        }
        let mut slots: Vec<IdSlot> = found.iter().map(|(key, _, r)| IdSlot { key: *key, record: Some(r.clone()), kind: "WIRE".into(), offset: None, instance: 0 }).collect();
        for (r, members) in groups {
            let l = crate::ladder::Ladder::from_record(&r).unwrap();
            let parts: Vec<(u64, crate::geom::Prim)> = members.iter().map(|k| (found[*k].0, found[*k].1.clone())).collect();
            for (k, place) in members.into_iter().zip(l.locate_parts(&parts)) {
                let place = place.expect("every part placed");
                assert!(!place.ambiguous, "part {k}");
                slots[k].offset = Some(place.offset);
                slots[k].instance = place.instance;
            }
        }
        slots
    }

    /// COPY of a ladder by each of `moves` (one after another, each made
    /// of the original's entities with the record byte for byte), then the
    /// migration: the original keeps its GUID, each copy gets one new GUID
    /// shared by its parts only, records follow the geometry, a second run
    /// changes nothing.
    fn copied_ladder_case(moves: &[P2], legacy: bool) {
        copied_ladder_case_with(moves, legacy, true);
        // Rails only: no reference number tells the instances apart.
        copied_ladder_case_with(moves, legacy, false);
    }

    fn copied_ladder_case_with(moves: &[P2], legacy: bool, show_refs: bool) {
        use crate::geom::p;
        let mut rng = Seeded(9);
        let guid = rng.next_guid().to_string();
        let ladder = crate::ladder::Ladder { origin: p(0.0, 100.0), width: 200.0, spacing: 20.0, rungs: 3, first_ref: 100, increment: 1, show_refs, draw_rungs: false, phases: 1 };
        let rec = if legacy { ladder.to_record("L1") } else { ladder.to_record(&guid).with(NAME, "L1") };
        let n = ladder_parts(&ladder, p(0.0, 0.0)).len();
        // Handles: the original 10.., copy c at 100 * (c + 1)..
        let mut found: Vec<(u64, crate::geom::Prim, Record)> = Vec::new();
        for (c, d) in std::iter::once(p(0.0, 0.0)).chain(moves.iter().copied()).enumerate() {
            let base = if c == 0 { 10 } else { 100 * c as u64 };
            for (k, q) in ladder_parts(&ladder, d).into_iter().enumerate() {
                found.push((base + k as u64, q, rec.clone()));
            }
        }
        let slots = ladder_slots(&found);
        let plan = assign_ids(&slots, &mut || rng.next_guid());
        let id = |k: usize| plan.iter().find(|c| c.index == k).map(|c| c.record.id.clone()).unwrap_or_else(|| slots[k].record.as_ref().unwrap().id.clone());
        let ids_of = |c: usize| -> std::collections::HashSet<String> { (c * n..(c + 1) * n).map(id).collect() };
        let what = format!("moves {moves:?}, legacy {legacy}, refs {show_refs}");
        assert_eq!(plan.len(), if legacy { (moves.len() + 1) * n } else { moves.len() * n }, "{what}: {plan:#?}");
        let mut all = std::collections::HashSet::new();
        for c in 0..=moves.len() {
            let ids = ids_of(c);
            assert_eq!(ids.len(), 1, "{what}: instance {c} has one GUID shared by its parts: {ids:?}");
            assert!(is_guid(ids.iter().next().unwrap()));
            assert!(all.insert(ids.into_iter().next().unwrap()), "{what}: instance {c} has a GUID of its own");
        }
        if !legacy {
            assert_eq!(ids_of(0), [guid.clone()].into_iter().collect(), "{what}: the original keeps its GUID");
        }
        // Records follow the geometry; names are unique.
        let mut names = std::collections::HashSet::new();
        for (c, d) in std::iter::once(p(0.0, 0.0)).chain(moves.iter().copied()).enumerate() {
            let r = plan.iter().find(|ch| ch.index == c * n).map(|ch| ch.record.clone()).unwrap_or_else(|| slots[c * n].record.clone().unwrap());
            assert_eq!(r.get("X"), Some(crate::settings::fmt_num(d.x).as_str()), "{what}");
            assert_eq!(r.get("Y"), Some(crate::settings::fmt_num(100.0 + d.y).as_str()), "{what}");
            assert!(names.insert(r.get(NAME).unwrap().to_string()), "{what}: names {names:?}");
        }
        // Second run on the result, located again: nothing to do.
        let mut after = found.clone();
        for ch in &plan {
            after[ch.index].2 = ch.record.clone();
        }
        let again = assign_ids(&ladder_slots(&after), &mut || rng.next_guid());
        assert!(again.is_empty(), "{what}: {again:#?}");
    }

    /// Regression: COPY of a ladder duplicates its records byte for byte
    /// (same GUID, same `X`/`Y`) and moves only the geometry. Far copies,
    /// copies of copies, copies touching the original exactly one ladder
    /// width to the right or left (a rail of the copy lies on a rail of the
    /// original) and a copy made in place.
    #[test]
    fn a_copied_ladder_gets_its_own_guid() {
        use crate::geom::p;
        for legacy in [false, true] {
            copied_ladder_case(&[p(300.0, 0.0), p(300.0, -300.0)], legacy);
            copied_ladder_case(&[p(400.0, 0.0)], legacy);
            copied_ladder_case(&[p(200.0, 0.0)], legacy);
            copied_ladder_case(&[p(-200.0, 0.0)], legacy);
            copied_ladder_case(&[p(200.0, 0.0), p(-200.0, 0.0)], legacy);
            copied_ladder_case(&[p(200.0, 0.0), p(400.0, 0.0)], legacy);
            copied_ladder_case(&[p(0.0, 0.0)], legacy);
            copied_ladder_case(&[p(0.0, -40.0)], legacy);
        }
    }

    /// A lone rail lying on a rail of the original, with nothing else of
    /// its copy left, fits two places equally: it is reported ambiguous
    /// rather than given a guessed identity.
    #[test]
    fn an_undecidable_ladder_part_is_reported() {
        use crate::geom::{p, Prim};
        let ladder = crate::ladder::Ladder { origin: p(0.0, 100.0), width: 200.0, spacing: 20.0, rungs: 3, first_ref: 100, increment: 1, show_refs: false, draw_rungs: false, phases: 1 };
        let mut found: Vec<(u64, Prim)> = ladder_parts(&ladder, p(0.0, 0.0)).into_iter().enumerate().map(|(k, q)| (10 + k as u64, q)).collect();
        // The left rail of a copy one width to the right.
        found.push((100, ladder_parts(&ladder, p(200.0, 0.0))[0].clone()));
        let places = ladder.locate_parts(&found);
        assert!(places[..2].iter().all(|q| q.is_some_and(|q| !q.ambiguous && q.instance == 0)));
        assert!(places[2].unwrap().ambiguous, "{places:?}");
    }

    /// COPY of single-entity objects (components, wires, wire numbers,
    /// dots, arrows) also duplicates their record: the older keeps it.
    #[test]
    fn copied_single_objects_get_new_guids() {
        let mut rng = Seeded(3);
        let mut slots = Vec::new();
        for (k, kind) in ["COMP", "WIRE", "WIRENO", "DOT", "ARROW"].iter().enumerate() {
            let g = rng.next_guid().to_string();
            let rec = Record::new(kind, &g).with("X", "0");
            slots.push(slot(10 + k as u64, Some(rec.clone()), kind));
            slots.push(IdSlot { offset: Some(crate::geom::p(50.0, 0.0)), ..slot(100 + k as u64, Some(rec), kind) });
        }
        let plan = assign_ids(&slots, &mut || rng.next_guid());
        assert_eq!(plan.len(), 5);
        for c in &plan {
            assert_eq!(c.reason, IdReason::Duplicate);
            assert!(slots[c.index].key >= 100, "the copy changes, not the original");
            assert_eq!(c.record.get("X"), Some("0"), "single objects keep their fields");
            assert_ne!(Some(c.record.id.as_str()), slots[c.index].record.as_ref().map(|r| r.id.as_str()));
        }
        let mut after = slots.clone();
        for ch in &plan {
            after[ch.index].record = Some(ch.record.clone());
        }
        assert!(assign_ids(&after, &mut || rng.next_guid()).is_empty());
    }
}
