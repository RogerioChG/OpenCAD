//! As configurações elétricas do desenho — o AutoCAD Electrical as guarda nos
//! atributos do bloco invisível `WD_M`; aqui elas são uma lista plana KEY=VALUE
//! que o hospedeiro armazena no desenho (veja `record`).

use std::fmt::Write as _;

/// Como as tags de componente são numeradas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagMode {
    /// A partir da referência de linha em que o componente está (`CR105`).
    LineRef,
    /// Um número sequencial por família (`CR1`, `CR2`, ...).
    Sequential,
}

/// Como os números de fio são numerados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireMode {
    /// A partir da referência de linha do início do fio (`105`, `105A`).
    LineRef,
    /// Um número sequencial (`1`, `2`, ...).
    Sequential,
}

/// Onde o número de fio é posicionado em relação ao seu fio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WirePlacement {
    Above,
    InLine,
    Below,
}

/// O padrão de símbolos que o menu de ícones oferece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    Iec,
    Jic,
}

/// Um tipo de fio (o *wire type* do AutoCAD Electrical, §4.2 da especificação):
/// a camada de fio das suas linhas, com a cor e a seção do condutor e se as
/// redes desse tipo recebem número de fio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireType {
    /// A camada das linhas deste tipo (também listada em [`Settings::wire_layers`]).
    pub layer: String,
    /// A cor do condutor, em maiúsculas e só com ASCII (`PRETO`, `AZUL-CLARO`).
    pub color: String,
    /// A seção em mm², com ponto decimal (`1.5`); vazia quando não informada.
    pub size: String,
    /// "Numerar fios": uma rede só com fios de tipos que não numeram não
    /// recebe número de fio (§4.2).
    pub numbered: bool,
    /// A posição é estável, mesmo quando o projeto renomeia a coluna.
    pub user: [String; 20],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LiveMode {
    #[default]
    Online,
    Offline,
    Off,
}

impl LiveMode {
    pub fn key(self) -> &'static str {
        match self { Self::Online => "ONLINE", Self::Offline => "OFFLINE", Self::Off => "OFF" }
    }
}

// Os quatro campos antigos permanecem legíveis. Só os campos livres precisam
// de escape. O espaço também é protegido contra o trim do leitor de WD_M.
fn encode_user(value: &str) -> String {
    value.replace('%', "%25").replace('|', "%7C").replace(';', "%3B").replace(' ', "%20")
        .replace('\n', "%0A").replace('\r', "%0D").replace('\t', "%09")
}
fn decode_user(value: &str) -> String {
    value.replace("%09", "\t").replace("%0D", "\r").replace("%0A", "\n")
        .replace("%20", " ").replace("%3B", ";").replace("%7C", "|").replace("%25", "%")
}

impl WireType {
    pub fn encode(&self) -> String {
        let mut result = format!("{}|{}|{}|{}", self.layer, self.color, self.size, yes(self.numbered));
        if let Some(end) = self.user.iter().rposition(|s| !s.is_empty()) {
            for field in &self.user[..=end] {
                result.push('|');
                result.push_str(&encode_user(field));
            }
        }
        result
    }
}

/// As seções padronizadas oferecidas (mm², série da NBR NM 280).
pub const WIRE_SIZES: &[&str] = &["0.5", "0.75", "1", "1.5", "2.5", "4", "6", "10", "16", "25", "35"];

/// As cores de condutor oferecidas e a cor (ACI) da camada de cada uma.
pub const WIRE_COLORS: &[(&str, i16)] = &[
    ("PRETO", 7),
    ("VERMELHO", 1),
    ("AZUL", 5),
    ("AZUL-CLARO", 4),
    ("BRANCO", 9),
    ("VERDE", 3),
    ("VERDE-AMARELO", 62),
    ("AMARELO", 2),
    ("MARROM", 34),
    ("CINZA", 8),
    ("LARANJA", 30),
    ("VIOLETA", 6),
    ("ROSA", 221),
];

