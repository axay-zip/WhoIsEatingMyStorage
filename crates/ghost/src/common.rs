//! Detectors that work the same on every OS, using only scan statistics.

use crate::{Confidence, DetectCtx, Detector, GhostItem, human};

pub(crate) fn detectors() -> Vec<Box<dyn Detector>> {
    vec![Box::new(Denied), Box::new(CloudPlaceholders), Box::new(Hardlinks)]
}

/// Folders the scan could not open: their contents are missing from the total.
struct Denied;

impl Detector for Denied {
    fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
        let n = ctx.stats.denied_dirs;
        if n == 0 {
            return vec![];
        }
        vec![GhostItem {
            id: "denied".into(),
            label: format!("{n} folders could not be read"),
            bytes: None,
            confidence: Confidence::Unknown,
            explanation: "The operating system refused access, so their size is not in the scan. \
                Running with more privileges (admin / root / Full Disk Access) lets the scan read them."
                .into(),
            requires_admin: !ctx.elevated,
            outside_scan: true,
        }]
    }
}

/// Online-only cloud files take (almost) no disk space but look big.
struct CloudPlaceholders;

impl Detector for CloudPlaceholders {
    fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
        let s = ctx.stats;
        if s.placeholders == 0 {
            return vec![];
        }
        vec![GhostItem {
            id: "cloud_placeholders".into(),
            label: format!("{} online-only cloud files ({} in the cloud)", s.placeholders, human(s.placeholder_logical)),
            bytes: Some(0),
            confidence: Confidence::Measured,
            explanation: "These files are stored in the cloud and only take space on this disk once opened. \
                They are shown with their on-disk size (about zero)."
                .into(),
            requires_admin: false,
            outside_scan: false,
        }]
    }
}

/// Unix: files with several hardlinks are counted once.
struct Hardlinks;

impl Detector for Hardlinks {
    fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
        let n = ctx.stats.hardlink_dups;
        if n == 0 {
            return vec![];
        }
        vec![GhostItem {
            id: "hardlinks".into(),
            label: format!("{n} extra hardlinks counted once"),
            bytes: Some(0),
            confidence: Confidence::Measured,
            explanation: "Several names point to the same data. The data is counted only for the first name found."
                .into(),
            requires_admin: false,
            outside_scan: false,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wie_scanner::{ScanStats, Tree};
    use wie_volumes::VolumeInfo;

    fn vol() -> VolumeInfo {
        VolumeInfo {
            mount: "/".into(),
            label: "disk".into(),
            fs_type: "ext4".into(),
            total: 100,
            free: 50,
            available: 40,
            used: 50,
            removable: false,
            network: false,
        }
    }

    #[test]
    fn denied_detector_reports_count() {
        let tree = Tree::new("/".into());
        let stats = ScanStats { denied_dirs: 3, ..Default::default() };
        let v = vol();
        let ctx = DetectCtx { tree: &tree, stats: &stats, volume: &v, elevated: false };
        let items = Denied.detect(&ctx);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "denied");
        assert!(items[0].label.contains('3'));
        assert!(items[0].requires_admin);
    }

    #[test]
    fn no_items_when_nothing_to_explain() {
        let tree = Tree::new("/".into());
        let stats = ScanStats::default();
        let v = vol();
        let ctx = DetectCtx { tree: &tree, stats: &stats, volume: &v, elevated: true };
        assert!(detectors().iter().all(|d| d.detect(&ctx).is_empty()));
    }
}
