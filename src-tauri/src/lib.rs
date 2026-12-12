//! Tauri shell for whoiseatingmystorage: wires the scanner, volumes and
//! Ghost Space crates to the Svelte UI through commands and events.

mod commands;
mod permissions;
mod state;

use std::sync::Arc;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(state::AppState::default()))
        .invoke_handler(tauri::generate_handler![
            commands::list_volumes,
            commands::start_scan,
            commands::cancel_scan,
            commands::get_view,
            commands::get_ancestors,
            commands::get_ghost_report,
            commands::get_scan_info,
            commands::node_path,
            commands::move_to_trash,
            commands::permissions_status,
            commands::relaunch_elevated,
            commands::open_full_disk_access_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
