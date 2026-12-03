//! Documento aperto e operazioni di alto livello, usate sia dall'app Tauri sia dal server di sviluppo.
use crate::acroform::{Field, list_fields};
use crate::export::{ExportRequest, export_with_report, has_xfa};
use crate::textedit::{
    Edit, ReplaceOutcome, TextEditError, TextEditor, TextRun, extract_all_runs, extract_runs,
};
use lopdf::Document;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MAX_PDF_BYTES: u64 = 200 * 1024 * 1024;

pub struct Session {
    pub path: PathBuf,
    pub bytes: Arc<Vec<u8>>,
    doc: Document,
    /// riquadri a quattro linee unificati in un rettangolo all'apertura
    merged_borders: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocInfo {
    pub path: String,
    pub name: String,
    pub pages: u32,
    pub fields: Vec<Field>,
    pub has_xfa: bool,
    pub merged_borders: usize,
}

/// Elemento con cui il testo modificato andrebbe a sovrapporsi.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collision {
    /// `field` oppure `text`
    pub kind: &'static str,
    pub id: Option<String>,
    pub widget: Option<usize>,
    pub name: Option<String>,
    pub rect: [f64; 4],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextCheck {
    pub ok: bool,
    pub overflow: bool,
    pub used_fallback: bool,
    pub missing: Vec<String>,
    pub error: Option<String>,
    pub old_width: f64,
    pub new_width: f64,
    /// larghezza del testo senza restringerlo
    pub natural_width: f64,
    /// ascissa di inizio della riga
    pub x: f64,
    /// collisioni del testo così com'è (senza restringerlo)
    pub collisions: Vec<Collision>,
    /// larghezza disponibile dall'inizio della riga fino al primo ostacolo
    pub available: Option<f64>,
    /// restringendo il testo si può farlo entrare nello spazio disponibile
    pub fit_possible: bool,
    /// se la richiesta chiedeva di restringere: (larghezza, corpo) applicati
    pub fit: Option<(f64, f64)>,
}

fn open_error(e: lopdf::Error) -> String {
    let m = e.to_string();
    if m.to_lowercase().contains("encrypt") || m.to_lowercase().contains("password") {
        "Il PDF è protetto da password e non può essere aperto.".into()
    } else {
        format!("Il file non è un PDF valido o è danneggiato ({m}).")
    }
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

impl Session {
    /// `merge_borders`: sostituisce con un rettangolo i bordi fatti di quattro linee separate.
    pub fn open(path: &Path, merge_borders: bool) -> Result<Self, String> {
        if !is_pdf(path) {
            return Err("Seleziona un file con estensione .pdf.".into());
        }
        let meta =
            std::fs::metadata(path).map_err(|e| format!("Impossibile leggere il file: {e}"))?;
        if meta.len() > MAX_PDF_BYTES {
            return Err("Il file supera il limite di 200 MB.".into());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("Impossibile leggere il file: {e}"))?;
        // legge in secondo piano i font installati, da usare se servono lettere che nel documento mancano
        crate::fonts::warm_up();
        let mut doc = Document::load_mem(&bytes).map_err(open_error)?;
        if doc.is_encrypted() {
            return Err("Il PDF è protetto da password e non può essere aperto.".into());
        }
        if doc.get_pages().is_empty() {
            return Err("Il PDF non contiene pagine.".into());
        }
        let merged_borders = if merge_borders {
            crate::borders::unify_document(&mut doc)
        } else {
            0
        };
        Ok(Self {
            path: path.to_path_buf(),
            bytes: Arc::new(bytes),
            doc,
            merged_borders,
        })
    }

    /// Documento nuovo con pagine bianche, non ancora salvato.
    pub fn new_blank(sizes: &[(f64, f64)]) -> Result<Self, String> {
        if sizes.is_empty() || sizes.len() > 500 {
            return Err("Il numero di pagine deve essere tra 1 e 500.".into());
        }
        let mut doc = crate::create::blank_document(sizes).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).map_err(|e| e.to_string())?;
        Ok(Self {
            path: PathBuf::from("Nuovo documento.pdf"),
            bytes: Arc::new(bytes),
            doc,
            merged_borders: 0,
        })
    }

    pub fn info(&self) -> DocInfo {
        DocInfo {
            path: self.path.to_string_lossy().into_owned(),
            name: self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            pages: self.doc.get_pages().len() as u32,
            fields: list_fields(&self.doc),
            has_xfa: has_xfa(&self.doc),
            merged_borders: self.merged_borders,
        }
    }

    pub fn runs(&self, page: u32) -> Result<Vec<TextRun>, String> {
        extract_all_runs(&self.doc, page).map_err(|e| e.to_string())
    }

    /// Tracciati della pagina che si possono selezionare e spostare.
    pub fn paths(&self, page: u32) -> Result<Vec<crate::borders::ContentPath>, String> {
        let pid = self
            .doc
            .get_pages()
            .get(&page)
            .copied()
            .ok_or_else(|| format!("pagina {page} non trovata"))?;
        crate::borders::list_content_on_page(&self.doc, pid).map_err(|e| e.to_string())
    }

    /// Copia del documento originale, su cui lavorare senza tenere bloccata la sessione.
    pub fn snapshot(&self) -> Document {
        self.doc.clone()
    }

    pub fn check_text_edit(doc: Document, edit: &Edit) -> TextCheck {
        let fail = |error: String, missing: Vec<String>| TextCheck {
            ok: false,
            overflow: false,
            used_fallback: false,
            missing,
            error: Some(error),
            old_width: 0.0,
            new_width: 0.0,
            natural_width: 0.0,
            x: 0.0,
            collisions: vec![],
            available: None,
            fit_possible: false,
            fit: None,
        };
        let runs = match extract_runs(&doc, edit.page) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string(), vec![]),
        };
        let Some(run) = runs.iter().find(|r| r.index == edit.run).cloned() else {
            return fail("Riga di testo non trovata.".into(), vec![]);
        };
        let fields = list_fields(&doc);
        // il testo così com'è, senza restringerlo
        let natural_edit = Edit {
            fit_to: None,
            ..edit.clone()
        };
        let natural = match TextEditor::new(doc.clone()).apply(std::slice::from_ref(&natural_edit))
        {
            Ok(r) => r[0],
            Err(TextEditError::MissingGlyphs(c)) => {
                return fail(
                    format!(
                        "Caratteri non disponibili in nessun font: {}",
                        c.iter().collect::<String>()
                    ),
                    c.iter().map(|c| c.to_string()).collect(),
                );
            }
            Err(e) => return fail(e.to_string(), vec![]),
        };
        let collisions = collisions_for(
            &run,
            &runs,
            &fields,
            edit.page,
            natural.old_width,
            natural.new_width,
        );
        let available = collisions
            .iter()
            .map(|c| c.rect[0])
            .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x))))
            .map(|x| (x - 2.0 - run.x).max(0.0));
        let fit_possible = available.is_some_and(|a| {
            natural.new_width > 0.0
                && a / natural.new_width >= crate::textedit::MIN_TZ * crate::textedit::MIN_SIZE
        });
        // risultato effettivo della richiesta (con eventuale compressione)
        let applied = if edit.fit_to.is_some() {
            TextEditor::new(doc)
                .apply(std::slice::from_ref(edit))
                .map(|r| r[0])
                .unwrap_or(natural)
        } else {
            natural
        };
        TextCheck {
            ok: true,
            overflow: applied.overflows(),
            used_fallback: applied.used_fallback,
            missing: vec![],
            error: None,
            old_width: applied.old_width,
            new_width: applied.new_width,
            natural_width: natural.new_width,
            x: run.x,
            collisions,
            available,
            fit_possible,
            fit: applied.fit,
        }
    }

    /// PDF con tutte le modifiche applicate e l'esito di ogni modifica di testo.
    pub fn export(
        doc: Document,
        req: &ExportRequest,
    ) -> Result<(Vec<u8>, Vec<ReplaceOutcome>), String> {
        let (mut doc, report) = export_with_report(doc, req).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        doc.save_to(&mut out)
            .map_err(|e| format!("Impossibile scrivere il PDF: {e}"))?;
        Ok((out, report))
    }
}

