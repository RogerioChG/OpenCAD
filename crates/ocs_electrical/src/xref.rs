//! Cross-references between parents and children (AEXREF, text style).
//!
//! As in AutoCAD Electrical, a parent lists the locations of its
//! normally-open children in `XREFNO` and of its normally-closed ones in
//! `XREFNC`; a child names its parent's location in `XREF`. Parent and
//! children are related by equal tag text (`TAG1` = `TAG2`).

use crate::model::{Component, Schematic};
use crate::symbols::{Contact, Role};

/// The cross-reference texts of one component.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XrefText {
    /// A child's parent location (and, on a parent, references to children
    /// that are neither NO nor NC).
    pub xref: String,
    pub xref_no: String,
    pub xref_nc: String,
}

/// The cross-reference texts every component should show, by index.
pub fn compute(s: &Schematic) -> Vec<XrefText> {
    let refs: Vec<Option<u32>> = s.components.iter().map(|c| s.component_ref(c)).collect();
    let fmt = |r: Option<u32>| match r {
        Some(r) => s.settings.xref_format.replace("%N", &r.to_string()).replace("%S", &s.settings.sheet),
        None => "?".into(),
    };
    let related = |a: &Component, b: &Component| !a.tag.trim().is_empty() && a.tag.eq_ignore_ascii_case(&b.tag) && !a.is_terminal() && !b.is_terminal();
    s.components
        .iter()
        .enumerate()
        .map(|(i, c)| match c.role {
            Role::Parent => {
                let mut kids: Vec<(Option<Contact>, Option<u32>, f64)> = s
                    .components
                    .iter()
                    .enumerate()
                    .filter(|(j, k)| *j != i && k.role == Role::Child && related(k, c))
                    .map(|(j, k)| (k.contact, refs[j], k.at.x))
                    .collect();
                kids.sort_by(|a, b| a.1.unwrap_or(u32::MAX).cmp(&b.1.unwrap_or(u32::MAX)).then(a.2.total_cmp(&b.2)));
                let list = |want: Option<Contact>| kids.iter().filter(|k| k.0 == want).map(|k| fmt(k.1)).collect::<Vec<_>>().join(",");
                XrefText { xref: list(None), xref_no: list(Some(Contact::No)), xref_nc: list(Some(Contact::Nc)) }
            }
            Role::Child => XrefText {
                xref: s
                    .components
                    .iter()
                    .enumerate()
                    .find(|(j, p)| *j != i && p.role == Role::Parent && related(p, c))
                    .map(|(j, _)| fmt(refs[j]))
                    .unwrap_or_default(),
                ..Default::default()
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::p;
    use crate::ladder::Ladder;

    fn comp(tag: &str, role: Role, contact: Option<Contact>, y: f64) -> Component {
        Component {
            key: 0,
            symbol: String::new(),
            family: "K".into(),
            role,
            contact,
            passthrough: false,
            tag: tag.into(),
            at: p(50.0, y),
            pins: vec![p(50.0, y), p(60.0, y)],
            pin_numbers: vec![],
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

    #[test]
    fn coil_and_contacts() {
        let s = Schematic {
            ladders: vec![Ladder { origin: p(0.0, 100.0), width: 100.0, spacing: 10.0, rungs: 10, first_ref: 100, increment: 1, show_refs: true, draw_rungs: false, phases: 1 }],
            components: vec![
                comp("K100", Role::Parent, None, 100.0),
                comp("K100", Role::Child, Some(Contact::No), 80.0),
                comp("K100", Role::Child, Some(Contact::Nc), 70.0),
                comp("K100", Role::Child, Some(Contact::No), 60.0),
                comp("K999", Role::Child, Some(Contact::No), 50.0),
            ],
            ..Default::default()
        };
        let x = compute(&s);
        assert_eq!(x[0], XrefText { xref: String::new(), xref_no: "102,104".into(), xref_nc: "103".into() });
        assert_eq!(x[1].xref, "100");
        assert_eq!(x[4].xref, "");
    }
}
