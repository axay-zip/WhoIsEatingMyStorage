//! Tauri commands called from the UI (see `src/lib/api.ts` for the TS side).
//!
//! Scans run on a background thread. While a scan runs, a ticker thread
//! sends a `scan-progress` event every 100 ms; at the end the UI gets
//! `scan-done` or `scan-failed`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use wie_ghost::{DetectCtx, GhostReport, build_report};
use wie_scanner::{NodeId, ScanCounters, ScanOptions, ScanStats, SizeMode, VizNode, scan_auto};
use wie_volumes::VolumeInfo;

use crate::permissions::{self, PermissionStatus};
use crate::services::Services;
use crate::state::{AppState, DoneScan, ScanId};

/// Payload of the `scan-progress` event.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub scan_id: ScanId,
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub errors: u64,
    pub current: String,
    pub top_level: Vec<(String, u64)>,
}

/// Payload of the `scan-done` event.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDone {
    pub scan_id: ScanId,
    pub stats: ScanStats,
    pub root: String,
    pub is_volume_root: bool,
}

/// Payload of the `scan-failed` event.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFailed {
    pub scan_id: ScanId,
    pub message: String,
}

fn progress(id: ScanId, c: &ScanCounters) -> ScanProgress {
    ScanProgress {
        scan_id: id,
        files: c.files.load(Ordering::Relaxed),
        dirs: c.dirs.load(Ordering::Relaxed),
        bytes: c.bytes.load(Ordering::Relaxed),
        errors: c.errors.load(Ordering::Relaxed),
        current: c.current.lock().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        top_level: c.top_level.lock().map(|t| t.clone()).unwrap_or_default(),
    }
}

#[tauri::command]
pub fn list_volumes() -> Vec<VolumeInfo> {
    wie_volumes::list_volumes()
}

#[tauri::command]
pub fn start_scan(app: AppHandle, state: State<'_, Arc<AppState>>, root: String) -> Result<ScanId, String> {
    let root = PathBuf::from(root);
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()));
    }
    let (id, counters, cancel) = state.begin();
    let state: Arc<AppState> = state.inner().clone();
    let finished = Arc::new(AtomicBool::new(false));

    // Ticker: progress events until the scan ends.
    {
        let (app, counters, finished) = (app.clone(), counters.clone(), finished.clone());
        thread::spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                let _ = app.emit("scan-progress", progress(id, &counters));
                thread::sleep(Duration::from_millis(100));
            }
        });
    }

    thread::spawn(move || {
        // Whole NTFS drives are read from the file table when running as admin (much faster).
        let result = scan_auto(&root, &ScanOptions::default(), &counters, &cancel);
        finished.store(true, Ordering::Relaxed);
        match result {
            Ok(tree) => {
                let stats = tree.stats();
                let volume = wie_volumes::volume_for(&root);
                let is_root = wie_volumes::is_volume_root(&root);
                let ghost = match &volume {
                    Some(v) => build_report(
                        &DetectCtx { tree: &tree, stats: &stats, volume: v, elevated: permissions::is_elevated() },
                        is_root,
                    ),
                    None => GhostReport::NotApplicable { reason: "Could not identify the drive for this folder.".into() },
                };
                // Save a snapshot for history and a usage sample for the forecast.
                app.state::<Arc<Services>>().record_scan(&tree, volume.as_ref());
                let done = ScanDone { scan_id: id, stats, root: root.to_string_lossy().into(), is_volume_root: is_root };
                state.finish(id, DoneScan { tree: RwLock::new(tree), root, volume, stats, ghost, baseline: RwLock::new(None) });
                let _ = app.emit("scan-done", done);
            }
            Err(e) => {
                state.fail(id, e.to_string());
                let _ = app.emit("scan-failed", ScanFailed { scan_id: id, message: e.to_string() });
            }
        }
    });
    Ok(id)
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, Arc<AppState>>, scan_id: ScanId) {
    state.cancel(scan_id);
}

