//! `wie-volumes`: lists mounted volumes and reports how full they are.
//!
//! Mount points come from `sysinfo`; the numbers come straight from the OS
//! (`statvfs` / `GetDiskFreeSpaceExW`) so that "free" includes space reserved
//! for root, which Ghost Space needs to explain.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// One mounted volume.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    pub mount: PathBuf,
    pub label: String,
    pub fs_type: String,
    pub total: u64,
    /// Free bytes including blocks reserved for root.
    pub free: u64,
    /// Free bytes this user may actually use.
    pub available: u64,
    /// `total - free`: what the OS reports as used.
    pub used: u64,
    pub removable: bool,
    pub network: bool,
}

/// Linux pseudo/virtual filesystems that hold no user data.
const PSEUDO_FS: &[&str] = &[
    "proc", "sysfs", "tmpfs", "devtmpfs", "devpts", "overlay", "squashfs", "cgroup", "cgroup2",
    "securityfs", "debugfs", "tracefs", "pstore", "bpf", "autofs", "mqueue", "hugetlbfs",
    "configfs", "fusectl", "efivarfs", "binfmt_misc", "nsfs", "ramfs", "rpc_pipefs",
];

/// Network filesystems: scanning them is slow, so the UI marks them.
const NETWORK_FS: &[&str] = &["nfs", "nfs4", "cifs", "smbfs", "smb3", "9p", "fuse.sshfs", "afpfs", "webdav"];

/// All real volumes, largest first.
pub fn list_volumes() -> Vec<VolumeInfo> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out: Vec<VolumeInfo> = Vec::new();
    for d in disks.iter() {
        let fs_type = d.file_system().to_string_lossy().to_string();
        if PSEUDO_FS.contains(&fs_type.as_str()) {
            continue;
        }
        let mount = d.mount_point().to_path_buf();
        if cfg!(target_os = "macos") && is_macos_system_mount(&mount) {
            continue;
        }
        if out.iter().any(|v| v.mount == mount) {
            continue; // bind mounts and snap loops can repeat a mount point
        }
        let (total, free, available) =
            usage(&mount).unwrap_or((d.total_space(), d.available_space(), d.available_space()));
        if total == 0 {
            continue;
        }
        out.push(VolumeInfo {
            label: d.name().to_string_lossy().to_string(),
            network: NETWORK_FS.contains(&fs_type.as_str()),
            fs_type,
            total,
            free,
            available,
            used: total.saturating_sub(free),
            removable: d.is_removable(),
            mount,
        });
    }
    out.sort_by(|a, b| b.total.cmp(&a.total));
    out
}

/// macOS: volumes under `/System/Volumes` (Data, VM, Preboot, Update …)
/// belong to the startup disk. The Data volume's folders are already reached
/// from `/` through firmlinks, so listing it again would show the same drive
/// twice. Pure so it can be tested on every OS.
pub fn is_macos_system_mount(mount: &Path) -> bool {
    let base = Path::new("/System/Volumes");
    mount.starts_with(base) && mount != base
}

/// `(total, free, available)` bytes for the volume holding `path`.
pub fn usage(path: &Path) -> io::Result<(u64, u64, u64)> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let c = CString::new(path.as_os_str().as_bytes())
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        // SAFETY: `c` is a valid NUL-terminated string; `s` is a valid out struct.
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let unit = s.f_frsize as u64;
        Ok((s.f_blocks as u64 * unit, s.f_bfree as u64 * unit, s.f_bavail as u64 * unit))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let w: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        // SAFETY: `w` is NUL-terminated; out pointers are valid.
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((total, free, avail))
    }
}

/// The longest mount point in `mounts` that contains `path`.
/// Pure so it can be tested with made-up mount lists.
pub fn longest_mount_prefix(mounts: &[PathBuf], path: &Path) -> Option<PathBuf> {
    mounts
        .iter()
        .filter(|m| path.starts_with(m))
        .max_by_key(|m| m.components().count())
        .cloned()
}

/// Mount point of the volume that holds `path`.
pub fn volume_root_of(path: &Path) -> Option<PathBuf> {
    let mounts: Vec<PathBuf> = list_volumes().into_iter().map(|v| v.mount).collect();
    longest_mount_prefix(&mounts, path)
}

/// True when `path` is itself a mount point (only then is Ghost Space meaningful).
pub fn is_volume_root(path: &Path) -> bool {
    volume_root_of(path).is_some_and(|m| same_path(&m, path))
}

/// Compares paths ignoring a trailing separator and, on Windows, letter case.
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().trim_end_matches(['/', '\\']).to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

/// Finds the [`VolumeInfo`] for the volume that holds `path`.
pub fn volume_for(path: &Path) -> Option<VolumeInfo> {
    let vols = list_volumes();
    let mounts: Vec<PathBuf> = vols.iter().map(|v| v.mount.clone()).collect();
    let m = longest_mount_prefix(&mounts, path)?;
    vols.into_iter().find(|v| v.mount == m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_of_temp_dir_is_sane() {
        let (total, free, available) = usage(&std::env::temp_dir()).unwrap();
        assert!(total > 0);
        assert!(total >= free);
        assert!(free >= available);
    }

    #[test]
    fn macos_system_mounts_are_recognised() {
        assert!(is_macos_system_mount(Path::new("/System/Volumes/Data")));
        assert!(is_macos_system_mount(Path::new("/System/Volumes/VM")));
        assert!(!is_macos_system_mount(Path::new("/")));
        assert!(!is_macos_system_mount(Path::new("/System/Volumes")));
        assert!(!is_macos_system_mount(Path::new("/Volumes/External")));
    }

    #[test]
    fn volume_root_of_nested_path() {
        let mounts = vec![PathBuf::from("/"), PathBuf::from("/home"), PathBuf::from("/home/x")];
        assert_eq!(longest_mount_prefix(&mounts, Path::new("/home/x/y")), Some(PathBuf::from("/home/x")));
        assert_eq!(longest_mount_prefix(&mounts, Path::new("/var")), Some(PathBuf::from("/")));
    }

    #[test]
    fn list_volumes_not_empty() {
        let v = list_volumes();
        assert!(!v.is_empty());
        assert!(v.iter().all(|x| x.used <= x.total));
    }

    #[test]
    fn temp_dir_is_not_a_volume_root() {
        assert!(!is_volume_root(&std::env::temp_dir()));
    }
}
