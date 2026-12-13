//! Smart Reclaim commands: list what can be freed, and move chosen items to
//! the Recycle Bin / Trash. Command and manual cleanups are never run here.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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

/// Items handed to the Trash in one call. On macOS each call is one Finder
/// request (and one trash sound), so batching makes large selections fast.
const TRASH_BATCH: usize = 200;

/// Only one reclaim runs at a time, so node ids stay valid between finding
/// the targets and removing them from the tree.
static RECLAIM_LOCK: Mutex<()> = Mutex::new(());

/// Moves the targets of the picked items to the Trash.
///
/// The report is computed again here, so only targets of real, trash-type
/// findings can be removed — the UI cannot pass arbitrary paths.
///
/// Runs on a blocking worker thread: a synchronous command would run on the
/// main thread and freeze the window until every item is in the Trash.
#[tauri::command]
pub async fn reclaim(
    state: State<'_, Arc<AppState>>,
    scan_id: ScanId,
    picks: Vec<Pick>,
) -> Result<ReclaimResult, String> {
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || reclaim_blocking(&state, scan_id, &picks))
        .await
        .map_err(|e| e.to_string())?
}

fn reclaim_blocking(state: &AppState, scan_id: ScanId, picks: &[Pick]) -> Result<ReclaimResult, String> {
    let _one_at_a_time = RECLAIM_LOCK.lock().map_err(|e| e.to_string())?;
    let done = state.done(scan_id)?;

    // Find the targets under a read lock only, so the UI can keep reading
    // the tree while the Trash work runs.
    let targets: Vec<(NodeId, PathBuf, u64)> = {
        let tree = done.tree.read().map_err(|e| e.to_string())?;
        let report = find(&tree, Os::current(), now_secs());
        let mut targets = Vec::new();
        for p in picks {
            let Some(g) = report.groups.iter().find(|g| g.rule_id == p.rule_id) else { continue };
            if !g.cleanup.is_trash() {
                continue;
            }
            let Some(item) = g.items.iter().find(|i| i.node_id == p.node_id) else { continue };
            for t in &item.targets {
                targets.push((*t, tree.path_of(*t), tree.node(*t).allocated));
            }
        }
        targets
    };

    let mut result = ReclaimResult::default();
    let mut moved: Vec<NodeId> = Vec::new();
    for chunk in targets.chunks(TRASH_BATCH) {
        if trash::delete_all(chunk.iter().map(|(_, p, _)| p)).is_ok() {
            for (id, _, size) in chunk {
                moved.push(*id);
                result.freed += size;
                result.moved += 1;
            }
            continue;
        }
        // The batch failed (a file in use, access denied …): go one at a
        // time, so one bad item does not stop the rest. Items the batch
        // already moved before failing are gone from their place: count them.
        for (id, path, size) in chunk {
            let outcome = if path.symlink_metadata().is_err() { Ok(()) } else { trash::delete(path) };
            match outcome {
                Ok(()) => {
                    moved.push(*id);
                    result.freed += size;
                    result.moved += 1;
                }
                Err(e) => result.failed.push((path.to_string_lossy().into(), e.to_string())),
            }
        }
    }

    let mut tree = done.tree.write().map_err(|e| e.to_string())?;
    for id in moved {
        tree.remove(id);
    }
    Ok(result)
}
