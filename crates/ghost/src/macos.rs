//! macOS detectors: APFS local snapshots and sibling volumes in the same
//! APFS container.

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

/// Where a mounted volume lives in APFS, from `diskutil info -plist <mount>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApfsLocation {
    /// The container, e.g. `disk5`.
    pub container: String,
    /// The mounted device, e.g. `disk5s5`, or `disk5s1s1` for the startup
    /// disk's sealed system snapshot.
    pub device: String,
}

/// Parses `diskutil info -plist <mount>`. `None` when the volume is not APFS.
pub fn parse_diskutil_info(plist_bytes: &[u8]) -> Option<ApfsLocation> {
    let root = plist::Value::from_reader(std::io::Cursor::new(plist_bytes)).ok()?;
    let d = root.as_dictionary()?;
    Some(ApfsLocation {
        container: d.get("APFSContainerReference")?.as_string()?.to_string(),
        device: d.get("DeviceIdentifier")?.as_string()?.to_string(),
    })
}

/// True when `device` is `volume` itself or a snapshot of it
/// (`disk5s1s1` is a snapshot of `disk5s1`; `disk5s10` is not).
fn is_same_volume(device: &str, volume: &str) -> bool {
    device == volume || device.strip_prefix(volume).is_some_and(|rest| rest.starts_with('s'))
}

/// Other volumes in the APFS container of the scanned volume, as (name, bytes).
/// Parses `diskutil apfs list -plist`.
///
/// Left out: the scanned volume itself, and the startup disk's System and
/// Data volumes, whose files a scan of `/` reaches through firmlinks.
/// Returns an empty list when the container is not found.
pub fn parse_apfs_siblings(plist_bytes: &[u8], at: &ApfsLocation) -> Vec<(String, u64)> {
    let Ok(root) = plist::Value::from_reader(std::io::Cursor::new(plist_bytes)) else {
        return vec![];
    };
    let Some(containers) = root.as_dictionary().and_then(|d| d.get("Containers")).and_then(|c| c.as_array())
    else {
        return vec![];
    };
    let Some(ours) = containers.iter().filter_map(|c| c.as_dictionary()).find(|c| {
        c.get("ContainerReference").and_then(|r| r.as_string()) == Some(at.container.as_str())
    }) else {
        return vec![];
    };
    let Some(volumes) = ours.get("Volumes").and_then(|v| v.as_array()) else {
        return vec![];
    };
    volumes
        .iter()
        .filter_map(|v| {
            let d = v.as_dictionary()?;
            let device = d.get("DeviceIdentifier")?.as_string()?;
            if is_same_volume(&at.device, device) {
                return None;
            }
            let roles = d.get("Roles").and_then(|r| r.as_array()).map(Vec::as_slice).unwrap_or_default();
            if roles.iter().any(|r| matches!(r.as_string(), Some("System" | "Data"))) {
                return None;
            }
            let name = d.get("Name")?.as_string()?.to_string();
            let used = d.get("CapacityInUse")?.as_unsigned_integer()?;
            Some((name, used))
        })
        .collect()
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
            let at = run("/usr/sbin/diskutil", &["info", "-plist", &mount]).and_then(|o| parse_diskutil_info(&o));
            if let (Some(at), Some(o)) = (at, run("/usr/sbin/diskutil", &["apfs", "list", "-plist"])) {
                out.extend(apfs_siblings_item(&parse_apfs_siblings(&o, &at)));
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
    const INFO: &[u8] = include_bytes!("../tests/fixtures/diskutil_info.plist");

    fn at(container: &str, device: &str) -> ApfsLocation {
        ApfsLocation { container: container.into(), device: device.into() }
    }

    #[test]
    fn parse_tmutil_three_snapshots() {
        assert_eq!(parse_tmutil_snapshots(TMUTIL).len(), 3);
        assert!(snapshots_item(&[]).is_none());
    }

    #[test]
    fn parse_diskutil_info_reads_container_and_device() {
        assert_eq!(parse_diskutil_info(INFO), Some(at("disk7", "disk7s1s1")));
        assert_eq!(parse_diskutil_info(b"not a plist"), None);
    }

    #[test]
    fn startup_disk_siblings_leave_out_system_and_data() {
        let s = parse_apfs_siblings(APFS, &parse_diskutil_info(INFO).unwrap());
        let names: Vec<&str> = s.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["Preboot", "Recovery", "VM"]);
        assert_eq!(apfs_siblings_item(&s).unwrap().bytes, Some(7_000_000_000 + 1_000_000_000 + 2_000_000_000));
    }

    #[test]
    fn other_disk_siblings_leave_out_only_the_scanned_volume() {
        let s = parse_apfs_siblings(APFS, &at("disk9", "disk9s1"));
        assert_eq!(s, vec![("Other Backup".to_string(), 5_000_000_000)]);
    }

    #[test]
    fn unknown_container_or_garbage_is_empty() {
        assert!(parse_apfs_siblings(APFS, &at("disk42", "disk42s1")).is_empty());
        assert!(parse_apfs_siblings(b"not a plist", &at("disk7", "disk7s1")).is_empty());
    }

    #[test]
    fn snapshot_belongs_to_its_volume_only() {
        assert!(is_same_volume("disk5s1s1", "disk5s1"));
        assert!(is_same_volume("disk5s1", "disk5s1"));
        assert!(!is_same_volume("disk5s10", "disk5s1"));
        assert!(!is_same_volume("disk5s1", "disk5s10"));
    }
}
