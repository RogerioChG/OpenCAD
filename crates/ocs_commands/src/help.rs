//! Catálogo local das páginas dos comandos e das variáveis de sistema.

#[derive(Debug)]
pub struct Page {
    pub name: &'static str,
    pub variable: bool,
    base: Option<&'static str>,
    en: Option<&'static str>,
    pt: Option<&'static str>,
}

pub static PAGES: &[Page] = include!(concat!(env!("OUT_DIR"), "/help_pages.rs"));

impl Page {
    pub fn source(&self, language: &str) -> &'static str {
        let variant = match language {
            "pt-BR" => self.pt,
            "en-US" => self.en,
            _ => None,
        };
        variant
            .or(self.base)
            .or(self.en)
            .or(self.pt)
            .unwrap_or_default()
    }
}

/// Preserva os destinos internos do Markdown, inclusive quando um nome tem
/// duas páginas (PERSPECTIVE). Não resolve endereços externos.
pub fn lookup(topic: &str) -> Option<&'static Page> {
    let topic = topic
        .trim()
        .trim_start_matches(['-', '\'', '_'])
        .to_ascii_uppercase();
    let (name, kind) = if let Some(name) = topic.strip_suffix("-SYSTEM-VARIABLE") {
        (name, Some(true))
    } else if let Some(name) = topic.strip_suffix("-COMMAND") {
        (name, Some(false))
    } else {
        (topic.as_str(), None)
    };
    let find = |name: &str| {
        PAGES
            .iter()
            .rev()
            .find(|p| p.name == name && kind.is_none_or(|v| p.variable == v))
    };
    find(name).or_else(|| name.split_once('_').and_then(|(base, _)| find(base)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_pages_and_ribbon_tokens_resolve_offline() {
        for page in PAGES {
            let suffix = if page.variable {
                "-System-Variable"
            } else {
                "-Command"
            };
            let found = lookup(&format!("{}{suffix}", page.name)).unwrap();
            assert!(std::ptr::eq(page, found));
            assert!(
                found.source("pt-BR").starts_with("---\nsummary:"),
                "{}",
                page.name
            );
        }
        for (token, name) in [
            ("-LAYER", "LAYER"),
            ("ARC_3P", "ARC"),
            ("_LINE", "LINE"),
            ("-LAYOUT", "LAYOUT"),
        ] {
            assert_eq!(lookup(token).unwrap().name, name);
        }
        assert!(lookup("osmode").unwrap().variable);
        assert!(lookup("NOSUCHTOPIC").is_none());
        assert!(lookup("https://example.org/LINE-Command").is_none());
    }

    #[test]
    fn help_language_uses_the_available_page() {
        let page = Page {
            name: "TEST",
            variable: false,
            base: Some("base"),
            en: None,
            pt: Some("traduzida"),
        };
        assert_eq!(page.source("pt-BR"), "traduzida");
        assert_eq!(page.source("en-US"), "base");
    }
}
