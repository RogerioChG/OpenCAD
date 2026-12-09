//! The electrical record an entity carries as XDATA: a kind, an id shared by
//! every entity of one object, and ordered `KEY=VALUE` fields. Kept as plain
//! strings so it round-trips DWG/DXF untouched and reads in any XDATA viewer.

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
}
