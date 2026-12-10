//! The schematic symbol library. Every symbol becomes a block of the same
//! name with attribute definitions, the way AutoCAD Electrical's library
//! symbols are blocks with `TAG1`/`TAG2`, `DESC1..3`, `XREF`, `TERMxx`, ...
//!
//! Names follow AutoCAD Electrical's convention:
//! `H|V` (horizontal or vertical wire flow) + a two-letter type + `1` parent
//! or `2` child + `1` normally open or `2` normally closed. `HPB11` is a
//! horizontal normally-open push button that is a parent; `VCR22` a vertical
//! normally-closed relay contact (a child of a coil).
//!
//! Geometry is drawn for horizontal wire flow, wires entering at (0, 0) and
//! leaving at (`length`, 0); vertical variants are the same drawing turned
//! a quarter turn clockwise, with the texts kept upright on the right.

use crate::geom::{p, HAlign, Prim, P2};

/// Whether a component owns a tag or borrows its parent's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Carries its own tag and lists its children (coils, push buttons).
    Parent,
    /// Takes a parent's tag (relay and timer contacts, overload contacts).
    Child,
}

/// A contact's normal state, for cross-references and reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    No,
    Nc,
}

/// The icon menu category a symbol is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    PushButtons,
    SelectorSwitches,
    LimitSwitches,
    RelaysContacts,
    Timers,
    MotorControl,
    PilotLights,
    Protection,
    Terminals,
    Miscellaneous,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::PushButtons,
        Category::SelectorSwitches,
        Category::LimitSwitches,
        Category::RelaysContacts,
        Category::Timers,
        Category::MotorControl,
        Category::PilotLights,
        Category::Protection,
        Category::Terminals,
        Category::Miscellaneous,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::PushButtons => "Push Buttons",
            Category::SelectorSwitches => "Selector Switches",
            Category::LimitSwitches => "Limit Switches",
            Category::RelaysContacts => "Relays/Contacts",
            Category::Timers => "Timers",
            Category::MotorControl => "Motor Control",
            Category::PilotLights => "Pilot Lights",
            Category::Protection => "Fuses/Circuit Breakers",
            Category::Terminals => "Terminals/Connectors",
            Category::Miscellaneous => "Miscellaneous",
        }
    }
}

/// One library symbol (horizontal form; see [`Symbol::oriented`]).
#[derive(Debug, Clone)]
pub struct Symbol {
    /// Library name of the horizontal form (`HPB11`).
    pub name: &'static str,
    /// What the icon menu shows.
    pub title: &'static str,
    pub category: Category,
    /// JIC/NFPA family code used in tags (`PB`, `CR`, ...).
    pub family_jic: &'static str,
    /// IEC 81346 letter code (`S`, `K`, ...).
    pub family_iec: &'static str,
    pub role: Role,
    pub contact: Option<Contact>,
    /// The two connection points are one circuit (terminals): a wire number
    /// passes through.
    pub passthrough: bool,
    /// Distance between the two connection points.
    pub length: f64,
    /// Default terminal (pin) numbers, `TERM01` and `TERM02`.
    pub pins: [&'static str; 2],
    draw: fn() -> Vec<Prim>,
}

/// Attribute tags the symbols carry, with their visibility.
pub const HIDDEN_ATTRS: [&str; 6] = ["MFG", "CAT", "ASSYCODE", "INST", "LOC", "RATING1"];

/// Text heights of the symbols' attributes, in symbol units.
pub const TAG_H: f64 = 2.5;
pub const SMALL_H: f64 = 1.8;
pub const PIN_H: f64 = 1.5;

/// One attribute definition of a symbol block.
#[derive(Debug, Clone, PartialEq)]
pub struct AttrDef {
    pub tag: String,
    pub at: P2,
    pub h: f64,
    pub align: HAlign,
    pub visible: bool,
    pub default: String,
}

/// A symbol in one orientation: block name, geometry, connection points and
/// attribute definitions, all relative to the insertion point.
#[derive(Debug, Clone)]
pub struct Oriented {
    pub block: String,
    pub vertical: bool,
    pub prims: Vec<Prim>,
    pub pins: [P2; 2],
    pub attrs: Vec<AttrDef>,
}

impl Symbol {
    /// The family code tags use under `iec`.
    pub fn family(&self, iec: bool) -> &'static str {
        if iec {
            self.family_iec
        } else {
            self.family_jic
        }
    }

