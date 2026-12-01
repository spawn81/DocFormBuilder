//! Comandi esposti al frontend.
use docbuilder_pdf::acroform::{Field, list_fields};
use docbuilder_pdf::export::{ExportRequest, export_with_report, has_xfa};
use docbuilder_pdf::textedit::{ReplaceOutcome, TextEditError, TextEditor, TextRun, extract_runs};
use lopdf::Document;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::State;

const MAX_PDF_BYTES: u64 = 200 * 1024 * 1024;

struct Loaded {
    path: PathBuf,
    bytes: Arc<Vec<u8>>,
    doc: Document,
}

#[derive(Default)]
pub struct AppState {
    loaded: Mutex<Option<Loaded>>,
}

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocInfo {
    path: String,
    name: String,
    pages: u32,
    fields: Vec<Field>,
    has_xfa: bool,
}

fn open_error(e: lopdf::Error) -> String {
    let m = e.to_string();
    if m.to_lowercase().contains("encrypt") || m.to_lowercase().contains("password") {
        "Il PDF è protetto da password e non può essere aperto.".into()
    } else {
        format!("Il file non è un PDF valido o è danneggiato ({m}).")
    }
}

fn load_from(path: &Path) -> CmdResult<Loaded> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        != Some(true)
    {
        return Err("Seleziona un file con estensione .pdf.".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("Impossibile leggere il file: {e}"))?;
    if meta.len() > MAX_PDF_BYTES {
        return Err("Il file supera il limite di 200 MB.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Impossibile leggere il file: {e}"))?;
    let doc = Document::load_mem(&bytes).map_err(open_error)?;
    if doc.is_encrypted() {
        return Err("Il PDF è protetto da password e non può essere aperto.".into());
    }
    if doc.get_pages().is_empty() {
        return Err("Il PDF non contiene pagine.".into());
    }
    Ok(Loaded {
        path: path.to_path_buf(),
        bytes: Arc::new(bytes),
        doc,
    })
}

#[tauri::command]
pub async fn open_document(state: State<'_, AppState>, path: String) -> CmdResult<DocInfo> {
    let loaded = tauri::async_runtime::spawn_blocking(move || load_from(Path::new(&path)))
        .await
        .map_err(|e| e.to_string())??;
    let info = DocInfo {
        path: loaded.path.to_string_lossy().into_owned(),
        name: loaded
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        pages: loaded.doc.get_pages().len() as u32,
        fields: list_fields(&loaded.doc),
        has_xfa: has_xfa(&loaded.doc),
    };
    *state.loaded.lock().unwrap() = Some(loaded);
    Ok(info)
}

/// Byte del PDF aperto, in binario (senza passare da JSON).
#[tauri::command]
pub fn document_bytes(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let g = state.loaded.lock().unwrap();
    let l = g.as_ref().ok_or("Nessun documento aperto.")?;
    Ok(tauri::ipc::Response::new(l.bytes.as_ref().clone()))
}

#[tauri::command]
pub async fn text_runs(state: State<'_, AppState>, page: u32) -> CmdResult<Vec<TextRun>> {
    let g = state.loaded.lock().unwrap();
    let l = g.as_ref().ok_or("Nessun documento aperto.")?;
    extract_runs(&l.doc, page).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextCheck {
    ok: bool,
    overflow: bool,
    used_fallback: bool,
    missing: Vec<String>,
    error: Option<String>,
}

/// Verifica una modifica di testo senza applicarla.
#[tauri::command]
pub async fn check_text_edit(
    state: State<'_, AppState>,
    page: u32,
    run: usize,
    text: String,
) -> CmdResult<TextCheck> {
    let doc = {
        let g = state.loaded.lock().unwrap();
        g.as_ref().ok_or("Nessun documento aperto.")?.doc.clone()
    };
    let mut ed = TextEditor::new(doc);
    Ok(match ed.replace_run(page, run, &text) {
        Ok(o) => TextCheck {
            ok: true,
            overflow: o.overflows(),
            used_fallback: o.used_fallback,
            missing: vec![],
            error: None,
        },
        Err(TextEditError::MissingGlyphs(c)) => TextCheck {
            ok: false,
            overflow: false,
            used_fallback: false,
            missing: c.iter().map(|c| c.to_string()).collect(),
            error: Some(format!(
                "Caratteri non disponibili in nessun font: {}",
                c.iter().collect::<String>()
            )),
        },
        Err(e) => TextCheck {
            ok: false,
            overflow: false,
            used_fallback: false,
            missing: vec![],
            error: Some(e.to_string()),
        },
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInfo {
    path: String,
    size: u64,
    text_results: Vec<ReplaceOutcome>,
}

#[tauri::command]
pub async fn export_document(
    state: State<'_, AppState>,
    request: ExportRequest,
    out_path: String,
) -> CmdResult<ExportInfo> {
    let (doc, source) = {
        let g = state.loaded.lock().unwrap();
        let l = g.as_ref().ok_or("Nessun documento aperto.")?;
        (l.doc.clone(), l.path.clone())
    };
    let out = PathBuf::from(&out_path);
    if out
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        != Some(true)
    {
        return Err("Il file di destinazione deve avere estensione .pdf.".into());
    }
    if std::fs::canonicalize(&source).ok() == std::fs::canonicalize(&out).ok() && out.exists() {
        return Err("Il file originale non viene mai sovrascritto: scegli un altro nome.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (mut doc, report) = export_with_report(doc, &request).map_err(|e| e.to_string())?;
        doc.save(&out)
            .map_err(|e| format!("Impossibile scrivere il file: {e}"))?;
        let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        Ok(ExportInfo {
            path: out.to_string_lossy().into_owned(),
            size,
            text_results: report,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub version: u32,
    pub source_path: String,
    pub edits: serde_json::Value,
}

#[tauri::command]
pub async fn save_project(path: String, project: Project) -> CmdResult<()> {
    if !path.to_lowercase().ends_with(".dbproj") {
        return Err("Il progetto deve avere estensione .dbproj.".into());
    }
    let json = serde_json::to_vec_pretty(&project).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("Impossibile salvare il progetto: {e}"))
}

#[tauri::command]
pub async fn load_project(path: String) -> CmdResult<Project> {
    if !path.to_lowercase().ends_with(".dbproj") {
        return Err("Seleziona un file .dbproj.".into());
    }
    let data = std::fs::read(&path).map_err(|e| format!("Impossibile leggere il progetto: {e}"))?;
    let p: Project =
        serde_json::from_slice(&data).map_err(|e| format!("Progetto non valido: {e}"))?;
    if p.version != 1 {
        return Err(format!(
            "Versione di progetto non supportata: {}",
            p.version
        ));
    }
    Ok(p)
}
