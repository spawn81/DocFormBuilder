use docbuilder_pdf::session::Session;
use std::path::Path;

const SAMPLE: &str = "tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf";

#[test]
#[cfg_attr(not(has_sample), ignore = "manca il PDF di esempio")]
fn il_modulo_di_esempio_si_apre_con_e_senza_unione() {
    let on = Session::open(Path::new(SAMPLE), true).unwrap().info();
    let off = Session::open(Path::new(SAMPLE), false).unwrap().info();
    println!("bordi uniti: {}", on.merged_borders);
    assert_eq!(off.merged_borders, 0);
    assert_eq!(on.fields.len(), off.fields.len());
}

use docbuilder_pdf::borders::unify_document;
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, dictionary};

fn op(name: &str, v: &[f64]) -> Operation {
    Operation::new(name, v.iter().map(|x| Object::Real(*x as f32)).collect())
}

fn page_with_field(lines: &[[f64; 4]]) -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let mut ops = vec![op("w", &[0.5])];
    for l in lines {
        ops.push(op("m", &[l[0], l[1]]));
        ops.push(op("l", &[l[2], l[3]]));
        ops.push(Operation::new("S", vec![]));
    }
    let content = doc.add_object(Stream::new(
        dictionary! {},
        Content { operations: ops }.encode().unwrap(),
    ));
    let field = doc.new_object_id();
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), 300.into(), 300.into()],
        "Annots" => vec![field.into()],
    });
    doc.objects.insert(field, dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("a"),
        "Rect" => vec![50.into(), 50.into(), 150.into(), 70.into()], "P" => page,
    }.into());
    doc.objects.insert(
        pages_id,
        dictionary! {
            "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
        }
        .into(),
    );
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => pages_id,
        "AcroForm" => dictionary! { "Fields" => vec![field.into()] },
    });
    doc.trailer.set("Root", catalog);
    doc
}

fn operators(doc: &Document) -> Vec<String> {
    let pid = *doc.get_pages().get(&1).unwrap();
    Content::decode(&doc.get_page_content(pid))
        .unwrap()
        .operations
        .into_iter()
        .map(|o| o.operator)
        .collect()
}

#[test]
fn unisce_i_quattro_lati_di_un_campo_del_documento() {
    let mut doc = page_with_field(&[
        [50.0, 70.0, 150.0, 70.0],
        [50.0, 50.0, 150.0, 50.0],
        [50.0, 50.0, 50.0, 70.0],
        [150.0, 50.0, 150.0, 70.0],
    ]);
    assert_eq!(unify_document(&mut doc), 1);
    let ops = operators(&doc);
    assert_eq!(ops.iter().filter(|o| *o == "re").count(), 1);
    assert_eq!(ops.iter().filter(|o| *o == "m" || *o == "l").count(), 0);
}

#[test]
fn senza_il_quarto_lato_il_documento_resta_uguale() {
    let mut doc = page_with_field(&[
        [50.0, 70.0, 150.0, 70.0],
        [50.0, 50.0, 150.0, 50.0],
        [50.0, 50.0, 50.0, 70.0],
    ]);
    let before = operators(&doc);
    assert_eq!(unify_document(&mut doc), 0);
    assert_eq!(operators(&doc), before);
}