    /// The tag attribute: children show their parent's tag in `TAG2`.
    pub fn tag_attr(&self) -> &'static str {
        match self.role {
            Role::Parent => "TAG1",
            Role::Child => "TAG2",
        }
    }

    /// The vertical form's name (`VPB11`).
    pub fn vertical_name(&self) -> String {
        format!("V{}", &self.name[1..])
    }

    /// The symbol drawn for horizontal or vertical wire flow.
    pub fn oriented(&self, vertical: bool) -> Oriented {
        let l = self.length;
        let base = (self.draw)();
        let (prims, pins) = if vertical {
            (
                base.iter().map(|q| q.transformed(-90.0, 1.0, p(0.0, 0.0), true)).collect(),
                [p(0.0, 0.0), p(0.0, -l)],
            )
        } else {
            (base, [p(0.0, 0.0), p(l, 0.0)])
        };
        let attrs = self.attr_defs(vertical, &prims);
        Oriented { block: if vertical { self.vertical_name() } else { self.name.to_string() }, vertical, prims, pins, attrs }
    }
}

impl Symbol {
    /// Whether this parent has children in the library (it then shows the
    /// `XREFNO` / `XREFNC` cross-reference pair).
    pub fn has_children(&self) -> bool {
        self.role == Role::Parent && library().iter().any(|s| s.role == Role::Child && s.family_jic == self.family_jic)
    }

    /// Whether this is a coil whose contacts are drawn as its children
    /// (relay, timer and motor-starter coils). A motor, a pilot light or a
    /// breaker is a parent without contacts, whatever its family letter.
    pub fn is_coil(&self) -> bool {
        self.role == Role::Parent && self.contact.is_none() && COIL_FAMILIES_JIC.contains(&self.family_jic)
    }

    /// The connection-point attributes (`X?TERMnn`): the digit is the side a
    /// wire comes from — 4 left, 1 right, 2 top, 8 bottom.
    pub fn connection_tags(&self, vertical: bool) -> [String; 2] {
        let (a, b) = if vertical { ('2', '8') } else { ('4', '1') };
        let second = if self.category == Category::Terminals { "01" } else { "02" };
        [format!("X{a}TERM01"), format!("X{b}TERM{second}")]
    }

    /// Where the pin numbers go: beside each lead, or, when the body is in
    /// the way there, above it (horizontal) or left of it (vertical).
    fn pin_label_spots(&self, vertical: bool, prims: &[Prim], ext: Rect) -> [(P2, HAlign); 2] {
        let l = self.length;
        let mut spots = if vertical {
            [(p(-0.8, -1.8), HAlign::Right), (p(-0.8, -l + 0.4), HAlign::Right)]
        } else {
            [(p(0.6, 0.8), HAlign::Left), (p(l - 0.6, 0.8), HAlign::Right)]
        };
        let blocked = spots.iter().zip(self.pins).any(|((at, al), t)| !clear(prims, text_box(*at, PIN_H, t, *al)));
        if blocked {
            for (at, _) in spots.iter_mut() {
                if vertical {
                    at.x = at.x.min(ext.x0 - 0.5);
                } else {
                    at.y = ext.y1 + 0.5;
                }
            }
        }
        spots
    }

