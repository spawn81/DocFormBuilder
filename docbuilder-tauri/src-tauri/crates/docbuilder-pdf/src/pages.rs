//! Struttura delle pagine: eliminare, duplicare e riordinare.
//!
//! Ogni pagina ha una chiave stabile (`key`). Le pagine del file originale hanno come chiave il loro numero
//! (da 1), le altre ne ricevono una più alta. Le richieste del client usano le chiavi; qui diventano posizioni.
use crate::create::{append_page, push_kid};
use crate::export::{acroform_id, array_id, array_remove};
use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Una pagina del documento finale, nell'ordine in cui compare.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSpec {
    pub key: u32,
    /// pagina originale da cui copiare il contenuto; `None` per una pagina bianca
    pub source: Option<u32>,
    pub width: f64,
    pub height: f64,
}

const INHERITED: [&[u8]; 4] = [b"MediaBox", b"CropBox", b"Rotate", b"Resources"];
/// Voci che non hanno senso su una copia della pagina.
const NOT_COPIED: [&[u8]; 5] = [b"Annots", b"StructParents", b"Thumb", b"B", b"PieceInfo"];

#[derive(Debug)]
pub struct Plan {
    /// pagine nell'ordine finale
    order: Vec<ObjectId>,
    /// tutte le pagine presenti nel documento di lavoro, nell'ordine dell'albero
    all: Vec<ObjectId>,
    pos: HashMap<u32, u32>,
}

impl Plan {
    /// Pagine nell'ordine finale.
    pub fn order(&self) -> &[ObjectId] {
        &self.order
    }
    /// Posizione (da 1) della pagina con questa chiave nel documento di lavoro.
    pub fn position(&self, key: u32) -> Option<u32> {
        self.pos.get(&key).copied()
    }
    /// Pagina d'appoggio per i campi aggiunti su pagine poi eliminate: sparisce in `finalize`.
    pub fn scratch(&mut self, doc: &mut Document, key: u32) -> Result<u32, String> {
        let id = append_page(doc, 595.0, 842.0).map_err(|e| e.to_string())?;
        self.all.push(id);
        let p = self.all.len() as u32;
        self.pos.insert(key, p);
        Ok(p)
    }
}

fn root_pages(doc: &Document) -> Result<ObjectId, String> {
    doc.catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(|p| p.as_reference())
        .map_err(|e| e.to_string())
}

fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut cur = Some(page);
    for _ in 0..64 {
        let id = cur?;
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        cur = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    }
    None
}

fn push_down(doc: &mut Document, page: ObjectId) -> Result<(), String> {
    for k in INHERITED {
        let has = doc.get_dictionary(page).map_err(|e| e.to_string())?.has(k);
        if !has && let Some(v) = inherited(doc, page, k) {
            doc.get_dictionary_mut(page)
                .map_err(|e| e.to_string())?
                .set(k.to_vec(), v);
        }
    }
    Ok(())
}

fn clone_contents(doc: &mut Document, o: &Object) -> Object {
    match o {
        Object::Reference(id) => match doc.get_object(*id).cloned() {
            Ok(Object::Stream(s)) => Object::Reference(doc.add_object(Object::Stream(s))),
            Ok(Object::Array(a)) => {
                Object::Array(a.iter().map(|e| clone_contents(doc, e)).collect())
            }
            _ => o.clone(),
        },
        Object::Array(a) => Object::Array(a.iter().map(|e| clone_contents(doc, e)).collect()),
        other => other.clone(),
    }
}

fn dict_of(doc: &Document, o: &Object) -> Option<Dictionary> {
    match o {
        Object::Reference(id) => doc.get_dictionary(*id).ok().cloned(),
        Object::Dictionary(d) => Some(d.clone()),
        _ => None,
    }
}

/// Copia le risorse e i loro sotto-dizionari (font, xobject, …): le modifiche a una pagina non toccano l'altra.
fn clone_resources(doc: &Document, o: &Object) -> Object {
    let Some(mut dict) = dict_of(doc, o) else {
        return o.clone();
    };
    let keys: Vec<Vec<u8>> = dict.iter().map(|(k, _)| k.clone()).collect();
    for k in keys {
        if let Some(sub) = dict.get(&k).ok().and_then(|v| dict_of(doc, v)) {
            dict.set(k, Object::Dictionary(sub));
        }
    }
    Object::Dictionary(dict)
}

fn duplicate(doc: &mut Document, src: ObjectId, root: ObjectId) -> Result<ObjectId, String> {
    let mut d = doc.get_dictionary(src).map_err(|e| e.to_string())?.clone();
    for k in INHERITED {
        if !d.has(k)
            && let Some(v) = inherited(doc, src, k)
        {
            d.set(k.to_vec(), v);
        }
    }
    for k in NOT_COPIED {
        d.remove(k);
    }
    d.set("Parent", root);
    if let Ok(c) = d.get(b"Contents").cloned() {
        let c = clone_contents(doc, &c);
        d.set("Contents", c);
    }
    if let Ok(r) = d.get(b"Resources").cloned() {
        d.set("Resources", clone_resources(doc, &r));
    }
    let id = doc.add_object(d);
    push_kid(doc, root, id).map_err(|e| e.to_string())?;
    Ok(id)
}

