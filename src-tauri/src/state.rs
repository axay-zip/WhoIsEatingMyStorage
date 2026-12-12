//! App state: the scans this window knows about.
//!
//! Only the most recent scan is kept in memory — a full tree of a large disk
//! can take hundreds of MB, so starting a new scan drops older ones.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use wie_ghost::GhostReport;
use wie_history::Baseline;
use wie_scanner::{ScanCounters, ScanStats, Tree};
use wie_volumes::VolumeInfo;

pub type ScanId = u32;

/// A finished scan.
pub struct DoneScan {
    /// Behind a lock because "move to Trash" removes nodes.
    pub tree: RwLock<Tree>,
    pub root: PathBuf,
    pub volume: Option<VolumeInfo>,
    pub stats: ScanStats,
    pub ghost: GhostReport,
    /// Snapshot this scan is being compared with: (snapshot id, sizes).
    pub baseline: RwLock<Option<(String, Baseline)>>,
}

pub enum ScanSlot {
    Running { cancel: Arc<AtomicBool> },
    Done(Arc<DoneScan>),
    Failed(String),
}

#[derive(Default)]
pub struct AppState {
    next_id: AtomicU32,
    scans: Mutex<HashMap<ScanId, ScanSlot>>,
}

impl AppState {
    /// Registers a new running scan, cancelling and dropping all others.
    pub fn begin(&self) -> (ScanId, Arc<ScanCounters>, Arc<AtomicBool>) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let counters = Arc::new(ScanCounters::default());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut scans = self.scans.lock().expect("state poisoned");
        for slot in scans.values() {
            if let ScanSlot::Running { cancel, .. } = slot {
                cancel.store(true, Ordering::Relaxed);
            }
        }
        scans.clear();
        scans.insert(id, ScanSlot::Running { cancel: cancel.clone() });
        (id, counters, cancel)
    }

    /// Stores a finished scan, unless the scan was dropped meanwhile.
    pub fn finish(&self, id: ScanId, done: DoneScan) {
        let mut scans = self.scans.lock().expect("state poisoned");
        if let Some(slot) = scans.get_mut(&id) {
            *slot = ScanSlot::Done(Arc::new(done));
        }
    }

    pub fn fail(&self, id: ScanId, message: String) {
        let mut scans = self.scans.lock().expect("state poisoned");
        if let Some(slot) = scans.get_mut(&id) {
            *slot = ScanSlot::Failed(message);
        }
    }

    pub fn cancel(&self, id: ScanId) {
        let scans = self.scans.lock().expect("state poisoned");
        if let Some(ScanSlot::Running { cancel, .. }) = scans.get(&id) {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// The finished scan `id`, or an error message for the UI.
    pub fn done(&self, id: ScanId) -> Result<Arc<DoneScan>, String> {
        let scans = self.scans.lock().expect("state poisoned");
        match scans.get(&id) {
            Some(ScanSlot::Done(d)) => Ok(d.clone()),
            Some(ScanSlot::Running { .. }) => Err("scan still running".into()),
            Some(ScanSlot::Failed(m)) => Err(m.clone()),
            None => Err("unknown scan".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done() -> DoneScan {
        let tree = Tree::new("/x".into());
        DoneScan {
            stats: tree.stats(),
            tree: RwLock::new(tree),
            root: "/x".into(),
            volume: None,
            ghost: GhostReport::NotApplicable { reason: "test".into() },
            baseline: RwLock::new(None),
        }
    }

    #[test]
    fn slot_transitions() {
        let s = AppState::default();
        let (id, _, _) = s.begin();
        assert_eq!(s.done(id).err().as_deref(), Some("scan still running"));
        s.finish(id, done());
        assert!(s.done(id).is_ok());
    }

    #[test]
    fn new_scan_cancels_and_drops_old_one() {
        let s = AppState::default();
        let (old, _, old_cancel) = s.begin();
        let (new, _, _) = s.begin();
        assert!(old_cancel.load(Ordering::Relaxed));
        assert_eq!(s.done(old).err().as_deref(), Some("unknown scan"));
        s.finish(old, done()); // late finish of a dropped scan is ignored
        assert_eq!(s.done(old).err().as_deref(), Some("unknown scan"));
        assert_ne!(old, new);
    }

    #[test]
    fn failed_scan_reports_message() {
        let s = AppState::default();
        let (id, _, _) = s.begin();
        s.fail(id, "boom".into());
        assert_eq!(s.done(id).err().as_deref(), Some("boom"));
    }
}