    fn attr_defs(&self, vertical: bool, prims: &[Prim]) -> Vec<AttrDef> {
        let l = self.length;
        let terminal = self.category == Category::Terminals;
        let mut attrs = Vec::new();
        let ext = extents(prims);
        let pin_pos = self.pin_label_spots(vertical, prims, ext);
        // The tag above (horizontal) or right of (vertical) the symbol;
        // cross-references and descriptions under it, clear of the body and
        // the pin numbers.
        let (tag_at, under, align) = if vertical {
            let x = if terminal { 2.5 } else { 4.0f64.max(ext.x1 + 1.5) };
            (p(x, -l / 2.0 + 0.5), p(x, -l / 2.0 - TAG_H * 0.9), HAlign::Left)
        } else if terminal {
            (p(l / 2.0, 2.0), p(l / 2.0, -2.0 - SMALL_H), HAlign::Center)
        } else {
            let pin_top = pin_pos.iter().map(|(at, _)| at.y + PIN_H).fold(0.0, f64::max);
            let tag_y = 5.5f64.max(ext.y1 + 1.5).max(pin_top + 0.6);
            let under_y = (-3.5f64).min(ext.y0 - 0.8) - SMALL_H;
            (p(l / 2.0, tag_y), p(l / 2.0, under_y), HAlign::Center)
        };
        let vis = |tag: &str, at: P2, h: f64, align: HAlign| AttrDef { tag: tag.to_string(), at, h, align, visible: true, default: String::new() };
        let hid = |tag: &str| AttrDef { tag: tag.to_string(), at: tag_at, h: SMALL_H, align, visible: false, default: String::new() };
        attrs.push(vis(self.tag_attr(), tag_at, TAG_H, align));
        let step = SMALL_H * 1.35;
        let mut y = under.y;
        match self.role {
            Role::Child => {
                attrs.push(vis("XREF", p(under.x, y), SMALL_H, align));
                y -= step;
            }
            Role::Parent if self.has_children() => {
                // Two columns under the symbol: NO references, NC references.
                if vertical {
                    attrs.push(vis("XREFNO", p(under.x, y), SMALL_H, HAlign::Left));
                    attrs.push(vis("XREFNC", p(under.x, y - step), SMALL_H, HAlign::Left));
                    y -= 2.0 * step;
                } else {
                    attrs.push(vis("XREFNO", p(under.x - 0.6, y), SMALL_H, HAlign::Right));
                    attrs.push(vis("XREFNC", p(under.x + 0.6, y), SMALL_H, HAlign::Left));
                    y -= step;
                }
            }
            Role::Parent => {}
        }
        for d in ["DESC1", "DESC2", "DESC3"] {
            attrs.push(vis(d, p(under.x, y), SMALL_H, align));
            y -= step;
        }
        // Connection points (invisible, value = nothing) and pin numbers.
        let pins = if vertical { [p(0.0, 0.0), p(0.0, -l)] } else { [p(0.0, 0.0), p(l, 0.0)] };
        let [c0, c1] = self.connection_tags(vertical);
        // Left-aligned: a reader that recomputes a justified text's insertion
        // point from its width would move the connection point.
        attrs.push(AttrDef { tag: c0, at: pins[0], h: PIN_H * 0.5, align: HAlign::Left, visible: false, default: String::new() });
        attrs.push(AttrDef { tag: c1, at: pins[1], h: PIN_H * 0.5, align: HAlign::Left, visible: false, default: String::new() });
        if terminal {
            let at = if vertical { p(2.5, -l / 2.0 - TAG_H * 0.9) } else { p(l / 2.0, -2.0 - PIN_H) };
            attrs.push(AttrDef { tag: "TERM01".into(), at, h: PIN_H, align, visible: true, default: self.pins[0].to_string() });
            attrs.push(hid("TAGSTRIP"));
        } else {
            for (k, (at, al)) in pin_pos.iter().enumerate() {
                let tag = if k == 0 { "TERM01" } else { "TERM02" };
                attrs.push(AttrDef { tag: tag.into(), at: *at, h: PIN_H, align: *al, visible: true, default: self.pins[k].to_string() });
            }
        }
        attrs.push(hid("FAMILY"));
        for h in HIDDEN_ATTRS {
            attrs.push(hid(h));
        }
        attrs
    }
}

// ── Layout of the attributes around the drawing ──────────────────────────

/// An axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Rect {
    fn contains(&self, q: P2) -> bool {
        q.x >= self.x0 && q.x <= self.x1 && q.y >= self.y0 && q.y <= self.y1
    }
}

/// The box a text takes, estimated from its height (a margin included).
fn text_box(at: P2, h: f64, text: &str, align: HAlign) -> Rect {
    let w = text.chars().count() as f64 * h * 0.9 + 0.3;
    let x0 = match align {
        HAlign::Left => at.x,
        HAlign::Center => at.x - w / 2.0,
        HAlign::Right => at.x - w,
    };
    Rect { x0, y0: at.y - 0.2, x1: x0 + w, y1: at.y + h + 0.2 }
}

