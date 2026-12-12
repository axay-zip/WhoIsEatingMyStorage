//! Smart Reclaim commands: list what can be freed, and move chosen items to
//! the Recycle Bin / Trash. Command and manual cleanups are never run here.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;
use wie_reclaim::{Os, ReclaimReport, find};
use wie_scanner::NodeId;

use crate::services::now_secs;
use crate::state::{AppState, ScanId};

#[tauri::command]
pub fn get_reclaim(state: State<'_, Arc<AppState>>, scan_id: ScanId) -> Result<ReclaimReport, String> {
    let done = state.done(scan_id)?;
    let tree = done.tree.read().map_err(|e| e.to_string())?;
    Ok(find(&tree, Os::current(), now_secs()))
}

/// One item the user ticked: the rule and the matched node.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub rule_id: String,
    pub node_id: NodeId,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReclaimResult {
    /// Bytes moved to the Trash.
    pub freed: u64,
    pub moved: u64,
    /// (path, reason) for everything that could not be moved (in use, denied …).
    pub failed: Vec<(String, String)>,
}

/// Moves the targets of the picked items to the Trash.
///
/// The report is computed again here, so only targets of real, trash-type
/// findings can be removed — the UI cannot pass arbitrary paths.
#[tauri::command]
pub fn reclaim(state: State<'_, Arc<AppState>>, scan_id: ScanId, picks: Vec<Pick>) -> Result<ReclaimResult, String> {
    let done = state.done(scan_id)?;
    let mut tree = done.tree.write().map_err(|e| e.to_string())?;
    let report = find(&tree, Os::current(), now_secs());
    let mut targets: Vec<(NodeId, PathBuf, u64)> = Vec::new();
    for p in &picks {
        let Some(g) = report.groups.iter().find(|g| g.rule_id == p.rule_id) else { continue };
        if !g.cleanup.is_trash() {
            continue;
        }
        let Some(item) = g.items.iter().find(|i| i.node_id == p.node_id) else { continue };
        for t in &item.targets {
            targets.push((*t, tree.path_of(*t), tree.node(*t).allocated));
        }
    }
    let mut result = ReclaimResult::default();
    // One at a time, so a file in use does not stop the rest.
    for (id, path, size) in targets {
        match trash::delete(&path) {
            Ok(()) => {
                tree.remove(id);
                result.freed += size;
                result.moved += 1;
            }
            Err(e) => result.failed.push((path.to_string_lossy().into(), e.to_string())),
        }
    }
    Ok(result)
}