/// A cor (ACI) da camada de um tipo de fio da cor `color`; 7 para uma cor fora da lista.
pub fn wire_color_aci(color: &str) -> i16 {
    WIRE_COLORS.iter().find(|(c, _)| c.eq_ignore_ascii_case(color.trim())).map_or(7, |(_, aci)| *aci)
}

/// Separador decimal das seções mostradas: vírgula (pt-BR) ou ponto (inglês).
/// Esta crate não depende do i18n; o app ajusta conforme o idioma da interface
/// (decisão do usuário, 14/12/2026: a seção segue o idioma).
static DECIMAL_COMMA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Usa vírgula (`true`) ou ponto (`false`) como separador decimal das seções mostradas.
pub fn set_decimal_comma(comma: bool) {
    DECIMAL_COMMA.store(comma, std::sync::atomic::Ordering::Relaxed);
}

/// A seção `size` (`1.5`) como é mostrada, sempre com ao menos uma casa
/// decimal: `1,0 mm²`, `1,5 mm²`, `0,75 mm²` (ou `1.0 mm²` com ponto, conforme
/// [`set_decimal_comma`]). Vazia continua vazia.
pub fn wire_size_display(size: &str) -> String {
    wire_size_display_with(size, DECIMAL_COMMA.load(std::sync::atomic::Ordering::Relaxed))
}

/// [`wire_size_display`] com o separador decimal explícito: vírgula se `comma`.
pub fn wire_size_display_with(size: &str, comma: bool) -> String {
    let size = size.trim();
    if size.is_empty() {
        return String::new();
    }
    let digits = if size.contains('.') { size.to_string() } else { format!("{size}.0") };
    let digits = if comma { digits.replace('.', ",") } else { digits };
    format!("{digits} mm²")
}

/// A seção digitada (`1,5`, `1.5`, `1,5 mm²`, `1.5MM2`) normalizada com ponto
/// decimal e sem zeros à direita (`1.5`); vazia continua vazia.
pub fn normalize_wire_size(size: &str) -> Result<String, String> {
    let t = size.trim().to_ascii_lowercase().replace("mm²", "").replace("mm2", "").replace("mm", "").replace(',', ".");
    let t = t.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    match t.parse::<f64>() {
        Ok(n) if n.is_finite() && n > 0.0 => Ok(fmt_num(n)),
        _ => Err(format!("Invalid wire size: {}", size.trim())),
    }
}

/// O nome da camada de um tipo de fio, no formato `%C_%S` do AutoCAD Electrical
/// (`PRETO_1_5MM2`). Só letras, dígitos, `-` e `_`, que valem até no DWG R14:
/// o separador decimal vira `_`. Sem seção, só a cor.
pub fn wire_type_layer(color: &str, size: &str) -> String {
    let color = color.trim().to_ascii_uppercase();
    if size.trim().is_empty() {
        color
    } else {
        format!("{color}_{}MM2", size.trim().replace('.', "_"))
    }
}