/// Points along a primitive, no more than 0.1 apart (a text's box corners).
fn sample(q: &Prim) -> Vec<P2> {
    let seg = |a: P2, b: P2| {
        let n = ((a.dist(b) / 0.1).ceil() as usize).max(1);
        (0..=n).map(move |k| a.add(b.sub(a).scale(k as f64 / n as f64))).collect::<Vec<_>>()
    };
    let arc = |c: P2, r: f64, a0: f64, a1: f64| {
        let mut sweep = a1 - a0;
        if sweep <= 0.0 {
            sweep += 360.0;
        }
        let n = ((sweep.to_radians() * r / 0.1).ceil() as usize).max(4);
        (0..=n).map(|k| (a0 + sweep * k as f64 / n as f64).to_radians()).map(|t| p(c.x + r * t.cos(), c.y + r * t.sin())).collect::<Vec<_>>()
    };
    match q {
        Prim::Line { a, b } => seg(*a, *b),
        Prim::Circle { c, r } => arc(*c, *r, 0.0, 360.0),
        Prim::Arc { c, r, start, end } => arc(*c, *r, *start, *end),
        Prim::Poly { pts, .. } => pts.iter().zip(pts.iter().cycle().skip(1)).flat_map(|(a, b)| seg(*a, *b)).collect(),
        Prim::Text { at, h, text, align, .. } => {
            let r = text_box(*at, *h, text, *align);
            vec![p(r.x0, r.y0), p(r.x1, r.y0), p(r.x0, r.y1), p(r.x1, r.y1)]
        }
    }
}

/// The extent of a drawing (the wire axis included).
fn extents(prims: &[Prim]) -> Rect {
    let mut r = Rect { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 };
    for q in prims.iter().flat_map(sample) {
        r = Rect { x0: r.x0.min(q.x), y0: r.y0.min(q.y), x1: r.x1.max(q.x), y1: r.y1.max(q.y) };
    }
    r
}

/// Whether no line of the drawing runs through `r`.
fn clear(prims: &[Prim], r: Rect) -> bool {
    !prims.iter().flat_map(sample).any(|q| r.contains(q))
}

// ── Drawings (horizontal, length 10 unless stated) ───────────────────────

fn leads(a: f64, b: f64, l: f64) -> Vec<Prim> {
    vec![Prim::line(0.0, 0.0, a, 0.0), Prim::line(b, 0.0, l, 0.0)]
}

/// Normally-open contact: the blade lifted off the fixed contact.
fn contact_no() -> Vec<Prim> {
    let mut v = leads(3.0, 7.0, 10.0);
    v.push(Prim::line(3.0, 0.0, 7.4, 2.4));
    v
}

/// Normally-closed contact: the blade resting across the fixed contact's stub.
fn contact_nc() -> Vec<Prim> {
    let mut v = leads(3.0, 7.0, 10.0);
    v.push(Prim::line(7.0, 0.0, 7.0, -2.0));
    v.push(Prim::line(3.0, 0.0, 7.8, -2.4));
    v
}

/// The push button head above `(x, y_from)`.
fn push_head(x: f64, y_from: f64) -> Vec<Prim> {
    vec![
        Prim::line(x, y_from, x, 3.8),
        Prim::line(x - 1.2, 3.8, x + 1.2, 3.8),
        Prim::line(x - 1.2, 3.8, x - 1.2, 3.1),
        Prim::line(x + 1.2, 3.8, x + 1.2, 3.1),
    ]
}

fn pb_no() -> Vec<Prim> {
    let mut v = contact_no();
    v.extend(push_head(5.2, 1.2));
    v
}

fn pb_nc() -> Vec<Prim> {
    let mut v = contact_nc();
    v.extend(push_head(5.4, -1.2));
    v
}

fn estop() -> Vec<Prim> {
    let mut v = contact_nc();
    v.push(Prim::line(5.4, -1.2, 5.4, 3.0));
    v.push(Prim::arc(5.4, 3.0, 1.6, 0.0, 180.0));
    v.push(Prim::line(3.8, 3.0, 7.0, 3.0));
    v
}

