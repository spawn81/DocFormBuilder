//! PDF minimo generato nel test: font TrueType semplice con codifica WinAnsi, senza ToUnicode,
//! non incorporato, con il testo ritagliato su un rettangolo (come fanno Word e altri produttori).
use docbuilder_pdf::textedit::{TextEditor, extract_runs};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, StringFormat, dictionary};

fn make_pdf() -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let widths: Vec<Object> = (32..=255).map(|_| 600.into()).collect();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Arial-BoldMT",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 255, "Widths" => widths,
    });
    let text = Object::String(b"Hello World \xE8".to_vec(), StringFormat::Literal);
    let ops = vec![
        Operation::new("q", vec![]),
        Operation::new("re", vec![72.into(), 700.into(), 100.into(), 14.into()]),
        Operation::new("W*", vec![]),
        Operation::new("n", vec![]),
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 12.into()]),
        Operation::new("Td", vec![72.into(), 702.into()]),
        Operation::new("Tj", vec![text]),
        Operation::new("ET", vec![]),
        Operation::new("Q", vec![]),
    ];
    let content = doc.add_object(Stream::new(
        dictionary! {},
        Content { operations: ops }.encode().unwrap(),
    ));
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
    });
    doc.objects.insert(
        pages_id,
        dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc
}

fn reload(mut d: Document) -> Document {
    let mut bytes = vec![];
    d.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}

fn first_text(doc: &Document) -> String {
    extract_runs(doc, 1).unwrap().remove(0).text
}

#[test]
fn legge_un_font_senza_tounicode_dalla_codifica() {
    assert_eq!(first_text(&make_pdf()), "Hello World è");
}

#[test]
fn usa_il_font_originale_solo_per_i_caratteri_gia_presenti() {
    let doc = make_pdf();
    let mut ed = TextEditor::new(doc);
    // 'H', 'e', 'l', 'o', ' ', 'W', 'r', 'd', 'è' sono già nella pagina: nessun ripiego
    let out = ed.replace_run(1, 0, "Hello Hello è").unwrap();
    assert!(!out.used_fallback);
    // 'z' non è mai stato usato: potrebbe mancare nel sottoinsieme incorporato, quindi si usa il ripiego
    let out = ed.replace_run(1, 0, "Hello zoo è").unwrap();
    assert!(out.used_fallback);
    assert_eq!(first_text(&reload(ed.finish().unwrap())), "Hello zoo è");
}

#[test]
fn il_testo_allungato_allarga_il_ritaglio() {
    let doc = make_pdf();
    let mut ed = TextEditor::new(doc);
    let out = ed
        .replace_run(1, 0, "Hello World è e molto altro testo dopo")
        .unwrap();
    assert!(out.overflows());
    let doc = reload(ed.finish().unwrap());
    let ops = Content::decode(&doc.get_page_content(doc.get_pages()[&1]))
        .unwrap()
        .operations;
    let re = ops.iter().find(|o| o.operator == "re").unwrap();
    let n: Vec<f32> = re.operands.iter().map(|o| o.as_float().unwrap()).collect();
    assert!(
        f64::from(n[0] + n[2]) >= 72.0 + out.new_width,
        "il ritaglio {n:?} non copre il nuovo testo"
    );
    assert!(first_text(&doc).ends_with("dopo"));
}

#[test]
fn i_simboli_non_sono_testo_modificabile() {
    // un frammento di soli caratteri di area privata (come le caselle di Word) non compare tra le righe
    let mut doc = make_pdf();
    let pid = doc.get_pages()[&1];
    let mut ops = Content::decode(&doc.get_page_content(pid))
        .unwrap()
        .operations;
    let pos = ops.iter().position(|o| o.operator == "ET").unwrap();
    // il font ha codifica WinAnsi: i simboli arrivano da un font con ToUnicode verso l'area privata
    let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <01> <F0A8> endbfchar endcmap end end";
    let tu = doc.add_object(Stream::new(dictionary! {}, cmap.to_vec()));
    let sym = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Symbolish", "FirstChar" => 1, "LastChar" => 1,
        "Widths" => vec![500.into()], "ToUnicode" => tu,
    });
    if let Ok(Object::Dictionary(res)) = doc
        .get_dictionary_mut(pid)
        .and_then(|p| p.get_mut(b"Resources"))
        && let Ok(Object::Dictionary(f)) = res.get_mut(b"Font")
    {
        f.set("F2", sym);
    }
    ops.splice(
        pos..pos,
        [
            Operation::new("Tf", vec![Object::Name(b"F2".to_vec()), 12.into()]),
            Operation::new("Td", vec![120.into(), 0.into()]),
            Operation::new("Tj", vec![Object::String(vec![1], StringFormat::Literal)]),
        ],
    );
    doc.change_page_content(pid, Content { operations: ops }.encode().unwrap())
        .unwrap();
    let runs = extract_runs(&doc, 1).unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].text, "Hello World è");
    // ma si trova tra tutte le righe, segnato come simbolo, per poterlo spostare o eliminare
    let all = docbuilder_pdf::textedit::extract_all_runs(&doc, 1).unwrap();
    assert_eq!(all.iter().filter(|r| r.symbol).count(), 1, "{all:?}");
    assert!(!all[0].symbol);
}
