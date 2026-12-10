//! Ladders: two vertical rails, rungs at a fixed spacing, and a line
//! reference number beside every rung (AELADDER). A ladder is what gives a
//! point of the schematic its line reference — the basis of reference-mode
//! component tags, wire numbers and cross-references.

use crate::geom::{p, HAlign, Prim, P2};
use crate::record::Record;
use crate::settings::fmt_num;

/// One ladder.
#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    /// Top of the left rail (the first rung's left end).
    pub origin: P2,
    pub width: f64,
    pub spacing: f64,
    pub rungs: u32,
    pub first_ref: u32,
    pub increment: u32,
    /// The rail reference numbers are drawn on (`false` hides them).
    pub show_refs: bool,
    /// Rung lines are drawn between the rails.
    pub draw_rungs: bool,
    /// 1 or 3 (3 draws a three-phase bus: three rails, no rungs).
    pub phases: u8,
}

impl Ladder {
    /// The y of rung `i` (0-based).
    pub fn rung_y(&self, i: u32) -> f64 {
        self.origin.y - self.spacing * i as f64
    }

    /// The line reference of rung `i`.
    pub fn rung_ref(&self, i: u32) -> u32 {
        self.first_ref + self.increment * i
    }

    /// The last line reference of the ladder.
    pub fn last_ref(&self) -> u32 {
        self.rung_ref(self.rungs.saturating_sub(1))
    }

    pub fn bottom_y(&self) -> f64 {
        self.rung_y(self.rungs.saturating_sub(1))
    }

    /// The rung index nearest to `y`, if `y` is within the ladder.
    pub fn rung_at(&self, pt: P2) -> Option<u32> {
        let margin_x = self.spacing.max(self.width * 0.05);
        if pt.x < self.origin.x - margin_x || pt.x > self.origin.x + self.width + margin_x {
            return None;
        }
        let half = self.spacing / 2.0;
        if pt.y > self.origin.y + half || pt.y < self.bottom_y() - half {
            return None;
        }
        let i = ((self.origin.y - pt.y) / self.spacing).round().max(0.0) as u32;
        Some(i.min(self.rungs.saturating_sub(1)))
    }

    /// The line reference at `pt`, if `pt` is within the ladder.
    pub fn line_ref_at(&self, pt: P2) -> Option<u32> {
        self.rung_at(pt).map(|i| self.rung_ref(i))
    }

    /// The y of line reference `r`, if the ladder has it.
    pub fn y_of_ref(&self, r: u32) -> Option<f64> {
        if r < self.first_ref || (r - self.first_ref) % self.increment != 0 {
            return None;
        }
        let i = (r - self.first_ref) / self.increment;
        (i < self.rungs).then(|| self.rung_y(i))
    }

    /// The ladder's geometry: rails, optional rungs, reference numbers.
    /// The rails run half a spacing beyond the first and last rung.
    pub fn geometry(&self, text_h: f64) -> Vec<(LadderPart, Prim)> {
        let mut out = Vec::new();
        let top = self.origin.y + self.spacing / 2.0;
        let bottom = self.bottom_y() - self.spacing / 2.0;
        let x0 = self.origin.x;
        let x1 = self.origin.x + self.width;
        if self.phases >= 3 {
            for k in 0..3 {
                let x = x0 + k as f64 * self.spacing;
                out.push((LadderPart::Rail, Prim::line(x, top, x, bottom)));
            }
        } else {
            out.push((LadderPart::Rail, Prim::line(x0, top, x0, bottom)));
            out.push((LadderPart::Rail, Prim::line(x1, top, x1, bottom)));
        }
        for i in 0..self.rungs {
            let y = self.rung_y(i);
            if self.draw_rungs && self.phases < 3 {
                out.push((LadderPart::Rung, Prim::line(x0, y, x1, y)));
            }
            if self.show_refs {
                out.push((
                    LadderPart::Reference,
                    Prim::Text {
                        at: p(x0 - text_h * 1.2, y - text_h / 2.0),
                        h: text_h,
                        text: self.rung_ref(i).to_string(),
                        align: HAlign::Right,
                        rot: 0.0,
                    },
                ));
            }
        }
        out
    }

    pub fn to_record(&self, id: &str) -> Record {
        let mut r = Record::new("LADDER", id);
        r.set("X", fmt_num(self.origin.x));
        r.set("Y", fmt_num(self.origin.y));
        r.set("WIDTH", fmt_num(self.width));
        r.set("SPACING", fmt_num(self.spacing));
        r.set("RUNGS", self.rungs.to_string());
        r.set("REF", self.first_ref.to_string());
        r.set("INC", self.increment.to_string());
        r.set("SHOWREFS", if self.show_refs { "1" } else { "0" });
        r.set("DRAWRUNGS", if self.draw_rungs { "1" } else { "0" });
        r.set("PHASES", self.phases.to_string());
        r
    }