/// Se `color` serve como cor de um tipo de fio: não vazia e só com letras ASCII,
/// dígitos e `-` (entra no nome da camada).
fn valid_wire_color(color: &str) -> bool {
    !color.is_empty() && color.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Propriedades do desenho + padrões do projeto (a caixa de diálogo Propriedades
/// do desenho do ACADE e o bloco `WD_M`).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub grid: crate::reference::Grid,
    pub combined_iec: bool,
    // ── Desenho ─────────────────────────────────────────────────────────
    /// Valor da folha, `%S` nos formatos.
    pub sheet: String,
    /// Número do desenho, `%D` nos formatos.
    pub drawing: String,
    /// Instalação IEC, `%I`.
    pub installation: String,
    /// Localização IEC, `%L`.
    pub location: String,
    pub standard: Standard,
    // ── Padrões da escada ──────────────────────────────────────────────
    /// Distância entre degraus.
    pub rung_spacing: f64,
    /// Distância entre os dois trilhos.
    pub ladder_width: f64,
    pub rungs: u32,
    /// O primeiro número de referência de linha.
    pub first_ref: u32,
    /// Incremento entre referências de linha consecutivas.
    pub ref_increment: u32,
    /// Desenha as linhas dos degraus quando uma escada é inserida.
    pub draw_rungs: bool,
    // ── Componentes ────────────────────────────────────────────────────
    pub tag_mode: TagMode,
    /// `%F` família, `%N` número (sequencial ou referência de linha), `%S`, `%D`,
    /// `%I`, `%L`. Precisa conter `%N`.
    pub tag_format: String,
    /// Sufixos acrescentados quando dois componentes de uma família compartilham
    /// uma referência de linha.
    pub tag_suffixes: Vec<String>,
    /// Escala aplicada a todo símbolo inserido.
    pub symbol_scale: f64,
    // ── Fios ───────────────────────────────────────────────────────────
    pub wire_mode: WireMode,
    /// `%N` o número, `%S`, `%D`.
    pub wire_format: String,
    pub wire_start: u32,
    pub wire_increment: u32,
    pub wire_suffixes: Vec<String>,
    pub wire_placement: WirePlacement,
    /// Camadas cujas linhas são fios (`WIRELAYS`). A primeira é o tipo de fio padrão.
    pub wire_layers: Vec<String>,
    /// Cor, seção e numeração das camadas de fio que as têm (`OCS_WIRETYPES`).
    /// Uma camada de fio sem tipo (a `WIRES` dos desenhos antigos) é fio, sem
    /// cor nem seção, e numera.
    pub wire_types: Vec<WireType>,
    pub layer_format: String,
    pub live_mode: LiveMode,
    // ── Referências cruzadas ───────────────────────────────────────────
    /// `%N` a referência de linha do componente relacionado, `%S` a sua folha.
    pub xref_format: String,
    // ── Texto ──────────────────────────────────────────────────────────
    pub text_height: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sheet: "1".into(),
            drawing: String::new(),
            installation: String::new(),
            grid: Default::default(),
            combined_iec: false,
            location: String::new(),
            standard: Standard::Iec,
            rung_spacing: 20.0,
            ladder_width: 200.0,
            rungs: 12,
            first_ref: 100,
            ref_increment: 1,
            // Como no AutoCAD Electrical, a escada nova sai com os degraus desenhados.
            draw_rungs: true,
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
            wire_types: Vec::new(),
            layer_format: "%C_%S".into(),
            live_mode: LiveMode::Online,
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
    /// As configurações como pares `(attribute, value)`, nomeados como os
    /// atributos do bloco `WD_M` do AutoCAD Electrical quando existe um (`OCS_*`
    /// para os que ele não tem), para que as configurações de um desenho sejam lidas nos dois sentidos.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let mut v: Vec<(&str, String)> = vec![
            ("OCS_IEC", yes(self.combined_iec).into()),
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
            ("OCS_LIVE", self.live_mode.key().into()),
            ("OCS_LAYERFMT", self.layer_format.clone()),
            ("WIRELAYS", self.wire_layers.join(",")),
            (
                "OCS_WIRETYPES",
                self.wire_types
                    .iter()
                    .map(WireType::encode)
                    .collect::<Vec<_>>()
                    .join(";"),
            ),
            ("XREFFMT", self.xref_format.clone()),
            ("OCS_TEXTH", fmt_num(self.text_height)),
        ];
        v.extend(self.grid.pairs());
        v.into_iter().map(|(k, val)| (k.to_string(), val)).collect()
    }

    /// Configurações lidas de volta de `pairs`; chaves desconhecidas são
    /// ignoradas, as ausentes mantêm seus padrões.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Settings {
        let mut s = Settings::default();
        for (k, v) in pairs {
            // Um valor inválido deixa o padrão: um desenho nunca deixa de abrir
            // por causa das suas configurações elétricas.
            let _ = s.set(k, v);
        }
        s
    }

    /// Muda uma configuração pela chave. Os erros dizem o que estava errado.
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
            "OCS_LIVE" => self.live_mode = match value.to_ascii_uppercase().as_str() {
                "ONLINE" => LiveMode::Online, "OFFLINE" => LiveMode::Offline, "OFF" => LiveMode::Off,
                _ => return Err(format!("{key}: ONLINE, OFFLINE, OFF")),
            },
            "OCS_LAYERFMT" if !value.is_empty() => self.layer_format = value.into(),
            "WIRELAYS" | "WIRE_LAYERS" => {
                let l = list(value);
                self.wire_layers = if l.is_empty() { vec!["WIRES".into()] } else { l };
            }
            "WIRE_TYPES" | "OCS_WIRETYPES" => {
                let mut types = Vec::new();
                for entry in value.split(';').map(str::trim).filter(|e| !e.is_empty()) {
                    let f: Vec<&str> = entry.split('|').map(str::trim).collect();
                    let (Some(layer), Some(color)) = (f.first().filter(|l| !l.is_empty()), f.get(1)) else {
                        return Err(format!("{key}: invalid wire type '{entry}'"));
                    };
                    let size = normalize_wire_size(f.get(2).copied().unwrap_or(""))?;
                    let numbered = f.get(3).is_none_or(|n| !matches!(*n, "0" | "N" | "NO" | "NAO" | "NÃO"));
                    types.retain(|t: &WireType| !t.layer.eq_ignore_ascii_case(layer));
                    types.push(WireType { layer: layer.to_string(), color: color.to_ascii_uppercase(), size, numbered,
                        user: std::array::from_fn(|i| decode_user(f.get(i+4).copied().unwrap_or_default())) });
                }
                self.wire_types = types;
            }
            "XREF_FORMAT" | "XREFFMT" => self.xref_format = value.into(),
            "TEXT_HEIGHT" | "OCS_TEXTH" => self.text_height = num(value)?,
            "OCS_IEC" => self.combined_iec = matches!(value, "1" | "Y" | "YES"),
            other if self.grid.set(other, value) => (),
            other => return Err(format!("unknown setting '{other}'")),
        }
        Ok(())
    }

    /// Se as linhas na camada `layer` são fios.
    pub fn is_wire_layer(&self, layer: &str) -> bool {
        self.wire_layers.iter().any(|l| crate::wildcard(l, layer))
    }

    /// O tipo de fio da camada `layer`, se ela tiver um.
    /// A seção mostrada do tipo de fio da camada `layer` (`1,5 mm²`); vazia se
    /// a camada não tiver tipo ou o tipo não tiver seção.
    pub fn wire_size_label(&self, layer: &str) -> String {
        self.wire_type(layer).map(|t| wire_size_display(&t.size)).unwrap_or_default()
    }

    pub fn wire_type(&self, layer: &str) -> Option<&WireType> {
        self.wire_types.iter().find(|t| t.layer.eq_ignore_ascii_case(layer))
    }

    /// Se os fios da camada `layer` pedem número de fio ("Numerar fios").
    pub fn wire_numbered(&self, layer: &str) -> bool {
        self.wire_type(layer).is_none_or(|t| t.numbered)
    }

    /// O texto de identificação do tipo de fio de `layer`: `PRETO 1,5 mm²`, só a
    /// cor ou só a seção quando falta a outra; sem tipo, o nome da camada.
    pub fn wire_type_label(&self, layer: &str) -> String {
        match self.wire_type(layer) {
            Some(t) => [t.color.clone(), wire_size_display(&t.size)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "),
            None => layer.to_string(),
        }
        .trim()
        .to_string()
    }

    /// A camada de fio padrão: a primeira de [`Settings::wire_layers`] que não
    /// é um curinga (`WIRES` se não houver).
    pub fn default_wire_layer(&self) -> String {
        self.wire_layers.iter().find(|l| !l.contains(['*', '?'])).cloned().unwrap_or_else(|| "WIRES".into())
    }

    /// Acrescenta o tipo de fio `color` + `size` (seção em mm², vazia se não
    /// houver) e devolve a sua camada. Recusa uma cor inválida ou um tipo cuja
    /// camada já é de fio.
    pub fn add_wire_type(&mut self, color: &str, size: &str, numbered: bool) -> Result<String, String> {
        self.add_wire_type_fields(color, size, numbered, Default::default())
    }

    pub fn add_wire_type_fields(&mut self, color: &str, size: &str, numbered: bool, user: [String;20]) -> Result<String, String> {
        let color = color.trim().to_ascii_uppercase();
        if !valid_wire_color(&color) {
            return Err(format!("Invalid wire color: {color}"));
        }
        let size = normalize_wire_size(size)?;
        // Expansão em uma passagem para nunca interpretar o conteúdo de USERn.
        let mut chars = self.layer_format.chars();
        let mut layer = String::new();
        while let Some(ch) = chars.next() {
            if ch != '%' { layer.push(ch); continue; }
            match chars.next() {
                Some('C') => layer.push_str(&color),
                Some('S') if !size.is_empty() => layer.push_str(&wire_type_layer("", &size)[1..]),
                Some('S') => {},
                Some(n @ '1'..='5') => layer.push_str(&user[n as usize - '1' as usize]),
                Some('%') => layer.push('%'),
                _ => return Err("Invalid wire layer format".into()),
            }
        }
        if size.is_empty() && self.layer_format == "%C_%S" { layer.pop(); }
        if layer.is_empty() || layer.chars().count()>255 || layer.chars().any(|c| c.is_whitespace() || c.is_control() || "/\\\":;?*|,='><".contains(c)) {
            return Err("Invalid wire layer format".into());
        }
        if self.wire_layers.iter().any(|l| l.eq_ignore_ascii_case(&layer)) {
            return Err(format!("Wire type already exists: {layer}"));
        }
        self.wire_layers.push(layer.clone());
        self.wire_types.push(WireType { layer: layer.clone(), color, size, numbered, user });
        Ok(layer)
    }

    /// Tira a camada de fio `layer` (e o seu tipo) da lista. A camada padrão
    /// não sai: outro tipo precisa ser marcado como padrão antes.
    pub fn remove_wire_type(&mut self, layer: &str) -> Result<(), String> {
        if self.default_wire_layer().eq_ignore_ascii_case(layer) {
            return Err("The default wire type cannot be removed".into());
        }
        if !self.wire_layers.iter().any(|l| l.eq_ignore_ascii_case(layer)) {
            return Err(format!("Wire type not found: {layer}"));
        }
        self.wire_layers.retain(|l| !l.eq_ignore_ascii_case(layer));
        self.wire_types.retain(|t| !t.layer.eq_ignore_ascii_case(layer));
        Ok(())
    }

    /// Torna a camada de fio `layer` o tipo padrão (a primeira da lista).
    pub fn set_default_wire_type(&mut self, layer: &str) -> Result<(), String> {
        let Some(k) = self.wire_layers.iter().position(|l| l.eq_ignore_ascii_case(layer)) else {
            return Err(format!("Wire type not found: {layer}"));
        };
        let l = self.wire_layers.remove(k);
        self.wire_layers.insert(0, l);
        Ok(())
    }

    /// Uma listagem legível para a linha de comando.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (k, v) in self.to_pairs() {
            let _ = writeln!(out, "  {k:<16} {v}");
        }
        out
    }

    /// Expande um formato de tag/fio: `%N` número, `%F` família, `%S` folha,
    /// `%D` desenho, `%I` instalação, `%L` localização.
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

