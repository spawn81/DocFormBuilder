use docbuilder_pdf::create::{A4, LETTER, page_size};
use docbuilder_pdf::export::{ExportError, ExportRequest, PageSize, export};
use docbuilder_pdf::items::{ContentItem, HeaderFooter, Slots};
use docbuilder_pdf::session::Session;
use docbuilder_pdf::textedit::{TextEditError, extract_runs};
use lopdf::Document;

fn blank(n: usize) -> Document {
    let s = Session::new_blank(&vec![A4; n]).unwrap();
    Document::load_mem(&s.bytes).unwrap()
}

fn reload(mut d: Document) -> Document {
    let mut bytes = vec![];
    d.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}

fn texts(d: &Document, page: u32) -> Vec<String> {
    extract_runs(d, page)
        .unwrap()
        .into_iter()
        .map(|r| r.text)
        .collect()
}

fn text_item(page: u32, rect: [f64; 4], text: &str) -> ContentItem {
    ContentItem::Text {
        id: "t1".into(),
        page,
        rect,
        text: text.into(),
        family: "sans".into(),
        bold: false,
        italic: false,
        size: 12.0,
        color: [0.0, 0.0, 0.0],
        align: 0,
    }
}

#[test]
fn crea_un_documento_con_pagine_bianche_di_dimensioni_diverse() {
    let doc = blank(3);
    assert_eq!(doc.get_pages().len(), 3);
    let (w, h) = page_size(&doc, doc.get_pages()[&1]);
    assert!((w - A4.0).abs() < 0.01 && (h - A4.1).abs() < 0.01);
    let s = Session::new_blank(&[A4, LETTER]).unwrap();
    let d = Document::load_mem(&s.bytes).unwrap();
    assert_eq!(page_size(&d, d.get_pages()[&2]), LETTER);
    assert!(Session::new_blank(&[]).is_err());
}

#[test]
fn scrive_testo_libero_con_accenti_e_a_capo() {
    let req = ExportRequest {
        items: vec![text_item(
            1,
            [72.0, 600.0, 300.0, 700.0],
            "Città è più ÀÈÌÒÙ € e un testo abbastanza lungo da andare a capo nel riquadro",
        )],
        ..Default::default()
    };
    let out = reload(export(blank(1), &req).unwrap());
    let t = texts(&out, 1);
    assert!(t.len() >= 2, "doveva andare a capo: {t:?}");
    let all = t.join(" ");
    assert!(all.contains("Città è più ÀÈÌÒÙ €"), "{all}");
    assert!(all.contains("riquadro"));
    // le righe partono dall'angolo in alto a sinistra e scendono
    let runs = extract_runs(&out, 1).unwrap();
    assert!((runs[0].x - 72.0).abs() < 0.5);
    assert!(runs[0].y < 700.0 && runs[0].y > runs[1].y);
}

#[test]
fn allineamento_a_destra_e_al_centro() {
    let item = |align| ContentItem::Text {
        id: "t".into(),
        page: 1,
        rect: [100.0, 740.0, 400.0, 700.0],
        text: "Ciao".into(),
        family: "sans".into(),
        bold: false,
        italic: false,
        size: 12.0,
        color: [0.0, 0.0, 0.0],
        align,
    };
    let x = |align| {
        extract_runs(
            &reload(
                export(
                    blank(1),
                    &ExportRequest {
                        items: vec![item(align)],
                        ..Default::default()
                    },
                )
                .unwrap(),
            ),
            1,
        )
        .unwrap()[0]
            .x
    };
    assert!(
        x(1) > x(0) + 100.0 && x(2) > x(1) + 50.0,
        "{} {} {}",
        x(0),
        x(1),
        x(2)
    );
}

#[test]
fn caratteri_senza_glifo_danno_errore() {
    let req = ExportRequest {
        items: vec![text_item(1, [72.0, 600.0, 300.0, 700.0], "ciao \u{1F600}")],
        ..Default::default()
    };
    assert!(matches!(
        export(blank(1), &req),
        Err(ExportError::Text(TextEditError::MissingGlyphs(_)))
    ));
}

#[test]
fn linee_e_rettangoli_vengono_disegnati() {
    let req = ExportRequest {
        items: vec![
            ContentItem::Line {
                id: "l".into(),
                page: 1,
                x1: 50.0,
                y1: 50.0,
                x2: 300.0,
                y2: 50.0,
                width: 2.0,
                color: [1.0, 0.0, 0.0],
                dashed: true,
            },
            ContentItem::Rect {
                id: "r".into(),
                page: 1,
                rect: [100.0, 100.0, 200.0, 160.0],
                width: 1.5,
                stroke: Some([0.0, 0.0, 1.0]),
                fill: Some([0.9, 0.9, 1.0]),
            },
            ContentItem::Rect {
                id: "r2".into(),
                page: 1,
                rect: [210.0, 100.0, 260.0, 160.0],
                width: 1.0,
                stroke: Some([0.0, 0.0, 0.0]),
                fill: None,
            },
        ],
        ..Default::default()
    };
    let out = reload(export(blank(1), &req).unwrap());
    let ops = lopdf::content::Content::decode(&out.get_page_content(out.get_pages()[&1]))
        .unwrap()
        .operations;
    let names: Vec<_> = ops.iter().map(|o| o.operator.as_str()).collect();
    for n in ["S", "B", "re", "d", "m", "l"] {
        assert!(names.contains(&n), "manca {n}: {names:?}");
    }
    assert_eq!(
        names.iter().filter(|n| **n == "q").count(),
        names.iter().filter(|n| **n == "Q").count()
    );
}