fn selector(no: bool) -> Vec<Prim> {
    let mut v = if no { contact_no() } else { contact_nc() };
    let (x, y) = if no { (5.2, 1.2) } else { (5.4, -1.2) };
    v.push(Prim::line(x, y, x, 3.4));
    v.push(Prim::line(x - 1.2, 4.4, x - 0.6, 3.4));
    v.push(Prim::line(x - 0.6, 3.4, x + 0.6, 3.4));
    v.push(Prim::line(x + 0.6, 3.4, x + 1.2, 4.4));
    v
}

fn limit(no: bool) -> Vec<Prim> {
    let mut v = if no { contact_no() } else { contact_nc() };
    let (x, y) = if no { (5.2, 1.2) } else { (5.4, -1.2) };
    v.push(Prim::line(x, y, x, 3.2));
    v.push(Prim::Poly { pts: vec![p(x - 1.0, 3.2), p(x + 1.0, 3.2), p(x, 4.4)], filled: false });
    v
}

fn coil() -> Vec<Prim> {
    let mut v = leads(3.0, 7.0, 10.0);
    v.push(Prim::rect(3.0, -2.5, 7.0, 2.5));
    v
}

fn timer_coil() -> Vec<Prim> {
    let mut v = coil();
    v.push(Prim::line(3.0, -2.5, 7.0, 2.5));
    v.push(Prim::line(3.0, 2.5, 7.0, -2.5));
    v
}

/// Contact with the delayed-action arc (on-delay timer contact).
fn timed(no: bool) -> Vec<Prim> {
    let mut v = if no { contact_no() } else { contact_nc() };
    let x = if no { 5.2 } else { 5.4 };
    let y = if no { 1.2 } else { -1.2 };
    v.push(Prim::line(x, y, x, 3.0));
    v.push(Prim::arc(x, 4.2, 1.2, 180.0, 360.0));
    v
}

fn pilot() -> Vec<Prim> {
    let mut v = leads(2.5, 7.5, 10.0);
    v.push(Prim::circle(5.0, 0.0, 2.5));
    let d = 2.5 * std::f64::consts::FRAC_1_SQRT_2;
    v.push(Prim::line(5.0 - d, -d, 5.0 + d, d));
    v.push(Prim::line(5.0 - d, d, 5.0 + d, -d));
    v
}

fn fuse() -> Vec<Prim> {
    vec![Prim::line(0.0, 0.0, 10.0, 0.0), Prim::rect(2.5, -1.2, 7.5, 1.2)]
}

fn breaker() -> Vec<Prim> {
    let mut v = contact_no();
    v.push(Prim::line(6.4, -0.6, 7.6, 0.6));
    v.push(Prim::line(6.4, 0.6, 7.6, -0.6));
    v
}

fn overload_heater() -> Vec<Prim> {
    let mut v = leads(2.5, 7.5, 10.0);
    v.push(Prim::rect(2.5, -2.0, 7.5, 2.0));
    v.push(Prim::line(2.5, 0.0, 3.8, 0.0));
    v.push(Prim::line(3.8, 0.0, 3.8, 1.0));
    v.push(Prim::line(3.8, 1.0, 6.2, 1.0));
    v.push(Prim::line(6.2, 1.0, 6.2, 0.0));
    v.push(Prim::line(6.2, 0.0, 7.5, 0.0));
    v
}

fn overload_contact() -> Vec<Prim> {
    let mut v = contact_nc();
    v.push(Prim::line(5.4, -1.2, 5.4, 2.4));
    v.push(Prim::line(4.4, 2.4, 5.4, 2.4));
    v.push(Prim::line(4.4, 2.4, 4.4, 3.6));
    v.push(Prim::line(4.4, 3.6, 6.4, 3.6));
    v
}

fn motor() -> Vec<Prim> {
    let mut v = leads(1.0, 9.0, 10.0);
    v.push(Prim::circle(5.0, 0.0, 4.0));
    v.push(Prim::text(5.0, -1.25, 2.5, "M", HAlign::Center));
    v
}

fn terminal() -> Vec<Prim> {
    vec![Prim::circle(1.0, 0.0, 1.0)]
}

fn terminal_square() -> Vec<Prim> {
    vec![Prim::rect(0.0, -1.0, 2.0, 1.0)]
}

