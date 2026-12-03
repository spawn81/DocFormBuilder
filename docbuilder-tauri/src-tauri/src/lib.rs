mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::open_document,
            commands::new_document,
            commands::document_bytes,
            commands::text_runs,
            commands::content_paths,
            commands::check_text_edit,
            commands::preview_document,
            commands::export_document,
            commands::save_project,
            commands::load_project,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("errore all'avvio dell'applicazione");
}
