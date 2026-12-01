//! Lettura del modello dei campi AcroForm.
use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    Text,
    Multiline,
    Comb,
    Checkbox,
    Radio,
    Combo,
    List,
    Button,
    Signature,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldValue {
    Bool(bool),
    Text(String),
    List(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Widget {
    /// identificativo dell'oggetto widget (`n_g`)
    pub id: String,
    /// pagina (da 1), 0 se sconosciuta
    pub page: u32,
    /// [x1, y1, x2, y2] in punti PDF, origine in basso a sinistra
    pub rect: [f64; 4],
    /// valore di esportazione dello stato "on" per checkbox e radio
    pub export_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    pub value: Option<FieldValue>,
    pub flags: i64,
    pub max_len: Option<i64>,
    pub options: Vec<FieldOption>,
    pub font_size: f64,
    pub quadding: i64,
    pub read_only: bool,
    pub required: bool,
    pub tooltip: Option<String>,
    pub background: Option<[f64; 3]>,
    pub border: Option<[f64; 3]>,
    pub widgets: Vec<Widget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, thiserror::Error)]
pub enum FormError {
    #[error("campo {0} non trovato")]
    NotFound(String),
    #[error("nome di campo già usato: {0}")]
    DuplicateName(String),
    #[error("nome di campo non valido: {0}")]
    InvalidName(String),
    #[error("operazione non supportata: {0}")]
    Unsupported(String),
    #[error("errore PDF: {0}")]
    Pdf(String),
}

impl From<lopdf::Error> for FormError {
    fn from(e: lopdf::Error) -> Self {
        FormError::Pdf(e.to_string())
    }
}

pub const FF_READONLY: i64 = 1;
pub const FF_REQUIRED: i64 = 1 << 1;
pub const FF_MULTILINE: i64 = 1 << 12;
pub const FF_RADIO: i64 = 1 << 15;
pub const FF_PUSHBUTTON: i64 = 1 << 16;
pub const FF_COMBO: i64 = 1 << 17;
pub const FF_COMB: i64 = 1 << 24;

pub fn id_str(id: ObjectId) -> String {
    format!("{}_{}", id.0, id.1)
}

pub fn parse_id(s: &str) -> Option<ObjectId> {
    let (a, b) = s.split_once('_')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

pub(crate) fn num(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

pub(crate) fn resolve<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    match o {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(o),
        _ => o,
    }
}

pub(crate) fn text_of(doc: &Document, o: &Object) -> Option<String> {
    match resolve(doc, o) {
        Object::String(..) => lopdf::decode_text_string(resolve(doc, o)).ok(),
        Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
        _ => None,
    }
}

/// Dizionario AcroForm e identificativo dei campi radice.
pub fn acroform_fields(doc: &Document) -> Vec<ObjectId> {
    let Ok(root) = doc.catalog() else {
        return vec![];
    };
    let Some(af) = root.get(b"AcroForm").ok().map(|o| resolve(doc, o)) else {
        return vec![];
    };
    let Ok(af) = af.as_dict() else { return vec![] };
    match af.get(b"Fields").ok().map(|o| resolve(doc, o)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| o.as_reference().ok()).collect(),
        _ => vec![],
    }
}

pub(crate) fn page_annot_ids(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Ok(p) = doc.get_dictionary(page) else {
        return vec![];
    };
    match p.get(b"Annots").ok().map(|o| resolve(doc, o)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| o.as_reference().ok()).collect(),
        _ => vec![],
    }
}

fn annot_pages(doc: &Document) -> HashMap<ObjectId, u32> {
    let mut m = HashMap::new();
    for (n, pid) in doc.get_pages() {
        for a in page_annot_ids(doc, pid) {
            m.insert(a, n);
        }
    }
    m
}

#[derive(Default, Clone)]
struct Inherited {
    ft: Option<Vec<u8>>,
    ff: Option<i64>,
    v: Option<Object>,
    da: Option<String>,
    q: Option<i64>,
    max_len: Option<i64>,
    opt: Option<Object>,
}

fn rect_of(doc: &Document, d: &Dictionary) -> [f64; 4] {
    let r: Vec<f64> = match d.get(b"Rect").ok().map(|o| resolve(doc, o)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| num(resolve(doc, o))).collect(),
        _ => vec![],
    };
    if r.len() == 4 {
        [
            r[0].min(r[2]),
            r[1].min(r[3]),
            r[0].max(r[2]),
            r[1].max(r[3]),
        ]
    } else {
        [0.0; 4]
    }
}