fn horn() -> Vec<Prim> {
    let mut v = leads(3.0, 7.0, 10.0);
    v.push(Prim::Poly { pts: vec![p(3.0, -1.5), p(3.0, 1.5), p(7.0, 3.0), p(7.0, -3.0)], filled: false });
    v
}

fn resistor() -> Vec<Prim> {
    let mut v = leads(2.5, 7.5, 10.0);
    v.push(Prim::rect(2.5, -1.0, 7.5, 1.0));
    v
}

fn generic_device() -> Vec<Prim> {
    let mut v = leads(2.0, 8.0, 10.0);
    v.push(Prim::rect(2.0, -2.5, 8.0, 2.5));
    v
}

macro_rules! sym {
    ($name:literal, $title:literal, $cat:ident, $jic:literal, $iec:literal, $role:ident, $contact:expr, $pins:expr, $draw:ident) => {
        Symbol {
            name: $name,
            title: $title,
            category: Category::$cat,
            family_jic: $jic,
            family_iec: $iec,
            role: Role::$role,
            contact: $contact,
            passthrough: false,
            length: 10.0,
            pins: $pins,
            draw: $draw,
        }
    };
}

/// JIC families of the library's coils (see [`Symbol::is_coil`]).
const COIL_FAMILIES_JIC: [&str; 3] = ["CR", "TD", "M"];

/// Type codes (block name characters 2–3) of AutoCAD Electrical's coil
/// symbols: control relays, timers and motor starters.
pub const COIL_TYPE_CODES: [&str; 4] = ["CR", "TD", "TR", "MS"];

const NO: Option<Contact> = Some(Contact::No);
const NC: Option<Contact> = Some(Contact::Nc);

/// Every symbol of the library, in icon-menu order.
pub fn library() -> &'static [Symbol] {
    static LIB: std::sync::OnceLock<Vec<Symbol>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let mut v = vec![
            sym!("HPB11", "Push Button NO", PushButtons, "PB", "S", Parent, NO, ["13", "14"], pb_no),
            sym!("HPB12", "Push Button NC", PushButtons, "PB", "S", Parent, NC, ["11", "12"], pb_nc),
            sym!("HPB22", "Push Button NC (child)", PushButtons, "PB", "S", Child, NC, ["21", "22"], pb_nc),
            sym!("HPB21", "Push Button NO (child)", PushButtons, "PB", "S", Child, NO, ["23", "24"], pb_no),
            sym!("HPB12E", "Emergency Stop NC", PushButtons, "PB", "S", Parent, NC, ["11", "12"], estop),
            sym!("HSS11", "Selector Switch NO", SelectorSwitches, "SS", "S", Parent, NO, ["13", "14"], ss_no),
            sym!("HSS12", "Selector Switch NC", SelectorSwitches, "SS", "S", Parent, NC, ["11", "12"], ss_nc),
            sym!("HSS21", "Selector Switch NO (child)", SelectorSwitches, "SS", "S", Child, NO, ["23", "24"], ss_no),
            sym!("HSS22", "Selector Switch NC (child)", SelectorSwitches, "SS", "S", Child, NC, ["21", "22"], ss_nc),
            sym!("HLS11", "Limit Switch NO", LimitSwitches, "LS", "B", Parent, NO, ["13", "14"], ls_no),
            sym!("HLS12", "Limit Switch NC", LimitSwitches, "LS", "B", Parent, NC, ["11", "12"], ls_nc),
            sym!("HCR1", "Relay Coil", RelaysContacts, "CR", "K", Parent, None, ["A1", "A2"], coil),
            sym!("HCR21", "Relay Contact NO", RelaysContacts, "CR", "K", Child, NO, ["13", "14"], contact_no),
            sym!("HCR22", "Relay Contact NC", RelaysContacts, "CR", "K", Child, NC, ["11", "12"], contact_nc),
            sym!("HTD1", "Timer Coil (on delay)", Timers, "TD", "K", Parent, None, ["A1", "A2"], timer_coil),
            sym!("HTD21", "Timer Contact NO (timed close)", Timers, "TD", "K", Child, NO, ["17", "18"], td_no),
            sym!("HTD22", "Timer Contact NC (timed open)", Timers, "TD", "K", Child, NC, ["15", "16"], td_nc),
            sym!("HMS1", "Motor Starter Coil", MotorControl, "M", "Q", Parent, None, ["A1", "A2"], coil),
            sym!("HMS21", "Motor Starter Contact NO", MotorControl, "M", "Q", Child, NO, ["13", "14"], contact_no),
            sym!("HMS22", "Motor Starter Contact NC", MotorControl, "M", "Q", Child, NC, ["21", "22"], contact_nc),
            sym!("HOL1", "Overload Heater", MotorControl, "OL", "F", Parent, None, ["1", "2"], overload_heater),
            sym!("HOL22", "Overload Contact NC", MotorControl, "OL", "F", Child, NC, ["95", "96"], overload_contact),
            sym!("HMO1", "Motor", MotorControl, "MTR", "M", Parent, None, ["U", "V"], motor),
            sym!("HLT1", "Pilot Light", PilotLights, "LT", "P", Parent, None, ["X1", "X2"], pilot),
            sym!("HFU1", "Fuse", Protection, "FU", "F", Parent, None, ["1", "2"], fuse),
            sym!("HCB1", "Circuit Breaker", Protection, "CB", "Q", Parent, None, ["1", "2"], breaker),
            sym!("HAN1", "Horn / Buzzer", Miscellaneous, "AN", "P", Parent, None, ["1", "2"], horn),
            sym!("HRE1", "Resistor", Miscellaneous, "RES", "R", Parent, None, ["1", "2"], resistor),
            sym!("HDV1", "Generic Device", Miscellaneous, "DEV", "U", Parent, None, ["1", "2"], generic_device),
        ];
        for (name, title, draw) in [("HT0001", "Terminal (round)", terminal as fn() -> Vec<Prim>), ("HT0002", "Terminal (square)", terminal_square)] {
            v.push(Symbol {
                name,
                title,
                category: Category::Terminals,
                family_jic: "TB",
                family_iec: "X",
                role: Role::Parent,
                contact: None,
                passthrough: true,
                length: 2.0,
                pins: ["1", ""],
                draw,
            });
        }
        v
    })
}

