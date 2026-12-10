//! The schematic as the engine sees it — components, wires and ladders read
//! from the drawing by the host — and what is derived from it: wire
//! networks, wire numbers, tee dots and the line reference of everything.

use std::collections::HashSet;

use crate::geom::{on_segment, seg_dist, P2};
use crate::ladder::{line_ref, Ladder};
use crate::settings::{Settings, WireMode, WirePlacement};
use crate::symbols::{Contact, Role};

/// Connection tolerance in drawing units.
pub const TOL: f64 = 1e-3;

/// A placed component (one symbol insert).
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    /// The insert's handle.
    pub key: u64,
    /// Block / library name (`HCR1`, `VPB11`).
    pub symbol: String,
    pub family: String,
    pub role: Role,
    pub contact: Option<Contact>,
    pub passthrough: bool,
    /// `TAG1`, or for a child the parent's tag in `TAG2`.
    pub tag: String,
    pub at: P2,
    /// Connection points in drawing coordinates.
    pub pins: Vec<P2>,
    /// `TERM01`, `TERM02`, ...
    pub pin_numbers: Vec<String>,
    pub desc: [String; 3],
    pub mfg: String,
    pub cat: String,
    pub loc: String,
    pub inst: String,
    pub rating: String,
    /// Current `XREF` attribute text.
    pub xref: String,
    /// Terminal strip (`TAGSTRIP`) of a terminal.
    pub strip: String,
}

impl Component {
    pub fn is_terminal(&self) -> bool {
        self.passthrough
    }

    /// `TAG:PIN`, how reports name one end of a connection.
    pub fn pin_name(&self, pin: usize) -> String {
        let tag = if self.is_terminal() && !self.strip.is_empty() { format!("{}:{}", self.strip, self.pin_numbers.first().cloned().unwrap_or_default()) } else { self.tag.clone() };
        match self.pin_numbers.get(pin).filter(|n| !n.is_empty() && !self.is_terminal()) {
            Some(n) => format!("{tag}:{n}"),
            None => tag,
        }
    }
}

/// One wire segment (a line on a wire layer).
#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    pub key: u64,
    pub a: P2,
    pub b: P2,
    /// A ladder rail, part of the bus networks.
    pub rail: bool,
    /// A wire number the user pinned (`EL_WIRENO FIX`).
    pub fixed: Option<String>,
    /// The unpinned wire number drawn on this wire, if any: new-only
    /// numbering keeps it and the reports list it until a renumber.
    pub label: Option<String>,
    pub layer: String,
}

/// A set of wires that are one potential, and the component pins on it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Network {
    pub wires: Vec<usize>,
    /// `(component index, pin index)`.
    pub pins: Vec<(usize, usize)>,
}

/// Everything the engine knows about one drawing.
#[derive(Debug, Clone, Default)]
pub struct Schematic {
    pub settings: Settings,
    pub ladders: Vec<Ladder>,
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    /// Signal links (source arrow point, destination arrow point): the
    /// wires at both ends are one network, so the destination carries the
    /// source's wire number (see [`crate::signals`]).
    pub links: Vec<(P2, P2)>,
}

/// Union-find of the pairwise reference build.
#[cfg(test)]
struct Dsu(Vec<usize>);

#[cfg(test)]
impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu((0..n).collect())
    }
    fn find(&mut self, x: usize) -> usize {
        let mut r = x;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut c = x;
        while self.0[c] != r {
            let next = self.0[c];
            self.0[c] = r;
            c = next;
        }
        r
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[ra.max(rb)] = ra.min(rb);
        }
    }
}

impl Schematic {
    /// The line reference of a point (none off every ladder).
    pub fn line_ref(&self, pt: P2) -> Option<u32> {
        line_ref(&self.ladders, pt)
    }

    /// The line reference of a component: its first pin's, else its
    /// insertion point's.
    pub fn component_ref(&self, c: &Component) -> Option<u32> {
        c.pins.iter().chain(std::iter::once(&c.at)).find_map(|q| self.line_ref(*q))
    }

