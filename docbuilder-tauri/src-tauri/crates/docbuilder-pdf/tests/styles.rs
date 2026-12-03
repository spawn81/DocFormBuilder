//! Stili di parti di una riga: grassetto, corsivo, corpo e colore.
use docbuilder_pdf::textedit::{Edit, Style, StyleSpan, TextEditor, extract_runs};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, StringFormat, dictionary};

fn doc() -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let widths: Vec<Object> = (32..=255).map(|_| 600.into()).collect();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Arial-BoldMT",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 255, "Widths" => widths,
    });
    let ops = vec![
        Operation::new("rg", vec![1.into(), 0.into(), 0.into()]),
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 12.into()]),
        Operation::new("Td", vec![72.into(), 700.into()]),
        Operation::new(
            "Tj",
            vec![Object::String(
                b"Hello World".to_vec(),
                StringFormat::Literal,
            )],
        ),
        Operation::new("Td", vec![200.into(), 0.into()]),
        Operation::new(
            "Tj",
            vec![Object::String(b"Dopo".to_vec(), StringFormat::Literal)],
        ),
        Operation::new("ET", vec![]),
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
    let mut bytes = vec![];
    doc.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}

fn style(start: usize, end: usize, st: Style) -> StyleSpan {
    StyleSpan {
        start,
        end,
        style: st,
    }
}

fn edit_with(spans: Vec<StyleSpan>) -> Document {
    let mut ed = TextEditor::new(doc());
    let out = ed
        .apply(&[Edit {
            page: 1,
            run: 0,
            text: "Hello World".into(),
            styles: spans,
            ..Default::default()
        }])
        .unwrap();
    assert!(out[0].new_width > 0.0);
    ed.finish().unwrap()
}

fn operators(d: &Document) -> Vec<(String, Vec<Object>)> {
    let pid = *d.get_pages().get(&1).unwrap();
    Content::decode(&d.get_page_content(pid))
        .unwrap()
        .operations
        .into_iter()
        .map(|o| (o.operator, o.operands))
        .collect()
}

fn texts(d: &Document) -> Vec<String> {
    extract_runs(d, 1)
        .unwrap()
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn reload(mut d: Document) -> Document {
    let mut bytes = vec![];
    d.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}

#[test]
fn senza_stili_la_riga_non_cambia() {
    let d = edit_with(vec![]);
    assert_eq!(operators(&d), operators(&doc()));
}

#[test]
fn il_colore_di_una_parola_usa_il_font_originale_e_ripristina_il_resto() {
    let green = Style {
        color: Some([0.0, 0.5, 0.0]),
        ..Default::default()
    };
    let d = edit_with(vec![style(6, 11, green)]);
    let ops = operators(&d);
    let rgs: Vec<_> = ops.iter().filter(|(o, _)| o == "rg").collect();
    // rosso iniziale, verde per la parola, di nuovo rosso per ciò che segue
    assert_eq!(rgs.len(), 3, "{ops:?}");
    assert_eq!(rgs[1].1[1].as_float().unwrap(), 0.5);
    assert_eq!(rgs[2].1[0].as_float().unwrap(), 1.0);
    // nessun font nuovo: le lettere c'erano già
    assert!(
        !ops.iter()
            .any(|(o, a)| o == "Tf" && matches!(&a[0], Object::Name(n) if n.starts_with(b"DBF")))
    );
    assert_eq!(texts(&reload(d)), ["Hello World", "Dopo"]);
}

#[test]
fn il_grassetto_di_una_parte_usa_un_font_diverso_e_il_testo_resta_leggibile() {
    let bold = Style {
        bold: Some(true),
        italic: Some(true),
        ..Default::default()
    };
    let d = edit_with(vec![style(0, 5, bold)]);
    let ops = operators(&d);
    let names: Vec<_> = ops
        .iter()
        .filter(|(o, _)| o == "Tf")
        .filter_map(|(_, a)| match &a[0] {
            Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
            _ => None,
        })
        .collect();
    assert!(names.iter().any(|n| n.starts_with("DBF")), "{names:?}");
    // alla fine il font originale è di nuovo attivo per il testo che segue
    assert_eq!(names.last().unwrap(), "F1");
    let out = reload(d);
    assert_eq!(texts(&out), ["Hello World", "Dopo"]);
    // e la riga seguente non si è spostata
    let runs = extract_runs(&out, 1).unwrap();
    assert_eq!(runs[1].x.round(), 272.0);
}

#[test]
fn il_corpo_cambia_solo_nel_tratto_indicato() {
    let big = Style {
        scale: Some(1.5),
        ..Default::default()
    };
    let d = edit_with(vec![style(0, 5, big)]);
    let sizes: Vec<f64> = operators(&d)
        .iter()
        .filter(|(o, _)| o == "Tf")
        .map(|(_, a)| a[1].as_float().map(f64::from).unwrap())
        .collect();
    assert!(sizes.contains(&18.0), "{sizes:?}");
    assert_eq!(*sizes.last().unwrap(), 12.0);
    assert_eq!(texts(&reload(d))[0], "Hello World");
}

#[test]
fn le_parti_con_stile_si_aggiungono_a_testo_nuovo() {
    let mut ed = TextEditor::new(doc());
    let red = Style {
        color: Some([0.0, 0.0, 1.0]),
        bold: Some(true),
        ..Default::default()
    };
    ed.apply(&[Edit {
        page: 1,
        run: 0,
        text: "Hello World nuovo".into(),
        styles: vec![style(12, 17, red)],
        ..Default::default()
    }])
    .unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(texts(&out)[0], "Hello World nuovo");
}

#[test]
fn gli_stili_arrivano_dal_json_dell_interfaccia() {
    let e: Edit = serde_json::from_str(
        r#"{"page":1,"run":0,"text":"ciao","styles":[{"start":1,"end":3,"bold":true,"scale":1.2,"color":[0,0.5,0]},{"start":0,"end":1,"italic":false}]}"#,
    )
    .unwrap();
    assert_eq!(e.styles.len(), 2);
    assert_eq!(e.styles[0].style.bold, Some(true));
    assert_eq!(e.styles[0].style.color, Some([0.0, 0.5, 0.0]));
    assert_eq!(e.styles[1].style.italic, Some(false));
    assert_eq!(e.styles[1].style.bold, None);
}
