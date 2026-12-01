use lopdf::Document;
use std::collections::{BTreeMap, BTreeSet};
fn main() {
    let doc = Document::load(std::env::args().nth(1).unwrap()).unwrap();
    let mut widgets = 0;
    let mut per_page = vec![];
    let mut other: BTreeMap<String, usize> = BTreeMap::new();
    let mut tr: BTreeMap<String, usize> = BTreeMap::new();
    let mut fonts_all: BTreeSet<String> = BTreeSet::new();
    let mut with_xobj = 0;
    for (_n, pid) in doc.get_pages() {
        let mut w = 0;
        for a in doc.get_page_annotations(pid).unwrap_or_default() {
            let st = a
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .unwrap_or_default();
            if st == "Widget" {
                w += 1
            } else {
                *other.entry(st).or_default() += 1
            }
        }
        widgets += w;
        per_page.push(w);
        let content = doc.get_page_content(pid);
        if let Ok(c) = lopdf::content::Content::decode(&content) {
            for o in &c.operations {
                if o.operator == "Tr" {
                    *tr.entry(format!("{:?}", o.operands)).or_default() += 1
                }
                if o.operator == "Do" {
                    with_xobj += 1
                }
            }
        }
        if let Ok(f) = doc.get_page_fonts(pid) {
            for (_, d) in f {
                fonts_all.insert(
                    d.get(b"BaseFont")
                        .ok()
                        .and_then(|o| o.as_name().ok())
                        .map(|s| {
                            String::from_utf8_lossy(s)
                                .split('+')
                                .next_back()
                                .unwrap()
                                .to_string()
                        })
                        .unwrap_or_default(),
                );
            }
        }
    }
    println!(
        "widget totali: {widgets}\nwidget per pagina: {per_page:?}\nannotazioni non-widget: {other:?}"
    );
    println!("Tr: {tr:?}\nDo (xobject): {with_xobj}\nfamiglie font nel documento: {fonts_all:?}");
}
