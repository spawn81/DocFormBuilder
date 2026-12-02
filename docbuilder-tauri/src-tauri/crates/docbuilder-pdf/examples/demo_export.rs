//! Uso: demo_export <in.pdf> <out.pdf>
use docbuilder_pdf::acroform::*;
use docbuilder_pdf::export::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let doc = lopdf::Document::load(&a[1]).unwrap();
    let fields = list_fields(&doc);
    let p1: Vec<&Field> = fields.iter().filter(|f| f.widgets[0].page == 1).collect();
    let mut ops = vec![];
    let mut texts = [
        "Rossi",
        "Mario",
        "Bolzano",
        "Italia",
        "12/05/1980",
        "Via Roma",
        "39100",
        "mario.rossi@example.it",
    ]
    .iter();
    for f in p1.iter().filter(|f| f.kind == FieldKind::Text) {
        if let Some(t) = texts.next() {
            ops.push(FieldOp::Value {
                id: f.id.clone(),
                value: FieldValue::Text(t.to_string()),
            });
        }
    }
    let cf = p1.iter().find(|f| f.kind == FieldKind::Comb).unwrap();
    ops.push(FieldOp::Value {
        id: cf.id.clone(),
        value: FieldValue::Text("RSSMRA80A01H501U".into()),
    });
    let r = p1.iter().find(|f| f.kind == FieldKind::Radio).unwrap();
    ops.push(FieldOp::Value {
        id: r.id.clone(),
        value: FieldValue::Text(r.widgets[0].export_value.clone().unwrap()),
    });
    let c = p1.iter().find(|f| f.kind == FieldKind::Checkbox).unwrap();
    ops.push(FieldOp::Value {
        id: c.id.clone(),
        value: FieldValue::Bool(true),
    });
    let nw = |r: [f64; 4], v: Option<&str>| NewWidget {
        page: 1,
        rect: r,
        export_value: v.map(String::from),
    };
    ops.push(FieldOp::Add {
        field: NewField {
            id: "n1".into(),
            name: "nuovo_testo".into(),
            kind: FieldKind::Text,
            widgets: vec![nw([60.0, 60.0, 260.0, 80.0], None)],
            props: FieldPatch {
                value: Some(FieldValue::Text("Campo aggiunto".into())),
                border: Some(vec![0.2, 0.3, 0.8]),
                background: Some(vec![0.95, 0.97, 1.0]),
                ..Default::default()
            },
        },
    });
    ops.push(FieldOp::Add {
        field: NewField {
            id: "n2".into(),
            name: "nuova_casella".into(),
            kind: FieldKind::Checkbox,
            widgets: vec![nw([280.0, 60.0, 294.0, 74.0], None)],
            props: FieldPatch {
                value: Some(FieldValue::Bool(true)),
                border: Some(vec![0.0, 0.0, 0.0]),
                ..Default::default()
            },
        },
    });
    ops.push(FieldOp::Add {
        field: NewField {
            id: "n3".into(),
            name: "nuovo_radio".into(),
            kind: FieldKind::Radio,
            widgets: vec![
                nw([320.0, 60.0, 334.0, 74.0], Some("A")),
                nw([350.0, 60.0, 364.0, 74.0], Some("B")),
            ],
            props: FieldPatch {
                value: Some(FieldValue::Text("B".into())),
                border: Some(vec![0.0, 0.0, 0.0]),
                ..Default::default()
            },
        },
    });
    let mut out = export(
        doc,
        &ExportRequest {
            text_edits: vec![],
            field_ops: ops,
            ..Default::default()
        },
    )
    .unwrap();
    out.save(&a[2]).unwrap();
}