    /// The displacements that carry one of this ladder's own parts onto
    /// `found` (a line or text read from the drawing); empty when none fits.
    /// Texts are compared at the height they were found with.
    pub fn part_offsets(&self, found: &Prim) -> Vec<P2> {
        PartIndex::new(self).fits(found).into_iter().map(|(o, _)| crate::record::offset_of_key(o)).collect()
    }

    /// Tell apart the ladders that share this ladder's record: the ladder
    /// itself and its copies. A plain COPY copies the record unchanged and
    /// moves only the geometry, so the parts found (each with its entity's
    /// handle) are sorted into instances, each a displacement from where
    /// the record places the ladder plus one part per slot (rail,
    /// reference number).
    ///
    /// Instances are taken one at a time: the displacement that fits the
    /// most slots, and on a tie the one made of the oldest entities (its
    /// slots' lowest handles, compared in order) — COPY makes new handles,
    /// so the original comes first. Each of its slots takes the
    /// lowest-handle part still free that fits it. This sorts out parts
    /// that fit two instances, such as the shared rail of a copy placed
    /// exactly one ladder width away, and copies made in place.
    ///
    /// `None` for a part no instance takes (nothing of the ladder fits
    /// it), and [`PartPlace::ambiguous`] for an instance another placement
    /// of the very same entities fits as well: the caller must not guess
    /// their identity.
    pub fn locate_parts(&self, found: &[(u64, Prim)]) -> Vec<Option<PartPlace>> {
        use std::collections::{BTreeMap, BTreeSet};
        let mut index = PartIndex::new(self);
        let fits: Vec<Vec<((i64, i64), usize)>> = found.iter().map(|(_, f)| index.fits(f)).collect();
        let mut place: Vec<Option<PartPlace>> = vec![None; found.len()];
        let mut instance = 0u32;
        loop {
            // Offset → slot → lowest free handle fitting it there.
            let mut cand: BTreeMap<(i64, i64), BTreeMap<usize, u64>> = BTreeMap::new();
            for (k, f) in fits.iter().enumerate().filter(|(k, _)| place[*k].is_none()) {
                for (o, slot) in f {
                    let h = cand.entry(*o).or_default().entry(*slot).or_insert(u64::MAX);
                    *h = (*h).min(found[k].0);
                }
            }
            let mut ranked: Vec<(std::cmp::Reverse<usize>, Vec<u64>, (i64, i64))> = cand
                .iter()
                .map(|(o, slots)| {
                    let mut oldest: Vec<u64> = slots.values().copied().collect();
                    oldest.sort_unstable();
                    (std::cmp::Reverse(slots.len()), oldest, *o)
                })
                .collect();
            ranked.sort();
            let Some((support, oldest, o)) = ranked.first().cloned() else { break };
            // Two placements of the very same entities: nothing tells them
            // apart.
            let ambiguous = ranked.get(1).is_some_and(|(s2, o2, _)| *s2 == support && *o2 == oldest);
            let mut order: Vec<usize> = (0..found.len()).filter(|k| place[*k].is_none()).collect();
            order.sort_by_key(|k| found[*k].0);
            let mut taken: BTreeSet<usize> = BTreeSet::new();
            for k in order {
                if let Some((_, slot)) = fits[k].iter().find(|(ok, slot)| *ok == o && !taken.contains(slot)) {
                    taken.insert(*slot);
                    place[k] = Some(PartPlace { offset: crate::record::offset_of_key(o), instance, ambiguous });
                }
            }
            instance += 1;
        }
        place
    }

    pub fn from_record(r: &Record) -> Option<Ladder> {
        if r.kind != "LADDER" {
            return None;
        }
        let f = |k: &str| r.get(k).and_then(|v| v.parse::<f64>().ok());
        let u = |k: &str| r.get(k).and_then(|v| v.parse::<u32>().ok());
        Some(Ladder {
            origin: p(f("X")?, f("Y")?),
            width: f("WIDTH")?,
            spacing: f("SPACING").filter(|s| *s > 0.0)?,
            rungs: u("RUNGS")?.max(1),
            first_ref: u("REF")?,
            increment: u("INC").unwrap_or(1).max(1),
            show_refs: r.get("SHOWREFS") != Some("0"),
            draw_rungs: r.get("DRAWRUNGS") == Some("1"),
            phases: u("PHASES").unwrap_or(1) as u8,
        })
    }
}

/// Where a ladder part found in the drawing belongs (see
/// [`Ladder::locate_parts`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartPlace {
    /// From where the part's record places the ladder.
    pub offset: P2,
    /// The ladder instance, numbered oldest first: parts with the same
    /// number are one ladder (copies in place share an offset, not this).
    pub instance: u32,
    /// Another displacement fits the same entities equally well (a lone
    /// rail left of a copy, lying on a rail of the original).
    pub ambiguous: bool,
}

