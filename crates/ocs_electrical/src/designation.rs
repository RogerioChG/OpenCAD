//! Aspectos de identificação. INST e LOC guardam os níveis separados pelo
//! próprio prefixo. O produto conserva hífens internos (ex. folha-família).
use crate::{model::Component, settings::Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aspect {
    Installation,
    Location,
    Product,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefDesignation(pub Vec<(Aspect, String)>);

impl RefDesignation {
    pub fn new(inst: &str, loc: &str, tag: &str) -> Self {
        let mut levels = Vec::new();
        for (aspect, field, prefix) in [(Aspect::Installation, inst, '='), (Aspect::Location, loc, '+')] {
            levels.extend(
                field
                    .split(prefix)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|v| (aspect, v.to_owned())),
            );
        }
        let mut result = Self(levels);
        let product = result.product_of(tag);
        if !product.is_empty() {
            result.0.push((Aspect::Product, product.into()));
        }
        result
    }

    /// Primeiro reconhece os códigos reais, inclusive um hífen em P-01.
    fn product_of<'a>(&self, tag: &'a str) -> &'a str {
        if tag.starts_with(['=', '+']) {
            if let Some(body) = tag.strip_prefix(&format!("{self}-")) {
                return body;
            }
        }
        product(tag)
    }
}

impl std::fmt::Display for RefDesignation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (aspect, value) in &self.0 {
            let prefix = match aspect {
                Aspect::Installation => '=',
                Aspect::Location => '+',
                Aspect::Product => '-',
            };
            write!(f, "{prefix}{value}")?;
        }
        Ok(())
    }
}

/// Retira só a parte estrutural, sem quebrar um produto como 7-K12.
pub fn product(tag: &str) -> &str {
    let tag = tag.trim();
    if tag.starts_with(['=', '+']) {
        if let Some((_, product)) = tag.split_once('-') {
            return product;
        }
    }
    tag.trim_start_matches('-')
}

impl Settings {
    pub fn designation(&self, inst: &str, loc: &str, tag: &str) -> String {
        if !self.combined_iec || tag.trim().is_empty() {
            return tag.into();
        }
        let inst = if inst.trim().is_empty() { &self.installation } else { inst };
        let loc = if loc.trim().is_empty() { &self.location } else { loc };
        RefDesignation::new(inst, loc, tag).to_string()
    }

    pub fn product_of<'a>(&self, c: &'a Component) -> &'a str {
        let inst = if c.inst.trim().is_empty() { &self.installation } else { &c.inst };
        let loc = if c.loc.trim().is_empty() { &self.location } else { &c.loc };
        RefDesignation::new(inst, loc, "").product_of(&c.tag)
    }

    pub fn component_tag(&self, c: &Component) -> String {
        if c.is_terminal() {
            c.tag.clone()
        } else {
            self.designation(&c.inst, &c.loc, &c.tag)
        }
    }

    pub fn for_component(&self, c: &Component) -> std::borrow::Cow<'_, Self> {
        if !self.combined_iec || (c.inst.is_empty() && c.loc.is_empty()) {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut s = self.clone();
        if !c.inst.trim().is_empty() {
            s.installation.clone_from(&c.inst);
        }
        if !c.loc.trim().is_empty() {
            s.location.clone_from(&c.loc);
        }
        std::borrow::Cow::Owned(s)
    }

    pub fn tag_text(&self, family: &str, number: &str) -> String {
        if !self.combined_iec {
            return self.expand(&self.tag_format, family, number);
        }
        // Retira somente os marcadores estruturais. Nunca descarte %N ao
        // interpretar um formato livre, pois a busca de uma tag deve avançar.
        let mut body = self.tag_format.as_str();
        for prefix in ["=%I", "+%L", "-"] {
            body = body.strip_prefix(prefix).unwrap_or(body);
        }
        let prefix = RefDesignation::new(&self.installation, &self.location, "");
        format!("{prefix}-{}", self.expand(body, family, number))
    }

    pub fn xref_text(&self, tag: &str, reference: &str, sheet: &str) -> String {
        let location = self.xref_format.replace("%N", reference).replace("%S", sheet);
        if self.combined_iec && !tag.is_empty() {
            format!("{tag} {location}")
        } else {
            location
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_prefixes_defaults_and_allocations() {
        let s = Settings {
            combined_iec: true,
            installation: "=A=B".into(),
            location: "+01+02".into(),
            ..Default::default()
        };
        let tag = s.designation("", "", "-7-K12");
        assert_eq!(tag, "=A=B+01+02-7-K12");
        assert_eq!(s.designation("", "", "=A=B+01+02-7-K12"), tag);
        assert_eq!(s.designation("C", "03", &tag), "=C+03-7-K12");
        let used = crate::tags::taken(["=A=B+01+02-K1"]);
        assert_eq!(crate::tags::allocate(&s, "K", Some(1), &used), "=A=B+01+02-K1A");
        let full = s.designation("U-1", "P-02", "7-K12");
        assert_eq!(s.designation("U-1", "P-02", &full), "=U-1+P-02-7-K12");
        let custom = Settings {
            tag_format: "=%I+%L-%F%N".into(),
            ..s.clone()
        };
        assert_eq!(custom.tag_text("K", "8"), "=A=B+01+02-K8");
        let other = Settings {
            location: "03".into(),
            ..s
        };
        assert_eq!(crate::tags::allocate(&other, "K", Some(1), &used), "=A=B+03-K1");
    }
}