fn ss_no() -> Vec<Prim> {
    selector(true)
}
fn ss_nc() -> Vec<Prim> {
    selector(false)
}
fn ls_no() -> Vec<Prim> {
    limit(true)
}
fn ls_nc() -> Vec<Prim> {
    limit(false)
}
fn td_no() -> Vec<Prim> {
    timed(true)
}
fn td_nc() -> Vec<Prim> {
    timed(false)
}

/// The symbol named `name` (either orientation's name) and whether that
/// name is the vertical form.
pub fn find(name: &str) -> Option<(&'static Symbol, bool)> {
    let upper = name.trim().to_ascii_uppercase();
    let (vertical, rest) = match upper.as_bytes().first() {
        Some(b'V') => (true, &upper[1..]),
        Some(b'H') => (false, &upper[1..]),
        _ => return None,
    };
    library().iter().find(|s| &s.name[1..] == rest).map(|s| (s, vertical))
}

/// The children a parent symbol's family uses: the contacts offered after a
/// coil or push button is placed.
pub fn children_of(parent: &Symbol) -> Vec<&'static Symbol> {
    library()
        .iter()
        .filter(|s| s.role == Role::Child && s.family_jic == parent.family_jic)
        .collect()
}

/// What a block's name says about it under AutoCAD Electrical's naming
/// convention, for blocks that are not in this library (symbols drawn in
/// AutoCAD Electrical and opened here).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockInfo {
    pub vertical: bool,
    pub role: Role,
    pub contact: Option<Contact>,
    /// A `0` third character: the wire number passes through (terminals).
    pub passthrough: bool,
    /// Characters 2–3, the family type (`CR`, `PB`, `T0`).
    pub type_code: String,
}

