//! `wie-ghost`: the Ghost Space explainer.
//!
//! After a scan of a whole volume, the OS-reported "used" space rarely
//! matches what the scan found. This crate lists the reasons item by item
//! (snapshots, shadow copies, reserved blocks, unreadable folders ...) and
//! reports whatever is left as "unexplained".
//!
//! Every detector has a pure function that turns raw data into a
//! [`GhostItem`] (tested on all OSes with fixtures) and a thin, OS-gated
//! function that gathers the live data.

mod common;
mod linux;
mod macos;
mod windows;

use serde::Serialize;
use wie_scanner::{ScanStats, Tree};
use wie_volumes::VolumeInfo;

pub use linux::{deleted_open_item, parse_deleted_link, reserved_item};
pub use macos::{
    ApfsLocation, apfs_siblings_item, parse_apfs_siblings, parse_diskutil_info, parse_tmutil_snapshots, snapshots_item,
};
pub use windows::{ntfs_meta_item, system_files_item, vss_item, winsxs_item};

/// How sure we are about an item's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    Measured,
    Estimated,
    Unknown,
}

/// One reason for (part of) the gap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GhostItem {
    /// Stable id, e.g. `"vss"`.
    pub id: String,
    pub label: String,
    /// Bytes this item accounts for. Negative = the scan over-counted.
    pub bytes: Option<i64>,
    pub confidence: Confidence,
    pub explanation: String,
    /// Running as admin/root would let us measure (more of) this.
    pub requires_admin: bool,
    /// True when these bytes are NOT part of the scanned total, so they
    /// explain the gap. False for informational items (already in the scan).
    pub outside_scan: bool,
}

/// The reconciliation result sent to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum GhostReport {
    NotApplicable {
        reason: String,
    },
    #[serde(rename_all = "camelCase")]
    Report {
        volume_used: u64,
        scanned: u64,
        /// `volume_used - scanned`.
        gap: i64,
        items: Vec<GhostItem>,
        /// `gap` minus the bytes of all measured/estimated outside-scan items.
        unexplained: i64,
    },
}

/// Everything a detector may look at.
pub struct DetectCtx<'a> {
    pub tree: &'a Tree,
    pub stats: &'a ScanStats,
    pub volume: &'a VolumeInfo,
    pub elevated: bool,
}

/// A source of [`GhostItem`]s.
pub trait Detector: Send + Sync {
    fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem>;
}

/// The common detectors plus the ones for the current OS.
pub fn detectors() -> Vec<Box<dyn Detector>> {
    let mut d = common::detectors();
    d.extend(windows::detectors());
    d.extend(macos::detectors());
    d.extend(linux::detectors());
    d
}

/// Builds the report for a finished scan.
/// `scan_root_is_volume_root` must be true, or the gap would be meaningless.
pub fn build_report(ctx: &DetectCtx, scan_root_is_volume_root: bool) -> GhostReport {
    if !scan_root_is_volume_root {
        return GhostReport::NotApplicable {
            reason: "Ghost Space needs a scan of a whole drive; this scan covers one folder.".into(),
        };
    }
    let items: Vec<GhostItem> = detectors().iter().flat_map(|d| d.detect(ctx)).collect();
    let scanned = ctx.tree.node(ctx.tree.root()).allocated;
    reconcile(ctx.volume.used, scanned, items)
}

/// Computes the gap and what is left unexplained, and orders the items:
/// largest |bytes| first, items of unknown size last.
pub fn reconcile(volume_used: u64, scanned: u64, mut items: Vec<GhostItem>) -> GhostReport {
    let gap = volume_used as i64 - scanned as i64;
    let explained: i64 = items.iter().filter(|i| i.outside_scan).filter_map(|i| i.bytes).sum();
    items.sort_by_key(|i| (i.bytes.is_none(), std::cmp::Reverse(i.bytes.map(|b| b.abs()).unwrap_or(0))));
    GhostReport::Report { volume_used, scanned, gap, items, unexplained: gap - explained }
}

/// Formats bytes for labels, e.g. `12.3 GB` (binary units).
pub(crate) fn human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, bytes: Option<i64>, outside: bool) -> GhostItem {
        GhostItem {
            id: id.into(),
            label: id.into(),
            bytes,
            confidence: if bytes.is_some() { Confidence::Measured } else { Confidence::Unknown },
            explanation: String::new(),
            requires_admin: false,
            outside_scan: outside,
        }
    }

    #[test]
    fn reconcile_subtracts_measured_outside_items() {
        let r = reconcile(1000, 700, vec![item("info", Some(50), false), item("vss", Some(200), true)]);
        let GhostReport::Report { gap, unexplained, items, .. } = r else { panic!() };
        assert_eq!(gap, 300);
        assert_eq!(unexplained, 100);
        assert_eq!(items[0].id, "vss");
    }

    #[test]
    fn reconcile_negative_gap() {
        let GhostReport::Report { gap, unexplained, .. } = reconcile(500, 600, vec![]) else { panic!() };
        assert_eq!(gap, -100);
        assert_eq!(unexplained, -100);
    }

    #[test]
    fn unknown_items_sort_last() {
        let r = reconcile(10, 0, vec![item("unknown", None, true), item("small", Some(1), true)]);
        let GhostReport::Report { items, .. } = r else { panic!() };
        assert_eq!(items.last().unwrap().id, "unknown");
    }

    #[test]
    fn report_not_applicable_for_subfolder() {
        let tree = Tree::new("/tmp/x".into());
        let stats = tree.stats();
        let vol = VolumeInfo {
            mount: "/".into(),
            label: "disk".into(),
            fs_type: "ext4".into(),
            total: 100,
            free: 50,
            available: 40,
            used: 50,
            removable: false,
            network: false,
        };
        let ctx = DetectCtx { tree: &tree, stats: &stats, volume: &vol, elevated: false };
        assert!(matches!(build_report(&ctx, false), GhostReport::NotApplicable { .. }));
    }

    #[test]
    fn report_serializes_with_type_tag() {
        let j = serde_json::to_value(reconcile(2, 1, vec![])).unwrap();
        assert_eq!(j["type"], "report");
        assert_eq!(j["volumeUsed"], 2);
    }

    #[test]
    fn human_formats_binary_units() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KB");
    }
}
