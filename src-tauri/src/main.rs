// Prevents an extra console window on Windows in release builds. Do not remove.
// (From the create-tauri-app template, see THIRD-PARTY-NOTICES.md.)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    wie_app_lib::run()
}