pub fn classify(block: &str) -> Option<BlockInfo> {
    if let Some((s, vertical)) = find(block) {
        return Some(BlockInfo { vertical, role: s.role, contact: s.contact, passthrough: s.passthrough, type_code: s.name[1..3].to_string() });
    }
    // Signal arrows (`HA?S*`, `HA?D*`) are not components.
    if crate::signals::signal_kind(block).is_some() {
        return None;
    }
    let c: Vec<char> = block.trim().to_ascii_uppercase().chars().collect();
    if c.len() < 4 || !(c[0] == 'H' || c[0] == 'V') || matches!(c[1], 'H' | 'V') {
        return None;
    }
    let role = if c[3] == '2' { Role::Child } else { Role::Parent };
    let contact = match c.get(4) {
        Some('1') => Some(Contact::No),
        Some('2') => Some(Contact::Nc),
        _ => None,
    };
    Some(BlockInfo { vertical: c[0] == 'V', role, contact, passthrough: c[2] == '0', type_code: c[1..3].iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_horizontal() {
        let lib = library();
        for (i, s) in lib.iter().enumerate() {
            assert!(s.name.starts_with('H'), "{}", s.name);
            assert!(lib[i + 1..].iter().all(|o| o.name != s.name), "{}", s.name);
        }
    }

    #[test]
    fn vertical_lookup() {
        let (s, v) = find("vcr22").unwrap();
        assert_eq!(s.name, "HCR22");
        assert!(v);
        let o = s.oriented(true);
        assert_eq!(o.block, "VCR22");
        assert_eq!(o.pins[1], p(0.0, -10.0));
        assert!(find("XCR1").is_none());
    }

    /// No visible text of a symbol runs over its drawing.
    #[test]
    fn texts_stay_off_the_drawing() {
        for s in library() {
            for vertical in [false, true] {
                let o = s.oriented(vertical);
                for a in o.attrs.iter().filter(|a| a.visible) {
                    let sample = if a.default.is_empty() { "K100" } else { a.default.as_str() };
                    let r = text_box(a.at, a.h, sample, a.align);
                    // Pins and texts at the leads may touch the wire axis.
                    let body: Vec<Prim> = o.prims.iter().filter(|q| !matches!(q, Prim::Line { a: x, b: y } if (x.y == 0.0 && y.y == 0.0) || (x.x == 0.0 && y.x == 0.0))).cloned().collect();
                    let r = if a.tag.starts_with("TERM") { r } else { Rect { y0: r.y0 + 0.2, y1: r.y1 - 0.2, ..r } };
                    assert!(clear(&body, r), "{} {}: {} at {:?}", o.block, if vertical { "V" } else { "H" }, a.tag, a.at);
                }
                // Connection points are left-aligned so readers keep them put.
                assert!(o.attrs.iter().filter(|a| a.tag.starts_with('X') && a.tag.contains("TERM")).all(|a| a.align == HAlign::Left && !a.visible));
            }
        }
    }

    #[test]
    fn motor_texts_clear_the_circle() {
        let (s, _) = find("HMO1").unwrap();
        let o = s.oriented(false);
        let at = |t: &str| o.attrs.iter().find(|a| a.tag == t).unwrap().at;
        assert!(at("TERM01").y >= 4.5, "{:?}", at("TERM01"));
        assert!(at("TAG1").y >= at("TERM01").y + PIN_H);
        assert!(at("DESC1").y + SMALL_H <= -4.5);
    }

    #[test]
    fn children_take_tag2() {
        let (s, _) = find("HCR21").unwrap();
        assert_eq!(s.tag_attr(), "TAG2");
        assert!(s.oriented(false).attrs.iter().any(|a| a.tag == "TAG2"));
        let (coil, _) = find("HCR1").unwrap();
        assert_eq!(children_of(coil).len(), 2);
    }

    #[test]
    fn classify_acade_names() {
        let i = classify("VCR22T").unwrap();
        assert!(i.vertical);
        assert_eq!(i.role, Role::Child);
        assert_eq!(i.contact, Some(Contact::Nc));
        assert!(classify("HT0005").unwrap().passthrough);
        assert!(classify("WD_M").is_none());
        assert!(classify("HHX1").is_none());
    }

    #[test]
    fn vertical_geometry_runs_downwards() {
        let (s, _) = find("HPB11").unwrap();
        let o = s.oriented(true);
        // The left lead (0,0)-(3,0) becomes (0,0)-(0,-3).
        assert!(o.prims.contains(&Prim::line(0.0, 0.0, 0.0, -3.0)));
    }
}
