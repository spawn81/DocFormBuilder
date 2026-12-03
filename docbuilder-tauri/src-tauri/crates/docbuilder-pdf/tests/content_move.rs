//! Spostamento delle righe di testo originali e dei tracciati.
use docbuilder_pdf::textedit::{Edit, TextEditor, extract_runs};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, StringFormat, dictionary};

fn text(s: &str) -> Object {
    Object::String(s.as_bytes().to_vec(), StringFormat::Literal)
}
fn op(name: &str, v: Vec<Object>) -> Operation {
    Operation::new(name, v)
}
fn n(v: f64) -> Object {
    Object::Real(v as f32)
}

/// Una pagina con tre pezzi di testo nello stesso blocco BT, posizionati con Td relativi, dentro un ritaglio.
fn page_with(ops: Vec<Operation>) -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let widths: Vec<Object> = (32..=255).map(|_| 600.into()).collect();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Arial-BoldMT",
        "Encoding" => "WinAnsiEncoding", "FirstChar" => 32, "LastChar" => 255, "Widths" => widths,
    });
    let content = doc.add_object(Stream::new(
        dictionary! {},
        Content { operations: ops }.encode().unwrap(),
    ));
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        },
        vec![128],
    ));
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font },
            "XObject" => dictionary! { "Im1" => image },
        },
    });
    doc.objects.insert(
        pages_id,
        dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    reload(doc)
}
fn reload(mut d: Document) -> Document {
    let mut bytes = vec![];
    d.save_to(&mut bytes).unwrap();
    Document::load_mem(&bytes).unwrap()
}

fn three_lines() -> Document {
    page_with(vec![
        op("q", vec![]),
        op("re", vec![n(70.0), n(695.0), n(60.0), n(20.0)]),
        op("W", vec![]),
        op("n", vec![]),
        op("BT", vec![]),
        op("Tf", vec![Object::Name(b"F1".to_vec()), 12.into()]),
        op("Td", vec![n(72.0), n(700.0)]),
        op("Tj", vec![text("AAAA")]),
        op("Td", vec![n(200.0), n(0.0)]),
        op("Tj", vec![text("BBBB")]),
        op("Td", vec![n(-200.0), n(-20.0)]),
        op("Tj", vec![text("CCCC")]),
        op("ET", vec![]),
        op("Q", vec![]),
    ])
}

fn positions(d: &Document) -> Vec<(String, i64, i64)> {
    extract_runs(d, 1)
        .unwrap()
        .into_iter()
        .map(|r| (r.text, r.x.round() as i64, r.y.round() as i64))
        .collect()
}

fn mv(page: u32, run: usize, text: &str, dx: f64, dy: f64) -> Edit {
    Edit {
        page,
        run,
        text: text.into(),
        dx,
        dy,
        ..Default::default()
    }
}

#[test]
fn una_riga_si_sposta_e_le_altre_restano_dove_sono() {
    let doc = three_lines();
    assert_eq!(
        positions(&doc),
        [
            ("AAAA".into(), 72, 700),
            ("BBBB".into(), 272, 700),
            ("CCCC".into(), 72, 680)
        ]
    );
    let mut ed = TextEditor::new(doc);
    ed.apply(&[mv(1, 0, "AAAA", 10.0, -100.0)]).unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(
        positions(&out),
        [
            ("AAAA".into(), 82, 600),
            ("BBBB".into(), 272, 700),
            ("CCCC".into(), 72, 680)
        ]
    );
}

#[test]
fn spostare_la_riga_di_mezzo_non_sposta_quelle_dopo() {
    let mut ed = TextEditor::new(three_lines());
    ed.apply(&[mv(1, 1, "BBBB", 0.0, 50.0)]).unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(
        positions(&out),
        [
            ("AAAA".into(), 72, 700),
            ("BBBB".into(), 272, 750),
            ("CCCC".into(), 72, 680)
        ]
    );
}

