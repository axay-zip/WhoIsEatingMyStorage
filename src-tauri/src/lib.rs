//! Tauri shell for whoiseatingmystorage: wires the scanner, volumes, Ghost
//! Space and history crates to the Svelte UI through commands and events.

mod commands;
mod history_cmds;
mod permissions;
mod reclaim_cmds;
mod services;
mod settings;
mod state;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};

use crate::services::{Services, show_main_window, start_sampler, sync_tray};
use crate::settings::CloseBehavior;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch focuses the running app (e.g. one hidden in the tray).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main_window(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(Arc::new(state::AppState::default()))
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let config_dir = app.path().app_config_dir()?;
            let services = Arc::new(Services::new(&data_dir, &config_dir));
            // A missing tray (some Linux desktops) must not stop the app from starting.
            if let Err(e) = sync_tray(app.handle(), services.settings().close_behavior) {
                eprintln!("tray: {e}");
            }
            start_sampler(services.clone());
            app.manage(services);
            Ok(())
        })
        .on_window_event(|window, event| {
            // "Run in background": the close button hides the window instead of quitting.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let tray = window
                    .app_handle()
                    .try_state::<Arc<Services>>()
                    .is_some_and(|s| s.settings().close_behavior == CloseBehavior::Tray);
                if tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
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
            history_cmds::app_info,
            history_cmds::get_settings,
            history_cmds::set_settings,
            history_cmds::list_history,
            history_cmds::delete_snapshot,
            history_cmds::set_compare,
            history_cmds::get_top_changes,
            history_cmds::get_usage_trend,
            history_cmds::save_png,
            history_cmds::recent_scans,
            history_cmds::get_writers,
            reclaim_cmds::get_reclaim,
            reclaim_cmds::reclaim,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
