//! Genera i dati di prova per sviluppare l'interfaccia nel browser.
//! Uso: dump_fixture <in.pdf> <cartella-uscita>
use docbuilder_pdf::acroform::list_fields;
use docbuilder_pdf::export::has_xfa;
use docbuilder_pdf::textedit::extract_runs;
use serde_json::json;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = lopdf::Document::load(&a[1]).unwrap();
    let pages = doc.get_pages().len() as u32;
    let mut runs = serde_json::Map::new();
    for p in 1..=pages {
        runs.insert(
            p.to_string(),
            serde_json::to_value(extract_runs(&doc, p).unwrap()).unwrap(),
        );
    }
    let info = json!({ "path": "/esempio/modulo.pdf", "name": "Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf", "pages": pages, "fields": list_fields(&doc), "hasXfa": has_xfa(&doc) });
    std::fs::create_dir_all(&a[2]).unwrap();
    std::fs::write(
        format!("{}/fixture.json", a[2]),
        serde_json::to_vec(&json!({ "info": info, "runs": runs })).unwrap(),
    )
    .unwrap();
    std::fs::copy(&a[1], format!("{}/sample.pdf", a[2])).unwrap();
}