#[test]
fn si_possono_spostare_e_modificare_insieme() {
    let mut ed = TextEditor::new(three_lines());
    ed.apply(&[mv(1, 0, "AAXX", 0.0, -40.0), mv(1, 2, "CCCC", 30.0, 0.0)])
        .unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(
        positions(&out),
        [
            ("AAXX".into(), 72, 660),
            ("BBBB".into(), 272, 700),
            ("CCCC".into(), 102, 680)
        ]
    );
}

#[test]
fn il_ritaglio_si_allarga_fino_alla_nuova_posizione() {
    let mut ed = TextEditor::new(three_lines());
    ed.apply(&[mv(1, 0, "AAAA", 0.0, -100.0)]).unwrap();
    let out = reload(ed.finish().unwrap());
    let pid = *out.get_pages().get(&1).unwrap();
    let ops = Content::decode(&out.get_page_content(pid))
        .unwrap()
        .operations;
    let re = ops.iter().find(|o| o.operator == "re").unwrap();
    let v: Vec<f64> = re
        .operands
        .iter()
        .map(|o| o.as_float().map(f64::from).unwrap())
        .collect();
    // prima era y 695..715: ora comprende anche 595..615
    assert_eq!((v[1], v[1] + v[3]), (595.0, 715.0), "{v:?}");
    assert_eq!(v[0], 70.0);
}

#[test]
fn uno_spostamento_nullo_non_cambia_il_contenuto() {
    let doc = three_lines();
    let pid = *doc.get_pages().get(&1).unwrap();
    let before = doc.get_page_content(pid);
    let mut ed = TextEditor::new(doc);
    ed.apply(&[mv(1, 0, "AAAA", 0.0, 0.0)]).unwrap();
    let out = ed.finish().unwrap();
    assert_eq!(out.get_page_content(pid), before);
}

use docbuilder_pdf::borders::list_content_on_page;
use docbuilder_pdf::export::{ContentMove, ExportRequest, export};

fn paths(d: &Document) -> Vec<(String, [i64; 4])> {
    let pid = *d.get_pages().get(&1).unwrap();
    list_content_on_page(d, pid)
        .unwrap()
        .into_iter()
        .map(|p| (p.kind.to_string(), p.rect.map(|v| v.round() as i64)))
        .collect()
}

fn shapes() -> Document {
    page_with(vec![
        op("q", vec![]),
        op(
            "cm",
            vec![n(1.0), n(0.0), n(0.0), n(1.0), n(100.0), n(100.0)],
        ),
        op("re", vec![n(10.0), n(10.0), n(50.0), n(20.0)]),
        op("S", vec![]),
        op("Q", vec![]),
        op("q", vec![]),
        op("cm", vec![n(2.0), n(0.0), n(0.0), n(2.0), n(0.0), n(0.0)]),
        op("re", vec![n(10.0), n(10.0), n(50.0), n(20.0)]),
        op("f", vec![]),
        op("Q", vec![]),
        op("m", vec![n(300.0), n(300.0)]),
        op("l", vec![n(400.0), n(300.0)]),
        op("m", vec![n(300.0), n(280.0)]),
        op("l", vec![n(400.0), n(280.0)]),
        op("S", vec![]),
        op("q", vec![]),
        op(
            "cm",
            vec![n(100.0), n(0.0), n(0.0), n(50.0), n(200.0), n(400.0)],
        ),
        op("Do", vec![Object::Name(b"Im1".to_vec())]),
        op("Q", vec![]),
    ])
}

fn run_moves(moves: Vec<ContentMove>) -> Document {
    let req = ExportRequest {
        content_moves: moves,
        ..Default::default()
    };
    reload(export(shapes(), &req).unwrap())
}

fn mvp(index: usize, dx: f64, dy: f64) -> ContentMove {
    ContentMove {
        page: 1,
        index,
        dx,
        dy,
        delete: false,
    }
}

#[test]
fn elenca_rettangoli_e_linee_con_il_loro_riquadro_in_pagina() {
    assert_eq!(
        paths(&shapes()),
        [
            ("rect".into(), [110, 110, 160, 130]),
            ("rect".into(), [20, 20, 120, 60]),
            ("line".into(), [300, 300, 400, 300]),
            ("line".into(), [300, 280, 400, 280]),
            ("image".into(), [200, 400, 300, 450]),
        ]
    );
}

