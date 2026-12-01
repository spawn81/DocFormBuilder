//! Generazione dei flussi di aspetto (`/AP /N`) dei campi.
//!
//! Le metriche usano Liberation Sans, compatibile con Helvetica.
use ttf_parser::Face;

const SANS: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");

fn face() -> Face<'static> {
    Face::parse(SANS, 0).expect("font incorporato")
}

/// Larghezza del testo in punti.
pub fn text_width(text: &str, size: f64) -> f64 {
    let f = face();
    let upem = f.units_per_em() as f64;
    text.chars()
        .map(|c| {
            f.glyph_index(c)
                .and_then(|g| f.glyph_hor_advance(g))
                .unwrap_or(0) as f64
                / upem
                * size
        })
        .sum()
}

/// Codifica WinAnsi (CP1252); i caratteri non rappresentabili diventano `?`.
pub fn winansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c as u32 {
            0..=0x7F | 0xA0..=0xFF => c as u32 as u8,
            _ => match c {
                '€' => 0x80,
                '‚' => 0x82,
                'ƒ' => 0x83,
                '„' => 0x84,
                '…' => 0x85,
                '†' => 0x86,
                '‡' => 0x87,
                'ˆ' => 0x88,
                '‰' => 0x89,
                'Š' => 0x8A,
                '‹' => 0x8B,
                'Œ' => 0x8C,
                'Ž' => 0x8E,
                '‘' => 0x91,
                '’' => 0x92,
                '“' => 0x93,
                '”' => 0x94,
                '•' => 0x95,
                '–' => 0x96,
                '—' => 0x97,
                '˜' => 0x98,
                '™' => 0x99,
                'š' => 0x9A,
                '›' => 0x9B,
                'œ' => 0x9C,
                'ž' => 0x9E,
                'Ÿ' => 0x9F,
                _ => b'?',
            },
        })
        .collect()
}

fn literal(bytes: &[u8]) -> Vec<u8> {
    let mut o = vec![b'('];
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                o.push(b'\\');
                o.push(b);
            }
            32..=126 => o.push(b),
            _ => o.extend(format!("\\{b:03o}").bytes()),
        }
    }
    o.push(b')');
    o
}

fn rgb(c: [f64; 3]) -> String {
    format!("{:.3} {:.3} {:.3}", c[0], c[1], c[2])
}

#[derive(Debug, Clone)]
pub struct Look {
    pub w: f64,
    pub h: f64,
    pub background: Option<[f64; 3]>,
    pub border: Option<[f64; 3]>,
    pub border_width: f64,
}

impl Look {
    fn frame(&self) -> String {
        let mut s = String::new();
        if let Some(bg) = self.background {
            s += &format!("q {} rg 0 0 {:.2} {:.2} re f Q\n", rgb(bg), self.w, self.h);
        }
        if let (Some(bc), true) = (self.border, self.border_width > 0.0) {
            let b = self.border_width;
            s += &format!(
                "q {} RG {:.2} w {:.2} {:.2} {:.2} {:.2} re S Q\n",
                rgb(bc),
                b,
                b / 2.0,
                b / 2.0,
                self.w - b,
                self.h - b
            );
        }
        s
    }
}

pub struct TextSpec<'a> {
    pub text: &'a str,
    pub font_size: f64,
    pub quadding: i64,
    pub multiline: bool,
    pub comb: Option<i64>,
}