fn check_node(len: usize, id: NodeId) -> Result<NodeId, String> {
    if (id as usize) < len { Ok(id) } else { Err(format!("unknown node {id}")) }
}

#[tauri::command]
pub fn get_view(
    state: State<'_, Arc<AppState>>,
    scan_id: ScanId,
    node_id: Option<NodeId>,
    depth: u8,
    min_fraction: f64,
    size_mode: SizeMode,
) -> Result<VizNode, String> {
    let done = state.done(scan_id)?;
    let tree = done.tree.read().map_err(|e| e.to_string())?;
    let id = check_node(tree.len(), node_id.unwrap_or(tree.root()))?;
    let base = done.baseline.read().map_err(|e| e.to_string())?;
    Ok(match base.as_ref() {
        Some((_, b)) => tree.view_with(id, depth.min(12), min_fraction, size_mode, &|n| b.delta(&tree, n)),
        None => tree.view(id, depth.min(12), min_fraction, size_mode),
    })
}

#[tauri::command]
pub fn get_ancestors(
    state: State<'_, Arc<AppState>>,
    scan_id: ScanId,
    node_id: NodeId,
) -> Result<Vec<(NodeId, String)>, String> {
    let done = state.done(scan_id)?;
    let tree = done.tree.read().map_err(|e| e.to_string())?;
    Ok(tree.ancestors(check_node(tree.len(), node_id)?))
}

/// Summary of a finished scan for the header (root, drive, totals).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanInfo {
    pub root: String,
    pub volume: Option<VolumeInfo>,
    pub stats: ScanStats,
}

#[tauri::command]
pub fn get_scan_info(state: State<'_, Arc<AppState>>, scan_id: ScanId) -> Result<ScanInfo, String> {
    let d = state.done(scan_id)?;
    Ok(ScanInfo { root: d.root.to_string_lossy().into(), volume: d.volume.clone(), stats: d.stats })
}

#[tauri::command]
pub fn get_ghost_report(state: State<'_, Arc<AppState>>, scan_id: ScanId) -> Result<GhostReport, String> {
    Ok(state.done(scan_id)?.ghost.clone())
}

#[tauri::command]
pub fn node_path(state: State<'_, Arc<AppState>>, scan_id: ScanId, node_id: NodeId) -> Result<String, String> {
    let done = state.done(scan_id)?;
    let tree = done.tree.read().map_err(|e| e.to_string())?;
    Ok(tree.path_of(check_node(tree.len(), node_id)?).to_string_lossy().into())
}

/// Moves a file or folder to the Recycle Bin / Trash (never deletes
/// permanently) and removes it from the tree. The UI asks first.
#[tauri::command]
pub fn move_to_trash(state: State<'_, Arc<AppState>>, scan_id: ScanId, node_id: NodeId) -> Result<(), String> {
    let done = state.done(scan_id)?;
    let mut tree = done.tree.write().map_err(|e| e.to_string())?;
    let id = check_node(tree.len(), node_id)?;
    if id == tree.root() {
        return Err("The scanned folder itself cannot be moved to the Trash from here.".into());
    }
    let path = tree.path_of(id);
    trash::delete(&path).map_err(|e| format!("Could not move {} to the Trash: {e}", path.display()))?;
    tree.remove(id);
    Ok(())
}

#[tauri::command]
pub fn permissions_status() -> PermissionStatus {
    permissions::status()
}

#[tauri::command]
pub fn relaunch_elevated(app: AppHandle) -> Result<(), String> {
    permissions::relaunch_elevated()?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    permissions::open_full_disk_access_settings()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_node_rejects_out_of_range() {
        assert_eq!(check_node(3, 2), Ok(2));
        assert!(check_node(3, 3).is_err());
    }

    #[test]
    fn progress_payload_is_camel_case() {
        let c = ScanCounters::default();
        c.files.store(7, Ordering::Relaxed);
        let j = serde_json::to_value(progress(1, &c)).unwrap();
        assert_eq!(j["scanId"], 1);
        assert_eq!(j["files"], 7);
        assert!(j.get("topLevel").is_some());
    }
}
