use docbuilder_pdf::acroform::*;
use docbuilder_pdf::export::*;
use docbuilder_pdf::textedit::{Edit, extract_runs};
use lopdf::{Document, Object};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
);

fn load() -> Document {
    Document::load(FILE).unwrap()
}

fn run(req: ExportRequest) -> Document {
    let mut doc = export(load(), &req).expect("export");
    let mut bytes = vec![];
    doc.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).expect("il file esportato si riapre")
}

fn ops(ops: Vec<FieldOp>) -> Document {
    run(ExportRequest {
        text_edits: vec![],
        field_ops: ops,
        ..Default::default()
    })
}

fn by_name(doc: &Document, name: &str) -> Field {
    list_fields(doc)
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("campo {name} non trovato"))
}

fn first_of(doc: &Document, kind: FieldKind) -> Field {
    list_fields(doc)
        .into_iter()
        .find(|f| f.kind == kind)
        .unwrap()
}

fn widgets(doc: &Document) -> usize {
    list_fields(doc).iter().map(|f| f.widgets.len()).sum()
}

fn ap_content(doc: &Document, widget_id: &str) -> String {
    let w = doc.get_dictionary(parse_id(widget_id).unwrap()).unwrap();
    let ap = w.get(b"AP").unwrap().as_dict().unwrap();
    let n = match ap.get(b"N").unwrap() {
        Object::Reference(r) => doc.get_object(*r).unwrap(),
        o => o,
    };
    let s = n.as_stream().expect("AP/N è uno stream");
    String::from_utf8_lossy(&s.decompressed_content().unwrap()).into_owned()
}

fn rect(page: u32) -> NewWidget {
    NewWidget {
        page,
        rect: [100.0, 500.0, 300.0, 520.0],
        export_value: None,
    }
}