fn color_of(doc: &Document, o: Option<&Object>) -> Option<[f64; 3]> {
    let a = match o.map(|o| resolve(doc, o)) {
        Some(Object::Array(a)) => a
            .iter()
            .filter_map(|o| num(resolve(doc, o)))
            .collect::<Vec<_>>(),
        _ => return None,
    };
    match a.len() {
        1 => Some([a[0]; 3]),
        3 => Some([a[0], a[1], a[2]]),
        4 => Some([
            (1.0 - a[0]) * (1.0 - a[3]),
            (1.0 - a[1]) * (1.0 - a[3]),
            (1.0 - a[2]) * (1.0 - a[3]),
        ]),
        _ => None,
    }
}

/// Dimensione del font da `/DA` (`/Helv 12 Tf`), 0 = automatica.
pub fn font_size_from_da(da: &str) -> f64 {
    let t: Vec<&str> = da.split_whitespace().collect();
    t.iter()
        .position(|s| *s == "Tf")
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| t.get(i))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0)
}

/// Nome dello stato "on" di un widget checkbox/radio, dal dizionario `/AP /N`.
pub fn on_state(doc: &Document, widget: &Dictionary) -> Option<String> {
    let ap = resolve(doc, widget.get(b"AP").ok()?).as_dict().ok()?;
    let n = resolve(doc, ap.get(b"N").ok()?).as_dict().ok()?;
    n.iter()
        .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
        .find(|k| k != "Off")
}

