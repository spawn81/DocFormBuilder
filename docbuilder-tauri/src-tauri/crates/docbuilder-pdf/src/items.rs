//! Elementi disegnati nella pagina (testo libero, linee, rettangoli) e intestazione/piè di pagina.
use crate::create::page_size;
use crate::fallback::{FallbackUse, Variant, pdf_string};
use crate::textedit::{TextEditError, TextEditor};
use lopdf::Object;
use lopdf::content::{Content, Operation};
use serde::{Deserialize, Serialize};

pub type Rgb = [f64; 3];

fn default_family() -> String {
    "sans".into()
}
fn default_size() -> f64 {
    12.0
}
fn black() -> Rgb {
    [0.0, 0.0, 0.0]
}
fn line_width() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ContentItem {
    #[serde(rename_all = "camelCase")]
    Text {
        id: String,
        page: u32,
        /// [x1, y1, x2, y2]: il testo parte dall'angolo in alto a sinistra e va a capo alla larghezza del riquadro
        rect: [f64; 4],
        text: String,
        #[serde(default = "default_family")]
        family: String,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
        #[serde(default = "default_size")]
        size: f64,
        #[serde(default = "black")]
        color: Rgb,
        /// 0 sinistra, 1 centro, 2 destra
        #[serde(default)]
        align: i64,
    },
    #[serde(rename_all = "camelCase")]
    Line {
        id: String,
        page: u32,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default = "line_width")]
        width: f64,
        #[serde(default = "black")]
        color: Rgb,
        #[serde(default)]
        dashed: bool,
    },
    #[serde(rename_all = "camelCase")]
    Rect {
        id: String,
        page: u32,
        rect: [f64; 4],
        #[serde(default = "line_width")]
        width: f64,
        stroke: Option<Rgb>,
        fill: Option<Rgb>,
    },
}
impl ContentItem {
    pub fn page(&self) -> u32 {
        match self {
            Self::Text { page, .. } | Self::Line { page, .. } | Self::Rect { page, .. } => *page,
        }
    }
    pub fn set_page(&mut self, p: u32) {
        match self {
            Self::Text { page, .. } | Self::Line { page, .. } | Self::Rect { page, .. } => {
                *page = p
            }
        }
    }
}

/// Testo da riportare in alto/in basso: sinistra, centro, destra.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Slots {
    pub left: String,
    pub center: String,
    pub right: String,
}

impl Slots {
    fn is_empty(&self) -> bool {
        self.left.is_empty() && self.center.is_empty() && self.right.is_empty()
    }
}

/// Intestazione e piè di pagina. Segnaposto: `{page}`, `{pages}`, `{date}`, `{title}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeaderFooter {
    pub header: Slots,
    pub footer: Slots,
    pub title: String,
    pub family: String,
    pub size: f64,
    pub color: Rgb,
    /// distanza dai bordi superiore/inferiore e laterali, in punti
    pub margin_y: f64,
    pub margin_x: f64,
    /// linea sotto l'intestazione e sopra il piè di pagina
    pub rule: bool,
    pub skip_first: bool,
    /// numero della prima pagina (per {page})
    pub first_number: u32,
}

impl Default for HeaderFooter {
    fn default() -> Self {
        Self {
            header: Slots::default(),
            footer: Slots::default(),
            title: String::new(),
            family: "sans".into(),
            size: 9.0,
            color: [0.35, 0.35, 0.35],
            margin_y: 28.0,
            margin_x: 40.0,
            rule: true,
            skip_first: false,
            first_number: 1,
        }
    }
}

impl HeaderFooter {
    pub fn is_empty(&self) -> bool {
        self.header.is_empty() && self.footer.is_empty()
    }
}

fn variant(family: &str, bold: bool, italic: bool) -> Variant {
    Variant {
        serif: family == "serif",
        bold,
        italic,
    }
}

/// Data di oggi come gg/mm/aaaa (calendario gregoriano, UTC).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}/{m:02}/{}", if m <= 2 { y + 1 } else { y })
}

fn substitute(template: &str, page: u32, pages: u32, hf: &HeaderFooter) -> String {
    template
        .replace("{page}", &page.to_string())
        .replace("{pages}", &pages.to_string())
        .replace("{date}", &today())
        .replace("{title}", &hf.title)
}

struct TextSpec<'a> {
    page_id: lopdf::ObjectId,
    /// angolo in alto a sinistra
    x: f64,
    y_top: f64,
    width: Option<f64>,
    text: &'a str,
    var: Variant,
    size: f64,
    color: Rgb,
    align: i64,
}

