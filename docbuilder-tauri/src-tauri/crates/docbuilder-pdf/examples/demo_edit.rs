//! Uso: demo_edit <in.pdf> <out.pdf>  (modifica alcune righe della pagina 1)
use docbuilder_pdf::textedit::{Edit, TextEditor, extract_runs};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = lopdf::Document::load(&a[1]).unwrap();
    let runs = extract_runs(&doc, 1).unwrap();
    let find = |s: &str| runs.iter().find(|r| r.text.starts_with(s)).unwrap().index;
    let mut ed = TextEditor::new(doc);
    ed.apply(&[
        Edit {
            page: 1,
            run: find("penali conseguenti"),
            text: "penali conseguenti a wky € dichiarazioni".into(),
            ..Default::default()
        },
        Edit {
            page: 1,
            run: find("Istanza di"),
            text: "Istanza di iscrizione al".into(),
            ..Default::default()
        },
        Edit {
            page: 1,
            run: find("All’Intendenza"),
            text: "All’Intendenza scolastica tedesca".into(),
            ..Default::default()
        },
    ])
    .unwrap();
    let mut d = ed.finish().unwrap();
    d.save(&a[2]).unwrap();
}
