//! Applicazione delle operazioni sui campi ed esportazione del documento.
use crate::acroform::*;
use crate::appearance::{Look, MarkStyle, TextSpec, button_stream, text_stream};
use crate::items::{ContentItem, HeaderFooter};
use crate::pages::{self, PageSpec};
use crate::textedit::{Edit, ReplaceOutcome, TextEditError, TextEditor};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat, dictionary};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FieldPatch {
    pub name: Option<String>,
    pub value: Option<FieldValue>,
    pub max_len: Option<i64>,
    pub read_only: Option<bool>,
    pub required: Option<bool>,
    pub font_size: Option<f64>,
    pub quadding: Option<i64>,
    pub options: Option<Vec<FieldOption>>,
    pub tooltip: Option<String>,
    /// vuoto = nessuno sfondo, 3 numeri = RGB
    pub background: Option<Vec<f64>>,
    pub border: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewWidget {
    pub page: u32,
    pub rect: [f64; 4],
    pub export_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewField {
    /// identificativo scelto dal client, usabile nelle operazioni successive
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    pub widgets: Vec<NewWidget>,
    #[serde(default)]
    pub props: FieldPatch,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FieldOp {
    Add {
        field: NewField,
    },
    Update {
        id: String,
        patch: FieldPatch,
    },
    Move {
        id: String,
        widget: Option<usize>,
        rect: [f64; 4],
        /// sposta e ridimensiona anche il riquadro disegnato nella pagina
        #[serde(default = "yes")]
        border: bool,
    },
    Delete {
        id: String,
        /// elimina anche il riquadro disegnato nella pagina
        #[serde(default = "yes")]
        border: bool,
    },
    Value {
        id: String,
        value: FieldValue,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportRequest {
    pub text_edits: Vec<Edit>,
    pub field_ops: Vec<FieldOp>,
    /// pagine bianche aggiunte in fondo
    pub extra_pages: Vec<PageSize>,
    /// elenco finale delle pagine, nell'ordine in cui compaiono; se è vuoto valgono tutte le originali più `extra_pages`.
    /// Le pagine delle altre voci (`page` di testo, elementi e campi) sono chiavi di questo elenco.
    pub pages: Vec<PageSpec>,
    /// testo libero, linee e rettangoli (stato finale)
    pub items: Vec<ContentItem>,
    pub header_footer: Option<HeaderFooter>,
    /// tracciati spostati; le righe di testo spostate sono in `text_edits` (`dx`, `dy`)
    pub content_moves: Vec<ContentMove>,
}

/// Spostamento di un tracciato (rettangolo, linea o figura) della pagina originale, in punti: stato finale.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentMove {
    pub page: u32,
    /// indice restituito da `Session::paths`
    pub index: usize,
    pub dx: f64,
    pub dy: f64,
    /// elimina l'elemento invece di spostarlo
    #[serde(default)]
    pub delete: bool,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PageSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error(transparent)]
    Text(#[from] TextEditError),
    #[error(transparent)]
    Form(#[from] FormError),
    #[error("{0}")]
    Pages(String),
}

/// Rimuove XFA, applica le modifiche di testo e poi quelle sui campi.
pub fn export(doc: Document, req: &ExportRequest) -> Result<Document, ExportError> {
    export_with_report(doc, req).map(|(d, _)| d)
}

/// Come `export`, ma restituisce anche l'esito di ogni modifica di testo (overflow, font di ripiego).
pub fn export_with_report(
    mut doc: Document,
    req: &ExportRequest,
) -> Result<(Document, Vec<ReplaceOutcome>), ExportError> {
    strip_xfa(&mut doc)?;
    let mut report = vec![];
    let hf = req.header_footer.as_ref().filter(|h| !h.is_empty());
    let specs = page_specs(&doc, req);
    let mut plan = pages::prepare(&mut doc, &specs).map_err(ExportError::Pages)?;
    // le chiavi di pagina della richiesta diventano posizioni nel documento di lavoro
    let mut req = req.clone();
    for op in &mut req.field_ops {
        if let FieldOp::Add { field } = op {
            for w in &mut field.widgets {
                w.page = match plan.position(w.page) {
                    Some(p) => p,
                    None => plan.scratch(&mut doc, w.page).map_err(ExportError::Pages)?,
                };
            }
        }
    }
    req.text_edits.retain_mut(|e| match plan.position(e.page) {
        Some(p) => {
            e.page = p;
            true
        }
        None => false,
    });
    req.items.retain_mut(|i| match plan.position(i.page()) {
        Some(p) => {
            i.set_page(p);
            true
        }
        None => false,
    });
    req.content_moves
        .retain_mut(|m| match plan.position(m.page) {
            Some(p) => {
                m.page = p;
                true
            }
            None => false,
        });
    // i tracciati si spostano per primi: gli altri passaggi non cambiano il loro ordine nel contenuto
    #[derive(Default)]
    struct PageEdits {
        moves: Vec<(usize, f64, f64)>,
        deletes: Vec<usize>,
    }
    let mut by_page: std::collections::BTreeMap<u32, PageEdits> = Default::default();
    for m in &req.content_moves {
        let e = by_page.entry(m.page).or_default();
        if m.delete {
            e.deletes.push(m.index);
        } else {
            e.moves.push((m.index, m.dx, m.dy));
        }
    }
    for (page, e) in by_page {
        let pid = doc
            .get_pages()
            .get(&page)
            .copied()
            .ok_or_else(|| ExportError::Pages(format!("pagina {page} non trovata")))?;
        crate::borders::edit_content_on_page(&mut doc, pid, &e.moves, &e.deletes)
            .map_err(|e| ExportError::Text(TextEditError::from(e)))?;
    }
    if !req.text_edits.is_empty() || !req.items.is_empty() || hf.is_some() {
        let mut ed = TextEditor::new(doc);
        if !req.text_edits.is_empty() {
            report = ed.apply(&req.text_edits)?;
        }
        for item in &req.items {
            ed.draw_item(item)?;
        }
        if let Some(hf) = hf {
            ed.draw_header_footer_on(hf, plan.order())?;
        }
        doc = ed.finish()?;
    }
    let mut fe = FormEditor::new(doc);
    for op in &req.field_ops {
        fe.apply(op)?;
    }
    let mut doc = fe.into_doc();
    pages::finalize(&mut doc, &plan).map_err(ExportError::Pages)?;
    doc.prune_objects();
    Ok((doc, report))
}

/// Elenco delle pagine finali: quello della richiesta, oppure le originali seguite dalle pagine bianche aggiunte.
fn page_specs(doc: &Document, req: &ExportRequest) -> Vec<PageSpec> {
    if !req.pages.is_empty() {
        return req.pages.clone();
    }
    let n = doc.get_pages().len() as u32;
    let originals = (1..=n).map(|k| PageSpec {
        key: k,
        source: Some(k),
        width: 0.0,
        height: 0.0,
    });
    let blanks = req.extra_pages.iter().enumerate().map(|(i, p)| PageSpec {
        key: n + 1 + i as u32,
        source: None,
        width: p.width,
        height: p.height,
    });
    originals.chain(blanks).collect()
}
/// Rimuove `/XFA` dall'AcroForm. Restituisce true se era presente.
pub fn strip_xfa(doc: &mut Document) -> Result<bool, FormError> {
    let Some(id) = acroform_id(doc, false)? else {
        return Ok(false);
    };
    Ok(doc.get_dictionary_mut(id)?.remove(b"XFA").is_some())
}

pub fn has_xfa(doc: &Document) -> bool {
    doc.catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_dict().ok())
        .map(|d| d.has(b"XFA"))
        .unwrap_or(false)
}

// ---------------------------------------------------------------- utilità

fn text_string(s: &str) -> Object {
    if s.chars()
        .all(|c| (c as u32) < 0x80 || ((0xA0..0x100).contains(&(c as u32))))
    {
        Object::String(s.chars().map(|c| c as u8).collect(), StringFormat::Literal)
    } else {
        let mut v = vec![0xFE, 0xFF];
        for u in s.encode_utf16() {
            v.extend(u.to_be_bytes());
        }
        Object::String(v, StringFormat::Literal)
    }
}

fn catalog_id(doc: &Document) -> Result<ObjectId, FormError> {
    Ok(doc.trailer.get(b"Root")?.as_reference()?)
}

/// Id dell'oggetto AcroForm; se è inline nel catalogo viene reso indiretto.
pub(crate) fn acroform_id(doc: &mut Document, create: bool) -> Result<Option<ObjectId>, FormError> {
    let cat = catalog_id(doc)?;
    let cur = doc.get_dictionary(cat)?.get(b"AcroForm").ok().cloned();
    match cur {
        Some(Object::Reference(id)) => Ok(Some(id)),
        Some(Object::Dictionary(d)) => {
            let id = doc.add_object(d);
            doc.get_dictionary_mut(cat)?.set("AcroForm", id);
            Ok(Some(id))
        }
        _ if create => {
            let id = doc.add_object(dictionary! { "Fields" => Vec::<Object>::new() });
            doc.get_dictionary_mut(cat)?.set("AcroForm", id);
            Ok(Some(id))
        }
        _ => Ok(None),
    }
}

/// Restituisce l'array indicato da `key` nel dizionario `owner`, rendendolo indiretto se serve.
pub(crate) fn array_id(
    doc: &mut Document,
    owner: ObjectId,
    key: &[u8],
) -> Result<ObjectId, FormError> {
    let cur = doc.get_dictionary(owner)?.get(key).ok().cloned();
    match cur {
        Some(Object::Reference(id)) => Ok(id),
        Some(Object::Array(a)) => {
            let id = doc.add_object(Object::Array(a));
            doc.get_dictionary_mut(owner)?.set(key.to_vec(), id);
            Ok(id)
        }
        _ => {
            let id = doc.add_object(Object::Array(vec![]));
            doc.get_dictionary_mut(owner)?.set(key.to_vec(), id);
            Ok(id)
        }
    }
}

fn array_push(doc: &mut Document, arr: ObjectId, item: ObjectId) -> Result<(), FormError> {
    if let Object::Array(a) = doc.get_object_mut(arr)? {
        a.push(Object::Reference(item));
    }
    Ok(())
}

pub(crate) fn array_remove(
    doc: &mut Document,
    arr: ObjectId,
    item: ObjectId,
) -> Result<(), FormError> {
    if let Object::Array(a) = doc.get_object_mut(arr)? {
        a.retain(|o| o.as_reference().map(|r| r != item).unwrap_or(true));
    }
    Ok(())
}

fn children(doc: &Document, parent: Option<ObjectId>, af: ObjectId) -> Vec<ObjectId> {
    let (owner, key): (ObjectId, &[u8]) = match parent {
        Some(p) => (p, b"Kids"),
        None => (af, b"Fields"),
    };
    match doc
        .get_dictionary(owner)
        .ok()
        .and_then(|d| d.get(key).ok())
        .map(|o| resolve(doc, o))
    {
        Some(Object::Array(a)) => a.iter().filter_map(|o| o.as_reference().ok()).collect(),
        _ => vec![],
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(|p| !p.trim().is_empty())
}

fn color_array(v: &[f64]) -> Option<Object> {
    match v.len() {
        0 => None,
        1 => Some(Object::Array(vec![Object::Real(v[0] as f32)])),
        _ => Some(Object::Array(
            v.iter().take(3).map(|c| Object::Real(*c as f32)).collect(),
        )),
    }
}

pub struct FormEditor {
    doc: Document,
    helv: Option<ObjectId>,
    created: HashMap<String, ObjectId>,
}

impl FormEditor {
    pub fn new(doc: Document) -> Self {
        Self {
            doc,
            helv: None,
            created: HashMap::new(),
        }
    }

    pub fn into_doc(self) -> Document {
        self.doc
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }

    fn resolve_id(&self, s: &str) -> Result<ObjectId, FormError> {
        self.created
            .get(s)
            .copied()
            .or_else(|| parse_id(s))
            .ok_or_else(|| FormError::NotFound(s.to_string()))
    }

    fn field(&self, id: ObjectId) -> Result<Field, FormError> {
        let s = id_str(id);
        list_fields(&self.doc)
            .into_iter()
            .find(|f| f.id == s)
            .ok_or(FormError::NotFound(s))
    }

    /// Vero per i campi creati in questa sessione: non hanno un riquadro nella pagina originale.
    fn is_new(&self, id: ObjectId) -> bool {
        self.created.values().any(|v| *v == id)
    }

    /// Applica al riquadro disegnato nella pagina (se esiste) l'azione indicata.
    fn follow_border(
        &mut self,
        page: u32,
        rect: [f64; 4],
        action: crate::borders::Action,
    ) -> Result<(), FormError> {
        if let Some(pid) = self.doc.get_pages().get(&page).copied() {
            crate::borders::edit_page(&mut self.doc, pid, rect, action)?;
        }
        Ok(())
    }

    fn helv_font(&mut self) -> ObjectId {
        if let Some(h) = self.helv {
            return h;
        }
        let id = self.doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
        });
        self.helv = Some(id);
        id
    }

    /// Assicura che l'AcroForm abbia `/DR /Font /Helv` e `/DA`.
    fn ensure_defaults(&mut self) -> Result<(), FormError> {
        let af = acroform_id(&mut self.doc, true)?.expect("creato");
        let helv = self.helv_font();
        let d = self.doc.get_dictionary_mut(af)?;
        if !d.has(b"DA") {
            d.set("DA", Object::string_literal("/Helv 0 Tf 0 g"));
        }
        if !d.has(b"DR") {
            d.set(
                "DR",
                dictionary! { "Font" => dictionary! { "Helv" => helv } },
            );
        }
        let has_helv = {
            let dr = d.get(b"DR").ok().and_then(|o| o.as_dict().ok());
            dr.and_then(|dr| dr.get(b"Font").ok())
                .and_then(|f| f.as_dict().ok())
                .map(|f| f.has(b"Helv"))
                .unwrap_or(false)
        };
        if let (false, Ok(Object::Dictionary(dr))) = (has_helv, d.get_mut(b"DR")) {
            match dr.get_mut(b"Font") {
                Ok(Object::Dictionary(f)) => f.set("Helv", helv),
                _ => dr.set("Font", dictionary! { "Helv" => helv }),
            }
        }
        Ok(())
    }

    fn form_xobject(&mut self, w: f64, h: f64, content: Vec<u8>) -> ObjectId {
        let helv = self.helv_font();
        let mut s = Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), Object::Real(w as f32), Object::Real(h as f32)],
                "Resources" => dictionary! { "Font" => dictionary! { "Helv" => helv } },
            },
            content,
        );
        let _ = s.compress();
        self.doc.add_object(s)
    }

    // ------------------------------------------------------------ aspetto

    fn regen_appearance(&mut self, f: &Field) -> Result<(), FormError> {
        for (wi, w) in f.widgets.iter().enumerate() {
            let wid = parse_id(&w.id).ok_or_else(|| FormError::NotFound(w.id.clone()))?;
            let (rw, rh) = (w.rect[2] - w.rect[0], w.rect[3] - w.rect[1]);
            if rw <= 0.0 || rh <= 0.0 {
                continue;
            }
            let bw = self
                .doc
                .get_dictionary(wid)?
                .get(b"BS")
                .ok()
                .and_then(|o| resolve(&self.doc, o).as_dict().ok())
                .and_then(|bs| bs.get(b"W").ok().and_then(num))
                .unwrap_or(if f.border.is_some() { 1.0 } else { 0.0 });
            let look = Look {
                w: rw,
                h: rh,
                background: f.background,
                border: f.border,
                border_width: bw,
            };
            match f.kind {
                FieldKind::Text
                | FieldKind::Multiline
                | FieldKind::Comb
                | FieldKind::Combo
                | FieldKind::List => {
                    let text = match &f.value {
                        Some(FieldValue::Text(t)) => {
                            // nei menu mostra l'etichetta dell'opzione
                            f.options
                                .iter()
                                .find(|o| &o.value == t)
                                .map(|o| o.label.clone())
                                .unwrap_or_else(|| t.clone())
                        }
                        Some(FieldValue::List(l)) => l.join(", "),
                        _ => String::new(),
                    };
                    let spec = TextSpec {
                        text: &text,
                        font_size: f.font_size,
                        quadding: f.quadding,
                        multiline: f.kind == FieldKind::Multiline,
                        comb: if f.kind == FieldKind::Comb {
                            f.max_len
                        } else {
                            None
                        },
                    };
                    let xo = self.form_xobject(rw, rh, text_stream(&look, &spec));
                    self.doc
                        .get_dictionary_mut(wid)?
                        .set("AP", dictionary! { "N" => xo });
                }
                FieldKind::Checkbox | FieldKind::Radio => {
                    let style = if f.kind == FieldKind::Radio {
                        MarkStyle::Circle
                    } else {
                        MarkStyle::Check
                    };
                    let on_name = w.export_value.clone().unwrap_or_else(|| {
                        if f.kind == FieldKind::Radio {
                            format!("Choice{}", wi + 1)
                        } else {
                            "Yes".into()
                        }
                    });
                    let on = self.form_xobject(rw, rh, button_stream(&look, style, true));
                    let off = self.form_xobject(rw, rh, button_stream(&look, style, false));
                    let state = match &f.value {
                        Some(FieldValue::Bool(true)) => on_name.clone(),
                        Some(FieldValue::Text(t)) if *t == on_name => on_name.clone(),
                        _ => "Off".into(),
                    };
                    let d = self.doc.get_dictionary_mut(wid)?;
                    let mut n = Dictionary::new();
                    n.set(on_name.as_bytes().to_vec(), on);
                    n.set("Off", off);
                    d.set("AP", dictionary! { "N" => n });
                    d.set("AS", Object::Name(state.into_bytes()));
                }
                _ => {}
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ valori

    fn set_value(&mut self, id: ObjectId, value: &FieldValue) -> Result<(), FormError> {
        let f = self.field(id)?;
        match f.kind {
            FieldKind::Checkbox => {
                let FieldValue::Bool(on) = value else {
                    return Err(FormError::Unsupported(
                        "il valore di una casella è vero/falso".into(),
                    ));
                };
                let on_name = f
                    .widgets
                    .first()
                    .and_then(|w| w.export_value.clone())
                    .unwrap_or_else(|| "Yes".into());
                let state = if *on { on_name } else { "Off".into() };
                self.doc
                    .get_dictionary_mut(id)?
                    .set("V", Object::Name(state.clone().into_bytes()));
                for w in &f.widgets {
                    let wid = parse_id(&w.id).unwrap();
                    let has_ap = on_state(&self.doc, self.doc.get_dictionary(wid)?).is_some();
                    self.doc
                        .get_dictionary_mut(wid)?
                        .set("AS", Object::Name(state.clone().into_bytes()));
                    if !has_ap {
                        let mut nf = self.field(id)?;
                        nf.value = Some(value.clone());
                        self.regen_appearance(&nf)?;
                    }
                }
            }
            FieldKind::Radio => {
                let selected = match value {
                    FieldValue::Text(t) if !t.is_empty() && t != "Off" => Some(t.clone()),
                    FieldValue::Text(_) | FieldValue::Bool(false) => None,
                    _ => {
                        return Err(FormError::Unsupported(
                            "il valore di un radio è il nome della scelta".into(),
                        ));
                    }
                };
                self.doc.get_dictionary_mut(id)?.set(
                    "V",
                    Object::Name(
                        selected
                            .clone()
                            .unwrap_or_else(|| "Off".into())
                            .into_bytes(),
                    ),
                );
                for w in &f.widgets {
                    let wid = parse_id(&w.id).unwrap();
                    let state = match (&selected, &w.export_value) {
                        (Some(s), Some(e)) if s == e => e.clone(),
                        _ => "Off".into(),
                    };
                    self.doc
                        .get_dictionary_mut(wid)?
                        .set("AS", Object::Name(state.into_bytes()));
                }
            }
            FieldKind::Text
            | FieldKind::Multiline
            | FieldKind::Comb
            | FieldKind::Combo
            | FieldKind::List => {
                let obj = match value {
                    FieldValue::Text(t) => text_string(t),
                    FieldValue::List(l) => {
                        Object::Array(l.iter().map(|s| text_string(s)).collect())
                    }
                    FieldValue::Bool(_) => {
                        return Err(FormError::Unsupported(
                            "valore non valido per un campo di testo".into(),
                        ));
                    }
                };
                self.doc.get_dictionary_mut(id)?.set("V", obj);
                let mut nf = f.clone();
                nf.value = Some(value.clone());
                self.regen_appearance(&nf)?;
            }
            _ => {
                return Err(FormError::Unsupported(format!(
                    "{:?} non ha un valore modificabile",
                    f.kind
                )));
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ patch

    fn apply_patch(
        &mut self,
        id: ObjectId,
        p: &FieldPatch,
        force_regen: bool,
    ) -> Result<(), FormError> {
        let f = self.field(id)?;
        if let Some(name) = &p.name {
            if !valid_name(name) {
                return Err(FormError::InvalidName(name.clone()));
            }
            if *name != f.name {
                let (old_prefix, _) = f.name.rsplit_once('.').unwrap_or(("", &f.name));
                let (new_prefix, leaf) = name.rsplit_once('.').unwrap_or(("", name));
                if old_prefix != new_prefix {
                    return Err(FormError::Unsupported(
                        "si può cambiare solo l'ultima parte del nome, non il percorso".into(),
                    ));
                }
                if list_fields(&self.doc)
                    .iter()
                    .any(|o| o.id != f.id && o.name == *name)
                {
                    return Err(FormError::DuplicateName(name.clone()));
                }
                self.doc.get_dictionary_mut(id)?.set("T", text_string(leaf));
            }
        }
        {
            let mut ff = f.flags;
            if let Some(r) = p.read_only {
                ff = if r {
                    ff | FF_READONLY
                } else {
                    ff & !FF_READONLY
                };
            }
            if let Some(r) = p.required {
                ff = if r {
                    ff | FF_REQUIRED
                } else {
                    ff & !FF_REQUIRED
                };
            }
            let d = self.doc.get_dictionary_mut(id)?;
            if ff != f.flags {
                d.set("Ff", ff);
            }
            if let Some(m) = p.max_len {
                d.set("MaxLen", m);
            }
            if let Some(q) = p.quadding {
                d.set("Q", q);
            }
            if let Some(fs) = p.font_size {
                d.set("DA", Object::string_literal(format!("/Helv {fs} Tf 0 g")));
            }
            if let Some(t) = &p.tooltip {
                if t.is_empty() {
                    d.remove(b"TU");
                } else {
                    d.set("TU", text_string(t));
                }
            }
            if let Some(opts) = &p.options {
                d.set(
                    "Opt",
                    Object::Array(
                        opts.iter()
                            .map(|o| {
                                Object::Array(vec![text_string(&o.value), text_string(&o.label)])
                            })
                            .collect(),
                    ),
                );
            }
        }
        if p.background.is_some() || p.border.is_some() {
            for w in &f.widgets {
                let wid = parse_id(&w.id).unwrap();
                let d = self.doc.get_dictionary_mut(wid)?;
                let mut mk = match d.get(b"MK") {
                    Ok(Object::Dictionary(m)) => m.clone(),
                    _ => Dictionary::new(),
                };
                if let Some(bg) = &p.background {
                    match color_array(bg) {
                        Some(a) => mk.set("BG", a),
                        None => {
                            mk.remove(b"BG");
                        }
                    }
                }
                if let Some(bc) = &p.border {
                    match color_array(bc) {
                        Some(a) => mk.set("BC", a),
                        None => {
                            mk.remove(b"BC");
                        }
                    }
                }
                d.set("MK", mk);
            }
        }
        let look_changed = force_regen
            || p.background.is_some()
            || p.border.is_some()
            || p.font_size.is_some()
            || p.quadding.is_some()
            || p.max_len.is_some()
            || p.options.is_some();
        if look_changed && f.kind != FieldKind::Button {
            let nf = self.field(id)?;
            self.regen_appearance(&nf)?;
        }
        if let Some(v) = &p.value {
            self.set_value(id, v)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ creazione

    fn ensure_parents(&mut self, parts: &[&str]) -> Result<Option<ObjectId>, FormError> {
        let af = acroform_id(&mut self.doc, true)?.expect("creato");
        let mut parent: Option<ObjectId> = None;
        for part in parts {
            let found = children(&self.doc, parent, af).into_iter().find(|c| {
                self.doc
                    .get_dictionary(*c)
                    .ok()
                    .and_then(|d| d.get(b"T").ok())
                    .and_then(|o| text_of(&self.doc, o))
                    .as_deref()
                    == Some(*part)
            });
            let id = match found {
                Some(id) => {
                    if !self.doc.get_dictionary(id)?.has(b"Kids") {
                        return Err(FormError::InvalidName(format!(
                            "{part} è già un campo, non un gruppo"
                        )));
                    }
                    id
                }
                None => {
                    let id = self.doc.add_object(
                        dictionary! { "T" => text_string(part), "Kids" => Vec::<Object>::new() },
                    );
                    self.attach(parent, id)?;
                    id
                }
            };
            parent = Some(id);
        }
        Ok(parent)
    }

    fn attach(&mut self, parent: Option<ObjectId>, child: ObjectId) -> Result<(), FormError> {
        match parent {
            Some(p) => {
                let kids = array_id(&mut self.doc, p, b"Kids")?;
                array_push(&mut self.doc, kids, child)?;
                self.doc.get_dictionary_mut(child)?.set("Parent", p);
            }
            None => {
                let af = acroform_id(&mut self.doc, true)?.expect("creato");
                let fields = array_id(&mut self.doc, af, b"Fields")?;
                array_push(&mut self.doc, fields, child)?;
            }
        }
        Ok(())
    }

    fn add_to_page(&mut self, page: u32, annot: ObjectId) -> Result<ObjectId, FormError> {
        let pid = *self
            .doc
            .get_pages()
            .get(&page)
            .ok_or_else(|| FormError::Pdf(format!("pagina {page} non trovata")))?;
        let arr = array_id(&mut self.doc, pid, b"Annots")?;
        array_push(&mut self.doc, arr, annot)?;
        self.doc.get_dictionary_mut(annot)?.set("P", pid);
        Ok(pid)
    }

    fn add_field(&mut self, nf: &NewField) -> Result<(), FormError> {
        if !valid_name(&nf.name) {
            return Err(FormError::InvalidName(nf.name.clone()));
        }
        if list_fields(&self.doc).iter().any(|f| f.name == nf.name) {
            return Err(FormError::DuplicateName(nf.name.clone()));
        }
        if nf.widgets.is_empty() {
            return Err(FormError::Unsupported(
                "un campo ha bisogno di almeno un'area".into(),
            ));
        }
        self.ensure_defaults()?;
        let parts: Vec<&str> = nf.name.split('.').collect();
        let (leaf, prefix) = parts.split_last().expect("nome valido");
        let parent = self.ensure_parents(prefix)?;

        let (ft, ff): (&str, i64) = match nf.kind {
            FieldKind::Text => ("Tx", 0),
            FieldKind::Multiline => ("Tx", FF_MULTILINE),
            FieldKind::Comb => ("Tx", FF_COMB),
            FieldKind::Checkbox => ("Btn", 0),
            FieldKind::Radio => ("Btn", FF_RADIO),
            FieldKind::Combo => ("Ch", FF_COMBO),
            FieldKind::List => ("Ch", 0),
            k => {
                return Err(FormError::Unsupported(format!(
                    "la creazione di campi {k:?} non è supportata"
                )));
            }
        };
        let widget_dict = |w: &NewWidget| {
            dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "F" => 4,
                "Rect" => w.rect.iter().map(|v| Object::Real(*v as f32)).collect::<Vec<_>>(),
            }
        };
        let mut field_dict = dictionary! { "FT" => ft, "T" => text_string(leaf), "DA" => Object::string_literal("/Helv 0 Tf 0 g") };
        if ff != 0 {
            field_dict.set("Ff", ff);
        }
        if nf.kind == FieldKind::Comb {
            field_dict.set("MaxLen", nf.props.max_len.unwrap_or(10));
        }
        let field_id;
        if nf.kind == FieldKind::Radio {
            field_dict.set("Kids", Vec::<Object>::new());
            field_id = self.doc.add_object(field_dict);
            for (i, w) in nf.widgets.iter().enumerate() {
                let mut wd = widget_dict(w);
                wd.set("AS", Object::Name(b"Off".to_vec()));
                let wid = self.doc.add_object(wd);
                let kids = array_id(&mut self.doc, field_id, b"Kids")?;
                array_push(&mut self.doc, kids, wid)?;
                self.doc.get_dictionary_mut(wid)?.set("Parent", field_id);
                self.add_to_page(w.page, wid)?;
                // stato "on" provvisorio: lo fissa la rigenerazione
                let name = w
                    .export_value
                    .clone()
                    .unwrap_or_else(|| format!("Choice{}", i + 1));
                let stub = self.form_xobject(1.0, 1.0, vec![]);
                self.doc.get_dictionary_mut(wid)?.set(
                    "AP",
                    dictionary! { "N" => dictionary! { name.as_str() => stub, "Off" => stub } },
                );
            }
        } else {
            let w = &nf.widgets[0];
            let mut merged = widget_dict(w);
            for (k, v) in field_dict.iter() {
                merged.set(k.clone(), v.clone());
            }
            field_id = self.doc.add_object(merged);
            self.add_to_page(w.page, field_id)?;
        }
        self.attach(parent, field_id)?;
        self.created.insert(nf.id.clone(), field_id);
        if nf.kind == FieldKind::Radio {
            // stato "on" definitivo = valore di esportazione scelto
            let f = self.field(field_id)?;
            self.regen_appearance(&f)?;
        }
        let mut props = nf.props.clone();
        props.name = None;
        props.max_len = None;
        self.apply_patch(field_id, &props, true)
    }

    // ------------------------------------------------------------ operazioni

    pub fn apply(&mut self, op: &FieldOp) -> Result<(), FormError> {
        match op {
            FieldOp::Add { field } => self.add_field(field),
            FieldOp::Update { id, patch } => {
                let id = self.resolve_id(id)?;
                self.apply_patch(id, patch, false)
            }
            FieldOp::Value { id, value } => {
                let id = self.resolve_id(id)?;
                self.set_value(id, value)
            }
            FieldOp::Move {
                id,
                widget,
                rect,
                border,
            } => {
                let id = self.resolve_id(id)?;
                let f = self.field(id)?;
                let w = f
                    .widgets
                    .get(widget.unwrap_or(0))
                    .ok_or_else(|| FormError::NotFound(format!("{} widget {:?}", f.id, widget)))?;
                let wid = parse_id(&w.id).unwrap();
                let r = [
                    rect[0].min(rect[2]),
                    rect[1].min(rect[3]),
                    rect[0].max(rect[2]),
                    rect[1].max(rect[3]),
                ];
                if *border && !self.is_new(id) {
                    self.follow_border(w.page, w.rect, crate::borders::Action::Resize(r))?;
                }
                self.doc.get_dictionary_mut(wid)?.set(
                    "Rect",
                    r.iter()
                        .map(|v| Object::Real(*v as f32))
                        .collect::<Vec<_>>(),
                );
                let nf = self.field(id)?;
                self.regen_appearance(&nf)
            }
            FieldOp::Delete { id, border } => {
                let id = self.resolve_id(id)?;
                let f = self.field(id)?;
                if *border && !self.is_new(id) {
                    for w in &f.widgets {
                        self.follow_border(w.page, w.rect, crate::borders::Action::Remove)?;
                    }
                }
                for w in &f.widgets {
                    let wid = parse_id(&w.id).unwrap();
                    for (_, pid) in self.doc.get_pages() {
                        if page_annot_ids(&self.doc, pid).contains(&wid) {
                            let arr = array_id(&mut self.doc, pid, b"Annots")?;
                            array_remove(&mut self.doc, arr, wid)?;
                        }
                    }
                }
                let parent = self
                    .doc
                    .get_dictionary(id)?
                    .get(b"Parent")
                    .ok()
                    .and_then(|o| o.as_reference().ok());
                match parent {
                    Some(p) => {
                        let kids = array_id(&mut self.doc, p, b"Kids")?;
                        array_remove(&mut self.doc, kids, id)?;
                    }
                    None => {
                        let af = acroform_id(&mut self.doc, true)?.expect("creato");
                        let fields = array_id(&mut self.doc, af, b"Fields")?;
                        array_remove(&mut self.doc, fields, id)?;
                    }
                }
                self.doc.delete_object(id);
                Ok(())
            }
        }
    }
}
