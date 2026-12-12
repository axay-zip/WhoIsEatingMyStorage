//! Per-OS size helpers: on-disk (allocated) size, cluster size and cloud
//! placeholder detection. Nothing here opens or reads file contents.

use std::fs::Metadata;
use std::path::Path;

/// Windows `FILE_ATTRIBUTE_*` bits that mark data which is not on the disk
/// (cloud "online-only" files). Values from the Windows SDK `winnt.h`.
const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
/// Compressed and sparse files are the only ones whose on-disk size is not
/// simply the length rounded up to a cluster.
#[cfg(windows)]
const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;
#[cfg(windows)]
const FILE_ATTRIBUTE_COMPRESSED: u32 = 0x0000_0800;

/// macOS `SF_DATALESS` (sys/stat.h): the file's data lives in iCloud only.
#[cfg(target_os = "macos")]
const SF_DATALESS: u32 = 0x4000_0000;

/// True when the given Windows attribute bits mark a cloud placeholder.
/// Pure so it can be tested on every OS.
pub fn is_cloud_placeholder_attrs(win_attrs: u32) -> bool {
    win_attrs
        & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE)
        != 0
}

/// True when the file's data is stored only in the cloud.
pub fn is_cloud_placeholder(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        is_cloud_placeholder_attrs(meta.file_attributes())
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        meta.st_flags() & SF_DATALESS != 0
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = meta;
        false
    }
}

/// Rounds `n` up to a multiple of `unit` (unit 0 or 1 = no rounding).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn round_up(n: u64, unit: u64) -> u64 {
    if unit <= 1 { n } else { n.div_ceil(unit) * unit }
}

/// Space the file takes on disk.
///
/// * Unix: `st_blocks * 512` — exact, handles sparse files and APFS/Btrfs.
/// * Windows: length rounded up to the cluster size, except for compressed or
///   sparse files where `GetCompressedFileSizeW` is asked (it reads metadata
///   only). Cloud placeholders count as 0.
pub fn allocated_size(meta: &Metadata, path: &Path, cluster: u64) -> u64 {
    if is_cloud_placeholder(meta) {
        return 0;
    }
    #[cfg(unix)]
    {
        let _ = (path, cluster);
        use std::os::unix::fs::MetadataExt;
        meta.blocks() * 512
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let attrs = meta.file_attributes();
        if attrs & (FILE_ATTRIBUTE_SPARSE_FILE | FILE_ATTRIBUTE_COMPRESSED) != 0 {
            if let Some(n) = win::compressed_size(path) {
                return round_up(n, cluster);
            }
        }
        round_up(meta.len(), cluster)
    }
}

/// Allocation unit of the volume that holds `root`, in bytes.
/// Unix returns 512 because `st_blocks` is already in 512-byte units.
pub fn cluster_size(root: &Path) -> u64 {
    #[cfg(windows)]
    {
        win::cluster_size(root).unwrap_or(4096)
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        512
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Storage::FileSystem::{
        GetCompressedFileSizeW, GetDiskFreeSpaceW, GetVolumePathNameW, INVALID_FILE_SIZE,
    };

    /// NUL-terminated UTF-16 for Win32 `W` functions.
    pub fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn compressed_size(path: &Path) -> Option<u64> {
        let w = wide(path);
        let mut high: u32 = 0;
        // SAFETY: `w` is NUL-terminated and outlives the call; `high` is a valid out pointer.
        let low = unsafe { GetCompressedFileSizeW(w.as_ptr(), &mut high) };
        if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != 0 {
            return None;
        }
        Some((u64::from(high) << 32) | u64::from(low))
    }

    pub fn cluster_size(root: &Path) -> Option<u64> {
        let w = wide(root);
        let mut vol = [0u16; 512];
        // SAFETY: buffers are valid for the lengths passed.
        let ok = unsafe { GetVolumePathNameW(w.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) };
        if ok == 0 {
            return None;
        }
        let (mut spc, mut bps, mut free, mut total) = (0u32, 0u32, 0u32, 0u32);
        // SAFETY: `vol` is NUL-terminated by GetVolumePathNameW; out pointers are valid.
        let ok = unsafe { GetDiskFreeSpaceW(vol.as_ptr(), &mut spc, &mut bps, &mut free, &mut total) };
        (ok != 0).then(|| u64::from(spc) * u64::from(bps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_cloud_attributes() {
        assert!(is_cloud_placeholder_attrs(0x0040_0000));
        assert!(is_cloud_placeholder_attrs(0x0004_0000));
        assert!(is_cloud_placeholder_attrs(0x1000));
        assert!(!is_cloud_placeholder_attrs(0x20)); // ARCHIVE
    }

    #[test]
    fn round_up_to_unit() {
        assert_eq!(round_up(1, 4096), 4096);
        assert_eq!(round_up(4096, 4096), 4096);
        assert_eq!(round_up(0, 4096), 0);
        assert_eq!(round_up(7, 1), 7);
    }
}
