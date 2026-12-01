use lopdf::Document;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = Document::load(&a[1]).unwrap();
    let want: Vec<char> =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 àèéìòùÀÈ.,;:()/-'’€@"
            .chars()
            .collect();
    for (n, pid) in doc.get_pages() {
        if n != 1 {
            continue;
        }
        for (name, f) in doc.get_page_fonts(pid).unwrap() {
            let tu = f.get(b"ToUnicode").ok().and_then(|o| {
                if let lopdf::Object::Reference(r) = o {
                    doc.get_object(*r).ok()
                } else {
                    None
                }
            });
            let Some(lopdf::Object::Stream(st)) = tu else {
                continue;
            };
            let map = docbuilder_pdf::cmap::parse_to_unicode(&st.decompressed_content().unwrap());
            let have: std::collections::HashSet<char> =
                map.values().filter_map(|s| s.chars().next()).collect();
            let missing: String = want.iter().filter(|c| !have.contains(c)).collect();
            println!(
                "{:<6} {:>3} glifi  mancano {:>2}/{}: {}",
                String::from_utf8_lossy(&name),
                have.len(),
                missing.chars().count(),
                want.len(),
                missing
            );
        }
    }
}