fn rgb_op(op: &str, c: Rgb) -> Operation {
    Operation::new(op, c.iter().map(|v| Object::Real(*v as f32)).collect())
}

fn real(v: f64) -> Object {
    Object::Real(v as f32)
}

impl TextEditor {
    fn text_width(var: Variant, s: &str, size: f64) -> Result<f64, TextEditError> {
        let mut w = 0.0;
        for ch in s.chars() {
            w += FallbackUse::width(var, ch)
                .ok_or_else(|| TextEditError::MissingGlyphs(vec![ch]))?
                / 1000.0
                * size;
        }
        Ok(w)
    }

    /// Righe del testo, a capo per larghezza e agli `\n`.
    fn wrap(
        var: Variant,
        text: &str,
        size: f64,
        width: Option<f64>,
    ) -> Result<Vec<String>, TextEditError> {
        let mut lines = vec![];
        for para in text.split('\n') {
            let Some(max) = width else {
                lines.push(para.to_string());
                continue;
            };
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{cur} {word}")
                };
                if cur.is_empty() || Self::text_width(var, &cand, size)? <= max {
                    cur = cand;
                } else {
                    lines.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                }
            }
            lines.push(cur);
        }
        Ok(lines)
    }

    fn append_ops(
        &mut self,
        page_id: lopdf::ObjectId,
        ops: Vec<Operation>,
    ) -> Result<(), TextEditError> {
        let mut content = Content::decode(&self.doc.get_page_content(page_id))?;
        content.operations.extend(ops);
        self.doc.change_page_content(page_id, content.encode()?)?;
        Ok(())
    }

    fn draw_text_spec(&mut self, t: &TextSpec) -> Result<(), TextEditError> {
        let lines = Self::wrap(t.var, t.text, t.size, t.width)?;
        let fb = self
            .fallbacks
            .entry(t.var)
            .or_insert_with(|| FallbackUse::new(t.var));
        fb.pages.insert(t.page_id);
        let mut ops = vec![Operation::new("q", vec![]), rgb_op("rg", t.color)];
        let leading = t.size * 1.2;
        for (i, line) in lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let w = Self::text_width(t.var, line, t.size)?;
            let x = match (t.width, t.align) {
                (Some(bw), 1) => t.x + (bw - w) / 2.0,
                (Some(bw), 2) => t.x + bw - w,
                _ => t.x,
            };
            let y = t.y_top - t.size * 0.8 - leading * i as f64;
            let mut bytes = vec![];
            for ch in line.chars() {
                let cid = fb
                    .cid(ch)
                    .ok_or_else(|| TextEditError::MissingGlyphs(vec![ch]))?;
                bytes.extend_from_slice(&cid.to_be_bytes());
            }
            ops.push(Operation::new("BT", vec![]));
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(t.var.resource_name().into_bytes()),
                    real(t.size),
                ],
            ));
            ops.push(Operation::new(
                "Tm",
                vec![1.into(), 0.into(), 0.into(), 1.into(), real(x), real(y)],
            ));
            ops.push(Operation::new(
                "TJ",
                vec![Object::Array(vec![pdf_string(bytes)])],
            ));
            ops.push(Operation::new("ET", vec![]));
        }
        ops.push(Operation::new("Q", vec![]));
        self.append_ops(t.page_id, ops)
    }

    fn page_id(&self, page: u32) -> Result<lopdf::ObjectId, TextEditError> {
        self.doc
            .get_pages()
            .get(&page)
            .copied()
            .ok_or(TextEditError::PageNotFound(page))
    }

    /// Disegna un elemento nella pagina.
    pub fn draw_item(&mut self, item: &ContentItem) -> Result<(), TextEditError> {
        match item {
            ContentItem::Text {
                page,
                rect,
                text,
                family,
                bold,
                italic,
                size,
                color,
                align,
                ..
            } => {
                let page_id = self.page_id(*page)?;
                let (x1, x2) = (rect[0].min(rect[2]), rect[0].max(rect[2]));
                let y_top = rect[1].max(rect[3]);
                self.draw_text_spec(&TextSpec {
                    page_id,
                    x: x1,
                    y_top,
                    width: Some(x2 - x1),
                    text,
                    var: variant(family, *bold, *italic),
                    size: *size,
                    color: *color,
                    align: *align,
                })
            }
            ContentItem::Line {
                page,
                x1,
                y1,
                x2,
                y2,
                width,
                color,
                dashed,
                ..
            } => {
                let page_id = self.page_id(*page)?;
                let mut ops = vec![
                    Operation::new("q", vec![]),
                    rgb_op("RG", *color),
                    Operation::new("w", vec![real(*width)]),
                ];
                if *dashed {
                    ops.push(Operation::new(
                        "d",
                        vec![
                            Object::Array(vec![real(width * 3.0), real(width * 2.0)]),
                            0.into(),
                        ],
                    ));
                }
                ops.push(Operation::new("m", vec![real(*x1), real(*y1)]));
                ops.push(Operation::new("l", vec![real(*x2), real(*y2)]));
                ops.push(Operation::new("S", vec![]));
                ops.push(Operation::new("Q", vec![]));
                self.append_ops(page_id, ops)
            }
            ContentItem::Rect {
                page,
                rect,
                width,
                stroke,
                fill,
                ..
            } => {
                let page_id = self.page_id(*page)?;
                let (x, y) = (rect[0].min(rect[2]), rect[1].min(rect[3]));
                let mut ops = vec![Operation::new("q", vec![])];
                if let Some(f) = fill {
                    ops.push(rgb_op("rg", *f));
                }
                if let Some(s) = stroke {
                    ops.push(rgb_op("RG", *s));
                    ops.push(Operation::new("w", vec![real(*width)]));
                }
                ops.push(Operation::new(
                    "re",
                    vec![
                        real(x),
                        real(y),
                        real((rect[2] - rect[0]).abs()),
                        real((rect[3] - rect[1]).abs()),
                    ],
                ));
                let paint = match (fill.is_some(), stroke.is_some()) {
                    (true, true) => "B",
                    (true, false) => "f",
                    (false, true) => "S",
                    (false, false) => "n",
                };
                ops.push(Operation::new(paint, vec![]));
                ops.push(Operation::new("Q", vec![]));
                self.append_ops(page_id, ops)
            }
        }
    }

    /// Aggiunge a ogni pagina l'intestazione e il piè di pagina.
    pub fn draw_header_footer(&mut self, hf: &HeaderFooter) -> Result<(), TextEditError> {
        let order: Vec<lopdf::ObjectId> = self.doc.get_pages().into_values().collect();
        self.draw_header_footer_on(hf, &order)
    }
    /// Intestazione e piè di pagina sulle pagine `order`, nell'ordine in cui compariranno.
    pub fn draw_header_footer_on(
        &mut self,
        hf: &HeaderFooter,
        order: &[lopdf::ObjectId],
    ) -> Result<(), TextEditError> {
        if hf.is_empty() {
            return Ok(());
        }
        let pages: Vec<(u32, lopdf::ObjectId)> = order
            .iter()
            .enumerate()
            .map(|(i, id)| (i as u32 + 1, *id))
            .collect();
        let total = pages.len() as u32;
        let var = variant(&hf.family, false, false);
        for (n, pid) in pages {
            if hf.skip_first && n == 1 {
                continue;
            }
            let number = hf.first_number + n - 1 - u32::from(hf.skip_first);
            let shown_total = hf.first_number + total - 1 - u32::from(hf.skip_first);
            let (w, h) = page_size(&self.doc, pid);
            let usable = (w - 2.0 * hf.margin_x).max(10.0);
            let rows = [
                (&hf.header, h - hf.margin_y, true),
                (&hf.footer, hf.margin_y + hf.size, false),
            ];
            for (slots, y_top, is_header) in rows {
                for (text, align) in [(&slots.left, 0), (&slots.center, 1), (&slots.right, 2)] {
                    if text.is_empty() {
                        continue;
                    }
                    let t = substitute(text, number, shown_total, hf);
                    self.draw_text_spec(&TextSpec {
                        page_id: pid,
                        x: hf.margin_x,
                        y_top,
                        width: Some(usable),
                        text: &t,
                        var,
                        size: hf.size,
                        color: hf.color,
                        align,
                    })?;
                }
                if hf.rule && !slots.is_empty() {
                    let y = if is_header {
                        y_top - hf.size * 1.5
                    } else {
                        y_top + hf.size * 0.4
                    };
                    let ops = vec![
                        Operation::new("q", vec![]),
                        rgb_op("RG", [0.6, 0.6, 0.6]),
                        Operation::new("w", vec![real(0.5)]),
                        Operation::new("m", vec![real(hf.margin_x), real(y)]),
                        Operation::new("l", vec![real(w - hf.margin_x), real(y)]),
                        Operation::new("S", vec![]),
                        Operation::new("Q", vec![]),
                    ];
                    self.append_ops(pid, ops)?;
                }
            }
        }
        Ok(())
    }
}
