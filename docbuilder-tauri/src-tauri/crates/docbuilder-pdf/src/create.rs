//! Creazione di documenti e pagine vuote.
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// Formati in punti (larghezza, altezza), verticali.
pub const A4: (f64, f64) = (595.28, 841.89);
pub const A5: (f64, f64) = (419.53, 595.28);
pub const LETTER: (f64, f64) = (612.0, 792.0);
pub const LEGAL: (f64, f64) = (612.0, 1008.0);

fn media_box(w: f64, h: f64) -> Object {
    Object::Array(vec![
        0.into(),
        0.into(),
        Object::Real(w as f32),
        Object::Real(h as f32),
    ])
}

/// Documento con `sizes.len()` pagine bianche.
pub fn blank_document(sizes: &[(f64, f64)]) -> Result<Document, lopdf::Error> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    doc.objects.insert(
        pages_id,
        dictionary! { "Type" => "Pages", "Kids" => Vec::<Object>::new(), "Count" => 0 }.into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    for (w, h) in sizes {
        append_page(&mut doc, *w, *h)?;
    }
    Ok(doc)
}

/// Aggiunge una pagina bianca in fondo e restituisce il suo identificativo.
pub fn append_page(doc: &mut Document, w: f64, h: f64) -> Result<ObjectId, lopdf::Error> {
    let pages_id = doc.catalog()?.get(b"Pages")?.as_reference()?;
    let content = doc.add_object(Stream::new(Dictionary::new(), vec![]));
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "MediaBox" => media_box(w, h),
        "Resources" => Dictionary::new(), "Contents" => content,
    });
    push_kid(doc, pages_id, page)?;
    Ok(page)
}

/// Aggiunge `page` in fondo ai figli del nodo `pages_id` (anche se `Kids` è un riferimento) e aggiorna `Count`.
pub fn push_kid(
    doc: &mut Document,
    pages_id: ObjectId,
    page: ObjectId,
) -> Result<(), lopdf::Error> {
    let cur = doc.get_dictionary(pages_id)?.get(b"Kids")?.clone();
    let mut kids = match cur {
        Object::Array(a) => a,
        Object::Reference(r) => doc.get_object(r)?.as_array()?.clone(),
        _ => vec![],
    };
    kids.push(page.into());
    let pages = doc.get_dictionary_mut(pages_id)?;
    pages.set("Kids", Object::Array(kids));
    let count = pages
        .get(b"Count")
        .ok()
        .and_then(|c| c.as_i64().ok())
        .unwrap_or(0);
    pages.set("Count", count + 1);
    Ok(())
}
/// Dimensioni (larghezza, altezza) della pagina dal suo `/MediaBox`, anche ereditato.
pub fn page_size(doc: &Document, page: ObjectId) -> (f64, f64) {
    let mut cur = Some(page);
    while let Some(id) = cur {
        let Ok(d) = doc.get_dictionary(id) else { break };
        if let Ok(Object::Array(a)) = d.get(b"MediaBox").map(|o| match o {
            Object::Reference(r) => doc.get_object(*r).unwrap_or(o),
            o => o,
        }) {
            let n: Vec<f64> = a
                .iter()
                .filter_map(|o| {
                    o.as_float()
                        .map(f64::from)
                        .ok()
                        .or_else(|| o.as_i64().ok().map(|i| i as f64))
                })
                .collect();
            if n.len() == 4 {
                return ((n[2] - n[0]).abs(), (n[3] - n[1]).abs());
            }
        }
        cur = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    }
    A4
}
