//! Signal source/destination arrows and multi-wire buses (AESOURCE,
//! AEDESTINATION, AEMULTIBUS).
//!
//! As in AutoCAD Electrical, a **source** arrow sits on a wire end of one
//! network and **destination** arrows with the same `SIGCODE` sit on wire
//! ends of other networks: the conductor continues there and the
//! destination network takes the source's wire number. A source may feed
//! many destinations; a destination links to one source. Each arrow's
//! `XREF` names the line reference of its partner(s).
//!
//! Blocks are named `HA1S<d>` (source) and `HA1D<d>` (destination), the
//! `HA?S*` / `HA?D*` families, where `<d>` is the side the wire comes from
//! (`1` right, `2` top, `4` left, `8` bottom, as connection-point tags).

use crate::geom::{p, seg_dist, HAlign, Prim, P2};
use crate::model::{Schematic, Wire, TOL};
use crate::symbols::{AttrDef, Oriented, SMALL_H, TAG_H};

/// Longest signal code AutoCAD Electrical accepts.
pub const MAX_CODE: usize = 32;

/// Which end of a signal an arrow is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    Source,
    Destination,
}

impl SignalKind {
    pub fn title(self) -> &'static str {
        match self {
            SignalKind::Source => "Source",
            SignalKind::Destination => "Destination",
        }
    }
    fn letter(self) -> char {
        match self {
            SignalKind::Source => 'S',
            SignalKind::Destination => 'D',
        }
    }
}

/// The kind of a signal arrow block (`HA?S*`, `HA?D*`, also `VA?…`).
pub fn signal_kind(block: &str) -> Option<SignalKind> {
    let c: Vec<char> = block.trim().to_ascii_uppercase().chars().collect();
    if c.len() < 4 || !matches!(c[0], 'H' | 'V') || c[1] != 'A' || !c[2].is_ascii_digit() {
        return None;
    }
    match c[3] {
        'S' => Some(SignalKind::Source),
        'D' => Some(SignalKind::Destination),
        _ => None,
    }
}

/// The side digit of the wire at `end`, whose other end is `other`: the
/// side of the arrow the wire comes from (`1` right, `2` top, `4` left,
/// `8` bottom).
pub fn side_of(end: P2, other: P2) -> u8 {
    let d = other.sub(end);
    if d.x.abs() >= d.y.abs() {
        if d.x <= 0.0 {
            4
        } else {
            1
        }
    } else if d.y > 0.0 {
        2
    } else {
        8
    }
}

/// The block name of an arrow.
pub fn block_name(kind: SignalKind, side: u8) -> String {
    format!("HA1{}{}", kind.letter(), side)
}

/// Unit vector the arrow points away from its wire, for a side digit.
fn outward(side: u8) -> P2 {
    match side {
        1 => p(-1.0, 0.0),
        2 => p(0.0, -1.0),
        8 => p(0.0, 1.0),
        _ => p(1.0, 0.0),
    }
}

/// Arrow length from the connection point to its far end.
pub const ARROW_LEN: f64 = 5.5;

/// The arrow's outline for a wire on the left, pointing right.
fn base_prims(kind: SignalKind) -> Vec<Prim> {
    let lead = Prim::line(0.0, 0.0, 1.5, 0.0);
    let body = match kind {
        // Points away from the wire: the signal leaves.
        SignalKind::Source => vec![p(1.5, -1.5), p(4.0, -1.5), p(ARROW_LEN, 0.0), p(4.0, 1.5), p(1.5, 1.5)],
        // Points into the wire: the signal arrives.
        SignalKind::Destination => vec![p(1.5, 0.0), p(3.0, 1.5), p(ARROW_LEN, 1.5), p(ARROW_LEN, -1.5), p(3.0, -1.5)],
    };
    vec![lead, Prim::Poly { pts: body, filled: false }]
}

