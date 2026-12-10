//! The engine behind OpenCAD Studio's **Electrical** ribbon tab: control
//! schematics in the manner of AutoCAD Electrical — ladders with line
//! references, a symbol library of blocks with attributes, component tags,
//! wires and wire numbers, parent/child cross-references, reports and the
//! electrical audit.
//!
//! The crate knows nothing of the drawing codec or the UI: the application
//! reads the drawing into a [`model::Schematic`], asks the engine, and writes
//! the answer back as entities. That keeps every rule here testable with a
//! plain `cargo test -p ocs_electrical`.

pub mod audit;
pub mod connectivity;
pub mod geom;
pub mod ladder;
pub mod model;
pub mod record;
pub mod reports;
pub mod settings;
pub mod signals;
pub mod svg;
pub mod symbols;
pub mod tags;
pub mod xref;

/// Layer names, as AutoCAD Electrical's defaults.
pub mod layers {
    /// Wires are lines on this layer (and any layer the wire types add).
    pub const WIRES: &str = "WIRES";
    pub const LADDER: &str = "LADDER";
    pub const LINE_REF: &str = "LINEREF";
    pub const WIRE_NUMBERS: &str = "WIRENO";
    pub const SYMBOLS: &str = "SYMS";
    pub const TAGS: &str = "TAGS";
    pub const DESC: &str = "DESC";
    pub const XREF: &str = "XREF";
    pub const TERMINALS: &str = "TERMS";
    pub const DOTS: &str = "WIRES";
    pub const REPORTS: &str = "REPORTS";
}

/// AutoCAD-style wildcard match, case-insensitive: `*` any run, `?` one
/// character, `#` a digit, `@` a letter.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => (0..=t.len()).any(|k| go(&p[1..], &t[k..])),
            Some(c) => match t.first() {
                None => false,
                Some(x) => {
                    let ok = match c {
                        '?' => true,
                        '#' => x.is_ascii_digit(),
                        '@' => x.is_alphabetic(),
                        c => c.eq_ignore_ascii_case(x),
                    };
                    ok && go(&p[1..], &t[1..])
                }
            },
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    go(&p, &t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn wildcards() {
        assert!(super::wildcard("WIRES", "wires"));
        assert!(super::wildcard("RED_*", "RED_1MM"));
        assert!(!super::wildcard("RED_*", "BLU_1MM"));
        assert!(super::wildcard("W?RE#", "WIRE1"));
    }
}
