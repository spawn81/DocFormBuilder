use docbuilder_pdf::textedit::{Edit, ReplaceOutcome, TextEditError, TextEditor, extract_runs};
use lopdf::Document;
use std::collections::BTreeMap;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/Modulo iscrizione concorso PNRR3 2025 - secondaria.pdf"
);

fn load() -> Document {
    Document::load(FILE).expect("PDF di esempio")
}

type Snapshot = BTreeMap<(i64, i64), String>;

fn snapshot(doc: &Document, page: u32) -> Snapshot {
    extract_runs(doc, page)
        .unwrap()
        .into_iter()
        .map(|r| {
            (
                ((r.x * 10.0).round() as i64, (r.y * 10.0).round() as i64),
                r.text,
            )
        })
        .collect()
}

fn find(doc: &Document, page: u32, starts: &str) -> usize {
    extract_runs(doc, page)
        .unwrap()
        .into_iter()
        .find(|r| r.text.starts_with(starts))
        .unwrap_or_else(|| panic!("riga '{starts}' non trovata"))
        .index
}

/// Applica una modifica, salva e ricarica il file.
fn edit(
    page: u32,
    starts: &str,
    f: impl Fn(&str) -> String,
) -> Result<(Document, ReplaceOutcome, Snapshot), TextEditError> {
    let doc = load();
    let before = snapshot(&doc, page);
    let idx = find(&doc, page, starts);
    let old = extract_runs(&doc, page).unwrap()[idx].text.clone();
    let mut ed = TextEditor::new(doc);
    let out = ed.replace_run(page, idx, &f(&old))?;
    let doc = ed.finish()?;
    let mut bytes = vec![];
    let mut doc = doc;
    doc.save_to(&mut bytes).unwrap();
    Ok((
        Document::load_mem(&bytes).expect("file valido dopo la modifica"),
        out,
        before,
    ))
}

fn all_text(doc: &Document, page: u32) -> String {
    snapshot(doc, page)
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}

fn changed(before: &Snapshot, after: &Snapshot) -> usize {
    before
        .iter()
        .filter(|(k, v)| after.get(*k) != Some(*v))
        .count()
}

#[test]
fn estrae_righe_leggibili() {
    let doc = load();
    let runs = extract_runs(&doc, 1).unwrap();
    assert!(
        runs.iter()
            .any(|r| r.text.starts_with("Bando di concorso per titoli ed esami"))
    );
    assert!(
        runs.iter()
            .any(|r| r.text.contains("penali conseguenti a false dichiarazioni"))
    );
    assert!(runs.len() > 30);
}

#[test]
fn sostituisce_testo_rimuove_il_vecchio_e_non_tocca_il_resto() {
    let (doc, out, before) = edit(1, "penali conseguenti", |_| {
        "penali conseguenti a dichiarazioni false".into()
    })
    .unwrap();
    assert!(!out.overflows(), "{out:?}");
    assert_eq!(doc.get_pages().len(), 32);
    let after = snapshot(&doc, 1);
    let text = all_text(&doc, 1);
    assert!(text.contains("penali conseguenti a dichiarazioni false"));
    assert!(
        !text.contains("false dichiarazioni"),
        "il testo vecchio non deve restare nel contenuto"
    );
    assert_eq!(changed(&before, &after), 1);
    assert_eq!(after.len(), before.len());
}

#[test]
fn modifica_a_meta_riga_con_font_misti() {
    let (doc, _, before) = edit(1, "docente delle scuole", |t| {
        t.replacen("statale", "statali", 1)
    })
    .unwrap();
    let after = snapshot(&doc, 1);
    assert!(after.values().any(|t| t.contains("carattere statali")));
    assert_eq!(changed(&before, &after), 1);
}

#[test]
fn glifi_mancanti_usano_il_font_di_ripiego() {
    // 'w', 'k', 'y' e '€' non sono nel font grassetto della riga
    let (doc, out, before) = edit(1, "penali conseguenti", |_| {
        "penali conseguenti a wky € dichiarazioni".into()
    })
    .unwrap();
    assert!(out.used_fallback);
    let after = snapshot(&doc, 1);
    let text = all_text(&doc, 1);
    assert!(
        text.contains("penali conseguenti a wky € dichiarazioni"),
        "{text}"
    );
    assert!(!text.contains("false dichiarazioni"));
    assert_eq!(
        changed(&before, &after),
        1,
        "il resto della pagina non deve spostarsi"
    );
    // il font incorporato è presente nelle risorse della pagina
    let pid = doc.get_pages()[&1];
    let fonts = doc.get_page_fonts(pid).unwrap();
    assert!(fonts.keys().any(|k| k.starts_with(b"DBF")));
}

#[test]
fn il_ripiego_e_riusabile_e_cumulabile() {
    // due modifiche sulla stessa pagina in un solo passaggio
    let doc = load();
    let a = find(&doc, 1, "penali conseguenti");
    let b = find(&doc, 1, "Per la seguente classe");
    let mut ed = TextEditor::new(doc);
    let out = ed
        .apply(&[
            Edit {
                page: 1,
                run: a,
                text: "penali conseguenti a wky".into(),
            },
            Edit {
                page: 1,
                run: b,
                text: "Per la seguente classe di concorso (€)".into(),
            },
        ])
        .unwrap();
    assert!(out.iter().all(|o| o.used_fallback));
    let mut doc = ed.finish().unwrap();
    let mut bytes = vec![];
    doc.save_to(&mut bytes).unwrap();
    let doc = Document::load_mem(&bytes).unwrap();
    let text = all_text(&doc, 1);
    assert!(text.contains("penali conseguenti a wky"));
    assert!(text.contains("Per la seguente classe di concorso (€)"));
}

#[test]
fn carattere_assente_anche_dal_ripiego_da_errore() {
    let doc = load();
    let idx = find(&doc, 1, "penali conseguenti");
    let mut ed = TextEditor::new(doc);
    match ed.replace_run(1, idx, "penali conseguenti a \u{1F600} dichiarazioni") {
        Err(TextEditError::MissingGlyphs(c)) => assert!(c.contains(&'\u{1F600}')),
        other => panic!("atteso MissingGlyphs, ottenuto {other:?}"),
    }
}

#[test]
fn segnala_overflow() {
    let (_, out, _) = edit(1, "penali conseguenti", |_| {
        "penali conseguenti a false dichiarazioni e tanto altro testo aggiunto".into()
    })
    .unwrap();
    assert!(out.overflows(), "{out:?}");
}

#[test]
fn nessuna_modifica_se_il_testo_e_uguale() {
    let (doc, out, before) = edit(1, "penali conseguenti", |t| t.to_string()).unwrap();
    assert!(!out.used_fallback);
    assert_eq!(before, snapshot(&doc, 1));
}

#[test]
fn modifica_su_altre_pagine() {
    // pagina 4: etichette degli esami
    let doc = load();
    let runs = extract_runs(&doc, 4).unwrap();
    let r = runs
        .iter()
        .find(|r| r.text.contains("Università"))
        .expect("Università in pagina 4");
    let new = r.text.replace("Università", "Ateneo");
    let (d, _, before) = edit(4, "Università", |_| new.clone()).unwrap();
    let after = snapshot(&d, 4);
    assert!(after.values().any(|t| t.contains("Ateneo")));
    assert_eq!(changed(&before, &after), 1);
}
