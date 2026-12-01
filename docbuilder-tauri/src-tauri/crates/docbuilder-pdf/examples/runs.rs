use docbuilder_pdf::textedit::extract_runs;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = lopdf::Document::load(&a[1]).unwrap();
    let page: u32 = a[2].parse().unwrap();
    for r in extract_runs(&doc, page).unwrap() {
        println!(
            "#{:<3} {:>6.1},{:>6.1} w={:>6.1} {:>2}fr {} {:>4.1} | {}",
            r.index, r.x, r.y, r.width, r.fragments, r.font, r.size, r.text
        );
    }
}
