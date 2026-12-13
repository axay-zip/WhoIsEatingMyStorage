//! Commands for Phase 2: history, growth comparison, forecast, settings,
//! app info and saving chart images.

use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, State};
use wie_history::{Baseline, Forecast, Grower, Sample, SnapshotMeta, forecast, top_changes};

use crate::services::{Services, sync_tray};
use crate::settings::Settings;
use crate::state::{AppState, ScanId};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    /// Where history and settings are kept (shown in Settings).
    pub data_dir: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle, services: State<'_, Arc<Services>>) -> AppInfo {
    let p = app.package_info();
    AppInfo {
        name: p.name.clone(),
        version: p.version.to_string(),
        data_dir: services.history.dir().to_string_lossy().into(),
    }
}

#[tauri::command]
pub fn get_settings(services: State<'_, Arc<Services>>) -> Settings {
    services.settings()
}

#[tauri::command]
pub fn set_settings(app: AppHandle, services: State<'_, Arc<Services>>, settings: Settings) -> Result<(), String> {
    services.set_settings(settings.clone()).map_err(|e| format!("Could not save settings: {e}"))?;
    sync_tray(&app, settings.close_behavior).map_err(|e| e.to_string())
}

/// Apps that wrote the most in the last `days` days (Phase 4).
#[tauri::command]
pub fn get_writers(services: State<'_, Arc<Services>>, days: u32) -> wie_writers::WritersReport {
    services.writers_report(days)
}

/// Saved scans of `root`, newest first.
#[tauri::command]
pub fn list_history(services: State<'_, Arc<Services>>, root: String) -> Vec<SnapshotMeta> {
    services.history.list(&root)
}

/// The newest saved scan of each folder, newest first (for the Drives page).
#[tauri::command]
pub fn recent_scans(services: State<'_, Arc<Services>>) -> Vec<SnapshotMeta> {
    let mut latest: Vec<SnapshotMeta> = services.history.roots().iter().filter_map(|r| services.history.list(r).into_iter().next()).collect();
    latest.sort_by_key(|m| std::cmp::Reverse(m.taken_at));
    latest.truncate(8);
    latest
}

#[tauri::command]
pub fn delete_snapshot(services: State<'_, Arc<Services>>, id: String) -> Result<(), String> {
    services.history.delete(&id).map_err(|e| e.to_string())
}

/// Compares the current scan with snapshot `snapshot_id` (or stops comparing
/// when `None`). Later `get_view` calls carry `delta` values.
#[tauri::command]
pub fn set_compare(
    state: State<'_, Arc<AppState>>,
    services: State<'_, Arc<Services>>,
    scan_id: ScanId,
    snapshot_id: Option<String>,
) -> Result<(), String> {
    let done = state.done(scan_id)?;
    let next = match snapshot_id {
        Some(id) => {
            let snap = services.history.load(&id).map_err(|e| format!("Could not open that scan: {e}"))?;
            Some((id, Baseline::from_snapshot(&snap)))
        }
        None => None,
    };
    *done.baseline.write().map_err(|e| e.to_string())? = next;
    Ok(())
}

/// Folders that grew (`grew = true`) or shrank the most since the compared snapshot.
#[tauri::command]
pub fn get_top_changes(state: State<'_, Arc<AppState>>, scan_id: ScanId, grew: bool, limit: usize) -> Result<Vec<Grower>, String> {
    let done = state.done(scan_id)?;
    let tree = done.tree.read().map_err(|e| e.to_string())?;
    let base = done.baseline.read().map_err(|e| e.to_string())?;
    Ok(match base.as_ref() {
        Some((_, b)) => top_changes(&tree, b, limit.min(100), grew),
        None => Vec::new(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTrend {
    pub mount: String,
    pub total: u64,
    pub samples: Vec<Sample>,
    pub forecast: Option<Forecast>,
}

/// Usage samples and the disk-full forecast for the drive holding `root`.
#[tauri::command]
pub fn get_usage_trend(services: State<'_, Arc<Services>>, root: String) -> Option<UsageTrend> {
    let v = wie_volumes::volume_for(&PathBuf::from(&root))?;
    let mount = v.mount.to_string_lossy().to_string();
    let samples = services.history.samples(&mount);
    Some(UsageTrend { forecast: forecast(&samples, v.total), mount, total: v.total, samples })
}

/// Writes a PNG chosen through the save dialog. Only `.png` paths are accepted.
#[tauri::command]
pub fn save_png(path: String, data_base64: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return Err("The file name must end in .png".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data_base64).map_err(|e| e.to_string())?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Not a PNG image".into());
    }
    std::fs::write(&p, bytes).map_err(|e| format!("Could not save {}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_png_rejects_other_extensions_and_non_png_data() {
        let dir = std::env::temp_dir();
        let txt = dir.join("wie-test.txt").to_string_lossy().to_string();
        assert!(save_png(txt, "aGVsbG8=".into()).is_err());
        let png = dir.join(format!("wie-test-{}.png", std::process::id()));
        assert!(save_png(png.to_string_lossy().into(), "aGVsbG8=".into()).is_err()); // "hello"
        let real = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\nrest");
        assert!(save_png(png.to_string_lossy().into(), real).is_ok());
        let _ = std::fs::remove_file(png);
    }
}