/// The arrow block for a wire coming from `side`: geometry and attribute
/// definitions relative to the connection point (the insertion point).
pub fn arrow(kind: SignalKind, side: u8) -> Oriented {
    let dir = outward(side);
    let deg = dir.y.atan2(dir.x).to_degrees();
    let prims = base_prims(kind).iter().map(|q| q.transformed(deg, 1.0, p(0.0, 0.0), true)).collect();
    let vis = |tag: &str, at: P2, h: f64, align: HAlign| AttrDef { tag: tag.into(), at, h, align, visible: true, default: String::new() };
    let step = SMALL_H * 1.35;
    let mut attrs = Vec::new();
    if dir.y == 0.0 {
        // Texts beyond the tip, description above, wire number under.
        let x = dir.x * (ARROW_LEN + 1.0);
        let align = if dir.x > 0.0 { HAlign::Left } else { HAlign::Right };
        let mid = dir.x * ARROW_LEN / 2.0;
        attrs.push(vis("SIGCODE", p(x, -TAG_H / 2.0), TAG_H, align));
        attrs.push(vis("XREF", p(x, -TAG_H / 2.0 - step), SMALL_H, align));
        attrs.push(vis("DESC1", p(mid, 2.2), SMALL_H, HAlign::Center));
        attrs.push(vis("WIRENO", p(mid, -2.2 - SMALL_H), SMALL_H, HAlign::Center));
    } else {
        // Texts to the right of the arrow, reading upright.
        let y = dir.y * ARROW_LEN;
        attrs.push(vis("SIGCODE", p(2.5, y - TAG_H / 2.0), TAG_H, HAlign::Left));
        attrs.push(vis("XREF", p(2.5, y - TAG_H / 2.0 - step), SMALL_H, HAlign::Left));
        attrs.push(vis("DESC1", p(2.5, y - TAG_H / 2.0 - 2.0 * step), SMALL_H, HAlign::Left));
        attrs.push(vis("WIRENO", p(-1.0, dir.y * 1.5), SMALL_H, HAlign::Right));
    }
    attrs.push(AttrDef { tag: format!("X{side}TERM01"), at: p(0.0, 0.0), h: SMALL_H * 0.5, align: HAlign::Left, visible: false, default: String::new() });
    Oriented { block: block_name(kind, side), vertical: dir.y != 0.0, prims, pins: [p(0.0, 0.0), p(0.0, 0.0)], attrs }
}

/// A signal arrow read from the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrow {
    /// The insert's handle.
    pub key: u64,
    pub kind: SignalKind,
    pub code: String,
    /// Connection point (on the wire end).
    pub at: P2,
    pub desc: String,
    pub xref: String,
    pub wireno: String,
}

fn same(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && a.trim().eq_ignore_ascii_case(b.trim())
}

/// The source a destination links to: the first source of its code.
pub fn source_of<'a>(arrows: &'a [Arrow], dest: &Arrow) -> Option<&'a Arrow> {
    arrows.iter().find(|a| a.kind == SignalKind::Source && same(&a.code, &dest.code))
}

/// The schematic links (source point, destination point) of the arrows.
pub fn links(arrows: &[Arrow]) -> Vec<(P2, P2)> {
    arrows
        .iter()
        .filter(|d| d.kind == SignalKind::Destination)
        .filter_map(|d| source_of(arrows, d).map(|s| (s.at, d.at)))
        .collect()
}

/// The `XREF` text of every arrow, by index: a source lists its
/// destinations' line references (`to 105,112`), a destination its
/// source's (`from 101`). Unmatched arrows get an empty text.
pub fn xref_texts(arrows: &[Arrow], s: &Schematic) -> Vec<String> {
    let fmt = |q: P2| match s.line_ref(q) {
        Some(r) => s.settings.xref_format.replace("%N", &r.to_string()).replace("%S", &s.settings.sheet),
        None => "?".into(),
    };
    arrows
        .iter()
        .map(|a| match a.kind {
            SignalKind::Source => {
                let mut dests: Vec<&Arrow> = arrows.iter().filter(|d| d.kind == SignalKind::Destination && same(&d.code, &a.code)).collect();
                dests.sort_by(|x, y| s.line_ref(x.at).unwrap_or(u32::MAX).cmp(&s.line_ref(y.at).unwrap_or(u32::MAX)).then(x.at.x.total_cmp(&y.at.x)));
                if dests.is_empty() {
                    String::new()
                } else {
                    format!("to {}", dests.iter().map(|d| fmt(d.at)).collect::<Vec<_>>().join(","))
                }
            }
            SignalKind::Destination => source_of(arrows, a).map(|src| format!("from {}", fmt(src.at))).unwrap_or_default(),
        })
        .collect()
}

