use docbuilder_pdf::acroform::{FieldKind, list_fields};
use lopdf::Document;
use std::collections::BTreeMap;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
);

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn legge_tutti_i_campi_del_documento_di_esempio() {
    let doc = Document::load(FILE).unwrap();
    let fields = list_fields(&doc);
    let widgets: usize = fields.iter().map(|f| f.widgets.len()).sum();
    assert_eq!(widgets, 1250);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for f in &fields {
        *kinds.entry(format!("{:?}", f.kind)).or_default() += 1;
    }
    println!("campi: {} widget: {widgets} {kinds:?}", fields.len());
    assert!(fields.iter().all(|f| {
        f.widgets
            .iter()
            .all(|w| w.page >= 1 && w.rect[2] > w.rect[0])
    }));
    assert_eq!(
        fields.iter().filter(|f| f.kind == FieldKind::Comb).count(),
        1
    );
    let cf = fields.iter().find(|f| f.kind == FieldKind::Comb).unwrap();
    assert_eq!(cf.max_len, Some(16));
    assert!(
        fields
            .iter()
            .filter(|f| f.kind == FieldKind::Radio)
            .all(|f| f.widgets.iter().all(|w| w.export_value.is_some()))
    );
    // nomi gerarchici
    assert!(
        fields
            .iter()
            .any(|f| f.name.starts_with("P15.Esami.Groupname3."))
    );
}
