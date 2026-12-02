//! Il JSON prodotto dal frontend (shared/types/doc.ts) deve essere accettato dal lato Rust.
use docbuilder_pdf::acroform::{FieldValue, list_fields};
use docbuilder_pdf::export::{ExportRequest, export};
use lopdf::Document;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
);

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn il_json_del_frontend_viene_accettato_ed_applicato() {
    let doc = Document::load(FILE).unwrap();
    let first_text = list_fields(&doc)
        .into_iter()
        .find(|f| f.name.starts_with("P15"))
        .unwrap();
    let json = format!(
        r#"{{
        "textEdits": [{{ "page": 1, "run": 30, "text": "A tal fine, ai sensi della LP. n. 17/1993" }}],
        "fieldOps": [
          {{ "type": "add", "field": {{ "id": "n1", "name": "nuovo", "kind": "text",
             "widgets": [{{ "page": 2, "rect": [10, 10, 110, 30], "exportValue": null }}],
             "props": {{ "border": [0.2, 0.2, 0.2], "fontSize": 0, "value": "ciao" }} }} }},
          {{ "type": "add", "field": {{ "id": "n2", "name": "gruppo", "kind": "radio",
             "widgets": [{{ "page": 2, "rect": [10, 40, 24, 54], "exportValue": "Scelta1" }}, {{ "page": 2, "rect": [40, 40, 54, 54], "exportValue": "Scelta2" }}],
             "props": {{ "border": [0, 0, 0], "value": "Scelta2" }} }} }},
          {{ "type": "update", "id": "n1", "patch": {{ "tooltip": "aiuto", "background": [], "required": true }} }},
          {{ "type": "move", "id": "n1", "widget": 0, "rect": [20, 20, 140, 44] }},
          {{ "type": "value", "id": "{id}", "value": "Roma" }},
          {{ "type": "delete", "id": "n2" }}
        ] }}"#,
        id = first_text.id
    );
    let req: ExportRequest =
        serde_json::from_str(&json).expect("il contratto JSON deve essere valido");
    assert_eq!(req.text_edits.len(), 1);
    assert_eq!(req.field_ops.len(), 6);
    let mut out = export(doc, &req).expect("export");
    let mut bytes = vec![];
    out.save_to(&mut bytes).unwrap();
    let out = Document::load_mem(&bytes).unwrap();
    let fields = list_fields(&out);
    let n1 = fields
        .iter()
        .find(|f| f.name == "nuovo")
        .expect("campo aggiunto");
    assert_eq!(n1.value, Some(FieldValue::Text("ciao".into())));
    assert_eq!(n1.widgets[0].rect, [20.0, 20.0, 140.0, 44.0]);
    assert!(n1.required);
    assert_eq!(n1.background, None);
    assert!(
        fields.iter().all(|f| f.name != "gruppo"),
        "il gruppo è stato eliminato"
    );
    assert_eq!(
        fields.iter().find(|f| f.id == first_text.id).unwrap().value,
        Some(FieldValue::Text("Roma".into()))
    );
}

#[test]
fn le_richieste_vuote_sono_valide() {
    let req: ExportRequest = serde_json::from_str("{}").unwrap();
    assert!(req.text_edits.is_empty() && req.field_ops.is_empty());
    let req: ExportRequest = serde_json::from_str(r#"{"textEdits":[],"fieldOps":[]}"#).unwrap();
    assert!(req.field_ops.is_empty());
}
