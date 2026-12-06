mod commands;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_volumes_and_targets,
            commands::start_scan,
            commands::cancel_scan,
            commands::get_directory_page,
            commands::get_treemap,
            commands::get_hidden_audit,
            commands::get_heavy_clusters,
            commands::search_arena,
            commands::scan_installed_apps,
            commands::find_duplicates,
            commands::cancel_duplicates,
            commands::preflight_transfer,
            commands::execute_transfer,
            commands::pause_transfer,
            commands::cancel_transfer,
            commands::get_transfer_journal,
            commands::undo_transfer,
            commands::reveal_in_file_manager,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lithos application");
}