fn new_field(id: &str, name: &str, kind: FieldKind, widgets: Vec<NewWidget>) -> FieldOp {
    FieldOp::Add {
        field: NewField {
            id: id.into(),
            name: name.into(),
            kind,
            widgets,
            props: FieldPatch::default(),
        },
    }
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn senza_modifiche_il_documento_resta_equivalente() {
    let doc = run(ExportRequest::default());
    assert_eq!(doc.get_pages().len(), 32);
    assert_eq!(widgets(&doc), 1250);
    let other: usize = doc
        .get_pages()
        .values()
        .map(|p| {
            doc.get_page_annotations(*p)
                .unwrap()
                .iter()
                .filter(|a| {
                    a.get(b"Subtype")
                        .and_then(|s| s.as_name())
                        .map(|n| n != b"Widget")
                        .unwrap_or(false)
                })
                .count()
        })
        .sum();
    assert_eq!(other, 7, "Highlight, Link e Popup preservati");
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn imposta_valore_di_testo() {
    let f = first_of(&load(), FieldKind::Text);
    let doc = ops(vec![FieldOp::Value {
        id: f.id.clone(),
        value: FieldValue::Text("Mario Rossi à €".into()),
    }]);
    let g = list_fields(&doc)
        .into_iter()
        .find(|x| x.id == f.id)
        .unwrap();
    assert_eq!(g.value, Some(FieldValue::Text("Mario Rossi à €".into())));
    assert!(ap_content(&doc, &g.widgets[0].id).contains("Tj"));
    assert_eq!(widgets(&doc), 1250);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn campo_a_caselle_scrive_un_carattere_per_casella() {
    let f = first_of(&load(), FieldKind::Comb);
    let doc = ops(vec![FieldOp::Value {
        id: f.id.clone(),
        value: FieldValue::Text("RSSMRA80A01H501U".into()),
    }]);
    let g = list_fields(&doc)
        .into_iter()
        .find(|x| x.id == f.id)
        .unwrap();
    assert_eq!(ap_content(&doc, &g.widgets[0].id).matches("Tj").count(), 16);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn checkbox_e_radio() {
    let d = load();
    let c = first_of(&d, FieldKind::Checkbox);
    let r = list_fields(&d)
        .into_iter()
        .find(|f| f.kind == FieldKind::Radio && f.widgets.len() >= 2)
        .unwrap();
    let pick = r.widgets[1].export_value.clone().unwrap();
    let doc = ops(vec![
        FieldOp::Value {
            id: c.id.clone(),
            value: FieldValue::Bool(true),
        },
        FieldOp::Value {
            id: r.id.clone(),
            value: FieldValue::Text(pick.clone()),
        },
    ]);
    let all = list_fields(&doc);
    assert_eq!(
        all.iter().find(|f| f.id == c.id).unwrap().value,
        Some(FieldValue::Bool(true))
    );
    assert_eq!(
        all.iter().find(|f| f.id == r.id).unwrap().value,
        Some(FieldValue::Text(pick.clone()))
    );
    // un solo widget del gruppo è attivo
    let rw = &all.iter().find(|f| f.id == r.id).unwrap().widgets;
    let on: Vec<_> = rw
        .iter()
        .filter(|w| {
            doc.get_dictionary(parse_id(&w.id).unwrap())
                .unwrap()
                .get(b"AS")
                .ok()
                .and_then(|o| o.as_name().ok())
                != Some(b"Off")
        })
        .collect();
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].export_value.as_deref(), Some(pick.as_str()));
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn aggiunge_campi_di_ogni_tipo() {
    let doc = ops(vec![
        new_field("n1", "nuovo.testo", FieldKind::Text, vec![rect(5)]),
        new_field("n2", "nuova_nota", FieldKind::Multiline, vec![rect(5)]),
        new_field(
            "n3",
            "nuova_casella",
            FieldKind::Checkbox,
            vec![NewWidget {
                rect: [50.0, 400.0, 62.0, 412.0],
                ..rect(5)
            }],
        ),
        new_field(
            "n4",
            "nuovo_gruppo",
            FieldKind::Radio,
            vec![
                NewWidget {
                    export_value: Some("A".into()),
                    ..rect(6)
                },
                NewWidget {
                    export_value: Some("B".into()),
                    rect: [100.0, 450.0, 112.0, 462.0],
                    page: 6,
                },
            ],
        ),
        new_field("n5", "nuovo_menu", FieldKind::Combo, vec![rect(7)]),
        new_field("n6", "nuove_caselle", FieldKind::Comb, vec![rect(7)]),
        FieldOp::Update {
            id: "n5".into(),
            patch: FieldPatch {
                options: Some(vec![FieldOption {
                    value: "a".into(),
                    label: "Alfa".into(),
                }]),
                value: Some(FieldValue::Text("a".into())),
                ..Default::default()
            },
        },
        FieldOp::Value {
            id: "n4".into(),
            value: FieldValue::Text("B".into()),
        },
    ]);
    assert_eq!(widgets(&doc), 1250 + 7);
    let t = by_name(&doc, "nuovo.testo");
    assert_eq!(t.kind, FieldKind::Text);
    assert_eq!(t.widgets[0].page, 5);
    assert_eq!(by_name(&doc, "nuova_nota").kind, FieldKind::Multiline);
    assert_eq!(by_name(&doc, "nuova_casella").kind, FieldKind::Checkbox);
    let g = by_name(&doc, "nuovo_gruppo");
    assert_eq!(
        (g.kind, g.widgets.len(), g.value.clone()),
        (FieldKind::Radio, 2, Some(FieldValue::Text("B".into())))
    );
    let m = by_name(&doc, "nuovo_menu");
    assert_eq!((m.kind, m.options.len()), (FieldKind::Combo, 1));
    assert!(ap_content(&doc, &m.widgets[0].id).contains("(Alfa)"));
    assert_eq!(by_name(&doc, "nuove_caselle").kind, FieldKind::Comb);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn nomi_duplicati_e_non_validi_sono_rifiutati() {
    let existing = first_of(&load(), FieldKind::Text).name;
    let e = export(
        load(),
        &ExportRequest {
            field_ops: vec![new_field("x", &existing, FieldKind::Text, vec![rect(1)])],
            ..Default::default()
        },
    );
    assert!(matches!(
        e,
        Err(ExportError::Form(FormError::DuplicateName(_)))
    ));
    for bad in ["", "a..b", ".a", "a."] {
        let e = export(
            load(),
            &ExportRequest {
                field_ops: vec![new_field("x", bad, FieldKind::Text, vec![rect(1)])],
                ..Default::default()
            },
        );
        assert!(
            matches!(e, Err(ExportError::Form(FormError::InvalidName(_)))),
            "{bad:?}"
        );
    }
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn rinomina_sposta_ed_elimina() {
    let d = load();
    let f = first_of(&d, FieldKind::Text);
    let (prefix, _) = f.name.rsplit_once('.').unwrap_or(("", ""));
    let new_name = if prefix.is_empty() {
        "rinominato".to_string()
    } else {
        format!("{prefix}.rinominato")
    };
    let g = list_fields(&d)
        .into_iter()
        .filter(|x| x.kind == FieldKind::Checkbox)
        .nth(3)
        .unwrap();
    let doc = ops(vec![
        FieldOp::Update {
            id: f.id.clone(),
            patch: FieldPatch {
                name: Some(new_name.clone()),
                required: Some(true),
                tooltip: Some("Suggerimento".into()),
                ..Default::default()
            },
        },
        FieldOp::Move {
            id: f.id.clone(),
            widget: None,
            rect: [10.0, 20.0, 110.0, 40.0],
            border: true,
        },
        FieldOp::Delete {
            id: g.id.clone(),
            border: true,
        },
    ]);
    let r = by_name(&doc, &new_name);
    assert!(r.required);
    assert_eq!(r.tooltip.as_deref(), Some("Suggerimento"));
    assert_eq!(r.widgets[0].rect, [10.0, 20.0, 110.0, 40.0]);
    assert!(
        list_fields(&doc)
            .iter()
            .all(|x| x.name != g.name || x.id != g.id)
    );
    assert_eq!(widgets(&doc), 1250 - g.widgets.len());
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn cambiare_il_percorso_del_nome_non_e_supportato() {
    let f = list_fields(&load())
        .into_iter()
        .find(|f| f.name.contains('.'))
        .unwrap();
    let e = export(
        load(),
        &ExportRequest {
            field_ops: vec![FieldOp::Update {
                id: f.id,
                patch: FieldPatch {
                    name: Some("altro.percorso.nome".into()),
                    ..Default::default()
                },
            }],
            ..Default::default()
        },
    );
    assert!(matches!(
        e,
        Err(ExportError::Form(FormError::Unsupported(_)))
    ));
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn testo_e_campi_insieme() {
    let d = load();
    let idx = extract_runs(&d, 1)
        .unwrap()
        .into_iter()
        .find(|r| r.text.starts_with("penali conseguenti"))
        .unwrap()
        .index;
    let f = first_of(&d, FieldKind::Text);
    let doc = run(ExportRequest {
        text_edits: vec![Edit {
            page: 1,
            run: idx,
            text: "penali conseguenti a wky".into(),
            ..Default::default()
        }],
        field_ops: vec![FieldOp::Value {
            id: f.id.clone(),
            value: FieldValue::Text("ok".into()),
        }],
        ..Default::default()
    });
    assert!(
        extract_runs(&doc, 1)
            .unwrap()
            .iter()
            .any(|r| r.text.contains("a wky"))
    );
    assert_eq!(
        list_fields(&doc)
            .into_iter()
            .find(|x| x.id == f.id)
            .unwrap()
            .value,
        Some(FieldValue::Text("ok".into()))
    );
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn rimuove_xfa() {
    let mut doc = load();
    assert!(!has_xfa(&doc));
    let cat = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let af = doc
        .get_dictionary_mut(cat)
        .unwrap()
        .get_mut(b"AcroForm")
        .unwrap();
    match af {
        Object::Dictionary(d) => d.set("XFA", Object::Array(vec![])),
        Object::Reference(r) => {
            let r = *r;
            doc.get_dictionary_mut(r)
                .unwrap()
                .set("XFA", Object::Array(vec![]));
        }
        _ => unreachable!(),
    }
    assert!(has_xfa(&doc));
    let out = export(doc, &ExportRequest::default()).unwrap();
    assert!(!has_xfa(&out));
}
