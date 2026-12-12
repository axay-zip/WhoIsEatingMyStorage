//! Linux detectors: blocks reserved for root, and deleted files that a
//! running program still holds open.

use std::path::PathBuf;

use crate::{Confidence, Detector, GhostItem, human};

/// ext2/3/4 reserve a share of blocks for root (5% by default). They count
/// as "used" for normal users but hold no files.
pub fn reserved_item(free: u64, available: u64) -> Option<GhostItem> {
    let reserved = free.saturating_sub(available);
    if reserved == 0 {
        return None;
    }
    Some(GhostItem {
        id: "reserved".into(),
        label: format!("Reserved for root: {}", human(reserved)),
        bytes: Some(reserved as i64),
        confidence: Confidence::Measured,
        explanation: "The filesystem keeps these blocks for the root user so the system can keep working \
            when the disk is full. On a data-only ext4 disk it can be lowered with `tune2fs -m`."
            .into(),
        requires_admin: false,
        // Reserved blocks are free (`total - free` excludes them), so they do
        // not explain the used-vs-scanned gap. Shown for information.
        outside_scan: false,
    })
}

/// `/proc/<pid>/fd/<n>` link target of a deleted file ends with " (deleted)".
pub fn parse_deleted_link(target: &str) -> Option<PathBuf> {
    target.strip_suffix(" (deleted)").filter(|p| p.starts_with('/')).map(PathBuf::from)
}

/// Deleted files still held open: their space is freed only when the
/// program closes them.
pub fn deleted_open_item(bytes: u64, files: usize, elevated: bool) -> Option<GhostItem> {
    if files == 0 && elevated {
        return None;
    }
    Some(GhostItem {
        id: "deleted_open".into(),
        label: if files == 0 {
            "Deleted files still open (other users' programs not checked)".into()
        } else {
            format!("{files} deleted files still open: {}", human(bytes))
        },
        bytes: (files > 0).then_some(bytes as i64),
        confidence: if files > 0 { Confidence::Measured } else { Confidence::Unknown },
        explanation: "A program still has these files open, so their space is not freed yet. Restarting the \
            program frees it. Find them with `lsof +L1`."
            .into(),
        requires_admin: !elevated,
        outside_scan: true,
    })
}

pub(crate) fn detectors() -> Vec<Box<dyn Detector>> {
    #[cfg(target_os = "linux")]
    {
        vec![Box::new(live::LinuxDetector)]
    }
    #[cfg(not(target_os = "linux"))]
    {
        vec![]
    }
}

#[cfg(target_os = "linux")]
mod live {
    use std::collections::HashSet;
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    use super::*;
    use crate::DetectCtx;

    pub struct LinuxDetector;

    impl Detector for LinuxDetector {
        fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
            let mut out = Vec::new();
            out.extend(reserved_item(ctx.volume.free, ctx.volume.available));
            if let Ok(meta) = fs::metadata(&ctx.volume.mount) {
                let (bytes, files) = deleted_open_on(meta.dev());
                out.extend(deleted_open_item(bytes, files, ctx.elevated));
            }
            out
        }
    }

    /// Sums deleted-but-open files on device `dev`, visiting every
    /// `/proc/<pid>/fd` we are allowed to read. Each inode is counted once.
    fn deleted_open_on(dev: u64) -> (u64, usize) {
        let mut seen = HashSet::new();
        let mut bytes = 0;
        let Ok(procs) = fs::read_dir("/proc") else { return (0, 0) };
        for p in procs.flatten() {
            let Ok(fds) = fs::read_dir(p.path().join("fd")) else { continue };
            for fd in fds.flatten() {
                let Ok(target) = fs::read_link(fd.path()) else { continue };
                if parse_deleted_link(&target.to_string_lossy()).is_none() {
                    continue;
                }
                // metadata() follows the fd link to the (deleted) inode.
                let Ok(m) = fs::metadata(fd.path()) else { continue };
                if m.dev() == dev && m.nlink() == 0 && seen.insert(m.ino()) {
                    bytes += m.blocks() * 512;
                }
            }
        }
        (bytes, seen.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_item_bytes() {
        assert_eq!(reserved_item(100, 60).unwrap().bytes, Some(40));
        assert!(reserved_item(100, 100).is_none());
    }

    #[test]
    fn parse_deleted_link_strips_suffix() {
        assert_eq!(parse_deleted_link("/tmp/big.log (deleted)"), Some(PathBuf::from("/tmp/big.log")));
        assert_eq!(parse_deleted_link("/tmp/alive.log"), None);
        assert_eq!(parse_deleted_link("socket:[123] (deleted)"), None);
    }

    #[test]
    fn deleted_open_unknown_when_not_root() {
        let i = deleted_open_item(0, 0, false).unwrap();
        assert_eq!(i.bytes, None);
        assert!(i.requires_admin);
        assert!(deleted_open_item(0, 0, true).is_none());
        assert_eq!(deleted_open_item(4096, 1, true).unwrap().bytes, Some(4096));
    }
}