/// Campi e altro testo sulla stessa riga che il testo allungato andrebbe a coprire.
fn collisions_for(
    run: &TextRun,
    runs: &[TextRun],
    fields: &[Field],
    page: u32,
    old_width: f64,
    new_width: f64,
) -> Vec<Collision> {
    let (y1, y2) = (run.y - 0.22 * run.size, run.y + 0.85 * run.size);
    let (old_end, new_end) = (run.x + old_width, run.x + new_width);
    let mut out = vec![];
    if new_end <= old_end + 0.5 {
        return out;
    }
    // si considerano solo gli ostacoli che iniziano dopo la fine originale: le sovrapposizioni già esistenti non contano
    let starts_in_new_space = |x1: f64| x1 >= old_end - 2.0 && x1 < new_end - 0.5;
    for f in fields {
        for (i, w) in f.widgets.iter().enumerate().filter(|(_, w)| w.page == page) {
            let r = w.rect;
            if r[1] < y2 && r[3] > y1 && starts_in_new_space(r[0]) {
                out.push(Collision {
                    kind: "field",
                    id: Some(f.id.clone()),
                    widget: Some(i),
                    name: Some(f.name.clone()),
                    rect: r,
                });
            }
        }
    }
    for other in runs.iter().filter(|o| o.index != run.index) {
        if (other.y - run.y).abs() < 0.5 * run.size && starts_in_new_space(other.x) {
            out.push(Collision {
                kind: "text",
                id: None,
                widget: None,
                name: Some(other.text.trim().to_string()),
                rect: [
                    other.x,
                    other.y - 0.22 * run.size,
                    other.x + other.width,
                    other.y + 0.85 * run.size,
                ],
            });
        }
    }
    out.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
    out
}
