//! Endereçamento da folha. O índice numérico preserva a ordenação das redes
//! e dos contatos, mesmo quando o rótulo usa letras ou zeros à esquerda.
use crate::geom::{p, HAlign, Prim, P2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Ladder,
    XY,
    X,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub mode: Mode,
    pub origin: P2,
    /// Passos positivos avançam para a direita e para baixo.
    pub dx: f64,
    pub dy: f64,
    pub columns: u32,
    pub rows: u32,
    pub horizontal: String,
    pub vertical: String,
    pub horizontal_first: bool,
    pub delimiter: String,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            mode: Mode::Ladder,
            origin: p(0., 0.),
            dx: 40.,
            dy: 30.,
            columns: 10,
            rows: 8,
            horizontal: "1".into(),
            vertical: "A".into(),
            horizontal_first: true,
            delimiter: "".into(),
        }
    }
}

fn label(first: &str, offset: u32) -> Option<String> {
    if first.is_empty() || first.len() > 8 {
        return None;
    }
    if first.bytes().all(|b| b.is_ascii_digit()) {
        let value = first.parse::<u32>().ok()?.checked_add(offset)?;
        return Some(format!("{value:0width$}", width = first.len()));
    }
    let mut n = 0u64;
    for b in first.bytes() {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        n = n * 26 + u64::from(b.to_ascii_uppercase() - b'A' + 1);
    }
    n += u64::from(offset);
    let mut text = String::new();
    while n > 0 {
        n -= 1;
        text.insert(0, (b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    Some(text)
}

impl Grid {
    pub fn valid(&self) -> bool {
        [self.columns, self.rows].iter().all(|n| (1..=1000).contains(n))
            && self.delimiter.len() <= 16
            && !self.delimiter.contains(['%', '\n', '\r'])
            && self.origin.x.is_finite()
            && self.origin.y.is_finite()
            && self.dx != 0.
            && self.dy != 0.
            && (self.origin.x + self.dx * self.columns as f64).is_finite()
            && (self.origin.y - self.dy * self.rows as f64).is_finite()
            && label(&self.horizontal, self.columns - 1).is_some()
            && label(&self.vertical, self.rows - 1).is_some()
    }

    /// A borda inicial pertence à célula. A final pertence à próxima.
    pub fn index(&self, pt: P2) -> Option<u32> {
        let axis = |d: f64, step: f64, n: u32| {
            // Corrige a imprecisão de bordas como 0,3 / 0,1.
            let scaled = d / step;
            let i = if (scaled - scaled.round()).abs() <= 1e-10 {
                scaled.round()
            } else {
                scaled.floor()
            };
            (i >= 0. && i < n as f64).then_some(i as u32)
        };
        let x = axis(pt.x - self.origin.x, self.dx, self.columns)?;
        match self.mode {
            Mode::Ladder => None,
            Mode::X => Some(x),
            Mode::XY => axis(self.origin.y - pt.y, self.dy, self.rows)?
                .checked_mul(self.columns)?
                .checked_add(x),
        }
    }

    pub fn text(&self, index: u32) -> String {
        if self.mode == Mode::Ladder || self.columns == 0 {
            return index.to_string();
        }
        let x = label(&self.horizontal, index % self.columns).unwrap_or_default();
        if self.mode == Mode::X {
            return x;
        }
        let y = label(&self.vertical, index / self.columns).unwrap_or_default();
        let (first, last) = if self.horizontal_first { (x, y) } else { (y, x) };
        // Dois eixos numéricos sem separação confundiriam as células 1/11 e 11/1.
        let same_kind = first.starts_with(char::is_alphabetic) == last.starts_with(char::is_alphabetic);
        let separator = if same_kind && self.delimiter.is_empty() {
            "."
        } else {
            &self.delimiter
        };
        format!("{first}{separator}{last}")
    }

    pub fn marks(&self, h: f64) -> Vec<Prim> {
        let mut out = vec![];
        if !self.valid() || self.mode == Mode::Ladder {
            return out;
        }
        let mut axis = |count: u32, step: f64, first: &str, along_x: bool| {
            let at = |d: f64, off: f64| {
                self.origin.add(if along_x {
                    p(step * d, off * self.dy.signum())
                } else {
                    p(-off * self.dx.signum(), -step * d)
                })
            };
            for i in 0..=count {
                out.push(Prim::Line {
                    a: at(i as f64, 0.),
                    b: at(i as f64, h),
                });
                if i < count {
                    out.push(Prim::Text {
                        at: at(i as f64 + 0.5, h * 1.5).sub(p(0., h / 2.)),
                        h,
                        text: label(first, i).unwrap(),
                        align: HAlign::Center,
                        rot: 0.,
                    });
                }
            }
        };
        axis(self.columns, self.dx, &self.horizontal, true);
        if self.mode == Mode::XY {
            axis(self.rows, self.dy, &self.vertical, false);
        }
        out
    }

    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "OCS_REFMODE",
                match self.mode {
                    Mode::Ladder => "L",
                    Mode::XY => "XY",
                    Mode::X => "X",
                }
                .into(),
            ),
            ("DATUMX", self.origin.x.to_string()),
            ("DATUMY", self.origin.y.to_string()),
            ("DISTH", self.dx.to_string()),
            ("DISTV", self.dy.to_string()),
            ("OCS_COLS", self.columns.to_string()),
            ("OCS_ROWS", self.rows.to_string()),
            ("CHAR_H", self.horizontal.clone()),
            ("CHAR_V", self.vertical.clone()),
            ("HORIZ_FIRST", u8::from(self.horizontal_first).to_string()),
            ("XY_DELIM", self.delimiter.clone()),
        ]
    }

    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let mut g = self.clone();
        match key {
            "OCS_REFMODE" => {
                g.mode = match value {
                    "L" => Mode::Ladder,
                    "XY" => Mode::XY,
                    "X" => Mode::X,
                    _ => return false,
                }
            }
            "DATUMX" => g.origin.x = value.parse().unwrap_or(f64::NAN),
            "DATUMY" => g.origin.y = value.parse().unwrap_or(f64::NAN),
            "DISTH" => g.dx = value.parse().unwrap_or(0.),
            "DISTV" => g.dy = value.parse().unwrap_or(0.),
            "OCS_COLS" => g.columns = value.parse().unwrap_or(0),
            "OCS_ROWS" => g.rows = value.parse().unwrap_or(0),
            "CHAR_H" => g.horizontal = value.into(),
            "CHAR_V" => g.vertical = value.into(),
            "HORIZ_FIRST" => g.horizontal_first = value == "1",
            "XY_DELIM" => g.delimiter = value.into(),
            _ => return false,
        }
        if !g.valid() {
            return false;
        }
        *self = g;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_grid_edges_and_wd_m() {
        let mut s = crate::settings::Settings::default();
        s.grid = Grid {
            mode: Mode::XY,
            origin: p(10., 20.),
            dx: -10.,
            dy: -5.,
            columns: 3,
            rows: 2,
            horizontal: "09".into(),
            vertical: "Z".into(),
            horizontal_first: false,
            delimiter: ".".into(),
        };
        s.combined_iec = true;
        let pairs = s.to_pairs();
        assert_eq!(
            crate::settings::Settings::from_pairs(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()))),
            s
        );
        let g = &mut s.grid;
        assert_eq!(g.index(p(10., 20.)), Some(0));
        assert_eq!(g.text(g.index(p(0., 25.)).unwrap()), "AA.10");
        assert_eq!(g.index(p(-20., 25.)), None);
        assert_eq!(g.index(p(10., 30.)), None);
        assert_eq!(g.marks(2.).len(), 12);
        g.mode = Mode::X;
        assert_eq!(g.text(g.index(p(7., -800.)).unwrap()), "09");
        for (k, v) in [("DISTH", "0"), ("DISTV", "NaN"), ("OCS_ROWS", "1001"), ("CHAR_V", "!")] {
            assert!(!g.set(k, v));
        }
    }
}
