//! The drawing's electrical settings — AutoCAD Electrical keeps them in the
//! invisible `WD_M` block's attributes; here they are a flat KEY=VALUE list
//! the host stores on the drawing (see `record`).

use std::fmt::Write as _;

/// How component tags are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagMode {
    /// From the line reference the component sits on (`CR105`).
    LineRef,
    /// A running number per family (`CR1`, `CR2`, ...).
    Sequential,
}

/// How wire numbers are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireMode {
    /// From the line reference of the wire's start (`105`, `105A`).
    LineRef,
    /// A running number (`1`, `2`, ...).
    Sequential,
}

/// Where a wire number is placed relative to its wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WirePlacement {
    Above,
    InLine,
    Below,
}

/// The symbol standard the icon menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    Iec,
    Jic,
}

/// Drawing properties + project defaults (ACADE's Drawing Properties dialog
/// and `WD_M` block).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    // ── Drawing ─────────────────────────────────────────────────────────
    /// Sheet value, `%S` in formats.
    pub sheet: String,
    /// Drawing number, `%D` in formats.
    pub drawing: String,
    /// IEC installation, `%I`.
    pub installation: String,
    /// IEC location, `%L`.
    pub location: String,
    pub standard: Standard,
    // ── Ladder defaults ────────────────────────────────────────────────
    /// Distance between rungs.
    pub rung_spacing: f64,
    /// Distance between the two rails.
    pub ladder_width: f64,
    pub rungs: u32,
    /// The first line reference number.
    pub first_ref: u32,
    /// Increment between consecutive line references.
    pub ref_increment: u32,
    /// Draw the rung lines when a ladder is inserted.
    pub draw_rungs: bool,
    // ── Components ─────────────────────────────────────────────────────
    pub tag_mode: TagMode,
    /// `%F` family, `%N` number (sequential or line reference), `%S`, `%D`,
    /// `%I`, `%L`. Must contain `%N`.
    pub tag_format: String,
    /// Suffixes appended when two components of one family share a line
    /// reference.
    pub tag_suffixes: Vec<String>,
    /// Scale applied to every inserted symbol.
    pub symbol_scale: f64,
    // ── Wires ──────────────────────────────────────────────────────────
    pub wire_mode: WireMode,
    /// `%N` the number, `%S`, `%D`.
    pub wire_format: String,
    pub wire_start: u32,
    pub wire_increment: u32,
    pub wire_suffixes: Vec<String>,
    pub wire_placement: WirePlacement,
    /// Layers whose lines are wires (`WIRELAYS`).
    pub wire_layers: Vec<String>,
    // ── Cross-references ───────────────────────────────────────────────
    /// `%N` the line reference of the related component, `%S` its sheet.
    pub xref_format: String,
    // ── Text ───────────────────────────────────────────────────────────
    pub text_height: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sheet: "1".into(),
            drawing: String::new(),
            installation: String::new(),
            location: String::new(),
            standard: Standard::Iec,
            rung_spacing: 20.0,
            ladder_width: 200.0,
            rungs: 12,
            first_ref: 100,
            ref_increment: 1,
            draw_rungs: false,
            tag_mode: TagMode::LineRef,
            tag_format: "%F%N".into(),
            tag_suffixes: "A B C D E F G H J K L M N P Q R S T U V W X Y Z"
                .split(' ')
                .map(String::from)
                .collect(),
            symbol_scale: 1.0,
            wire_mode: WireMode::LineRef,
            wire_format: "%N".into(),
            wire_start: 1,
            wire_increment: 1,
            wire_suffixes: "A B C D E F G H J K L M N P Q R S T U V W X Y Z"
                .split(' ')
                .map(String::from)
                .collect(),
            wire_placement: WirePlacement::Above,
            wire_layers: vec!["WIRES".into()],
            xref_format: "%N".into(),
            text_height: 2.5,
        }
    }
}