#[test]
fn sposta_solo_i_tracciati_indicati_tenendo_conto_della_scala() {
    let out = run_moves(vec![
        mvp(0, 5.0, -20.0),
        mvp(1, 10.0, 10.0),
        mvp(3, 0.0, 15.0),
    ]);
    assert_eq!(
        paths(&out),
        [
            ("rect".into(), [115, 90, 165, 110]),
            ("rect".into(), [30, 30, 130, 70]),
            ("line".into(), [300, 300, 400, 300]),
            ("line".into(), [300, 295, 400, 295]),
            ("image".into(), [200, 400, 300, 450]),
        ]
    );
}

#[test]
fn le_linee_dello_stesso_tracciato_si_spostano_una_per_volta() {
    let out = run_moves(vec![mvp(2, 0.0, -50.0)]);
    assert_eq!(paths(&out)[2].1, [300, 250, 400, 250]);
    assert_eq!(paths(&out)[3].1, [300, 280, 400, 280]);
}

#[test]
fn indici_fuori_elenco_e_spostamenti_nulli_si_ignorano() {
    let out = run_moves(vec![mvp(99, 5.0, 5.0), mvp(0, 0.0, 0.0)]);
    assert_eq!(paths(&out), paths(&shapes()));
}

fn del(index: usize) -> ContentMove {
    ContentMove {
        delete: true,
        ..mvp(index, 0.0, 0.0)
    }
}

fn ops_of(d: &Document) -> Vec<String> {
    let pid = *d.get_pages().get(&1).unwrap();
    Content::decode(&d.get_page_content(pid))
        .unwrap()
        .operations
        .into_iter()
        .map(|o| o.operator)
        .collect()
}

#[test]
fn sposta_un_immagine() {
    let out = run_moves(vec![mvp(4, 10.0, -100.0)]);
    assert_eq!(paths(&out)[4], ("image".into(), [210, 300, 310, 350]));
}

#[test]
fn elimina_tracciati_e_immagini_senza_cambiare_gli_altri() {
    let out = run_moves(vec![del(0), del(4)]);
    assert_eq!(
        paths(&out),
        [
            ("rect".into(), [20, 20, 120, 60]),
            ("line".into(), [300, 300, 400, 300]),
            ("line".into(), [300, 280, 400, 280]),
        ]
    );
    assert!(!ops_of(&out).contains(&"Do".to_string()));
}

#[test]
fn un_tracciato_senza_piu_forme_non_disegna_piu() {
    // le due linee condividono un solo operatore S: finché ne resta una, S resta
    let one = run_moves(vec![del(2)]);
    assert_eq!(ops_of(&one).iter().filter(|o| *o == "S").count(), 2);
    let both = run_moves(vec![del(2), del(3)]);
    assert_eq!(ops_of(&both).iter().filter(|o| *o == "S").count(), 1);
    assert!(ops_of(&both).contains(&"n".to_string()));
}

#[test]
fn una_riga_eliminata_non_sposta_le_altre() {
    let mut ed = TextEditor::new(three_lines());
    let del = Edit {
        page: 1,
        run: 0,
        delete: true,
        ..Default::default()
    };
    ed.apply(&[del]).unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(
        positions(&out),
        [("BBBB".into(), 272, 700), ("CCCC".into(), 72, 680)]
    );
}

#[test]
fn eliminare_la_riga_di_mezzo_conserva_la_posizione_di_quelle_dopo() {
    // le righe sono sulla stessa riga di base con Td relativi: C parte da dove l'avrebbe lasciata B
    let mut ed = TextEditor::new(three_lines());
    let del = Edit {
        page: 1,
        run: 1,
        delete: true,
        ..Default::default()
    };
    ed.apply(&[del]).unwrap();
    let out = reload(ed.finish().unwrap());
    assert_eq!(
        positions(&out),
        [("AAAA".into(), 72, 700), ("CCCC".into(), 72, 680)]
    );
}
