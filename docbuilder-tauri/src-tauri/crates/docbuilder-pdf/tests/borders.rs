use docbuilder_pdf::acroform::{FieldKind, list_fields};
use docbuilder_pdf::borders::{Action, edit_page};
use lopdf::Document;
use std::collections::BTreeMap;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
);

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn quanti_campi_hanno_un_riquadro_riconosciuto() {
    let mut doc = Document::load(FILE).unwrap();
    let pages = doc.get_pages();
    let mut per_page: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    for f in list_fields(&doc) {
        if !matches!(
            f.kind,
            FieldKind::Text | FieldKind::Multiline | FieldKind::Comb | FieldKind::Combo
        ) {
            continue;
        }
        for w in &f.widgets {
            let e = per_page.entry(w.page).or_default();
            e.1 += 1;
            if edit_page(&mut doc, pages[&w.page], w.rect, Action::Remove).unwrap() > 0 {
                e.0 += 1;
            }
        }
    }
    let (hit, all) = per_page
        .values()
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    println!("riquadri riconosciuti: {hit} di {all}");
    for (p, (h, a)) in &per_page {
        println!("  pagina {p}: {h}/{a}");
    }
}

use docbuilder_pdf::borders::debug_paths;
use docbuilder_pdf::export::{ExportRequest, FieldOp, export};
use lopdf::content::Content;

fn page1_ops(doc: &Document) -> Vec<lopdf::content::Operation> {
    Content::decode(&doc.get_page_content(doc.get_pages()[&1]))
        .unwrap()
        .operations
}

/// Primo campo di testo della pagina 1 il cui riquadro è nel contenuto della pagina.
fn field_with_border(doc: &Document) -> docbuilder_pdf::acroform::Field {
    let ops = page1_ops(doc);
    list_fields(doc)
        .into_iter()
        .find(|f| {
            f.kind == FieldKind::Text
                && f.widgets[0].page == 1
                && !debug_paths(&ops, f.widgets[0].rect, 6.0).is_empty()
        })
        .expect("campo con riquadro")
}

fn boxes_near(doc: &Document, rect: [f64; 4]) -> usize {
    debug_paths(&page1_ops(doc), rect, 0.0)
        .iter()
        .filter(|l| l.contains("rect=true"))
        .count()
}

fn run(doc: Document, ops: Vec<FieldOp>) -> Document {
    export(
        doc,
        &ExportRequest {
            text_edits: vec![],
            field_ops: ops,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn eliminare_un_campo_elimina_anche_il_riquadro() {
    let doc = Document::load(FILE).unwrap();
    let f = field_with_border(&doc);
    let rect = f.widgets[0].rect;
    assert!(
        boxes_near(&doc, rect) >= 1,
        "il documento ha un riquadro nel contenuto"
    );
    let senza = run(
        doc.clone(),
        vec![FieldOp::Delete {
            id: f.id.clone(),
            border: true,
        }],
    );
    assert_eq!(boxes_near(&senza, rect), 0, "il riquadro deve sparire");
    assert!(list_fields(&senza).iter().all(|x| x.id != f.id));
    // con `border: false` resta
    let con = run(
        doc.clone(),
        vec![FieldOp::Delete {
            id: f.id.clone(),
            border: false,
        }],
    );
    assert!(boxes_near(&con, rect) >= 1);
    // gli altri riquadri non vengono toccati
    let others = |d: &Document| debug_paths(&page1_ops(d), [0.0, 0.0, 600.0, 850.0], 0.0).len();
    assert!(others(&senza) < others(&doc) && others(&doc) - others(&senza) <= 2);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn spostare_un_campo_sposta_il_riquadro_con_lo_stesso_margine() {
    let doc = Document::load(FILE).unwrap();
    let f = field_with_border(&doc);
    let r = f.widgets[0].rect;
    let new = [r[0] + 40.0, r[1] - 100.0, r[2] + 40.0, r[3] - 100.0];
    let moved = run(
        doc.clone(),
        vec![FieldOp::Move {
            id: f.id.clone(),
            widget: None,
            rect: new,
            border: true,
        }],
    );
    assert_eq!(
        boxes_near(&moved, r),
        boxes_near(&doc, r) - 1,
        "il vecchio riquadro non c'è più"
    );
    assert!(
        boxes_near(&moved, new) >= 1,
        "il riquadro è nella nuova posizione"
    );
    let g = list_fields(&moved)
        .into_iter()
        .find(|x| x.id == f.id)
        .unwrap();
    assert_eq!(g.widgets[0].rect, [new[0], new[1], new[2], new[3]]);
}

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn i_campi_nuovi_non_toccano_il_contenuto_della_pagina() {
    use docbuilder_pdf::export::{NewField, NewWidget};
    let doc = Document::load(FILE).unwrap();
    let before = page1_ops(&doc).len();
    let out = run(
        doc,
        vec![
            FieldOp::Add {
                field: NewField {
                    id: "n1".into(),
                    name: "nuovo".into(),
                    kind: FieldKind::Text,
                    widgets: vec![NewWidget {
                        page: 1,
                        rect: [100.0, 100.0, 200.0, 120.0],
                        export_value: None,
                    }],
                    props: Default::default(),
                },
            },
            FieldOp::Delete {
                id: "n1".into(),
                border: true,
            },
        ],
    );
    assert_eq!(page1_ops(&out).len(), before);
}
