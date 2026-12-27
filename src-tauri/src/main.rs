// Prevents an extra console window from popping up on Windows release
// builds (the window is pointless for a GUI app and undercuts the
// "lightweight, polished" goal).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod fuzzer;
mod history;

use commands::ActiveRun;
use history::ScanHistory;
use tauri::Manager;
use tokio::sync::Mutex;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ActiveRun(Mutex::new(None)))
        .setup(|app| {
            // %APPDATA%\<identifier>\ on Windows: per user, and kept across updates.
            let dir = app.path().app_data_dir()?;
            app.manage(ScanHistory::new(dir.join("scan-history.jsonl")));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::start_fuzz,
            commands::stop_fuzz,
            commands::list_bundled_wordlists,
            commands::list_scan_history,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the FuzzIt application");
}
