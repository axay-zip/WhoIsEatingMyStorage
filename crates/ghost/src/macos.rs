//! macOS detectors: APFS local snapshots and sibling volumes in the same
//! APFS container. (Not yet tested on a Mac — see the README checklist.)

use crate::{Confidence, Detector, GhostItem, human};

/// Snapshot names from `tmutil listlocalsnapshots /` output.
pub fn parse_tmutil_snapshots(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("com.apple."))
        .map(str::to_string)
        .collect()
}

/// APFS local snapshots keep deleted data alive until they expire.
pub fn snapshots_item(names: &[String]) -> Option<GhostItem> {
    if names.is_empty() {
        return None;
    }
    Some(GhostItem {
        id: "apfs_snapshots".into(),
        label: format!("{} local Time Machine / APFS snapshots", names.len()),
        bytes: None,
        confidence: Confidence::Unknown,
        explanation: "Snapshots keep the blocks of deleted and changed files until macOS removes them \
            (usually within 24 hours, or sooner when space runs low). List them with \
            `tmutil listlocalsnapshots /`."
            .into(),
        requires_admin: false,
        outside_scan: true,
    })
}

/// Other volumes in the APFS container that holds `mount`, as (name, bytes).
/// Parses `diskutil apfs list -plist`. Returns an empty list when the
/// container cannot be identified.
pub fn parse_apfs_siblings(plist_bytes: &[u8], mount: &str) -> Vec<(String, u64)> {
    let Ok(root) = plist::Value::from_reader(std::io::Cursor::new(plist_bytes)) else {
        return vec![];
    };
    let containers = root
        .as_dictionary()
        .and_then(|d| d.get("Containers"))
        .and_then(|c| c.as_array())
        .cloned()
        .unwrap_or_default();
    for c in containers {
        let vols = c
            .as_dictionary()
            .and_then(|d| d.get("APFSVolumes"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let is_ours = |v: &plist::Value| {
            v.as_dictionary().and_then(|d| d.get("MountPoint")).and_then(|m| m.as_string()) == Some(mount)
        };
        if !vols.iter().any(is_ours) {
            continue;
        }
        return vols
            .iter()
            .filter(|v| !is_ours(v))
            .filter_map(|v| {
                let d = v.as_dictionary()?;
                let name = d.get("Name")?.as_string()?.to_string();
                let used = d.get("CapacityInUse")?.as_unsigned_integer()?;
                Some((name, used))
            })
            .collect();
    }
    vec![]
}

/// Space used by the other volumes of the same container (Preboot, VM,
/// Recovery, the read-only System volume ...).
pub fn apfs_siblings_item(siblings: &[(String, u64)]) -> Option<GhostItem> {
    if siblings.is_empty() {
        return None;
    }
    let total: u64 = siblings.iter().map(|(_, b)| b).sum();
    let parts: Vec<String> = siblings.iter().map(|(n, b)| format!("{n} {}", human(*b))).collect();
    Some(GhostItem {
        id: "apfs_siblings".into(),
        label: format!("Other APFS volumes sharing this disk: {}", human(total)),
        bytes: Some(total as i64),
        confidence: Confidence::Measured,
        explanation: format!(
            "APFS volumes in one container share free space. {}. Depending on how macOS reports usage, some of this may \
             already be included in this volume's figure.",
            parts.join(", ")
        ),
        requires_admin: false,
        outside_scan: true,
    })
}

pub(crate) fn detectors() -> Vec<Box<dyn Detector>> {
    #[cfg(target_os = "macos")]
    {
        vec![Box::new(live::MacDetector)]
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![]
    }
}

#[cfg(target_os = "macos")]
mod live {
    use std::process::Command;

    use super::*;
    use crate::DetectCtx;

    pub struct MacDetector;

    /// Runs a system tool with fixed arguments (no shell) and returns stdout.
    fn run(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
        let out = Command::new(cmd).args(args).output().ok()?;
        out.status.success().then_some(out.stdout)
    }

    impl Detector for MacDetector {
        fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
            let mut out = Vec::new();
            let mount = ctx.volume.mount.to_string_lossy().to_string();
            if let Some(o) = run("/usr/bin/tmutil", &["listlocalsnapshots", &mount]) {
                out.extend(snapshots_item(&parse_tmutil_snapshots(&String::from_utf8_lossy(&o))));
            }
            if let Some(o) = run("/usr/sbin/diskutil", &["apfs", "list", "-plist"]) {
                out.extend(apfs_siblings_item(&parse_apfs_siblings(&o, &mount)));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TMUTIL: &str = include_str!("../tests/fixtures/tmutil.txt");
    const APFS: &[u8] = include_bytes!("../tests/fixtures/diskutil_apfs_list.plist");

    #[test]
    fn parse_tmutil_three_snapshots() {
        assert_eq!(parse_tmutil_snapshots(TMUTIL).len(), 3);
        assert!(snapshots_item(&[]).is_none());
    }

    #[test]
    fn parse_apfs_siblings_excludes_data_volume() {
        let s = parse_apfs_siblings(APFS, "/System/Volumes/Data");
        let names: Vec<&str> = s.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["Example HD", "Preboot", "VM"]);
        assert_eq!(apfs_siblings_item(&s).unwrap().bytes, Some(11_000_000_000 + 7_000_000_000 + 2_000_000_000));
    }

    #[test]
    fn parse_apfs_siblings_garbage_is_empty() {
        assert!(parse_apfs_siblings(b"not a plist", "/").is_empty());
    }
}