fn yes(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

impl Settings {
    /// The settings as `(attribute, value)` pairs, named as AutoCAD
    /// Electrical's `WD_M` block attributes where one exists (`OCS_*` for
    /// the ones it lacks), so a drawing's settings read both ways.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let v: Vec<(&str, String)> = vec![
            ("SHEET", self.sheet.clone()),
            ("SHEETDWGNAME", self.drawing.clone()),
            ("IEC_INST", self.installation.clone()),
            ("IEC_LOC", self.location.clone()),
            ("OCS_STANDARD", match self.standard { Standard::Iec => "IEC", Standard::Jic => "JIC" }.into()),
            ("RUNGDIST", fmt_num(self.rung_spacing)),
            ("DLADW", fmt_num(self.ladder_width)),
            ("OCS_RUNGS", self.rungs.to_string()),
            ("OCS_FIRSTREF", self.first_ref.to_string()),
            ("RUNGINC", self.ref_increment.to_string()),
            ("DRWRUNG", yes(self.draw_rungs).into()),
            ("TAGMODE", match self.tag_mode { TagMode::LineRef => "R", TagMode::Sequential => "S" }.into()),
            ("TAGFMT", self.tag_format.clone()),
            ("TAG-RSUF", self.tag_suffixes.join(",")),
            ("FEATURE_SCL", fmt_num(self.symbol_scale)),
            ("WIREMODE", match self.wire_mode { WireMode::LineRef => "R", WireMode::Sequential => "S" }.into()),
            ("WIREFMT", self.wire_format.clone()),
            ("WIRE-START", self.wire_start.to_string()),
            ("WINC", self.wire_increment.to_string()),
            ("WIRE-RSUF", self.wire_suffixes.join(",")),
            (
                "OCS_WNUM_PLACE",
                match self.wire_placement {
                    WirePlacement::Above => "ABOVE",
                    WirePlacement::InLine => "INLINE",
                    WirePlacement::Below => "BELOW",
                }
                .into(),
            ),
            ("WIRELAYS", self.wire_layers.join(",")),
            ("XREFFMT", self.xref_format.clone()),
            ("OCS_TEXTH", fmt_num(self.text_height)),
        ];
        v.into_iter().map(|(k, val)| (k.to_string(), val)).collect()
    }

    /// Settings read back from `pairs`; unknown keys are ignored, missing
    /// ones keep their defaults.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Settings {
        let mut s = Settings::default();
        for (k, v) in pairs {
            // A bad value leaves the default: a drawing never fails to open
            // over its electrical settings.
            let _ = s.set(k, v);
        }
        s
    }

    /// Change one setting by key. Errors name what was wrong.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        let num = |v: &str| v.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0).ok_or_else(|| format!("{key}: a positive number is expected, got '{v}'"));
        let int = |v: &str| v.parse::<u32>().map_err(|_| format!("{key}: a whole number is expected, got '{v}'"));
        let list = |v: &str| v.split([',', ' ', ';']).filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>();
        match key.trim().to_ascii_uppercase().as_str() {
            "SHEET" | "SHEET_" => self.sheet = value.into(),
            "DRAWING" | "SHEETDWGNAME" => self.drawing = value.into(),
            "INST" | "INSTALLATION" | "IEC_INST" => self.installation = value.into(),
            "LOC" | "LOCATION" | "IEC_LOC" => self.location = value.into(),
            "STANDARD" | "OCS_STANDARD" => {
                self.standard = match value.to_ascii_uppercase().as_str() {
                    "IEC" => Standard::Iec,
                    "JIC" | "NFPA" => Standard::Jic,
                    _ => return Err(format!("{key}: IEC or JIC")),
                }
            }
            "RUNG_SPACING" | "SPACING" | "RUNGDIST" => self.rung_spacing = num(value)?,
            "LADDER_WIDTH" | "WIDTH" | "DLADW" => self.ladder_width = num(value)?,
            "RUNGS" | "OCS_RUNGS" => self.rungs = int(value)?.max(1),
            "FIRST_REF" | "REF" | "OCS_FIRSTREF" => self.first_ref = int(value)?,
            "REF_INCREMENT" | "INC" | "RUNGINC" => self.ref_increment = int(value)?.max(1),
            "DRAW_RUNGS" | "DRWRUNG" => self.draw_rungs = matches!(value, "1" | "Y" | "YES" | "y" | "yes" | "S" | "SIM"),
            "TAG_MODE" | "TAGMODE" => {
                self.tag_mode = match value.to_ascii_uppercase().as_str() {
                    "R" | "REF" | "LINEREF" => TagMode::LineRef,
                    "S" | "SEQ" | "SEQUENTIAL" => TagMode::Sequential,
                    _ => return Err(format!("{key}: R (line reference) or S (sequential)")),
                }
            }
            "TAG_FORMAT" | "TAGFMT" => {
                if !value.contains("%N") {
                    return Err(format!("{key}: the format must contain %N"));
                }
                self.tag_format = value.into()
            }
            "TAG_SUFFIXES" | "TAG-RSUF" => self.tag_suffixes = list(value),
            "SYMBOL_SCALE" | "SCALE" | "FEATURE_SCL" => self.symbol_scale = num(value)?,
            "WIRE_MODE" | "WIREMODE" => {
                self.wire_mode = match value.to_ascii_uppercase().as_str() {
                    "R" | "REF" | "LINEREF" => WireMode::LineRef,
                    "S" | "SEQ" | "SEQUENTIAL" => WireMode::Sequential,
                    _ => return Err(format!("{key}: R (line reference) or S (sequential)")),
                }
            }
            "WIRE_FORMAT" | "WIREFMT" => {
                if !value.contains("%N") {
                    return Err(format!("{key}: the format must contain %N"));
                }
                self.wire_format = value.into()
            }
            "WIRE_START" | "WIRE-START" => self.wire_start = int(value)?,
            "WIRE_INCREMENT" | "WINC" => self.wire_increment = int(value)?.max(1),
            "WIRE_SUFFIXES" | "WIRE-RSUF" => self.wire_suffixes = list(value),
            "WIRE_PLACEMENT" | "OCS_WNUM_PLACE" => {
                self.wire_placement = match value.to_ascii_uppercase().as_str() {
                    "ABOVE" | "A" => WirePlacement::Above,
                    "INLINE" | "I" => WirePlacement::InLine,
                    "BELOW" | "B" => WirePlacement::Below,
                    _ => return Err(format!("{key}: ABOVE, INLINE or BELOW")),
                }
            }
            "WIRELAYS" | "WIRE_LAYERS" => {
                let l = list(value);
                self.wire_layers = if l.is_empty() { vec!["WIRES".into()] } else { l };
            }
            "XREF_FORMAT" | "XREFFMT" => self.xref_format = value.into(),
            "TEXT_HEIGHT" | "OCS_TEXTH" => self.text_height = num(value)?,
            other => return Err(format!("unknown setting '{other}'")),
        }
        Ok(())
    }

    /// Whether lines on `layer` are wires.
    pub fn is_wire_layer(&self, layer: &str) -> bool {
        self.wire_layers.iter().any(|l| crate::wildcard(l, layer))
    }

    /// A readable listing for the command line.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (k, v) in self.to_pairs() {
            let _ = writeln!(out, "  {k:<16} {v}");
        }
        out
    }

    /// Expand a tag/wire format: `%N` number, `%F` family, `%S` sheet, `%D`
    /// drawing, `%I` installation, `%L` location.
    pub fn expand(&self, format: &str, family: &str, number: &str) -> String {
        format
            .replace("%F", family)
            .replace("%N", number)
            .replace("%S", &self.sheet)
            .replace("%D", &self.drawing)
            .replace("%I", &self.installation)
            .replace("%L", &self.location)
    }
}

/// A number without trailing zeros.
pub fn fmt_num(n: f64) -> String {
    let s = format!("{n:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.set("TAG_MODE", "S").unwrap();
        s.set("SHEET", "02").unwrap();
        s.set("RUNGDIST", "12.5").unwrap();
        s.set("WIRELAYS", "WIRES,RED_1MM").unwrap();
        let pairs = s.to_pairs();
        let back = Settings::from_pairs(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        assert_eq!(back, s);
    }

    #[test]
    fn format_needs_number() {
        let mut s = Settings::default();
        assert!(s.set("TAG_FORMAT", "%F").is_err());
        assert!(s.set("TAG_FORMAT", "%S-%F%N").is_ok());
        assert_eq!(s.expand(&s.tag_format, "CR", "105"), "1-CR105");
    }

    #[test]
    fn numbers_print_short() {
        assert_eq!(fmt_num(10.0), "10");
        assert_eq!(fmt_num(2.5), "2.5");
    }
}