/// Um número sem zeros à direita.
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

    /// Tipos de fio: cor, seção e numeração voltam iguais, e um desenho antigo
    /// (sem `OCS_WIRETYPES`) continua com `WIRES` como fio, sem tipo.
    #[test]
    fn wire_types_round_trip_and_old_drawings_keep_wires() {
        let old = Settings::from_pairs([("WIRELAYS", "WIRES")]);
        assert_eq!(old.wire_layers, ["WIRES"]);
        assert!(old.wire_types.is_empty() && old.wire_numbered("WIRES") && old.is_wire_layer("WIRES"));
        assert_eq!(old.wire_type_label("WIRES"), "WIRES");

        let mut s = Settings::default();
        assert_eq!(s.add_wire_type("preto", "1,5", true).unwrap(), "PRETO_1_5MM2");
        assert_eq!(s.add_wire_type("AZUL-CLARO", "0.75 mm²", false).unwrap(), "AZUL-CLARO_0_75MM2");
        assert_eq!(s.add_wire_type("VERDE-AMARELO", "", true).unwrap(), "VERDE-AMARELO");
        assert!(s.add_wire_type("PRETO", "1.50", true).is_err(), "o mesmo tipo duas vezes");
        assert!(s.add_wire_type("PRE;TO", "1", true).is_err() && s.add_wire_type("PRETO", "abc", true).is_err());
        assert_eq!(s.wire_layers, ["WIRES", "PRETO_1_5MM2", "AZUL-CLARO_0_75MM2", "VERDE-AMARELO"]);
        assert!(s.is_wire_layer("preto_1_5mm2") && !s.wire_numbered("AZUL-CLARO_0_75MM2"));
        assert_eq!(s.wire_type_label("PRETO_1_5MM2"), "PRETO 1,5 mm²");
        assert_eq!(s.wire_type_label("VERDE-AMARELO"), "VERDE-AMARELO");

        let back = Settings::from_pairs(s.to_pairs().iter().map(|(k, v)| (k.as_str(), v.as_str())));
        assert_eq!(back, s);

        // O padrão é o primeiro; ele não sai da lista.
        assert_eq!(s.default_wire_layer(), "WIRES");
        assert!(s.remove_wire_type("WIRES").is_err());
        s.set_default_wire_type("PRETO_1_5MM2").unwrap();
        assert_eq!(s.default_wire_layer(), "PRETO_1_5MM2");
        s.remove_wire_type("WIRES").unwrap();
        assert!(s.remove_wire_type("PRETO_1_5MM2").is_err());
        assert_eq!(s.wire_layers, ["PRETO_1_5MM2", "AZUL-CLARO_0_75MM2", "VERDE-AMARELO"]);
        // Curingas da lista (`RED_*`) não são o padrão.
        let w = Settings::from_pairs([("WIRELAYS", "RED_*,WIRES")]);
        assert_eq!(w.default_wire_layer(), "WIRES");
    }

    #[test]
    fn wire_user_fields_modes_and_layer_format() {
        let mut s = Settings::default();
        s.set("OCS_LIVE","OFFLINE").unwrap();
        s.set("OCS_LAYERFMT","%C-%S-%1%2%3%4%5").unwrap();
        let mut fields = std::array::from_fn(|i| (i+1).to_string());
        fields[19] = " |;%25\nção\t ".into();
        let layer=s.add_wire_type_fields("azul","1.5",false,fields).unwrap();
        assert_eq!(layer,"AZUL-1_5MM2-12345");
        let pairs=s.to_pairs();
        assert_eq!(Settings::from_pairs(pairs.iter().map(|(k,v)|(k.as_str(),v.as_str()))),s);
        s.layer_format="%C/".into();
        assert!(s.add_wire_type("red","1",true).is_err());
    }

    #[test]
    fn wire_sizes_and_colors() {
        assert_eq!(normalize_wire_size("2,50").unwrap(), "2.5");
        assert_eq!(normalize_wire_size("10mm2").unwrap(), "10");
        assert_eq!(wire_size_display("0.75"), "0,75 mm²");
        assert_eq!(wire_size_display("1"), "1,0 mm²");
        assert_eq!(wire_size_display("35"), "35,0 mm²");
        assert_eq!(wire_size_display(""), "");
        assert_eq!(wire_size_display_with("1", false), "1.0 mm²");
        assert_eq!(wire_size_display_with("0.75", false), "0.75 mm²");
        assert_eq!(wire_size_display_with("2.5", true), "2,5 mm²");
        assert_eq!(wire_type_layer("PRETO", "0.5"), "PRETO_0_5MM2");
        assert_eq!(wire_color_aci("vermelho"), 1);
        assert_eq!(wire_color_aci("OUTRA"), 7);
        assert!(WIRE_SIZES.iter().all(|s| normalize_wire_size(s).unwrap() == *s));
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