/// Contenuto dello stream di aspetto di un campo di testo.
pub fn text_stream(look: &Look, spec: &TextSpec) -> Vec<u8> {
    let bw = look.border_width.max(1.0);
    let mut out = look.frame();
    if spec.text.is_empty() {
        return out.into_bytes();
    }
    let avail_w = (look.w - 2.0 * bw - 4.0).max(1.0);
    let fs = if spec.font_size > 0.0 {
        spec.font_size
    } else if spec.multiline {
        12.0
    } else {
        let by_height = (look.h - 2.0 * bw - 2.0) / 1.15;
        let unit = text_width(spec.text, 1.0).max(0.001);
        by_height.min(avail_w / unit).clamp(4.0, 12.0)
    };
    let mut body: Vec<u8> = vec![];
    body.extend(
        format!(
            "/Tx BMC q {:.2} {:.2} {:.2} {:.2} re W n BT /Helv {:.2} Tf 0 g\n",
            bw,
            bw,
            look.w - 2.0 * bw,
            look.h - 2.0 * bw,
            fs
        )
        .bytes(),
    );
    if let Some(n) = spec.comb.filter(|n| *n > 0) {
        let cell = look.w / n as f64;
        let y = (look.h - fs * 0.716) / 2.0;
        let mut x_prev = 0.0;
        for (i, ch) in spec.text.chars().take(n as usize).enumerate() {
            let cw = text_width(&ch.to_string(), fs);
            let x = cell * i as f64 + (cell - cw) / 2.0;
            body.extend(
                format!("{:.2} {:.2} Td ", x - x_prev, if i == 0 { y } else { 0.0 }).bytes(),
            );
            body.extend(literal(&winansi(&ch.to_string())));
            body.extend(b" Tj\n");
            x_prev = x;
        }
    } else {
        let lines: Vec<String> = if spec.multiline {
            wrap(spec.text, avail_w, fs)
        } else {
            vec![spec.text.replace('\n', " ")]
        };
        let leading = fs * 1.15;
        let mut y = if spec.multiline {
            look.h - bw - 2.0 - fs * 0.93
        } else {
            (look.h - fs * 0.716) / 2.0
        };
        let (mut px, mut py) = (0.0, 0.0);
        for line in &lines {
            let tw = text_width(line, fs);
            let x = match spec.quadding {
                1 => ((look.w - tw) / 2.0).max(bw + 2.0),
                2 => (look.w - bw - 2.0 - tw).max(bw + 2.0),
                _ => bw + 2.0,
            };
            body.extend(format!("{:.2} {:.2} Td ", x - px, y - py).bytes());
            body.extend(literal(&winansi(line)));
            body.extend(b" Tj\n");
            px = x;
            py = y;
            y -= leading;
        }
    }
    body.extend(b"ET Q EMC\n");
    out.push_str("");
    let mut v = out.into_bytes();
    v.extend(body);
    v
}

/// Va a capo per larghezza, rispettando i ritorni a capo espliciti.
pub fn wrap(text: &str, width: f64, fs: f64) -> Vec<String> {
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let candidate = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if text_width(&candidate, fs) <= width || cur.is_empty() {
                cur = candidate;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        lines.push(cur);
    }
    lines
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkStyle {
    Check,
    Cross,
    Circle,
}

/// Stream per lo stato "on" (`on = true`) o "off" di checkbox e radio.
pub fn button_stream(look: &Look, style: MarkStyle, on: bool) -> Vec<u8> {
    let (w, h) = (look.w, look.h);
    let mut s = String::new();
    if style == MarkStyle::Circle {
        let r = (w.min(h)) / 2.0;
        let k = 0.5523 * r;
        let ellipse = |cx: f64, cy: f64, r: f64, k: f64| {
            format!(
                "{:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c\n",
                cx + r,
                cy,
                cx + r,
                cy + k,
                cx + k,
                cy + r,
                cx,
                cy + r,
                cx - k,
                cy + r,
                cx - r,
                cy + k,
                cx - r,
                cy,
                cx - r,
                cy - k,
                cx - k,
                cy - r,
                cx,
                cy - r,
                cx + k,
                cy - r,
                cx + r,
                cy - k,
                cx + r,
                cy
            )
        };
        let (cx, cy) = (w / 2.0, h / 2.0);
        if let Some(bg) = look.background {
            s += &format!("q {} rg {} f Q\n", rgb(bg), ellipse(cx, cy, r, k));
        }
        if let Some(bc) = look.border {
            let b = look.border_width.max(0.5);
            s += &format!(
                "q {} RG {:.2} w {} S Q\n",
                rgb(bc),
                b,
                ellipse(cx, cy, r - b / 2.0, k * (r - b / 2.0) / r)
            );
        }
        if on {
            let rr = r * 0.45;
            s += &format!("q 0 g {} f Q\n", ellipse(cx, cy, rr, 0.5523 * rr));
        }
    } else {
        s += &look.frame();
        if on {
            let m = w.min(h);
            let (ox, oy) = ((w - m) / 2.0, (h - m) / 2.0);
            match style {
                MarkStyle::Check => {
                    s += &format!(
                        "q 0 g {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h f Q\n",
                        ox + 0.2 * m,
                        oy + 0.52 * m,
                        ox + 0.3 * m,
                        oy + 0.62 * m,
                        ox + 0.43 * m,
                        oy + 0.42 * m,
                        ox + 0.72 * m,
                        oy + 0.82 * m,
                        ox + 0.82 * m,
                        oy + 0.74 * m,
                        ox + 0.43 * m,
                        oy + 0.2 * m
                    );
                }
                _ => {
                    let (a, b) = (0.22 * m, 0.78 * m);
                    s += &format!(
                        "q 0 G {:.2} w {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} m {:.2} {:.2} l S Q\n",
                        (m * 0.09).max(1.0),
                        ox + a,
                        oy + a,
                        ox + b,
                        oy + b,
                        ox + a,
                        oy + b,
                        ox + b,
                        oy + a
                    );
                }
            }
        }
    }
    s.into_bytes()
}
