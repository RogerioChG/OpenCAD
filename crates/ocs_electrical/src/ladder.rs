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
