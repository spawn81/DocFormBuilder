use docbuilder_pdf::acroform::{FieldKind, list_fields};
use docbuilder_pdf::create::A4;
use docbuilder_pdf::export::{ExportRequest, FieldOp, NewField, NewWidget, export};
use docbuilder_pdf::items::{ContentItem, HeaderFooter, Slots};
use docbuilder_pdf::pages::PageSpec;
use docbuilder_pdf::textedit::{Edit, extract_runs};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, StringFormat, dictionary};

fn spec(key: u32, source: Option<u32>) -> PageSpec {
    PageSpec {
        key,
        source,
        width: A4.0,
        height: A4.1,
    }
}
fn label(page: u32, text: &str) -> ContentItem {
    ContentItem::Text {
        id: format!("t{page}"),
        page,
        rect: [50.0, 700.0, 300.0, 650.0],
        text: text.into(),
        family: "sans".into(),
        bold: false,
        italic: false,
        size: 14.0,
        color: [0.0, 0.0, 0.0],
        align: 0,
    }
}
fn reload(mut d: Document) -> Document {
    let mut bytes = vec![];
    d.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}
/// Documento di tre pagine con il testo P1, P2, P3 già nel contenuto (font TrueType semplice, come nei test sintetici).
fn three() -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let widths: Vec<Object> = (32..=255).map(|_| 600.into()).collect();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Arial-BoldMT",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 255, "Widths" => widths,
    });
    let mut kids = vec![];
    for n in 1..=3 {
        let ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), 12.into()]),
            Operation::new("Td", vec![72.into(), 700.into()]),
            Operation::new(
                "Tj",
                vec![Object::String(
                    format!("P{n}").into_bytes(),
                    StringFormat::Literal,
                )],
            ),
            Operation::new("ET", vec![]),
        ];
        let content = doc.add_object(Stream::new(
            dictionary! {},
            Content { operations: ops }.encode().unwrap(),
        ));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        });
        kids.push(Object::from(page));
    }
    doc.objects.insert(
        pages_id,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => 3 }.into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    reload(doc)
}
fn order(d: &Document) -> Vec<String> {
    (1..=d.get_pages().len() as u32)
        .map(|p| {
            extract_runs(d, p)
                .unwrap()
                .into_iter()
                .map(|r| r.text)
                .collect::<Vec<_>>()
                .join("")
        })
        .collect()
}
fn req(pages: Vec<PageSpec>) -> ExportRequest {
    ExportRequest {
        pages,
        ..Default::default()
    }
}
fn add_field(id: &str, page: u32) -> FieldOp {
    FieldOp::Add {
        field: NewField {
            id: id.into(),
            name: id.into(),
            kind: FieldKind::Text,
            widgets: vec![NewWidget {
                page,
                rect: [50.0, 50.0, 150.0, 70.0],
                export_value: None,
            }],
            props: Default::default(),
        },
    }
}

#[test]
fn riordina_elimina_e_duplica() {
    let pages = vec![spec(3, Some(3)), spec(1, Some(1)), spec(4, Some(1))];
    let out = reload(export(three(), &req(pages)).unwrap());
    assert_eq!(order(&out), ["P3", "P1", "P1"]);
}

#[test]
fn la_copia_e_indipendente_dall_originale() {
    let mut r = req(vec![spec(1, Some(1)), spec(4, Some(1)), spec(2, Some(2))]);
    r.items = vec![label(4, "copia"), label(1, "orig")];
    let out = reload(export(three(), &r).unwrap());
    assert_eq!(order(&out), ["P1orig", "P1copia", "P2"]);
}

#[test]
fn le_modifiche_di_testo_seguono_la_chiave_non_la_posizione() {
    let mut r = req(vec![spec(3, Some(3)), spec(1, Some(1))]);
    r.text_edits = vec![Edit {
        page: 3,
        run: 0,
        text: "P9".into(),
        ..Default::default()
    }];
    let out = reload(export(three(), &r).unwrap());
    assert_eq!(order(&out), ["P9", "P1"]);
}

#[test]
fn intestazione_e_numeri_seguono_l_ordine_finale() {
    let mut hf: HeaderFooter = serde_json::from_str("{}").unwrap();
    hf.footer = Slots {
        center: "n{page}/{pages}".into(),
        ..Default::default()
    };
    let mut r = req(vec![spec(2, Some(2)), spec(1, Some(1))]);
    r.header_footer = Some(hf);
    let out = reload(export(three(), &r).unwrap());
    let o = order(&out);
    assert!(o[0].starts_with("P2") && o[0].contains("n1/2"), "{o:?}");
    assert!(o[1].starts_with("P1") && o[1].contains("n2/2"), "{o:?}");
}

#[test]
fn pagine_bianche_nuove_in_mezzo() {
    let mut r = req(vec![spec(1, Some(1)), spec(4, None), spec(2, Some(2))]);
    r.items = vec![label(4, "nuova")];
    let out = reload(export(three(), &r).unwrap());
    assert_eq!(order(&out), ["P1", "nuova", "P2"]);
}

#[test]
fn richieste_non_valide_danno_errore() {
    assert!(export(three(), &req(vec![spec(1, Some(2))])).is_err());
    assert!(export(three(), &req(vec![spec(1, Some(1)), spec(1, Some(1))])).is_err());
    assert!(export(three(), &req(vec![spec(4, Some(9))])).is_err());
}

#[test]
fn eliminare_una_pagina_toglie_i_suoi_campi() {
    let mut r = req(vec![spec(1, Some(1)), spec(3, Some(3))]);
    // il campo "b" è sulla pagina 2, che viene eliminata
    r.field_ops = vec![add_field("a", 1), add_field("b", 2), add_field("c", 3)];
    let out = reload(export(three(), &r).unwrap());
    let mut names: Vec<_> = list_fields(&out)
        .iter()
        .map(|f| (f.name.clone(), f.widgets[0].page))
        .collect();
    names.sort();
    assert_eq!(names, [("a".to_string(), 1), ("c".to_string(), 2)]);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn campo_aggiunto_su_una_pagina_poi_eliminata_non_lascia_tracce() {
    let mut r = req(vec![spec(1, Some(1))]);
    // la chiave 7 non è nell'elenco: la pagina è stata eliminata dopo aver aggiunto il campo
    r.field_ops = vec![add_field("z", 7)];
    let out = reload(export(three(), &r).unwrap());
    assert_eq!(out.get_pages().len(), 1);
    assert!(list_fields(&out).is_empty());
}

const SAMPLE: &str = "tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf";

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn sul_modulo_di_esempio_elimina_riordina_e_duplica() {
    let doc = Document::load(SAMPLE).unwrap();
    let before = list_fields(&doc);
    let n = doc.get_pages().len() as u32;
    let on_page5 = before
        .iter()
        .filter(|f| f.widgets.iter().all(|w| w.page == 5))
        .count();
    assert!(on_page5 > 0);
    // pagina 5 eliminata, pagina 1 spostata in fondo e duplicata subito dopo la 2
    let mut pages: Vec<PageSpec> = (1..=n)
        .filter(|k| *k != 5 && *k != 1)
        .map(|k| spec(k, Some(k)))
        .collect();
    pages.insert(1, spec(n + 1, Some(1)));
    pages.push(spec(1, Some(1)));
    let out = reload(export(doc, &req(pages)).unwrap());
    assert_eq!(out.get_pages().len() as u32, n);
    let after = list_fields(&out);
    assert_eq!(after.len(), before.len() - on_page5);
    assert!(after.iter().all(|f| f.widgets.iter().all(|w| w.page > 0)));
}
