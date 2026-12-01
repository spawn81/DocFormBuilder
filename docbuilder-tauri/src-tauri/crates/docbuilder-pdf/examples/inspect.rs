//! Analisi di un PDF: campi AcroForm, XFA, font e contenuto di pagina.
//! Uso: cargo run --example inspect -- <file.pdf> [pagina]
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeMap;

fn name(o: &Object) -> String {
    o.as_name()
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .unwrap_or_default()
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    match o {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(o),
        _ => o,
    }
}

fn walk(
    doc: &Document,
    id: ObjectId,
    prefix: &str,
    inherited_ft: Option<String>,
    out: &mut Vec<(String, String, i64, usize)>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }
    let Ok(d) = doc.get_dictionary(id) else {
        return;
    };
    let mut full = prefix.to_string();
    if let Ok(Object::String(t, _)) = d.get(b"T") {
        let t = lopdf::decode_text_string(&Object::String(t.clone(), lopdf::StringFormat::Literal))
            .unwrap_or_default();
        if !full.is_empty() {
            full.push('.');
        }
        full.push_str(&t);
    }
    let ft = d.get(b"FT").ok().map(name).or(inherited_ft);
    let ff = d.get(b"Ff").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0);
    if let Ok(Object::Array(kids)) = d.get(b"Kids") {
        for k in kids {
            if let Object::Reference(kid) = k {
                walk(doc, *kid, &full, ft.clone(), out, depth + 1);
            }
        }
        // i kid senza /T sono widget del campo: contarli
        let widgets = kids
            .iter()
            .filter(|k| match k {
                Object::Reference(r) => doc
                    .get_dictionary(*r)
                    .map(|d| !d.has(b"T"))
                    .unwrap_or(false),
                _ => false,
            })
            .count();
        if widgets > 0 {
            out.push((full, ft.unwrap_or_default(), ff, widgets));
        }
    } else {
        out.push((full, ft.unwrap_or_default(), ff, 1));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = Document::load(&args[1]).expect("load");
    println!(
        "versione PDF: {}  cifrato: {}  pagine: {}",
        doc.version,
        doc.is_encrypted(),
        doc.get_pages().len()
    );
    let root = doc.catalog().unwrap();
    let af = root.get(b"AcroForm").ok().map(|o| deref(&doc, o).clone());
    let Some(Object::Dictionary(af)) = af else {
        println!("nessun AcroForm");
        return;
    };
    println!(
        "AcroForm chiavi: {:?}",
        af.iter()
            .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
            .collect::<Vec<_>>()
    );
    println!("XFA presente: {}", af.has(b"XFA"));
    println!("NeedAppearances: {:?}", af.get(b"NeedAppearances").ok());
    println!(
        "DA: {:?}",
        af.get(b"DA")
            .ok()
            .and_then(|o| o.as_str().ok())
            .map(|s| String::from_utf8_lossy(s).into_owned())
    );
    if let Ok(dr) = af.get(b"DR").map(|o| deref(&doc, o))
        && let Ok(d) = dr.as_dict()
        && let Ok(f) = d
            .get(b"Font")
            .map(|o| deref(&doc, o))
            .and_then(|o| o.as_dict())
    {
        println!(
            "DR fonts: {:?}",
            f.iter()
                .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
                .collect::<Vec<_>>()
        );
    }
    let mut fields = vec![];
    if let Ok(Object::Array(fs)) = af.get(b"Fields").map(|o| deref(&doc, o)) {
        for f in fs {
            if let Object::Reference(id) = f {
                walk(&doc, *id, "", None, &mut fields, 0);
            }
        }
    }
    let mut by_type: BTreeMap<String, usize> = BTreeMap::new();
    for (_, ft, ff, _) in &fields {
        let kind = match (ft.as_str(), *ff) {
            ("Btn", f) if f & (1 << 16) != 0 => "Btn pulsante".to_string(),
            ("Btn", f) if f & (1 << 15) != 0 => "Btn radio".to_string(),
            ("Btn", _) => "Btn checkbox".to_string(),
            ("Ch", f) if f & (1 << 17) != 0 => "Ch combo".to_string(),
            ("Ch", _) => "Ch lista".to_string(),
            ("Tx", f) if f & (1 << 24) != 0 => "Tx comb".to_string(),
            ("Tx", f) if f & (1 << 12) != 0 => "Tx multilinea".to_string(),
            (t, _) => t.to_string(),
        };
        *by_type.entry(kind).or_default() += 1;
    }
    println!("campi (nodi terminali): {}", fields.len());
    for (k, v) in &by_type {
        println!("  {k}: {v}");
    }
    let mut names: Vec<_> = fields.iter().map(|f| f.0.clone()).collect();
    names.sort();
    let dup = names.windows(2).filter(|w| w[0] == w[1]).count();
    println!("nomi duplicati: {dup}");

    // widget per pagina
    for (n, pid) in doc.get_pages() {
        let annots = doc.get_page_annotations(pid).map(|a| a.len()).unwrap_or(0);
        if n == 1 || n == 32 {
            println!("pagina {n}: annotazioni {annots}");
        }
    }

    // pagina da ispezionare
    let pn: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pid = *doc.get_pages().get(&pn).expect("pagina");
    println!("\n== pagina {pn} ==");
    if let Ok(fonts) = doc.get_page_fonts(pid) {
        for (k, f) in fonts {
            let sub = f.get(b"Subtype").map(name).unwrap_or_default();
            let base = f.get(b"BaseFont").map(name).unwrap_or_default();
            let enc = f
                .get(b"Encoding")
                .ok()
                .map(|o| match o {
                    Object::Name(n) => String::from_utf8_lossy(n).into_owned(),
                    _ => "<oggetto>".into(),
                })
                .unwrap_or_default();
            let tu = f.has(b"ToUnicode");
            let emb = f
                .get(b"FontDescriptor")
                .ok()
                .map(|o| deref(&doc, o))
                .and_then(|o| o.as_dict().ok())
                .map(|d: &Dictionary| {
                    d.has(b"FontFile") || d.has(b"FontFile2") || d.has(b"FontFile3")
                })
                .unwrap_or(false);
            println!(
                "font {}: {sub} {base} enc={enc} ToUnicode={tu} incorporato={emb}",
                String::from_utf8_lossy(&k)
            );
        }
    }
    let content = doc.get_page_content(pid);
    println!("stream contenuto: {} byte", content.len());
    let c = lopdf::content::Content::decode(&content).unwrap();
    let mut ops: BTreeMap<String, usize> = BTreeMap::new();
    for o in &c.operations {
        *ops.entry(o.operator.clone()).or_default() += 1;
    }
    println!("operatori: {ops:?}");
    println!("-- primi 40 operatori di testo --");
    let mut n = 0;
    for o in &c.operations {
        if matches!(
            o.operator.as_str(),
            "Tf" | "Tm" | "Td" | "TD" | "Tj" | "TJ" | "BT" | "ET"
        ) {
            println!("{} {:?}", o.operator, o.operands);
            n += 1;
            if n >= 40 {
                break;
            }
        }
    }
}