#[test]
fn pagine_aggiunte_in_fondo_e_testo_su_di_esse() {
    let req = ExportRequest {
        extra_pages: vec![PageSize {
            width: 400.0,
            height: 300.0,
        }],
        items: vec![text_item(2, [20.0, 280.0, 380.0, 250.0], "Seconda pagina")],
        ..Default::default()
    };
    let out = reload(export(blank(1), &req).unwrap());
    assert_eq!(out.get_pages().len(), 2);
    assert_eq!(page_size(&out, out.get_pages()[&2]), (400.0, 300.0));
    assert!(texts(&out, 2).iter().any(|t| t.contains("Seconda pagina")));
}

fn hf() -> HeaderFooter {
    HeaderFooter {
        header: Slots {
            left: "{title}".into(),
            center: String::new(),
            right: "{date}".into(),
        },
        footer: Slots {
            left: String::new(),
            center: "Pagina {page} di {pages}".into(),
            right: String::new(),
        },
        title: "Relazione".into(),
        ..Default::default()
    }
}

#[test]
fn intestazione_e_piede_con_numero_di_pagina_su_tutte_le_pagine() {
    let req = ExportRequest {
        header_footer: Some(hf()),
        ..Default::default()
    };
    let out = reload(export(blank(3), &req).unwrap());
    for p in 1..=3 {
        let t = texts(&out, p).join(" | ");
        assert!(t.contains("Relazione"), "pagina {p}: {t}");
        assert!(t.contains(&format!("Pagina {p} di 3")), "pagina {p}: {t}");
        // la data è nel formato gg/mm/aaaa
        assert!(t.chars().filter(|c| *c == '/').count() >= 2, "{t}");
    }
    // intestazione in alto, piè di pagina in basso
    let runs = extract_runs(&out, 1).unwrap();
    let top = runs.iter().find(|r| r.text.contains("Relazione")).unwrap();
    let bottom = runs.iter().find(|r| r.text.contains("Pagina 1")).unwrap();
    assert!(top.y > 780.0 && bottom.y < 60.0, "{} {}", top.y, bottom.y);
    // al centro: sta a metà pagina
    assert!((bottom.x + bottom.width / 2.0 - A4.0 / 2.0).abs() < 2.0);
}

#[test]
fn salta_la_prima_pagina_e_rinumera() {
    let mut h = hf();
    h.skip_first = true;
    let req = ExportRequest {
        header_footer: Some(h),
        ..Default::default()
    };
    let out = reload(export(blank(3), &req).unwrap());
    assert!(texts(&out, 1).is_empty());
    assert!(texts(&out, 2).join(" ").contains("Pagina 1 di 2"));
    assert!(texts(&out, 3).join(" ").contains("Pagina 2 di 2"));
}

#[test]
fn intestazione_vuota_non_cambia_il_documento() {
    let req = ExportRequest {
        header_footer: Some(HeaderFooter::default()),
        ..Default::default()
    };
    let out = reload(export(blank(2), &req).unwrap());
    assert!(texts(&out, 1).is_empty() && texts(&out, 2).is_empty());
}

#[test]
fn il_contratto_json_accetta_elementi_e_intestazione() {
    let json = r#"{
      "extraPages": [{ "width": 400, "height": 300 }],
      "items": [
        { "type": "text", "id": "a", "page": 1, "rect": [10, 100, 200, 60], "text": "Ciao" },
        { "type": "line", "id": "b", "page": 1, "x1": 0, "y1": 0, "x2": 10, "y2": 10 },
        { "type": "rect", "id": "c", "page": 1, "rect": [0, 0, 10, 10], "fill": [1, 1, 0] }
      ],
      "headerFooter": { "footer": { "center": "{page}/{pages}" }, "size": 8, "skipFirst": false }
    }"#;
    let req: ExportRequest = serde_json::from_str(json).unwrap();
    assert_eq!(req.items.len(), 3);
    let out = reload(export(blank(1), &req).unwrap());
    assert_eq!(out.get_pages().len(), 2);
    assert!(texts(&out, 1).iter().any(|t| t == "Ciao") && texts(&out, 2).join(" ").contains("2/2"));
}
#[test]
fn un_secondo_salvataggio_non_rovina_il_testo_del_primo() {
    let first = ExportRequest {
        items: vec![text_item(1, [10.0, 100.0, 300.0, 60.0], "Ciao")],
        ..Default::default()
    };
    let once = reload(export(blank(1), &first).unwrap());
    let second = ExportRequest {
        items: vec![text_item(1, [10.0, 200.0, 300.0, 160.0], "Mondo zzz")],
        ..Default::default()
    };
    let twice = reload(export(once, &second).unwrap());
    let all = texts(&twice, 1).join(" ");
    assert!(all.contains("Ciao") && all.contains("Mondo zzz"), "{all}");
    // e un terzo salvataggio
    let third = ExportRequest {
        items: vec![text_item(1, [10.0, 300.0, 300.0, 260.0], "Terzo xyz")],
        ..Default::default()
    };
    let out = reload(export(twice, &third).unwrap());
    let all = texts(&out, 1).join(" ");
    assert!(
        ["Ciao", "Mondo zzz", "Terzo xyz"]
            .iter()
            .all(|t| all.contains(t)),
        "{all}"
    );
}
