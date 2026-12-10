//! Stable identifiers for projects, catalogs, devices, functions, sheets and
//! drawing representations.
//!
//! The store never invents GUIDs: callers generate them (the drawing side
//! already writes `ID=<GUID>` into XDATA, plan F0.2) and the store keeps them
//! unchanged. Handles and tags are never keys (plan §5.3.1).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::StoreError;

/// A 128-bit identifier kept in canonical text form: lowercase, hyphenated
/// `8-4-4-4-12` hex. Parsing accepts upper case and surrounding braces
/// (`{...}`, the form ACADE and Windows tools write), so the same identifier
/// always compares equal and sorts the same in every backend.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Guid(String);

impl Guid {
    /// Parses and normalizes `text`.
    pub fn parse(text: &str) -> Result<Self, StoreError> {
        let trimmed = text.trim();
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or(trimmed);
        let bytes = inner.as_bytes();
        let well_formed = bytes.len() == 36
            && bytes.iter().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => *byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            });
        if !well_formed {
            return Err(StoreError::InvalidGuid(text.to_owned()));
        }
        Ok(Self(inner.to_ascii_lowercase()))
    }

    /// Builds a GUID from its 128-bit value (big-endian text order).
    pub fn from_u128(value: u128) -> Self {
        let hex = format!("{value:032x}");
        Self(format!(
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        ))
    }

    /// The canonical text form.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Guid {
    type Err = StoreError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl TryFrom<String> for Guid {
    type Error = StoreError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<Guid> for String {
    fn from(guid: Guid) -> Self {
        guid.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_normalizes_case_and_braces() {
        let a = Guid::parse("{6F9619FF-8B86-D011-B42D-00CF4FC964FF}").unwrap();
        let b = Guid::parse("6f9619ff-8b86-d011-b42d-00cf4fc964ff").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.as_str(), "6f9619ff-8b86-d011-b42d-00cf4fc964ff");
    }

    #[test]
    fn parse_rejects_malformed_text() {
        for bad in [
            "",
            "1234",
            "6f9619ff8b86d011b42d00cf4fc964ff",
            "6f9619ff-8b86-d011-b42d-00cf4fc964fg",
        ] {
            assert!(Guid::parse(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn from_u128_round_trips_through_parse() {
        let guid = Guid::from_u128(0x0123_4567_89ab_cdef_0011_2233_4455_6677);
        assert_eq!(guid.as_str(), "01234567-89ab-cdef-0011-223344556677");
        assert_eq!(Guid::parse(guid.as_str()).unwrap(), guid);
    }
}
