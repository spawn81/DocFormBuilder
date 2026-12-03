//! Comandi esposti al frontend. La logica sta in `docbuilder_pdf::session`.
use docbuilder_pdf::export::ExportRequest;
use docbuilder_pdf::session::{DocInfo, Session, TextCheck};
use docbuilder_pdf::textedit::{Edit, ReplaceOutcome, TextRun};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

#[derive(Default)]
pub struct AppState {
    session: Mutex<Option<Session>>,
}

type CmdResult<T> = Result<T, String>;

const NO_DOC: &str = "Nessun documento aperto.";

fn with_session<T>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&Session) -> CmdResult<T>,
) -> CmdResult<T> {
    let g = state
        .session
        .lock()
        .map_err(|_| "Stato interno non disponibile.".to_string())?;
    f(g.as_ref().ok_or(NO_DOC)?)
}

#[tauri::command]
pub async fn open_document(
    state: State<'_, AppState>,
    path: String,
    merge_borders: Option<bool>,
) -> CmdResult<DocInfo> {
    let merge = merge_borders.unwrap_or(true);
    let session =
        tauri::async_runtime::spawn_blocking(move || Session::open(Path::new(&path), merge))
            .await
            .map_err(|e| e.to_string())??;
    let info = session.info();
    *state
        .session
        .lock()
        .map_err(|_| "Stato interno non disponibile.".to_string())? = Some(session);
    Ok(info)
}

/// Crea un documento vuoto. Le dimensioni sono in punti (1 pt = 1/72 di pollice).
#[tauri::command]
pub async fn new_document(
    state: State<'_, AppState>,
    width: f64,
    height: f64,
    pages: u32,
) -> CmdResult<DocInfo> {
    if !(36.0..=14_400.0).contains(&width) || !(36.0..=14_400.0).contains(&height) {
        return Err("Dimensioni della pagina non valide.".into());
    }
    let session = Session::new_blank(&vec![(width, height); pages as usize])?;
    let info = session.info();
    *state
        .session
        .lock()
        .map_err(|_| "Stato interno non disponibile.".to_string())? = Some(session);
    Ok(info)
}

/// Byte del PDF aperto, in binario (senza passare da JSON).
#[tauri::command]
pub fn document_bytes(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    with_session(&state, |s| {
        Ok(tauri::ipc::Response::new(s.bytes.as_ref().clone()))
    })
}

#[tauri::command]
pub async fn text_runs(state: State<'_, AppState>, page: u32) -> CmdResult<Vec<TextRun>> {
    with_session(&state, |s| s.runs(page))
}

/// Tracciati della pagina (rettangoli, linee, figure) che si possono spostare.
#[tauri::command]
pub async fn content_paths(
    state: State<'_, AppState>,
    page: u32,
) -> CmdResult<Vec<docbuilder_pdf::borders::ContentPath>> {
    with_session(&state, |s| s.paths(page))
}

/// Verifica una modifica di testo senza applicarla.
#[tauri::command]
pub async fn check_text_edit(state: State<'_, AppState>, edit: Edit) -> CmdResult<TextCheck> {
    let doc = with_session(&state, |s| Ok(s.snapshot()))?;
    tauri::async_runtime::spawn_blocking(move || Session::check_text_edit(doc, &edit))
        .await
        .map_err(|e| e.to_string())
}

/// Anteprima fedele: il PDF con tutte le modifiche applicate, come verrebbe esportato.
#[tauri::command]
pub async fn preview_document(
    state: State<'_, AppState>,
    request: ExportRequest,
) -> CmdResult<tauri::ipc::Response> {
    let doc = with_session(&state, |s| Ok(s.snapshot()))?;
    let (bytes, _) = tauri::async_runtime::spawn_blocking(move || Session::export(doc, &request))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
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
    let (doc, source) = with_session(&state, |s| Ok((s.snapshot(), s.path.clone())))?;
    let out = PathBuf::from(&out_path);
    if !out
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return Err("Il file di destinazione deve avere estensione .pdf.".into());
    }
    if std::fs::canonicalize(&source).ok() == std::fs::canonicalize(&out).ok() && out.exists() {
        return Err("Il file originale non viene mai sovrascritto: scegli un altro nome.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (bytes, report) = Session::export(doc, &request)?;
        std::fs::write(&out, &bytes).map_err(|e| format!("Impossibile scrivere il file: {e}"))?;
        Ok(ExportInfo {
            path: out.to_string_lossy().into_owned(),
            size: bytes.len() as u64,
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
    /// se il progetto parte da un documento vuoto: dimensioni e numero di pagine
    #[serde(default)]
    pub blank: Option<serde_json::Value>,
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