fn walk(
    doc: &Document,
    id: ObjectId,
    prefix: &str,
    inh: &Inherited,
    pages: &HashMap<ObjectId, u32>,
    out: &mut Vec<Field>,
    depth: usize,
) {
    if depth > 32 {
        return;
    }
    let Ok(d) = doc.get_dictionary(id) else {
        return;
    };
    let mut inh = inh.clone();
    if let Some(o) = d
        .get(b"FT")
        .ok()
        .and_then(|o| resolve(doc, o).as_name().ok())
    {
        inh.ft = Some(o.to_vec());
    }
    if let Some(v) = d.get(b"Ff").ok().and_then(|o| num(resolve(doc, o))) {
        inh.ff = Some(v as i64);
    }
    if let Ok(v) = d.get(b"V") {
        inh.v = Some(resolve(doc, v).clone());
    }
    if let Some(v) = d.get(b"DA").ok().and_then(|o| text_of(doc, o)) {
        inh.da = Some(v);
    }
    if let Some(v) = d.get(b"Q").ok().and_then(|o| num(resolve(doc, o))) {
        inh.q = Some(v as i64);
    }
    if let Some(v) = d.get(b"MaxLen").ok().and_then(|o| num(resolve(doc, o))) {
        inh.max_len = Some(v as i64);
    }
    if let Ok(v) = d.get(b"Opt") {
        inh.opt = Some(resolve(doc, v).clone());
    }
    let mut name = prefix.to_string();
    if let Some(t) = d.get(b"T").ok().and_then(|o| text_of(doc, o)) {
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&t);
    }
    let kids: Vec<ObjectId> = match d.get(b"Kids").ok().map(|o| resolve(doc, o)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| o.as_reference().ok()).collect(),
        _ => vec![],
    };
    let (field_kids, widget_kids): (Vec<_>, Vec<_>) = kids.iter().partition(|k| {
        doc.get_dictionary(**k)
            .map(|d| d.has(b"T"))
            .unwrap_or(false)
    });
    if !field_kids.is_empty() {
        for k in field_kids {
            walk(doc, k, &name, &inh, pages, out, depth + 1);
        }
        return;
    }
    let widget_ids: Vec<ObjectId> = if widget_kids.is_empty() {
        vec![id]
    } else {
        widget_kids
    };
    let ff = inh.ff.unwrap_or(0);
    let kind = match inh.ft.as_deref() {
        Some(b"Btn") if ff & FF_PUSHBUTTON != 0 => FieldKind::Button,
        Some(b"Btn") if ff & FF_RADIO != 0 => FieldKind::Radio,
        Some(b"Btn") => FieldKind::Checkbox,
        Some(b"Ch") if ff & FF_COMBO != 0 => FieldKind::Combo,
        Some(b"Ch") => FieldKind::List,
        Some(b"Tx") if ff & FF_COMB != 0 && inh.max_len.is_some() => FieldKind::Comb,
        Some(b"Tx") if ff & FF_MULTILINE != 0 => FieldKind::Multiline,
        Some(b"Tx") => FieldKind::Text,
        Some(b"Sig") => FieldKind::Signature,
        _ => FieldKind::Unknown,
    };
    let widgets: Vec<Widget> = widget_ids
        .iter()
        .filter_map(|wid| {
            let wd = doc.get_dictionary(*wid).ok()?;
            let page = pages.get(wid).copied().or_else(|| {
                let p = wd.get(b"P").ok()?.as_reference().ok()?;
                doc.get_pages()
                    .iter()
                    .find(|(_, pid)| **pid == p)
                    .map(|(n, _)| *n)
            });
            Some(Widget {
                id: id_str(*wid),
                page: page.unwrap_or(0),
                rect: rect_of(doc, wd),
                export_value: if matches!(kind, FieldKind::Checkbox | FieldKind::Radio) {
                    on_state(doc, wd)
                } else {
                    None
                },
            })
        })
        .collect();
    // il widget con le informazioni di aspetto: il primo
    let first = widget_ids
        .first()
        .and_then(|w| doc.get_dictionary(*w).ok())
        .unwrap_or(d);
    let mk = first
        .get(b"MK")
        .ok()
        .and_then(|o| resolve(doc, o).as_dict().ok());
    let value = match (&inh.v, kind) {
        (Some(Object::Name(n)), FieldKind::Checkbox) => {
            Some(FieldValue::Bool(n.as_slice() != b"Off"))
        }
        (None, FieldKind::Checkbox) => {
            let st = first
                .get(b"AS")
                .ok()
                .and_then(|o| o.as_name().ok())
                .map(|n| n != b"Off")
                .unwrap_or(false);
            Some(FieldValue::Bool(st))
        }
        (Some(Object::Name(n)), FieldKind::Radio) if n.as_slice() != b"Off" => {
            Some(FieldValue::Text(String::from_utf8_lossy(n).into_owned()))
        }
        (Some(Object::Array(a)), _) => Some(FieldValue::List(
            a.iter().filter_map(|o| text_of(doc, o)).collect(),
        )),
        (
            Some(o @ (Object::String(..) | Object::Name(_))),
            FieldKind::Text
            | FieldKind::Multiline
            | FieldKind::Comb
            | FieldKind::Combo
            | FieldKind::List,
        ) => text_of(doc, o).map(FieldValue::Text),
        _ => None,
    };
    let options = match &inh.opt {
        Some(Object::Array(a)) => a
            .iter()
            .filter_map(|o| match resolve(doc, o) {
                Object::Array(p) if p.len() == 2 => Some(FieldOption {
                    value: text_of(doc, &p[0])?,
                    label: text_of(doc, &p[1])?,
                }),
                o => text_of(doc, o).map(|t| FieldOption {
                    value: t.clone(),
                    label: t,
                }),
            })
            .collect(),
        _ => vec![],
    };
    out.push(Field {
        id: id_str(id),
        name,
        kind,
        value,
        flags: ff,
        max_len: inh.max_len,
        options,
        font_size: inh.da.as_deref().map(font_size_from_da).unwrap_or(0.0),
        quadding: inh.q.unwrap_or(0),
        read_only: ff & FF_READONLY != 0,
        required: ff & FF_REQUIRED != 0,
        tooltip: d.get(b"TU").ok().and_then(|o| text_of(doc, o)),
        background: color_of(doc, mk.and_then(|m| m.get(b"BG").ok())),
        border: color_of(doc, mk.and_then(|m| m.get(b"BC").ok())),
        widgets,
    });
}

/// Tutti i campi terminali del documento.
pub fn list_fields(doc: &Document) -> Vec<Field> {
    let pages = annot_pages(doc);
    let mut out = vec![];
    // il DA dell'AcroForm è il valore predefinito
    let default_da = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_dict().ok())
        .and_then(|a| a.get(b"DA").ok())
        .and_then(|o| text_of(doc, o));
    let base = Inherited {
        da: default_da,
        ..Default::default()
    };
    for id in acroform_fields(doc) {
        walk(doc, id, "", &base, &pages, &mut out, 0);
    }
    out
}