/// The next free signal code (`SIG1`, `SIG2`, ...).
pub fn next_code(arrows: &[Arrow]) -> String {
    (1..).map(|n| format!("SIG{n}")).find(|c| !arrows.iter().any(|a| same(&a.code, c))).unwrap_or_default()
}

/// Source codes no destination uses yet, in drawing order.
pub fn unmatched_sources(arrows: &[Arrow]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in arrows.iter().filter(|a| a.kind == SignalKind::Source) {
        let used = arrows.iter().any(|d| d.kind == SignalKind::Destination && same(&d.code, &s.code));
        if !used && !s.code.trim().is_empty() && !out.iter().any(|c| same(c, &s.code)) {
            out.push(s.code.trim().to_string());
        }
    }
    out
}

/// Whether a source with `code` exists already.
pub fn source_exists(arrows: &[Arrow], code: &str) -> bool {
    arrows.iter().any(|a| a.kind == SignalKind::Source && same(&a.code, code))
}

/// The wire end an arrow picked at `q` goes on: the nearer end of the
/// nearest non-rail wire within `tol`, with the side digit its wire comes
/// from.
pub fn wire_end(wires: &[Wire], q: P2, tol: f64) -> Option<(P2, u8)> {
    let w = wires
        .iter()
        .filter(|w| !w.rail && w.a.dist(w.b) > TOL)
        .map(|w| (seg_dist(q, w.a, w.b).0, w))
        .filter(|(d, _)| *d <= tol)
        .min_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let (end, other) = if q.dist(w.a) <= q.dist(w.b) { (w.a, w.b) } else { (w.b, w.a) };
    Some((end, side_of(end, other)))
}

// ── Multiple wire bus ────────────────────────────────────────────────────

/// The start points of an `n`-wire bus picked at `start`, heading for
/// `toward`: stacked downwards when the bus first runs across, to the right
/// when it first runs up or down.
pub fn bus_starts(start: P2, toward: P2, n: usize, spacing: f64) -> Vec<P2> {
    let d = toward.sub(start);
    (0..n.max(1))
        .map(|k| {
            let o = k as f64 * spacing;
            if d.x.abs() >= d.y.abs() {
                p(start.x, start.y - o)
            } else {
                p(start.x + o, start.y)
            }
        })
        .collect()
}