/// Prepara il documento: aggiunge in fondo le pagine nuove (copie e bianche) e verifica l'elenco.
pub fn prepare(doc: &mut Document, specs: &[PageSpec]) -> Result<Plan, String> {
    let originals = doc.get_pages();
    let n = originals.len() as u32;
    if specs.is_empty() {
        return Err("Il documento deve avere almeno una pagina.".into());
    }
    let mut seen = HashSet::new();
    for s in specs {
        if s.key == 0 || !seen.insert(s.key) {
            return Err(format!("Chiave di pagina non valida: {}.", s.key));
        }
        match s.source {
            Some(src) if s.key <= n && src != s.key => {
                return Err(format!(
                    "La pagina {} non può avere un'altra origine.",
                    s.key
                ));
            }
            Some(src) if src == 0 || src > n => {
                return Err(format!("Pagina di origine {src} inesistente."));
            }
            None if s.key <= n => {
                return Err(format!(
                    "La pagina {} è una pagina del file originale.",
                    s.key
                ));
            }
            _ => {}
        }
    }
    let root = root_pages(doc)?;
    let mut ids: HashMap<u32, ObjectId> = originals.iter().map(|(k, v)| (*k, *v)).collect();
    let mut all: Vec<ObjectId> = originals.values().copied().collect();
    let mut pos: HashMap<u32, u32> = (1..=n).map(|k| (k, k)).collect();
    let mut added: Vec<&PageSpec> = specs.iter().filter(|s| s.key > n).collect();
    added.sort_by_key(|s| s.key);
    for s in added {
        let id = match s.source {
            Some(src) => duplicate(doc, originals[&src], root)?,
            None => append_page(doc, s.width, s.height).map_err(|e| e.to_string())?,
        };
        all.push(id);
        pos.insert(s.key, all.len() as u32);
        ids.insert(s.key, id);
    }
    let order = specs
        .iter()
        .filter_map(|s| ids.get(&s.key).copied())
        .collect();
    Ok(Plan { order, all, pos })
}

fn annotation_ids(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Some(a) = doc
        .get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
    else {
        return vec![];
    };
    let arr = match a {
        Object::Reference(id) => doc.get_object(*id).ok().and_then(|o| o.as_array().ok()),
        o => o.as_array().ok(),
    };
    arr.map(|a| a.iter().filter_map(|o| o.as_reference().ok()).collect())
        .unwrap_or_default()
}

/// Toglie un widget dal modulo; i campi rimasti senza widget spariscono con lui.
fn drop_widget(doc: &mut Document, node: ObjectId) -> Result<(), String> {
    let parent = doc
        .get_dictionary(node)
        .ok()
        .and_then(|d| d.get(b"Parent").ok())
        .and_then(|p| p.as_reference().ok());
    match parent {
        Some(p) => {
            let kids = array_id(doc, p, b"Kids").map_err(|e| e.to_string())?;
            array_remove(doc, kids, node).map_err(|e| e.to_string())?;
            let empty = doc
                .get_object(kids)
                .ok()
                .and_then(|o| o.as_array().ok())
                .is_some_and(|a| a.is_empty());
            if empty {
                drop_widget(doc, p)?;
            }
        }
        None => {
            if let Some(af) = acroform_id(doc, false).map_err(|e| e.to_string())? {
                let fields = array_id(doc, af, b"Fields").map_err(|e| e.to_string())?;
                array_remove(doc, fields, node).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// Applica ordine ed eliminazioni. Non fa nulla se le pagine sono già tutte, nell'ordine dell'albero.
pub fn finalize(doc: &mut Document, plan: &Plan) -> Result<(), String> {
    if plan.order == plan.all {
        return Ok(());
    }
    let root = root_pages(doc)?;
    for id in &plan.order {
        push_down(doc, *id)?;
        doc.get_dictionary_mut(*id)
            .map_err(|e| e.to_string())?
            .set("Parent", root);
    }
    let kids: Vec<Object> = plan.order.iter().map(|i| Object::Reference(*i)).collect();
    let count = kids.len() as i64;
    let r = doc.get_dictionary_mut(root).map_err(|e| e.to_string())?;
    r.set("Kids", Object::Array(kids));
    r.set("Count", count);
    let keep: HashSet<ObjectId> = plan.order.iter().copied().collect();
    let dropped: Vec<ObjectId> = plan
        .all
        .iter()
        .copied()
        .filter(|i| !keep.contains(i))
        .collect();
    for page in &dropped {
        for annot in annotation_ids(doc, *page) {
            let is_widget = doc
                .get_dictionary(annot)
                .ok()
                .and_then(|d| d.get(b"Subtype").ok())
                .and_then(|s| s.as_name().ok())
                .is_some_and(|n| n == b"Widget");
            if is_widget {
                drop_widget(doc, annot)?;
            }
        }
    }
    for page in dropped {
        doc.objects.remove(&page);
    }
    Ok(())
}