    /// The wires a point touches (ends or anywhere along them).
    pub fn wires_at(&self, pt: P2) -> Vec<usize> {
        self.wires.iter().enumerate().filter(|(_, w)| on_segment(pt, w.a, w.b, TOL)).map(|(i, _)| i).collect()
    }

    /// The wire networks: wires joined end-to-wire, plus the component pins
    /// on them. Pass-through components (terminals) join the networks on
    /// both their sides. Ladder rails are networks of their own: a rung
    /// ending on a rail is not joined to it (nor, through it, to every other
    /// rung), so each rung's runs between components are separate networks.
    ///
    /// Networks come in the order of their lowest wire index, each with its
    /// wires ascending and its pins in component order. Built through the
    /// spatial index of [`crate::connectivity`]; to follow edits without
    /// rebuilding, keep a [`crate::connectivity::LiveSchematic`].
    pub fn networks(&self) -> Vec<Network> {
        crate::connectivity::Connectivity::build(self).networks(self)
    }

    /// [`Schematic::networks`] by testing every pair of wires: the
    /// reference the indexed and incremental builds are checked against.
    #[cfg(test)]
    pub(crate) fn networks_reference(&self) -> Vec<Network> {
        let n = self.wires.len();
        let mut dsu = Dsu::new(n);
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (wi, wj) = (&self.wires[i], &self.wires[j]);
                if wi.rail != wj.rail {
                    continue;
                }
                if on_segment(wi.a, wj.a, wj.b, TOL) || on_segment(wi.b, wj.a, wj.b, TOL) {
                    dsu.union(i, j);
                }
            }
        }
        let mut pin_wires: Vec<Vec<Vec<usize>>> = Vec::with_capacity(self.components.len());
        for c in &self.components {
            let per_pin: Vec<Vec<usize>> = c.pins.iter().map(|q| self.wires_at(*q)).collect();
            if c.passthrough {
                let all: Vec<usize> = per_pin.iter().flatten().copied().filter(|w| !self.wires[*w].rail).collect();
                for w in all.windows(2) {
                    dsu.union(w[0], w[1]);
                }
            }
            pin_wires.push(per_pin);
        }
        // Signal arrows: a destination continues its source's network.
        for (a, b) in &self.links {
            let joined: Vec<usize> = self.wires_at(*a).into_iter().chain(self.wires_at(*b)).filter(|w| !self.wires[*w].rail).collect();
            for w in joined.windows(2) {
                dsu.union(w[0], w[1]);
            }
        }
        let mut roots: Vec<usize> = Vec::new();
        let mut nets: Vec<Network> = Vec::new();
        for w in 0..n {
            let r = dsu.find(w);
            let k = match roots.iter().position(|x| *x == r) {
                Some(k) => k,
                None => {
                    roots.push(r);
                    nets.push(Network::default());
                    roots.len() - 1
                }
            };
            nets[k].wires.push(w);
        }
        for (ci, per_pin) in pin_wires.iter().enumerate() {
            for (pi, ws) in per_pin.iter().enumerate() {
                // A pin on a rung end that meets a rail belongs to the rung.
                if let Some(w) = ws.iter().find(|w| !self.wires[**w].rail).or(ws.first()) {
                    let r = dsu.find(*w);
                    if let Some(k) = roots.iter().position(|x| *x == r) {
                        if !nets[k].pins.contains(&(ci, pi)) {
                            nets[k].pins.push((ci, pi));
                        }
                    }
                }
            }
        }
        nets
    }

    /// The point a network is numbered from: the wire end with the lowest
    /// line reference, then leftmost; topmost-leftmost off the ladders.
    pub fn anchor(&self, net: &Network) -> (Option<u32>, P2) {
        let mut best: Option<(Option<u32>, P2)> = None;
        for &w in &net.wires {
            let wire = &self.wires[w];
            for q in [wire.a, wire.b] {
                let r = self.line_ref(q);
                let better = match &best {
                    None => true,
                    Some((br, bq)) => match (r, br) {
                        (Some(a), Some(b)) => (a, q.x) < (*b, bq.x),
                        (Some(_), None) => true,
                        (None, Some(_)) => false,
                        (None, None) => (-q.y, q.x) < (-bq.y, bq.x),
                    },
                };
                if better {
                    best = Some((r, q));
                }
            }
        }
        best.unwrap_or((None, P2 { x: 0.0, y: 0.0 }))
    }

    /// Whether a network takes a wire number: not a ladder rail (a power
    /// bus), nor a wire touching only rails without any component pin (an
    /// empty rung).
    pub fn numbered(&self, net: &Network) -> bool {
        if net.wires.is_empty() || net.wires.iter().all(|w| self.wires[*w].rail) {
            return false;
        }
        if net.pins.is_empty() {
            let on_rail = |q: P2| self.wires.iter().any(|r| r.rail && on_segment(q, r.a, r.b, TOL));
            if net.wires.iter().any(|w| on_rail(self.wires[*w].a) || on_rail(self.wires[*w].b)) {
                return false;
            }
        }
        true
    }

    /// A wire number for every network (`None` for one without wires, a
    /// rail or an empty rung; see [`Schematic::numbered`]): what numbering
    /// every wire afresh gives. Pinned numbers are kept and never reused;
    /// unpinned numbers already drawn are replaced.
    pub fn wire_numbers(&self, nets: &[Network]) -> Vec<Option<String>> {
        self.assign_wire_numbers(nets, false)
    }

    /// The wire number each network carries now: its pinned number, else
    /// the unpinned one drawn on it, else the number new-only numbering
    /// gives it, never one already drawn on another network. This is what
    /// the drawing shows and the reports list.
    pub fn current_wire_numbers(&self, nets: &[Network]) -> Vec<Option<String>> {
        self.assign_wire_numbers(nets, true)
    }

    fn assign_wire_numbers(&self, nets: &[Network], keep_drawn: bool) -> Vec<Option<String>> {
        let s = &self.settings;
        let mut taken: HashSet<String> = HashSet::new();
        let mut out: Vec<Option<String>> = vec![None; nets.len()];
        for (k, net) in nets.iter().enumerate() {
            if let Some(f) = net.wires.iter().find_map(|w| self.wires[*w].fixed.clone()) {
                taken.insert(f.to_ascii_uppercase());
                out[k] = Some(f);
            }
        }
        if keep_drawn {
            for (k, net) in nets.iter().enumerate() {
                if out[k].is_some() {
                    continue;
                }
                if let Some(l) = net.wires.iter().find_map(|w| self.wires[*w].label.clone()) {
                    taken.insert(l.to_ascii_uppercase());
                    out[k] = Some(l);
                }
            }
        }
        let mut order: Vec<usize> = (0..nets.len()).filter(|k| out[*k].is_none() && self.numbered(&nets[*k])).collect();
        let anchors: Vec<(Option<u32>, P2)> = nets.iter().map(|n| self.anchor(n)).collect();
        order.sort_by(|a, b| {
            let (ra, pa) = anchors[*a];
            let (rb, pb) = anchors[*b];
            ra.unwrap_or(u32::MAX).cmp(&rb.unwrap_or(u32::MAX)).then((-pa.y).total_cmp(&-pb.y)).then(pa.x.total_cmp(&pb.x))
        });
        let mut counter = s.wire_start;
        for k in order {
            let fmt = |num: &str| s.expand(&s.wire_format, "", num);
            let mut chosen = None;
            if let (WireMode::LineRef, Some(r)) = (s.wire_mode, anchors[k].0) {
                let plain = fmt(&r.to_string());
                if !taken.contains(&plain.to_ascii_uppercase()) {
                    chosen = Some(plain);
                } else {
                    chosen = s.wire_suffixes.iter().map(|x| fmt(&format!("{r}{x}"))).find(|t| !taken.contains(&t.to_ascii_uppercase()));
                }
            }
            let number = chosen.unwrap_or_else(|| loop {
                let t = fmt(&counter.to_string());
                counter += s.wire_increment;
                if !taken.contains(&t.to_ascii_uppercase()) {
                    break t;
                }
            });
            taken.insert(number.to_ascii_uppercase());
            out[k] = Some(number);
        }
        out
    }

    /// Where a network's number is written: on its longest horizontal
    /// non-rail wire, else its longest wire. Returns the text position, the
    /// rotation (degrees) and the wire it labels.
    pub fn label_spot(&self, net: &Network) -> Option<(P2, f64, usize)> {
        let len = |w: &Wire| w.a.dist(w.b);
        let horizontal = |w: &Wire| (w.a.y - w.b.y).abs() <= TOL;
        let pick = net
            .wires
            .iter()
            .copied()
            .filter(|w| !self.wires[*w].rail && horizontal(&self.wires[*w]))
            .max_by(|a, b| len(&self.wires[*a]).total_cmp(&len(&self.wires[*b])))
            .or_else(|| net.wires.iter().copied().filter(|w| !self.wires[*w].rail).max_by(|a, b| len(&self.wires[*a]).total_cmp(&len(&self.wires[*b]))))
            .or_else(|| net.wires.first().copied())?;
        let w = &self.wires[pick];
        let mid = P2 { x: (w.a.x + w.b.x) / 2.0, y: (w.a.y + w.b.y) / 2.0 };
        let h = self.settings.text_height;
        let off = match self.settings.wire_placement {
            WirePlacement::Above => h * 0.4,
            WirePlacement::InLine => -h / 2.0,
            WirePlacement::Below => -h * 1.4,
        };
        if horizontal(w) {
            Some((P2 { x: mid.x, y: mid.y + off }, 0.0, pick))
        } else {
            // A vertical wire reads its number upright, to its left.
            Some((P2 { x: mid.x - h * 0.4, y: mid.y }, 90.0, pick))
        }
    }

    /// Points where three or more wire arms meet (tee connections), where
    /// a connection dot is drawn.
    pub fn tee_points(&self) -> Vec<P2> {
        let mut out: Vec<P2> = Vec::new();
        for w in &self.wires {
            for q in [w.a, w.b] {
                if out.iter().any(|d| d.approx(q, TOL)) {
                    continue;
                }
                let mut arms = 0;
                for o in &self.wires {
                    if o.a.approx(q, TOL) || o.b.approx(q, TOL) {
                        arms += 1;
                    } else if on_segment(q, o.a, o.b, TOL) {
                        arms += 2;
                    }
                }
                if arms >= 3 {
                    out.push(q);
                }
            }
        }
        out
    }

    /// Wire ends that touch nothing: no other wire, no pin, no rail.
    pub fn dangling_ends(&self) -> Vec<(usize, P2)> {
        let mut out = Vec::new();
        for (i, w) in self.wires.iter().enumerate() {
            if w.rail {
                continue;
            }
            for q in [w.a, w.b] {
                let wire_hit = self.wires.iter().enumerate().any(|(j, o)| j != i && on_segment(q, o.a, o.b, TOL));
                let pin_hit = self.components.iter().any(|c| c.pins.iter().any(|pp| pp.approx(q, TOL)));
                let link_hit = self.links.iter().any(|(a, b)| a.approx(q, TOL) || b.approx(q, TOL));
                if !wire_hit && !pin_hit && !link_hit {
                    out.push((i, q));
                }
            }
        }
        out
    }

    /// Index of the wire nearest to `pt` within `tol`.
    pub fn wire_near(&self, pt: P2, tol: f64) -> Option<usize> {
        self.wires
            .iter()
            .enumerate()
            .map(|(i, w)| (i, seg_dist(pt, w.a, w.b).0))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// Split segment `a`–`b` around the span `[p1, p2]` lying on it (a
/// component dropped onto a wire): the pieces left outside the span, in
/// order from `a`. Pieces shorter than the tolerance are dropped.
pub fn split_around(a: P2, b: P2, p1: P2, p2: P2) -> Vec<(P2, P2)> {
    let (_, t1) = seg_dist(p1, a, b);
    let (_, t2) = seg_dist(p2, a, b);
    let (t1, t2) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
    let at = |t: f64| P2 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
    let mut out = Vec::new();
    if at(t1).dist(a) > TOL {
        out.push((a, at(t1)));
    }
    if at(t2).dist(b) > TOL {
        out.push((at(t2), b));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::p;

    fn wire(key: u64, ax: f64, ay: f64, bx: f64, by: f64) -> Wire {
        Wire { key, a: p(ax, ay), b: p(bx, by), rail: false, fixed: None, label: None, layer: "WIRES".into() }
    }

    fn comp(key: u64, tag: &str, pins: [P2; 2], pass: bool) -> Component {
        Component {
            key,
            symbol: "HCR1".into(),
            family: "K".into(),
            role: Role::Parent,
            contact: None,
            passthrough: pass,
            tag: tag.into(),
            at: pins[0],
            pins: pins.to_vec(),
            pin_numbers: vec!["A1".into(), "A2".into()],
            desc: Default::default(),
            mfg: String::new(),
            cat: String::new(),
            loc: String::new(),
            inst: String::new(),
            rating: String::new(),
            xref: String::new(),
            strip: String::new(),
        }
    }

    fn ladder() -> Ladder {
        Ladder { origin: p(0.0, 100.0), width: 100.0, spacing: 10.0, rungs: 5, first_ref: 100, increment: 1, show_refs: true, draw_rungs: false, phases: 1 }
    }

    #[test]
    fn tees_join_and_crossings_do_not() {
        let s = Schematic {
            wires: vec![
                wire(1, 0.0, 100.0, 40.0, 100.0),
                wire(2, 20.0, 100.0, 20.0, 90.0), // tee onto wire 1
                wire(3, 10.0, 95.0, 30.0, 95.0),  // crosses wire 2
            ],
            ..Default::default()
        };
        let nets = s.networks();
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].wires, vec![0, 1]);
        assert_eq!(s.tee_points(), vec![p(20.0, 100.0)]);
    }

    #[test]
    fn a_component_separates_and_a_terminal_joins() {
        let mut s = Schematic {
            wires: vec![wire(1, 0.0, 100.0, 40.0, 100.0), wire(2, 50.0, 100.0, 100.0, 100.0)],
            components: vec![comp(9, "K100", [p(40.0, 100.0), p(50.0, 100.0)], false)],
            ladders: vec![ladder()],
            ..Default::default()
        };
        let nets = s.networks();
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].pins, vec![(0, 0)]);
        assert_eq!(s.wire_numbers(&nets), vec![Some("100".into()), Some("100A".into())]);
        s.components[0].passthrough = true;
        assert_eq!(s.networks().len(), 1);
    }

    #[test]
    fn sequential_numbers_skip_fixed_ones() {
        let mut s = Schematic {
            wires: vec![wire(1, 0.0, 100.0, 10.0, 100.0), wire(2, 0.0, 90.0, 10.0, 90.0), wire(3, 0.0, 80.0, 10.0, 80.0)],
            ..Default::default()
        };
        s.settings.set("WIRE_MODE", "S").unwrap();
        s.wires[2].fixed = Some("2".into());
        let nets = s.networks();
        assert_eq!(s.wire_numbers(&nets), vec![Some("1".into()), Some("3".into()), Some("2".into())]);
    }

    #[test]
    fn current_numbers_keep_drawn_ones_and_never_reuse_them() {
        let mut s = Schematic {
            wires: vec![wire(1, 0.0, 100.0, 10.0, 100.0), wire(2, 0.0, 90.0, 10.0, 90.0), wire(3, 0.0, 80.0, 10.0, 80.0)],
            ..Default::default()
        };
        s.settings.set("WIRE_MODE", "S").unwrap();
        // The lowest network was numbered 1 before the others were drawn.
        s.wires[2].label = Some("1".into());
        s.wires[1].fixed = Some("2".into());
        let nets = s.networks();
        assert_eq!(s.current_wire_numbers(&nets), vec![Some("3".into()), Some("2".into()), Some("1".into())]);
        // Numbering afresh replaces the unpinned number and keeps the pinned one.
        assert_eq!(s.wire_numbers(&nets), vec![Some("1".into()), Some("2".into()), Some("3".into())]);
    }

    fn rail(key: u64, x: f64) -> Wire {
        Wire { rail: true, ..wire(key, x, 100.0, x, 60.0) }
    }

    #[test]
    fn rails_do_not_join_rungs() {
        // Rails at x=0 and x=100; rung 100 holds a component, rung 103 is
        // empty.
        let s = Schematic {
            wires: vec![
                rail(1, 0.0),
                rail(2, 100.0),
                wire(3, 0.0, 70.0, 100.0, 70.0),
                wire(4, 0.0, 100.0, 40.0, 100.0),
                wire(5, 50.0, 100.0, 100.0, 100.0),
            ],
            components: vec![comp(9, "K100", [p(40.0, 100.0), p(50.0, 100.0)], false)],
            ladders: vec![ladder()],
            ..Default::default()
        };
        let nets = s.networks();
        assert_eq!(nets.len(), 5, "{nets:?}");
        let numbers = s.wire_numbers(&nets);
        let of = |w: usize| numbers[nets.iter().position(|n| n.wires.contains(&w)).unwrap()].clone();
        assert_eq!(of(0), None, "a rail");
        assert_eq!(of(1), None, "a rail");
        assert_eq!(of(2), None, "an empty rung");
        assert_eq!(of(3).as_deref(), Some("100"));
        assert_eq!(of(4).as_deref(), Some("100A"));
        // Rung ends on the rails are connected; nothing dangles.
        assert!(s.dangling_ends().is_empty());
        let spot = s.label_spot(&nets[nets.iter().position(|n| n.wires.contains(&3)).unwrap()]).unwrap();
        assert_eq!(spot.2, 3);
    }

    #[test]
    fn a_signal_link_joins_two_networks() {
        let mut s = Schematic {
            wires: vec![wire(1, 0.0, 100.0, 40.0, 100.0), wire(2, 0.0, 80.0, 40.0, 80.0)],
            components: vec![comp(9, "K100", [p(0.0, 100.0), p(-10.0, 100.0)], false)],
            ladders: vec![ladder()],
            ..Default::default()
        };
        assert_eq!(s.networks().len(), 2);
        assert_eq!(s.dangling_ends().len(), 3);
        s.links.push((p(40.0, 100.0), p(40.0, 80.0)));
        let nets = s.networks();
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].wires, vec![0, 1]);
        // The destination's wire carries the source's number (line 100).
        assert_eq!(s.wire_numbers(&nets), vec![Some("100".into())]);
        assert_eq!(s.dangling_ends().len(), 1);
    }

    #[test]
    fn dangling_ends_are_found() {
        let s = Schematic { wires: vec![wire(1, 0.0, 0.0, 10.0, 0.0)], ..Default::default() };
        assert_eq!(s.dangling_ends().len(), 2);
    }

    #[test]
    fn split_a_wire_around_a_symbol() {
        let parts = split_around(p(0.0, 0.0), p(100.0, 0.0), p(40.0, 0.0), p(50.0, 0.0));
        assert_eq!(parts, vec![(p(0.0, 0.0), p(40.0, 0.0)), (p(50.0, 0.0), p(100.0, 0.0))]);
        assert!(split_around(p(0.0, 0.0), p(10.0, 0.0), p(0.0, 0.0), p(10.0, 0.0)).is_empty());
    }
}