fn sign(v: f64) -> f64 {
    if v < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// One orthogonal run of a bus whose wires start at `starts` (stacked on
/// one vertical or horizontal line, wire 0 first) and whose wire 0 ends at
/// `to`. Each wire runs across its stacking line, then turns towards `to`;
/// the corners nest so no two wires cross. Returns the segments and the
/// end of each wire (the starts of the next run).
pub fn bus_run(starts: &[P2], to: P2) -> (Vec<(P2, P2)>, Vec<P2>) {
    let Some(&s0) = starts.first() else { return (Vec::new(), Vec::new()) };
    let stacked_vertically = if starts.len() > 1 {
        starts.iter().all(|q| (q.x - s0.x).abs() <= TOL)
    } else {
        let d = to.sub(s0);
        d.x.abs() >= d.y.abs()
    };
    let mut segs = Vec::new();
    let mut ends = Vec::new();
    let push = |a: P2, b: P2, segs: &mut Vec<(P2, P2)>| {
        if a.dist(b) > TOL {
            segs.push((a, b));
        }
    };
    if stacked_vertically {
        // Across first, then up or down.
        let sx = sign(to.x - s0.x);
        let straight = (to.y - s0.y).abs() <= TOL;
        let sy = sign(to.y - s0.y);
        for q in starts {
            let off = q.y - s0.y;
            if straight {
                let e = p(to.x, q.y);
                push(*q, e, &mut segs);
                ends.push(e);
            } else {
                let cx = to.x - sx * off * sy;
                let (c, e) = (p(cx, q.y), p(cx, to.y));
                push(*q, c, &mut segs);
                push(c, e, &mut segs);
                ends.push(e);
            }
        }
    } else {
        // Up or down first, then across.
        let sy = sign(to.y - s0.y);
        let straight = (to.x - s0.x).abs() <= TOL;
        let sx = sign(to.x - s0.x);
        for q in starts {
            let off = q.x - s0.x;
            if straight {
                let e = p(q.x, to.y);
                push(*q, e, &mut segs);
                ends.push(e);
            } else {
                let cy = to.y - sy * off * sx;
                let (c, e) = (p(q.x, cy), p(to.x, cy));
                push(*q, c, &mut segs);
                push(c, e, &mut segs);
                ends.push(e);
            }
        }
    }
    (segs, ends)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::proper_crossing;
    use crate::ladder::Ladder;

    fn arrow_at(key: u64, kind: SignalKind, code: &str, x: f64, y: f64) -> Arrow {
        Arrow { key, kind, code: code.into(), at: p(x, y), desc: String::new(), xref: String::new(), wireno: String::new() }
    }

    fn wire(key: u64, ax: f64, ay: f64, bx: f64, by: f64) -> Wire {
        Wire { key, a: p(ax, ay), b: p(bx, by), rail: false, fixed: None, label: None, layer: "WIRES".into() }
    }

    #[test]
    fn arrow_names() {
        assert_eq!(signal_kind("HA1S4"), Some(SignalKind::Source));
        assert_eq!(signal_kind("ha2d1"), Some(SignalKind::Destination));
        assert_eq!(signal_kind("HAN1"), None);
        assert_eq!(signal_kind("HCR1"), None);
        assert_eq!(block_name(SignalKind::Destination, 8), "HA1D8");
        assert!(crate::symbols::classify("HA1S4").is_none(), "an arrow is not a component");
    }

    #[test]
    fn arrows_point_away_from_their_wire() {
        // A wire ending at (10, 0) from the left: the arrow extends right.
        let (end, side) = wire_end(&[wire(1, 0.0, 0.0, 10.0, 0.0)], p(9.0, 0.5), 2.0).unwrap();
        assert_eq!((end, side), (p(10.0, 0.0), 4));
        let o = arrow(SignalKind::Source, side);
        assert_eq!(o.block, "HA1S4");
        assert!(o.attrs.iter().any(|a| a.tag == "X4TERM01" && a.at == p(0.0, 0.0)));
        assert!(o.prims.iter().all(|q| match q {
            Prim::Poly { pts, .. } => pts.iter().all(|q| q.x >= 0.0),
            _ => true,
        }));
        // A wire coming down from above: the arrow extends downwards.
        assert_eq!(side_of(p(0.0, 0.0), p(0.0, 20.0)), 2);
        let o = arrow(SignalKind::Destination, 2);
        assert!(o.vertical);
        assert!(o.prims.iter().all(|q| match q {
            Prim::Poly { pts, .. } => pts.iter().all(|q| q.y <= 1e-9),
            _ => true,
        }));
        assert!(wire_end(&[wire(1, 0.0, 0.0, 10.0, 0.0)], p(5.0, 9.0), 2.0).is_none());
    }

    #[test]
    fn sources_link_to_their_destinations() {
        let arrows = vec![
            arrow_at(1, SignalKind::Source, "SIG1", 100.0, 100.0),
            arrow_at(2, SignalKind::Destination, "sig1", 0.0, 80.0),
            arrow_at(3, SignalKind::Destination, "SIG1", 0.0, 60.0),
            arrow_at(4, SignalKind::Source, "SIG2", 100.0, 90.0),
            arrow_at(5, SignalKind::Destination, "SIG9", 0.0, 70.0),
        ];
        assert_eq!(links(&arrows), vec![(p(100.0, 100.0), p(0.0, 80.0)), (p(100.0, 100.0), p(0.0, 60.0))]);
        assert_eq!(unmatched_sources(&arrows), vec!["SIG2".to_string()]);
        assert_eq!(next_code(&arrows), "SIG3");
        assert!(source_exists(&arrows, "sig2"));
        assert!(!source_exists(&arrows, "SIG9"));

        let s = Schematic {
            ladders: vec![Ladder { origin: p(0.0, 100.0), width: 100.0, spacing: 10.0, rungs: 5, first_ref: 100, increment: 1, show_refs: true, draw_rungs: false, phases: 1 }],
            ..Default::default()
        };
        let x = xref_texts(&arrows, &s);
        assert_eq!(x[0], "to 102,104");
        assert_eq!(x[1], "from 100");
        assert_eq!(x[3], "");
        assert_eq!(x[4], "");
    }

    #[test]
    fn a_linked_destination_takes_the_source_number() {
        let mut s = Schematic {
            ladders: vec![Ladder { origin: p(0.0, 100.0), width: 100.0, spacing: 10.0, rungs: 5, first_ref: 100, increment: 1, show_refs: true, draw_rungs: false, phases: 1 }],
            wires: vec![wire(1, 0.0, 100.0, 90.0, 100.0), wire(2, 10.0, 70.0, 90.0, 70.0)],
            ..Default::default()
        };
        let arrows = vec![arrow_at(1, SignalKind::Source, "A", 90.0, 100.0), arrow_at(2, SignalKind::Destination, "A", 10.0, 70.0)];
        s.links = links(&arrows);
        let nets = s.networks();
        assert_eq!(nets.len(), 1);
        assert_eq!(s.wire_numbers(&nets), vec![Some("100".into())]);
    }

    #[test]
    fn a_straight_bus() {
        let starts = bus_starts(p(0.0, 0.0), p(50.0, 2.0), 3, 5.0);
        assert_eq!(starts, vec![p(0.0, 0.0), p(0.0, -5.0), p(0.0, -10.0)]);
        let (segs, ends) = bus_run(&starts, p(50.0, 0.0));
        assert_eq!(segs.len(), 3);
        assert_eq!(ends, vec![p(50.0, 0.0), p(50.0, -5.0), p(50.0, -10.0)]);
        // Vertical start: stacked to the right.
        assert_eq!(bus_starts(p(0.0, 0.0), p(1.0, -40.0), 2, 4.0), vec![p(0.0, 0.0), p(4.0, 0.0)]);
    }

    fn no_crossings(segs: &[(P2, P2)]) {
        for (i, a) in segs.iter().enumerate() {
            for b in &segs[i + 1..] {
                assert!(proper_crossing(a.0, a.1, b.0, b.1, 1e-9).is_none(), "{a:?} crosses {b:?}");
            }
        }
    }

    #[test]
    fn bus_corners_nest() {
        let starts = bus_starts(p(0.0, 0.0), p(50.0, 0.0), 3, 5.0);
        for to in [p(50.0, -40.0), p(50.0, 40.0), p(-50.0, -40.0), p(-50.0, 40.0)] {
            let (segs, ends) = bus_run(&starts, to);
            assert_eq!(segs.len(), 6, "{to:?}");
            assert_eq!(ends[0], to);
            no_crossings(&segs);
            // Ends stack across, spacing kept.
            assert!((ends[1].y - to.y).abs() < 1e-9 && (ends[1].x - ends[0].x).abs() == 5.0);
            // Going on the same way, then across, crosses nothing either.
            let (more, _) = bus_run(&ends, p(to.x + 30.0, to.y + 30.0 * to.y.signum()));
            let all: Vec<(P2, P2)> = segs.iter().chain(more.iter()).copied().collect();
            no_crossings(&all);
        }
        // Down then right: the leftmost (wire 0) turns lowest.
        let starts = bus_starts(p(0.0, 0.0), p(0.0, -50.0), 3, 5.0);
        let (segs, ends) = bus_run(&starts, p(40.0, -50.0));
        no_crossings(&segs);
        assert_eq!(ends, vec![p(40.0, -50.0), p(40.0, -45.0), p(40.0, -40.0)]);
    }
}
