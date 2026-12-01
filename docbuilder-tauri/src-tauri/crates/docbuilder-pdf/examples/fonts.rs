//! Descrive i font di una pagina. Uso: fonts <file.pdf> <pagina>
use lopdf::{Document, Object};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = Document::load(&a[1]).unwrap();
    let pid = doc.get_pages()[&a[2].parse().unwrap()];
    for (name, f) in doc.get_page_fonts(pid).unwrap() {
        let g = |k: &[u8]| {
            f.get(k).ok().map(|o| match o {
                Object::Name(n) => String::from_utf8_lossy(n).into_owned(),
                Object::Reference(r) => format!("ref {}", r.0),
                Object::Dictionary(_) => "dict".into(),
                Object::Array(_) => "array".into(),
                o => format!("{o:?}"),
            })
        };
        let mut file = String::new();
        let desc = f
            .get(b"FontDescriptor")
            .ok()
            .and_then(|o| o.as_reference().ok())
            .and_then(|r| doc.get_dictionary(r).ok());
        if let Some(d) = desc {
            for k in [&b"FontFile"[..], b"FontFile2", b"FontFile3"] {
                if d.has(k) {
                    file = String::from_utf8_lossy(k).into_owned()
                }
            }
        }
        let mut enc = g(b"Encoding").unwrap_or_default();
        if let Ok(Object::Reference(r)) = f.get(b"Encoding")
            && let Ok(d) = doc.get_dictionary(*r)
        {
            enc = format!(
                "dict base={:?} differences={}",
                d.get(b"BaseEncoding")
                    .ok()
                    .and_then(|o| o.as_name().ok())
                    .map(|n| String::from_utf8_lossy(n).into_owned()),
                d.has(b"Differences")
            );
        }
        println!(
            "{}: {} {} enc={} ToUnicode={} FirstChar={} file={}",
            String::from_utf8_lossy(&name),
            g(b"Subtype").unwrap_or_default(),
            g(b"BaseFont").unwrap_or_default(),
            enc,
            f.has(b"ToUnicode"),
            g(b"FirstChar").unwrap_or_default(),
            file
        );
    }
}