/// A ladder's own lines, and its reference texts by height (made once per
/// height met), for matching parts found in the drawing. Each line and
/// text is a slot: its index in the ladder's geometry.
struct PartIndex<'a> {
    ladder: &'a Ladder,
    lines: Vec<(usize, P2, P2)>,
    /// Text height bits → text → (slot, position) of each reference number.
    texts: std::collections::HashMap<u64, std::collections::HashMap<String, Vec<(usize, P2)>>>,
}

impl<'a> PartIndex<'a> {
    fn new(ladder: &'a Ladder) -> PartIndex<'a> {
        let lines = ladder
            .geometry(1.0)
            .into_iter()
            .enumerate()
            .filter_map(|(k, (_, q))| match q {
                Prim::Line { a, b } => Some((k, a, b)),
                _ => None,
            })
            .collect();
        PartIndex { ladder, lines, texts: Default::default() }
    }

    /// The (displacement key, slot) pairs that fit `found`.
    fn fits(&mut self, found: &Prim) -> Vec<((i64, i64), usize)> {
        use crate::record::offset_key;
        let tol = crate::model::TOL;
        let mut out = Vec::new();
        match found {
            Prim::Line { a, b } => {
                let d = b.sub(*a);
                for (slot, pa, pb) in &self.lines {
                    let e = pb.sub(*pa);
                    if d.approx(e, tol) {
                        out.push((offset_key(a.sub(*pa)), *slot));
                    } else if d.approx(p(-e.x, -e.y), tol) {
                        out.push((offset_key(a.sub(*pb)), *slot));
                    }
                }
            }
            Prim::Text { at, h, text, .. } => {
                let ladder = self.ladder;
                let by_text = self.texts.entry(h.to_bits()).or_insert_with(|| {
                    let mut m: std::collections::HashMap<String, Vec<(usize, P2)>> = Default::default();
                    for (k, (_, q)) in ladder.geometry(*h).into_iter().enumerate() {
                        if let Prim::Text { at, text, .. } = q {
                            m.entry(text).or_default().push((k, at));
                        }
                    }
                    m
                });
                if let Some(spots) = by_text.get(text) {
                    out.extend(spots.iter().map(|(slot, q)| (offset_key(at.sub(*q)), *slot)));
                }
            }
            _ => {}
        }
        out
    }
}

/// What a ladder primitive is (each becomes its own entity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LadderPart {
    Rail,
    Rung,
    Reference,
}

/// The line reference of `pt` across all `ladders`; `None` off every ladder.
pub fn line_ref(ladders: &[Ladder], pt: P2) -> Option<u32> {
    ladders.iter().find_map(|l| l.line_ref_at(pt))
}

/// Whether a new ladder's references would overlap an existing ladder's.
pub fn overlapping_refs(ladders: &[Ladder], new: &Ladder) -> Option<u32> {
    let (a0, a1) = (new.first_ref, new.last_ref());
    ladders
        .iter()
        .find(|l| l.first_ref <= a1 && a0 <= l.last_ref())
        .map(|l| l.first_ref.max(a0))
}

/// The first reference free after every existing ladder (`fallback` with
/// none), rounded up to the next hundred like ACADE's next-ladder default.
pub fn next_first_ref(ladders: &[Ladder], fallback: u32) -> u32 {
    match ladders.iter().map(|l| l.last_ref()).max() {
        None => fallback,
        Some(last) => (last / 100 + 1) * 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ladder() -> Ladder {
        Ladder {
            origin: p(0.0, 100.0),
            width: 100.0,
            spacing: 10.0,
            rungs: 5,
            first_ref: 100,
            increment: 1,
            show_refs: true,
            draw_rungs: false,
            phases: 1,
        }
    }

    #[test]
    fn line_references() {
        let l = ladder();
        assert_eq!(l.line_ref_at(p(50.0, 100.0)), Some(100));
        assert_eq!(l.line_ref_at(p(50.0, 91.0)), Some(101));
        assert_eq!(l.line_ref_at(p(50.0, 60.0)), Some(104));
        assert_eq!(l.line_ref_at(p(50.0, 40.0)), None);
        assert_eq!(l.line_ref_at(p(500.0, 100.0)), None);
        assert_eq!(l.y_of_ref(103), Some(70.0));
    }

    #[test]
    fn record_round_trip() {
        let l = ladder();
        assert_eq!(Ladder::from_record(&l.to_record("L1")), Some(l));
    }

    #[test]
    fn next_ladder_starts_at_next_hundred() {
        assert_eq!(next_first_ref(&[ladder()], 100), 200);
        assert_eq!(next_first_ref(&[], 100), 100);
        let mut second = ladder();
        second.first_ref = 102;
        assert_eq!(overlapping_refs(&[ladder()], &second), Some(102));
    }
}
