//! Estrazione e sostituzione di righe di testo negli stream di contenuto.
//!
//! Strategia: ogni operatore di testo originale della riga viene trasformato in un
//! "avanzamento puro" (`[-n] TJ`), tranne il primo, che scrive il nuovo testo. Il punto
//! corrente dopo ogni operatore resta identico all'originale, quindi nulla di ciò che segue
//! si sposta. Il testo vecchio non rimane nel file.
use crate::cmap::parse_to_unicode;
use crate::fallback::{FallbackUse, Variant, pdf_string};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, ObjectId};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, thiserror::Error)]
pub enum TextEditError {
    #[error("pagina {0} non trovata")]
    PageNotFound(u32),
    #[error("riga di testo {0} non trovata")]
    RunNotFound(usize),
    #[error("il font della riga non contiene i caratteri: {0:?}")]
    MissingGlyphs(Vec<char>),
    #[error("errore PDF: {0}")]
    Pdf(String),
}

impl From<lopdf::Error> for TextEditError {
    fn from(e: lopdf::Error) -> Self {
        Self::Pdf(e.to_string())
    }
}

type M = [f64; 6];
const IDENT: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(a: M, b: M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn translate(x: f64, y: f64) -> M {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn num(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn nums(ops: &[Object]) -> Vec<f64> {
    ops.iter().filter_map(num).collect()
}

// ---------------------------------------------------------------- font

#[derive(Debug, Default, Clone)]
pub struct FontInfo {
    pub base_font: String,
    pub two_byte: bool,
    pub to_unicode: HashMap<u32, String>,
    pub inverse: HashMap<char, u32>,
    /// `inverse` va limitato ai codici già usati nella pagina (glifi disponibili sconosciuti)
    usage_filter: bool,
    widths: HashMap<u32, f64>,
    default_width: f64,
}

impl FontInfo {
    fn width(&self, code: u32) -> f64 {
        self.widths
            .get(&code)
            .copied()
            .unwrap_or(self.default_width)
    }

    fn codes(&self, bytes: &[u8]) -> Vec<u32> {
        if self.two_byte {
            bytes
                .chunks(2)
                .map(|c| {
                    if c.len() == 2 {
                        (c[0] as u32) << 8 | c[1] as u32
                    } else {
                        c[0] as u32
                    }
                })
                .collect()
        } else {
            bytes.iter().map(|b| *b as u32).collect()
        }
    }

    fn decode(&self, bytes: &[u8]) -> String {
        self.codes(bytes)
            .iter()
            .map(|c| {
                self.to_unicode
                    .get(c)
                    .cloned()
                    .unwrap_or_else(|| "\u{FFFD}".into())
            })
            .collect()
    }

    pub fn encode(&self, text: &str) -> Result<Vec<u8>, Vec<char>> {
        let mut out = vec![];
        let mut missing = vec![];
        for ch in text.chars() {
            match self.inverse.get(&ch) {
                Some(code) if self.two_byte => out.extend_from_slice(&(*code as u16).to_be_bytes()),
                Some(code) => out.push(*code as u8),
                None => {
                    if !missing.contains(&ch) {
                        missing.push(ch)
                    }
                }
            }
        }
        if missing.is_empty() {
            Ok(out)
        } else {
            Err(missing)
        }
    }
}

fn dict_of<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a lopdf::Dictionary> {
    match o {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn resolve<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    match o {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(o),
        _ => o,
    }
}

/// Codifica di un font semplice: codifica di base più `/Differences`.
fn simple_encoding(doc: &Document, font: &lopdf::Dictionary, subtype: &[u8]) -> HashMap<u32, char> {
    let default_base: &[u8] = if subtype == b"TrueType" {
        b"WinAnsiEncoding"
    } else {
        b"StandardEncoding"
    };
    let mut base: Vec<u8> = default_base.to_vec();
    let mut diffs: Vec<Object> = vec![];
    match font.get(b"Encoding").ok().map(|o| resolve(doc, o)) {
        Some(Object::Name(n)) => base = n.clone(),
        Some(Object::Dictionary(d)) => {
            if let Some(Object::Name(n)) = d.get(b"BaseEncoding").ok().map(|o| resolve(doc, o)) {
                base = n.clone();
            }
            if let Some(Object::Array(a)) = d.get(b"Differences").ok().map(|o| resolve(doc, o)) {
                diffs = a.clone();
            }
        }
        _ => {}
    }
    let mut map = HashMap::new();
    for code in 0x20..=0xFFu32 {
        if let Some(ch) = crate::encoding::base_char(&base, code) {
            map.insert(code, ch);
        }
    }
    let mut code = 0u32;
    for o in &diffs {
        match o {
            Object::Integer(i) => code = (*i).max(0) as u32,
            Object::Name(n) => {
                if let Some(ch) = crate::encoding::glyph_char(&String::from_utf8_lossy(n)) {
                    map.insert(code, ch);
                }
                code += 1;
            }
            _ => {}
        }
    }
    map
}

/// Dati del font TrueType/OpenType incorporato, se presente.
fn embedded_font_data(doc: &Document, font: &lopdf::Dictionary) -> Option<Vec<u8>> {
    let desc = font
        .get(b"FontDescriptor")
        .ok()
        .and_then(|o| dict_of(doc, o))?;
    let key = [&b"FontFile2"[..], b"FontFile3"]
        .into_iter()
        .find(|k| desc.has(k))?;
    match resolve(doc, desc.get(key).ok()?) {
        Object::Stream(s) => s.decompressed_content().ok(),
        _ => None,
    }
}

/// Codici di un font semplice il cui glifo esiste nel sottoinsieme incorporato.
/// `None` se il font non è leggibile o non ha una cmap utilizzabile.
fn embedded_glyph_codes(
    doc: &Document,
    font: &lopdf::Dictionary,
    enc: &HashMap<u32, char>,
) -> Option<std::collections::HashSet<u32>> {
    let data = embedded_font_data(doc, font)?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    let mut set = std::collections::HashSet::new();
    let mut mapped = 0;
    for (code, ch) in enc {
        let gid = face
            .glyph_index(*ch)
            .or_else(|| face.glyph_index(char::from_u32(0xF000 + code)?));
        if let Some(gid) = gid {
            mapped += 1;
            if ch.is_whitespace() || face.glyph_bounding_box(gid).is_some() {
                set.insert(*code);
            }
        }
    }
    (mapped > 0).then_some(set)
}

/// glyph id -> carattere dalla cmap Unicode del font incorporato.
fn embedded_gid_unicode(doc: &Document, font: &lopdf::Dictionary) -> Option<HashMap<u32, char>> {
    let desc_font = font
        .get(b"DescendantFonts")
        .ok()
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
        .and_then(|a| a.first())
        .and_then(|o| dict_of(doc, o))?;
    let data = embedded_font_data(doc, desc_font)?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    let mut map = HashMap::new();
    for sub in face.tables().cmap?.subtables {
        if !sub.is_unicode() {
            continue;
        }
        sub.codepoints(|cp| {
            if let (Some(ch), Some(g)) = (char::from_u32(cp), sub.glyph_index(cp)) {
                map.entry(g.0 as u32).or_insert(ch);
            }
        });
    }
    (!map.is_empty()).then_some(map)
}

fn load_font(doc: &Document, font: &lopdf::Dictionary) -> FontInfo {
    let subtype = font
        .get(b"Subtype")
        .ok()
        .and_then(|o| o.as_name().ok())
        .unwrap_or(b"");
    let mut info = FontInfo {
        base_font: font
            .get(b"BaseFont")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .unwrap_or_default(),
        two_byte: subtype == b"Type0",
        ..Default::default()
    };
    if let Ok(tu) = font.get(b"ToUnicode")
        && let Object::Stream(s) = resolve(doc, tu)
        && let Ok(data) = s.decompressed_content()
    {
        info.to_unicode = parse_to_unicode(&data);
    }
    for (code, s) in &info.to_unicode {
        let mut it = s.chars();
        if let (Some(c), None) = (it.next(), it.next()) {
            info.inverse.entry(c).or_insert(*code);
        }
    }
    let has_to_unicode = !info.to_unicode.is_empty();
    if !info.two_byte {
        // Font semplice: i caratteri non coperti dalla ToUnicode vengono dalla codifica
        let enc = simple_encoding(doc, font, subtype);
        let available = embedded_glyph_codes(doc, font, &enc);
        for (code, ch) in &enc {
            info.to_unicode
                .entry(*code)
                .or_insert_with(|| ch.to_string());
        }
        if !has_to_unicode {
            for (code, ch) in &enc {
                if available.as_ref().is_none_or(|a| a.contains(code)) {
                    info.inverse.entry(*ch).or_insert(*code);
                }
            }
            info.usage_filter = available.is_none();
        }
    } else if !has_to_unicode && let Some(map) = embedded_gid_unicode(doc, font) {
        // Font composto senza ToUnicode: CID = GID, i caratteri vengono dalla cmap del font incorporato
        for (gid, ch) in map {
            info.inverse.entry(ch).or_insert(gid);
            info.to_unicode.insert(gid, ch.to_string());
        }
    }
    if info.two_byte {
        let desc = font
            .get(b"DescendantFonts")
            .ok()
            .map(|o| resolve(doc, o))
            .and_then(|o| o.as_array().ok())
            .and_then(|a| a.first())
            .and_then(|o| dict_of(doc, o));
        if let Some(d) = desc {
            info.default_width = d.get(b"DW").ok().and_then(num).unwrap_or(1000.0);
            if let Some(Object::Array(w)) = d.get(b"W").ok().map(|o| resolve(doc, o)) {
                let mut i = 0;
                while i < w.len() {
                    let Some(first) = num(resolve(doc, &w[i])) else {
                        break;
                    };
                    match w.get(i + 1).map(|o| resolve(doc, o)) {
                        Some(Object::Array(list)) => {
                            for (k, v) in list.iter().enumerate() {
                                if let Some(v) = num(resolve(doc, v)) {
                                    info.widths.insert(first as u32 + k as u32, v);
                                }
                            }
                            i += 2;
                        }
                        Some(last) => {
                            let (Some(last), Some(v)) =
                                (num(last), w.get(i + 2).and_then(|o| num(resolve(doc, o))))
                            else {
                                break;
                            };
                            for c in first as u32..=last as u32 {
                                info.widths.insert(c, v);
                            }
                            i += 3;
                        }
                        None => break,
                    }
                }
            }
        }
    } else {
        let first = font.get(b"FirstChar").ok().and_then(num).unwrap_or(0.0) as u32;
        if let Some(Object::Array(w)) = font.get(b"Widths").ok().map(|o| resolve(doc, o)) {
            for (k, v) in w.iter().enumerate() {
                if let Some(v) = num(resolve(doc, v)) {
                    info.widths.insert(first + k as u32, v);
                }
            }
        }
        info.default_width = font
            .get(b"FontDescriptor")
            .ok()
            .and_then(|o| dict_of(doc, o))
            .and_then(|d| d.get(b"MissingWidth").ok().and_then(num))
            .unwrap_or(0.0);
    }
    info
}

// ---------------------------------------------------------------- interprete

#[derive(Clone)]
struct GState {
    ctm: M,
    font: Vec<u8>,
    size: f64,
    tc: f64,
    tw: f64,
    tz: f64,
    tl: f64,
    /// ritagli rettangolari attivi (annidati): indice dell'operatore `re`, rettangolo [x, y, w, h] e CTM
    clips: Vec<(usize, [f64; 4], M)>,
    /// operatori che impostano il colore di riempimento (`g`, `rg`, `k`, oppure `cs` e `sc`)
    fill: Vec<Operation>,
}

impl Default for GState {
    fn default() -> Self {
        Self {
            ctm: IDENT,
            font: vec![],
            size: 0.0,
            tc: 0.0,
            tw: 0.0,
            tz: 100.0,
            tl: 0.0,
            clips: vec![],
            fill: vec![],
        }
    }
}

/// Un operatore Tj o TJ.
#[derive(Debug, Clone)]
struct Fragment {
    op_index: usize,
    bt: usize,
    font: Vec<u8>,
    size: f64,
    eff_size: f64,
    bytes: Vec<u8>,
    x: f64,
    y: f64,
    end_x: f64,
    /// avanzamento in spazio testo (unità di testo, Th già applicato)
    advance: f64,
    tz: f64,
    tc: f64,
    tw: f64,
    ctm: M,
    clips: Vec<(usize, [f64; 4], M)>,
    /// matrice del testo e della riga nel momento in cui il frammento viene mostrato
    tm: M,
    tlm: M,
    fill: Vec<Operation>,
}

fn show_bytes(ops: &[Object]) -> Vec<u8> {
    let mut v = vec![];
    for o in ops {
        match o {
            Object::String(s, _) => v.extend_from_slice(s),
            Object::Array(a) => {
                for e in a {
                    if let Object::String(s, _) = e {
                        v.extend_from_slice(s)
                    }
                }
            }
            _ => {}
        }
    }
    v
}

fn advance_of(font: &FontInfo, st: &GState, operand: &[Object]) -> f64 {
    let th = st.tz / 100.0;
    let mut tx = 0.0;
    let add_str = |s: &[u8], tx: &mut f64| {
        for code in font.codes(s) {
            *tx += (font.width(code) / 1000.0 * st.size
                + st.tc
                + if !font.two_byte && code == 32 {
                    st.tw
                } else {
                    0.0
                })
                * th;
        }
    };
    for o in operand {
        match o {
            Object::String(s, _) => add_str(s, &mut tx),
            Object::Array(a) => {
                for e in a {
                    match e {
                        Object::String(s, _) => add_str(s, &mut tx),
                        other => {
                            if let Some(n) = num(other) {
                                tx -= n / 1000.0 * st.size * th
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    tx
}

struct Analysis {
    content: Content,
    fonts: BTreeMap<Vec<u8>, FontInfo>,
    fragments: Vec<Fragment>,
}

fn analyze(doc: &Document, page_id: ObjectId) -> Result<Analysis, TextEditError> {
    let data = doc.get_page_content(page_id);
    let content = Content::decode(&data)?;
    let mut fonts = BTreeMap::new();
    if let Ok(map) = doc.get_page_fonts(page_id) {
        for (name, d) in map {
            fonts.insert(name, load_font(doc, d));
        }
    }
    let default_font = FontInfo::default();
    let mut gs = GState::default();
    let mut stack: Vec<GState> = vec![];
    let (mut tm, mut tlm) = (IDENT, IDENT);
    let mut bt = 0usize;
    let mut fragments = vec![];

    let mut last_re: Option<(usize, [f64; 4], M)> = None;
    for (i, op) in content.operations.iter().enumerate() {
        let a = nums(&op.operands);
        match op.operator.as_str() {
            "q" => stack.push(gs.clone()),
            "Q" => {
                if let Some(s) = stack.pop() {
                    gs = s
                }
            }
            "cm" if a.len() == 6 => gs.ctm = mul([a[0], a[1], a[2], a[3], a[4], a[5]], gs.ctm),
            "re" if a.len() == 4 => last_re = Some((i, [a[0], a[1], a[2], a[3]], gs.ctm)),
            "W" | "W*" => {
                if let Some(c) = last_re {
                    gs.clips.push(c);
                }
            }
            "BT" => {
                bt += 1;
                tm = IDENT;
                tlm = IDENT
            }
            "Tf" => {
                if let Some(Object::Name(n)) = op.operands.first() {
                    gs.font = n.clone()
                }
                if let Some(s) = op.operands.get(1).and_then(num) {
                    gs.size = s
                }
            }
            "g" | "rg" | "k" | "cs" => gs.fill = vec![op.clone()],
            "sc" | "scn" => {
                if gs.fill.first().is_some_and(|o| o.operator == "cs") {
                    gs.fill.truncate(1);
                    gs.fill.push(op.clone());
                } else {
                    gs.fill = vec![op.clone()];
                }
            }
            "Tc" if !a.is_empty() => gs.tc = a[0],
            "Tw" if !a.is_empty() => gs.tw = a[0],
            "Tz" if !a.is_empty() => gs.tz = a[0],
            "TL" if !a.is_empty() => gs.tl = a[0],
            "Tm" if a.len() == 6 => {
                tm = [a[0], a[1], a[2], a[3], a[4], a[5]];
                tlm = tm
            }
            "Td" if a.len() == 2 => {
                tlm = mul(translate(a[0], a[1]), tlm);
                tm = tlm
            }
            "TD" if a.len() == 2 => {
                gs.tl = -a[1];
                tlm = mul(translate(a[0], a[1]), tlm);
                tm = tlm
            }
            "T*" => {
                tlm = mul(translate(0.0, -gs.tl), tlm);
                tm = tlm
            }
            "Tj" | "TJ" | "'" | "\"" => {
                if op.operator == "'" || op.operator == "\"" {
                    tlm = mul(translate(0.0, -gs.tl), tlm);
                    tm = tlm;
                }
                let font = fonts.get(&gs.font).unwrap_or(&default_font);
                let operand: &[Object] = if op.operator == "\"" {
                    &op.operands[2.min(op.operands.len())..]
                } else {
                    &op.operands
                };
                let adv = advance_of(font, &gs, operand);
                let start = mul(tm, gs.ctm);
                let end = mul(translate(adv, 0.0), start);
                if op.operator == "Tj" || op.operator == "TJ" {
                    fragments.push(Fragment {
                        op_index: i,
                        bt,
                        font: gs.font.clone(),
                        size: gs.size,
                        eff_size: (gs.size * start[3]).abs().max((gs.size * start[2]).abs()),
                        bytes: show_bytes(operand),
                        x: start[4],
                        y: start[5],
                        end_x: end[4],
                        advance: adv,
                        tz: gs.tz,
                        tc: gs.tc,
                        tw: gs.tw,
                        ctm: gs.ctm,
                        clips: gs.clips.clone(),
                        tm,
                        tlm,
                        fill: gs.fill.clone(),
                    });
                }
                tm = mul(translate(adv, 0.0), tm);
            }
            _ => {}
        }
    }
    let filtered: Vec<Vec<u8>> = fonts
        .iter()
        .filter(|(_, f)| f.usage_filter)
        .map(|(n, _)| n.clone())
        .collect();
    for name in filtered {
        let used: std::collections::HashSet<u32> = {
            let f = &fonts[&name];
            fragments
                .iter()
                .filter(|fr| fr.font == name)
                .flat_map(|fr| f.codes(&fr.bytes))
                .collect()
        };
        if let Some(f) = fonts.get_mut(&name) {
            f.inverse.retain(|_, c| used.contains(c));
        }
    }
    Ok(Analysis {
        content,
        fonts,
        fragments,
    })
}

// ---------------------------------------------------------------- righe

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    pub index: usize,
    pub text: String,
    pub font: String,
    /// nome PostScript del font (`ArialNarrow-Bold`), senza il prefisso del subset
    pub base_font: String,
    pub size: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub fragments: usize,
    /// solo simboli (caselle, punti elenco): si possono spostare ed eliminare, non riscrivere
    pub symbol: bool,
    /// colore del testo (RGB), se è un colore semplice
    pub color: Option<[f64; 3]>,
}

/// Distanza massima (in corpi del font) tra due frammenti della stessa riga.
/// Il testo giustificato produce spazi tra parole di oltre 1,5 corpi.
const MAX_GAP_EM: f64 = 3.0;

/// Limiti della compressione del testo: larghezza minima e corpo minimo (frazioni dell'originale).
pub const MIN_TZ: f64 = 0.75;
pub const MIN_SIZE: f64 = 0.8;

/// Come sopra, ma tra frammenti di blocchi `BT` diversi.
const MAX_GAP_OTHER_BT_EM: f64 = 1.0;

/// Indici dei frammenti per riga.
/// Vero se il frammento contiene solo caratteri di aree private Unicode (simboli: caselle, punti elenco).
/// Non è testo modificabile e non deve unirsi al testo accanto.
fn is_symbol(an: &Analysis, f: &Fragment) -> bool {
    let text = an
        .fonts
        .get(&f.font)
        .map(|ft| ft.decode(&f.bytes))
        .unwrap_or_default();
    !text.is_empty() && text.chars().all(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
}

fn group_runs(an: &Analysis) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = vec![];
    for (fi, f) in an.fragments.iter().enumerate() {
        let joined = match runs.last() {
            Some(r) if !is_symbol(an, f) && !is_symbol(an, &an.fragments[*r.last().unwrap()]) => {
                let p = &an.fragments[*r.last().unwrap()];
                // Blocchi BT diversi si uniscono solo se quasi attaccati: altrimenti due colonne
                // sulla stessa riga diventerebbero una sola riga.
                let max_gap = if p.bt == f.bt {
                    MAX_GAP_EM
                } else {
                    MAX_GAP_OTHER_BT_EM
                };
                (p.y - f.y).abs() < 0.5
                    && (f.x - p.end_x) > -0.5 * f.eff_size
                    && (f.x - p.end_x) < max_gap * f.eff_size
            }
            _ => false,
        };
        if joined {
            runs.last_mut().unwrap().push(fi)
        } else {
            runs.push(vec![fi])
        }
    }
    runs
}

fn run_text(an: &Analysis, run: &[usize]) -> String {
    let mut out = String::new();
    let mut prev_end: Option<f64> = None;
    for &fi in run {
        let f = &an.fragments[fi];
        let font = an.fonts.get(&f.font);
        let t = font.map(|ft| ft.decode(&f.bytes)).unwrap_or_default();
        if let Some(pe) = prev_end
            && f.x - pe > 0.1 * f.eff_size
            && !out.ends_with(' ')
            && !t.starts_with(' ')
        {
            out.push(' ')
        }
        out.push_str(&t);
        prev_end = Some(f.end_x);
    }
    out
}

fn page_id(doc: &Document, page: u32) -> Result<ObjectId, TextEditError> {
    doc.get_pages()
        .get(&page)
        .copied()
        .ok_or(TextEditError::PageNotFound(page))
}

/// Righe di testo modificabili: senza i simboli.
pub fn extract_runs(doc: &Document, page: u32) -> Result<Vec<TextRun>, TextEditError> {
    Ok(extract_all_runs(doc, page)?
        .into_iter()
        .filter(|r| !r.symbol)
        .collect())
}
/// Come `extract_runs`, ma con anche le righe fatte solo di simboli (`symbol`), che si possono spostare ed eliminare.
pub fn extract_all_runs(doc: &Document, page: u32) -> Result<Vec<TextRun>, TextEditError> {
    let an = analyze(doc, page_id(doc, page)?)?;
    let runs = group_runs(&an);
    Ok(runs
        .iter()
        .enumerate()
        .filter_map(|(index, r)| {
            let text = run_text(&an, r);
            if text.trim().is_empty() {
                return None;
            }
            let symbol = r.iter().all(|fi| is_symbol(&an, &an.fragments[*fi]));
            let first = &an.fragments[r[0]];
            let last = &an.fragments[*r.last().unwrap()];
            Some(TextRun {
                index,
                text,
                font: String::from_utf8_lossy(&first.font).into_owned(),
                base_font: an
                    .fonts
                    .get(&first.font)
                    .map(|f| {
                        f.base_font
                            .rsplit('+')
                            .next()
                            .unwrap_or(&f.base_font)
                            .to_string()
                    })
                    .unwrap_or_default(),
                size: first.size,
                x: first.x,
                y: first.y,
                width: last.end_x - first.x,
                fragments: r.len(),
                symbol,
                color: rgb_of(&first.fill),
            })
        })
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceOutcome {
    pub old_width: f64,
    pub new_width: f64,
    /// almeno un carattere è stato scritto con il font di ripiego
    pub used_fallback: bool,
    /// il testo è stato stretto: (fattore di larghezza, fattore del corpo)
    pub fit: Option<(f64, f64)>,
}

impl ReplaceOutcome {
    /// vero se il nuovo testo è più largo dell'originale oltre la tolleranza (2%)
    pub fn overflows(&self) -> bool {
        self.new_width > self.old_width * 1.02
    }
}

/// Stile di un tratto di testo scritto di nuovo. Ciò che non è indicato resta quello della riga originale.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    /// moltiplicatore del corpo originale
    pub scale: Option<f64>,
    pub color: Option<[f64; 3]>,
}
impl Style {
    fn is_plain(&self) -> bool {
        *self == Style::default()
    }
}
/// Stile di un intervallo di caratteri `[start, end)` del nuovo testo.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleSpan {
    pub start: usize,
    pub end: usize,
    #[serde(flatten)]
    pub style: Style,
}
/// Stile di ogni carattere del testo, dagli intervalli (se si sovrappongono, vale l'ultimo per ogni campo).
fn char_styles(spans: &[StyleSpan], len: usize) -> Vec<Style> {
    let mut out = vec![Style::default(); len];
    for sp in spans {
        for st in out.iter_mut().take(sp.end.min(len)).skip(sp.start) {
            if sp.style.bold.is_some() {
                st.bold = sp.style.bold;
            }
            if sp.style.italic.is_some() {
                st.italic = sp.style.italic;
            }
            if sp.style.scale.is_some() {
                st.scale = sp.style.scale;
            }
            if sp.style.color.is_some() {
                st.color = sp.style.color;
            }
        }
    }
    out
}

/// Modifica richiesta: `run` è l'indice restituito da `extract_runs` sul documento originale.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub page: u32,
    pub run: usize,
    pub text: String,
    /// Larghezza disponibile in punti: se il testo è più largo viene stretto per entrarci.
    #[serde(default)]
    pub fit_to: Option<f64>,
    /// Spostamento della riga nella pagina, in punti (x verso destra, y verso l'alto). Il testo resta quello indicato.
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
    /// Elimina la riga dalla pagina (il resto del testo non si sposta).
    #[serde(default)]
    pub delete: bool,
    /// Stili di parti del nuovo testo (grassetto, corsivo, corpo, colore).
    #[serde(default)]
    pub styles: Vec<StyleSpan>,
}

/// Applica modifiche di testo a un documento. I font di ripiego vengono incorporati da `finish`.
pub struct TextEditor {
    pub(crate) doc: Document,
    pub(crate) fallbacks: std::collections::BTreeMap<Variant, FallbackUse>,
    /// accodato ai nomi dei font di ripiego, così non sovrascrivono quelli di una modifica precedente
    font_suffix: String,
}

/// Font da provare per ogni combinazione di grassetto e corsivo richiesta.
type StyledCandidates =
    std::collections::HashMap<(Option<bool>, Option<bool>), Vec<(Variant, f64)>>;
/// Un pezzo del testo riscritto: codici del font originale o caratteri di un altro font, con corpo e colore.
enum Seg {
    Orig {
        codes: Vec<u32>,
        scale: f64,
        color: Option<[f64; 3]>,
    },
    Face {
        var: Variant,
        hs: f64,
        text: String,
        scale: f64,
        color: Option<[f64; 3]>,
    },
}
fn push_codes(segs: &mut Vec<Seg>, c: u32, scale: f64, color: Option<[f64; 3]>) {
    match segs.last_mut() {
        Some(Seg::Orig {
            codes,
            scale: s,
            color: col,
        }) if *s == scale && *col == color => codes.push(c),
        _ => segs.push(Seg::Orig {
            codes: vec![c],
            scale,
            color,
        }),
    }
}
fn push_face(
    segs: &mut Vec<Seg>,
    var: Variant,
    hs: f64,
    ch: char,
    scale: f64,
    color: Option<[f64; 3]>,
) {
    match segs.last_mut() {
        Some(Seg::Face {
            var: v,
            text,
            scale: s,
            color: col,
            ..
        }) if *v == var && *s == scale && *col == color => text.push(ch),
        _ => segs.push(Seg::Face {
            var,
            hs,
            text: ch.to_string(),
            scale,
            color,
        }),
    }
}
/// Colore RGB degli operatori di riempimento, se sono `g`, `rg` o `k`. Senza operatori è nero.
fn rgb_of(fill: &[Operation]) -> Option<[f64; 3]> {
    let Some(op) = fill.first() else {
        return Some([0.0, 0.0, 0.0]);
    };
    let n = nums(&op.operands);
    match (op.operator.as_str(), n.as_slice()) {
        ("g", [v]) => Some([*v, *v, *v]),
        ("rg", [r, g, b]) => Some([*r, *g, *b]),
        ("k", [c, m, y, k]) => Some([
            (1.0 - c) * (1.0 - k),
            (1.0 - m) * (1.0 - k),
            (1.0 - y) * (1.0 - k),
        ]),
        _ => None,
    }
}
/// Operatori per impostare il colore del testo; senza colore ripristinano quello originale.
fn color_ops(color: Option<[f64; 3]>, original: &[Operation]) -> Vec<Operation> {
    match color {
        Some(c) => vec![Operation::new("rg", c.iter().map(|v| real(*v)).collect())],
        None if original.is_empty() => vec![Operation::new("g", vec![0.into()])],
        None => original.to_vec(),
    }
}

impl TextEditor {
    pub fn new(doc: Document) -> Self {
        let font_suffix = free_font_suffix(&doc);
        Self {
            doc,
            fallbacks: Default::default(),
            font_suffix,
        }
    }
    /// Nome della risorsa font di ripiego per questa variante in questo documento.
    pub(crate) fn font_resource(&self, var: Variant) -> Vec<u8> {
        format!("{}{}", var.resource_name(), self.font_suffix).into_bytes()
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }

    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.doc
    }

    /// Sostituisce il testo di una riga (scorciatoia per una sola modifica).
    pub fn replace_run(
        &mut self,
        page: u32,
        run_index: usize,
        new_text: &str,
    ) -> Result<ReplaceOutcome, TextEditError> {
        let mut r = self.apply(&[Edit {
            page,
            run: run_index,
            text: new_text.to_string(),
            ..Default::default()
        }])?;
        Ok(r.remove(0))
    }

    /// Applica più modifiche. Più modifiche sulla stessa pagina si riferiscono tutte allo stato originale
    /// della pagina e vengono applicate insieme.
    pub fn apply(&mut self, edits: &[Edit]) -> Result<Vec<ReplaceOutcome>, TextEditError> {
        let mut outcomes = vec![None; edits.len()];
        let mut pages: Vec<u32> = edits.iter().map(|e| e.page).collect();
        pages.sort();
        pages.dedup();
        for page in pages {
            let pid = page_id(&self.doc, page)?;
            let an = analyze(&self.doc, pid)?;
            let runs = group_runs(&an);
            let mut replacement: std::collections::HashMap<usize, Vec<Operation>> =
                Default::default();
            for (ei, edit) in edits.iter().enumerate().filter(|(_, e)| e.page == page) {
                let run = runs
                    .get(edit.run)
                    .ok_or(TextEditError::RunNotFound(edit.run))?;
                if edit.delete {
                    let w = an.fragments[*run.last().unwrap()].end_x - an.fragments[run[0]].x;
                    outcomes[ei] = Some(ReplaceOutcome {
                        old_width: w,
                        new_width: 0.0,
                        used_fallback: false,
                        fit: None,
                    });
                    for &fi in run {
                        plan_delete(&an.fragments[fi], &mut replacement);
                    }
                    continue;
                }
                let styles = char_styles(&edit.styles, edit.text.chars().count());
                let out = match edit.fit_to {
                    Some(avail) => {
                        // prova senza restringere: se non entra, riscrive la riga stretta
                        let mut scratch = Default::default();
                        let natural =
                            self.edit_run(pid, &an, run, &edit.text, &styles, None, &mut scratch)?;
                        if natural.new_width > avail + 0.5 && natural.new_width > 0.0 {
                            let s = (avail / natural.new_width).clamp(0.0, 1.0);
                            let tz = s.max(MIN_TZ);
                            let size = (s / tz).max(MIN_SIZE);
                            self.edit_run(
                                pid,
                                &an,
                                run,
                                &edit.text,
                                &styles,
                                Some((tz, size)),
                                &mut replacement,
                            )?
                        } else {
                            self.edit_run(
                                pid,
                                &an,
                                run,
                                &edit.text,
                                &styles,
                                None,
                                &mut replacement,
                            )?
                        }
                    }
                    None => {
                        self.edit_run(pid, &an, run, &edit.text, &styles, None, &mut replacement)?
                    }
                };
                outcomes[ei] = Some(out);
            }
            let mut wraps: std::collections::HashMap<usize, (Vec<Operation>, Vec<Operation>)> =
                Default::default();
            for edit in edits
                .iter()
                .filter(|e| e.page == page && !e.delete && (e.dx != 0.0 || e.dy != 0.0))
            {
                let run = runs
                    .get(edit.run)
                    .ok_or(TextEditError::RunNotFound(edit.run))?;
                for &fi in run {
                    plan_move(
                        &an.fragments[fi],
                        edit.dx,
                        edit.dy,
                        &mut wraps,
                        &mut replacement,
                    );
                }
            }
            if replacement.is_empty() && wraps.is_empty() {
                continue;
            }
            let mut ops = Vec::with_capacity(an.content.operations.len());
            for (i, op) in an.content.operations.iter().enumerate() {
                let core = replacement.remove(&i).unwrap_or_else(|| vec![op.clone()]);
                match wraps.remove(&i) {
                    Some((before, after)) => {
                        ops.extend(before);
                        ops.extend(core);
                        ops.extend(after);
                    }
                    None => ops.extend(core),
                }
            }
            let bytes = Content { operations: ops }.encode()?;
            self.doc.change_page_content(pid, bytes)?;
        }
        Ok(outcomes
            .into_iter()
            .map(|o| o.expect("tutte le modifiche valutate"))
            .collect())
    }

    #[allow(clippy::too_many_arguments)]
    fn edit_run(
        &mut self,
        pid: ObjectId,
        an: &Analysis,
        run: &[usize],
        new_text: &str,
        styles: &[Style],
        fit: Option<(f64, f64)>,
        replacement: &mut std::collections::HashMap<usize, Vec<Operation>>,
    ) -> Result<ReplaceOutcome, TextEditError> {
        let refs = char_refs(an, run);
        let old: Vec<&str> = refs.iter().map(|r| r.text.as_str()).collect();
        let new: Vec<(String, Style)> = new_text
            .chars()
            .enumerate()
            .map(|(i, c)| (c.to_string(), styles.get(i).copied().unwrap_or_default()))
            .collect();
        // un carattere uguale ma con uno stile nuovo va riscritto
        let same = |o: &str, n: &(String, Style)| o == n.0 && n.1.is_plain();
        let max_common = old.len().min(new.len());
        let mut p = 0;
        while p < max_common && same(old[p], &new[p]) {
            p += 1
        }
        let mut sfx = 0;
        while sfx < max_common - p && same(old[old.len() - 1 - sfx], &new[new.len() - 1 - sfx]) {
            sfx += 1
        }
        // restringendo, tutta la riga viene riscritta nel primo frammento
        let (p, sfx) = if fit.is_some() { (0, 0) } else { (p, sfx) };
        let (old_lo, old_hi) = (p, old.len() - sfx);
        let inserted: Vec<(char, Style)> = new[p..new.len() - sfx]
            .iter()
            .map(|(c, st)| (c.chars().next().unwrap(), *st))
            .collect();
        let first_frag = &an.fragments[run[0]];
        let old_width = an.fragments[*run.last().unwrap()].end_x - first_frag.x;
        if old_lo == old_hi && inserted.is_empty() {
            return Ok(ReplaceOutcome {
                old_width,
                new_width: old_width,
                used_fallback: false,
                fit: None,
            });
        }

        let removed: Vec<(usize, usize)> =
            refs[old_lo..old_hi].iter().filter_map(|r| r.frag).collect();
        let (target_k, insert_pos) = if let Some(&(k, pos)) = removed.first() {
            (k, pos)
        } else if let Some((k, pos)) = refs[..old_lo].iter().rev().find_map(|r| r.frag) {
            (k, pos + 1)
        } else {
            (0, 0)
        };

        let mut new_total = old_width;
        let mut used_fallback = false;
        for (k, &fi) in run.iter().enumerate() {
            let f = &an.fragments[fi];
            let drop: Vec<usize> = removed
                .iter()
                .filter(|(kk, _)| *kk == k)
                .map(|(_, pos)| *pos)
                .collect();
            if drop.is_empty() && k != target_k {
                continue;
            }
            let font = an
                .fonts
                .get(&f.font)
                .ok_or_else(|| TextEditError::Pdf("font non trovato".into()))?;
            let cands = Variant::candidates(&font.base_font, None, None);
            let mut styled_cands: StyledCandidates = Default::default();
            // segmenti: codici originali, con il testo inserito diviso tra font originale e altri font
            let codes = font.codes(&f.bytes);
            let mut segs: Vec<Seg> = vec![];
            let mut insert_here = |segs: &mut Vec<Seg>| -> Result<(), TextEditError> {
                let mut missing = vec![];
                for (ch, st) in &inserted {
                    let (scale, color) = (st.scale.unwrap_or(1.0), st.color);
                    let wants_font = st.bold.is_some() || st.italic.is_some();
                    if !wants_font && let Some(c) = font.inverse.get(ch) {
                        push_codes(segs, *c, scale, color);
                        continue;
                    }
                    let list: &Vec<(Variant, f64)> = if wants_font {
                        styled_cands.entry((st.bold, st.italic)).or_insert_with(|| {
                            Variant::candidates(&font.base_font, st.bold, st.italic)
                        })
                    } else {
                        &cands
                    };
                    match list.iter().find(|(v, _)| FallbackUse::has_glyph(*v, *ch)) {
                        Some(&(var, hs)) => push_face(segs, var, hs, *ch, scale, color),
                        None => missing.push(*ch),
                    }
                }
                if missing.is_empty() {
                    Ok(())
                } else {
                    Err(TextEditError::MissingGlyphs(missing))
                }
            };
            let mut inserted_done = k != target_k;
            for (pos, c) in codes.iter().enumerate() {
                if !inserted_done && pos == insert_pos {
                    insert_here(&mut segs)?;
                    inserted_done = true;
                }
                if !drop.contains(&pos) {
                    push_codes(&mut segs, *c, 1.0, None);
                }
            }
            if !inserted_done {
                insert_here(&mut segs)?;
            }
            // operatori; con la riga stretta il frammento di destinazione usa corpo e larghezza ridotti
            let (tz_f, sz_f) = if k == target_k {
                fit.unwrap_or((1.0, 1.0))
            } else {
                (1.0, 1.0)
            };
            let scaled = tz_f != 1.0 || sz_f != 1.0;
            let (base_size, base_tz) = (f.size * sz_f, f.tz * tz_f);
            let orig_state = GState {
                size: base_size,
                tz: base_tz,
                tc: f.tc,
                tw: f.tw,
                ..Default::default()
            };
            let th = f.tz / 100.0;
            let mut ops: Vec<Operation> = vec![];
            let mut new_adv = 0.0;
            let font_name = f.font.clone();
            if scaled {
                ops.push(Operation::new(
                    "Tf",
                    vec![
                        Object::Name(font_name.clone()),
                        Object::Real(base_size as f32),
                    ],
                ));
                ops.push(Operation::new("Tz", vec![Object::Real(base_tz as f32)]));
            }
            // stato corrente: font (None = originale), scala orizzontale, moltiplicatore del corpo, colore
            let mut cur: (Option<Variant>, f64, f64) = (None, 1.0, 1.0);
            let mut cur_color: Option<[f64; 3]> = None;
            for seg in &segs {
                let (var, hs, scale, color) = match seg {
                    Seg::Orig { scale, color, .. } => (None, 1.0, *scale, *color),
                    Seg::Face {
                        var,
                        hs,
                        scale,
                        color,
                        ..
                    } => (Some(*var), *hs, *scale, *color),
                };
                if (var, hs, scale) != cur {
                    let name = var
                        .map(|v| self.font_resource(v))
                        .unwrap_or_else(|| font_name.clone());
                    ops.push(Operation::new(
                        "Tf",
                        vec![Object::Name(name), Object::Real((base_size * scale) as f32)],
                    ));
                    ops.push(Operation::new(
                        "Tz",
                        vec![Object::Real((base_tz * hs) as f32)],
                    ));
                    cur = (var, hs, scale);
                }
                if color != cur_color {
                    ops.extend(color_ops(color, &f.fill));
                    cur_color = color;
                }
                match seg {
                    Seg::Orig {
                        codes: v, scale, ..
                    } => {
                        let bytes: Vec<u8> = if font.two_byte {
                            v.iter().flat_map(|c| (*c as u16).to_be_bytes()).collect()
                        } else {
                            v.iter().map(|c| *c as u8).collect()
                        };
                        let obj = pdf_string(bytes);
                        let st = GState {
                            size: base_size * scale,
                            ..orig_state.clone()
                        };
                        new_adv += advance_of(font, &st, std::slice::from_ref(&obj));
                        ops.push(Operation::new("TJ", vec![Object::Array(vec![obj])]));
                    }
                    Seg::Face {
                        var,
                        hs,
                        text,
                        scale,
                        ..
                    } => {
                        used_fallback = true;
                        let fb = self
                            .fallbacks
                            .entry(*var)
                            .or_insert_with(|| FallbackUse::new(*var));
                        fb.pages.insert(pid);
                        let mut bytes = vec![];
                        let mut w = 0.0;
                        for ch in text.chars() {
                            let cid = fb.cid(ch).expect("glifo verificato");
                            bytes.extend_from_slice(&cid.to_be_bytes());
                            w += (FallbackUse::width(*var, ch).unwrap_or(0.0) / 1000.0
                                * base_size
                                * scale
                                + f.tc)
                                * (base_tz * hs / 100.0);
                        }
                        new_adv += w;
                        ops.push(Operation::new(
                            "TJ",
                            vec![Object::Array(vec![pdf_string(bytes)])],
                        ));
                    }
                }
            }
            if cur != (None, 1.0, 1.0) || scaled {
                ops.push(Operation::new(
                    "Tf",
                    vec![Object::Name(font_name.clone()), Object::Real(f.size as f32)],
                ));
                ops.push(Operation::new("Tz", vec![Object::Real(f.tz as f32)]));
            }
            if cur_color.is_some() {
                ops.extend(color_ops(None, &f.fill));
            }
            let compensation = -(f.advance - new_adv) / (f.size * th) * 1000.0;
            if compensation.abs() > 1e-6 || ops.is_empty() {
                ops.push(Operation::new(
                    "TJ",
                    vec![Object::Array(vec![Object::Real(compensation as f32)])],
                ));
            }
            replacement.insert(f.op_index, ops);
            widen_clip(f, new_adv, replacement);
            new_total += (new_adv - f.advance) * scale_x(f);
        }
        Ok(ReplaceOutcome {
            old_width,
            new_width: new_total,
            used_fallback,
            fit,
        })
    }

    /// Incorpora i font di ripiego usati e restituisce il documento.
    pub fn finish(mut self) -> Result<Document, TextEditError> {
        let fallbacks = std::mem::take(&mut self.fallbacks);
        for fb in fallbacks.values() {
            let name = String::from_utf8_lossy(&self.font_resource(fb.variant)).into_owned();
            fb.embed(&mut self.doc, &name).map_err(TextEditError::Pdf)?;
        }
        Ok(self.doc)
    }
}

/// Suffisso che rende nuovi i nomi `DBF…` rispetto a quelli già nelle pagine (documento già salvato da DocBuilder).
fn free_font_suffix(doc: &Document) -> String {
    let mut used: std::collections::HashSet<Vec<u8>> = Default::default();
    for pid in doc.get_pages().into_values() {
        if let Ok(fonts) = doc.get_page_fonts(pid) {
            used.extend(fonts.into_keys().filter(|k| k.starts_with(b"DBF")));
        }
    }
    let mut n = 0;
    loop {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("g{n}")
        };
        if !used
            .iter()
            .any(|k| k.ends_with(suffix.as_bytes()) && (n > 0 || k.len() == 6))
        {
            return suffix;
        }
        n += 1;
    }
}

/// Spostamento (dx, dy) in pagina espresso nello spazio di una matrice: il vettore che, moltiplicato per la parte lineare, dà (dx, dy).
fn to_space(m: M, dx: f64, dy: f64) -> Option<(f64, f64)> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 {
        return None;
    }
    Some(((dx * m[3] - dy * m[2]) / det, (m[0] * dy - m[1] * dx) / det))
}

fn real(v: f64) -> Object {
    Object::Real(v as f32)
}

/// Toglie il testo di un frammento ma lascia l'avanzamento, così il testo che segue resta dov'era.
fn plan_delete(f: &Fragment, replacement: &mut std::collections::HashMap<usize, Vec<Operation>>) {
    let th = f.size * f.tz / 100.0;
    let ops = if th.abs() > 1e-9 && f.advance.abs() > 1e-9 {
        vec![Operation::new(
            "TJ",
            vec![Object::Array(vec![real(-f.advance * 1000.0 / th)])],
        )]
    } else {
        vec![]
    };
    replacement.insert(f.op_index, ops);
}

fn tm_op(m: M) -> Operation {
    Operation::new("Tm", m.iter().map(|v| real(*v)).collect())
}

/// Prepara lo spostamento di un frammento: prima della sua riga di testo imposta la matrice spostata e dopo
/// ripristina quella originale (così il testo che segue resta dov'era). Il ritaglio, se c'è, viene allargato
/// fino a comprendere la nuova posizione.
fn plan_move(
    f: &Fragment,
    dx: f64,
    dy: f64,
    wraps: &mut std::collections::HashMap<usize, (Vec<Operation>, Vec<Operation>)>,
    replacement: &mut std::collections::HashMap<usize, Vec<Operation>>,
) {
    let Some((tx, ty)) = to_space(f.ctm, dx, dy) else {
        return;
    };
    let moved = mul(f.tm, translate(tx, ty));
    let after = mul(translate(f.advance, 0.0), f.tm);
    // quanto il testo è avanzato dall'ultimo posizionamento della riga, in unità di testo
    let l = f.tlm;
    let a = if l[0].abs() > 1e-9 {
        (after[4] - l[4]) / l[0]
    } else if l[1].abs() > 1e-9 {
        (after[5] - l[5]) / l[1]
    } else {
        0.0
    };
    let mut restore = vec![tm_op(f.tlm)];
    let th = f.size * f.tz / 100.0;
    if a.abs() > 1e-9 && th.abs() > 1e-9 {
        restore.push(Operation::new(
            "TJ",
            vec![Object::Array(vec![real(-a * 1000.0 / th)])],
        ));
    }
    wraps.insert(f.op_index, (vec![tm_op(moved)], restore));
    for &(re_idx, rect, cm) in &f.clips {
        let Some((cx, cy)) = to_space(cm, dx, dy) else {
            continue;
        };
        let cur = replacement
            .get(&re_idx)
            .and_then(|v| v.first())
            .map(|op| nums(&op.operands))
            .filter(|n| n.len() == 4)
            .map(|n| [n[0], n[1], n[2], n[3]])
            .unwrap_or(rect);
        let (x1, x2) = (cur[0].min(cur[0] + cur[2]), cur[0].max(cur[0] + cur[2]));
        let (y1, y2) = (cur[1].min(cur[1] + cur[3]), cur[1].max(cur[1] + cur[3]));
        let (nx1, nx2) = (x1.min(x1 + cx), x2.max(x2 + cx));
        let (ny1, ny2) = (y1.min(y1 + cy), y2.max(y2 + cy));
        replacement.insert(
            re_idx,
            vec![Operation::new(
                "re",
                vec![real(nx1), real(ny1), real(nx2 - nx1), real(ny2 - ny1)],
            )],
        );
    }
}

/// Molti PDF (Word) ritagliano ogni pezzo di testo sul rettangolo originale: se il nuovo testo è più
/// lungo, la parte eccedente sparirebbe. Si allarga quindi il rettangolo di ritaglio.
fn widen_clip(
    f: &Fragment,
    new_adv: f64,
    replacement: &mut std::collections::HashMap<usize, Vec<Operation>>,
) {
    let c = f.ctm;
    let new_end = f.x + new_adv * scale_x(f);
    // il ritaglio effettivo è l'intersezione di tutti quelli annidati: vanno allargati tutti
    for &(re_idx, rect, clip_ctm) in &f.clips {
        let plain = c[1].abs() < 1e-9 && c[2].abs() < 1e-9 && c[0] > 0.0 && clip_ctm == c;
        let right = (rect[0] + rect[2]) * c[0] + c[4];
        if !plain || new_end + 1.0 <= right {
            continue;
        }
        let new_w = (new_end + 2.0 - c[4]) / c[0] - rect[0];
        let current = replacement
            .get(&re_idx)
            .and_then(|v| v.first())
            .and_then(|op| op.operands.get(2))
            .and_then(num)
            .unwrap_or(rect[2]);
        if new_w > current {
            let ops = [rect[0], rect[1], new_w, rect[3]]
                .iter()
                .map(|v| Object::Real(*v as f32))
                .collect();
            replacement.insert(re_idx, vec![Operation::new("re", ops)]);
        }
    }
}

fn scale_x(f: &Fragment) -> f64 {
    if f.advance.abs() > 1e-9 {
        (f.end_x - f.x) / f.advance
    } else {
        1.0
    }
}

/// Elemento di testo di una riga: un codice di un frammento oppure uno spazio sintetico tra frammenti.
struct CharRef {
    frag: Option<(usize, usize)>, // (indice nella riga, posizione del codice)
    text: String,
}

fn char_refs(an: &Analysis, run: &[usize]) -> Vec<CharRef> {
    let mut out: Vec<CharRef> = vec![];
    let mut prev_end: Option<f64> = None;
    for (k, &fi) in run.iter().enumerate() {
        let f = &an.fragments[fi];
        let font = an.fonts.get(&f.font);
        let codes = font.map(|ft| ft.codes(&f.bytes)).unwrap_or_default();
        let first_text = codes
            .first()
            .and_then(|c| font.and_then(|ft| ft.to_unicode.get(c)));
        if let Some(pe) = prev_end {
            let ends_space = out.last().is_some_and(|c| c.text == " ");
            if f.x - pe > 0.1 * f.eff_size
                && !ends_space
                && first_text.map(|t| t.as_str()) != Some(" ")
            {
                out.push(CharRef {
                    frag: None,
                    text: " ".into(),
                });
            }
        }
        for (pos, c) in codes.iter().enumerate() {
            let t = font
                .and_then(|ft| ft.to_unicode.get(c))
                .cloned()
                .unwrap_or_else(|| "\u{FFFD}".into());
            out.push(CharRef {
                frag: Some((k, pos)),
                text: t,
            });
        }
        prev_end = Some(f.end_x);
    }
    out
}
