//! Windows detectors: shadow copies, NTFS metadata, system files, WinSxS.
//!
//! The `*_item` functions are pure and tested everywhere; the live data is
//! gathered only on Windows.

use crate::{Confidence, Detector, GhostItem, human};

/// Volume Shadow Copy storage (restore points, backups). Not visible to a
/// normal folder scan. Measuring it needs admin.
pub fn vss_item(used: Option<u64>, elevated: bool, inside_scan: bool) -> GhostItem {
    GhostItem {
        id: "vss".into(),
        label: match used {
            Some(b) => format!("Shadow copies / restore points: {}", human(b)),
            None => "Shadow copies / restore points".into(),
        },
        bytes: used.map(|b| b as i64),
        confidence: if used.is_some() { Confidence::Measured } else { Confidence::Unknown },
        explanation: if inside_scan {
            "Windows keeps older versions of changed blocks for System Restore and backups. This fast scan \
             read them inside System Volume Information, so they are already in the total. Manage them in \
             System Protection settings."
                .into()
        } else {
            "Windows keeps older versions of changed blocks for System Restore and backups. \
             Manage them in System Protection settings."
                .into()
        },
        requires_admin: used.is_none() && !elevated,
        outside_scan: !inside_scan,
    }
}

/// NTFS's own file table ($MFT). Hidden from folder listings.
pub fn ntfs_meta_item(mft_bytes: Option<u64>, elevated: bool) -> GhostItem {
    GhostItem {
        id: "ntfs_meta".into(),
        label: match mft_bytes {
            Some(b) => format!("NTFS file table ($MFT): {}", human(b)),
            None => "NTFS file table ($MFT)".into(),
        },
        bytes: mft_bytes.map(|b| b as i64),
        confidence: if mft_bytes.is_some() { Confidence::Measured } else { Confidence::Unknown },
        explanation: "NTFS stores a record for every file in a hidden table. It grows with the number of files \
            and does not shrink when they are deleted."
            .into(),
        requires_admin: mft_bytes.is_none() && !elevated,
        outside_scan: true,
    }
}

/// WinSxS is full of hardlinks into System32; the Phase 1 scanner counts
/// each link, so the Windows folder looks bigger than it is.
pub fn winsxs_item(winsxs_allocated: Option<u64>) -> Option<GhostItem> {
    let size = winsxs_allocated?;
    Some(GhostItem {
        id: "winsxs_links".into(),
        label: format!("WinSxS hardlinks may be counted twice (folder shows {})", human(size)),
        bytes: None,
        confidence: Confidence::Unknown,
        explanation: "Many files in Windows\\WinSxS are hardlinks to files in Windows\\System32. This scan counts \
            each link, so the scan total can be larger than the real usage. A later version reads link counts \
            directly from NTFS."
            .into(),
        requires_admin: false,
        outside_scan: false,
    })
}

/// hiberfil.sys / pagefile.sys / swapfile.sys at the drive root: in the scan,
/// but worth pointing out because they are often the biggest single files.
pub fn system_files_item(found: &[(String, u64)]) -> Option<GhostItem> {
    if found.is_empty() {
        return None;
    }
    let total: u64 = found.iter().map(|(_, b)| b).sum();
    let names: Vec<String> = found.iter().map(|(n, b)| format!("{n} {}", human(*b))).collect();
    Some(GhostItem {
        id: "system_files".into(),
        label: format!("Hibernation and page files: {}", human(total)),
        bytes: Some(total as i64),
        confidence: Confidence::Measured,
        explanation: format!(
            "{}. These are already in the scan. Hibernation can be turned off with `powercfg /hibernate off` \
             (admin); the page file size is set in System > Advanced > Performance.",
            names.join(", ")
        ),
        requires_admin: false,
        outside_scan: false,
    })
}

pub(crate) fn detectors() -> Vec<Box<dyn Detector>> {
    #[cfg(windows)]
    {
        vec![Box::new(live::WindowsDetector)]
    }
    #[cfg(not(windows))]
    {
        vec![]
    }
}

#[cfg(windows)]
mod live {
    use std::collections::HashMap;
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{FSCTL_GET_NTFS_VOLUME_DATA, NTFS_VOLUME_DATA_BUFFER};
    use wie_scanner::{NodeId, Tree};
    use wmi::{Variant, WMIConnection};

    use super::*;
    use crate::DetectCtx;

    pub struct WindowsDetector;

    impl Detector for WindowsDetector {
        fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem> {
            let letter = drive_letter(&ctx.volume.mount.to_string_lossy());
            let mut out = Vec::new();
            let fs = ctx.volume.fs_type.to_ascii_lowercase();
            if let Some(l) = &letter {
                // A file-table scan reads System Volume Information, where shadow copies live.
                let fast = ctx.tree.method() == wie_scanner::ScanMethod::NtfsMft;
                out.push(vss_item(shadow_storage_used(l), ctx.elevated, fast));
                if fs == "ntfs" {
                    out.push(ntfs_meta_item(mft_size(l), ctx.elevated));
                }
            }
            let tree = ctx.tree;
            let windows = child_ci(tree, tree.root(), "Windows");
            let winsxs = windows.and_then(|w| child_ci(tree, w, "WinSxS"));
            // Only the folder walk counts WinSxS hardlinks more than once.
            if tree.method() != wie_scanner::ScanMethod::NtfsMft {
                out.extend(winsxs_item(winsxs.map(|id| tree.node(id).allocated)));
            }
            let found: Vec<(String, u64)> = ["hiberfil.sys", "pagefile.sys", "swapfile.sys"]
                .iter()
                .filter_map(|n| child_ci(tree, tree.root(), n).map(|id| (n.to_string(), tree.node(id).allocated)))
                .filter(|(_, b)| *b > 0)
                .collect();
            out.extend(system_files_item(&found));
            out
        }
    }

    /// Case-insensitive child lookup (Windows names are case-insensitive).
    fn child_ci(tree: &Tree, parent: NodeId, name: &str) -> Option<NodeId> {
        tree.node(parent).children.iter().copied().find(|c| tree.node(*c).name.eq_ignore_ascii_case(name))
    }

    /// "C:\\" -> "C:".
    fn drive_letter(mount: &str) -> Option<String> {
        let b = mount.as_bytes();
        (b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic()).then(|| format!("{}:", b[0] as char))
    }

    /// Bytes used by shadow copies on the volume, via WMI. Needs admin.
    fn shadow_storage_used(letter: &str) -> Option<u64> {
        let con = WMIConnection::new().ok()?;
        let vols: Vec<HashMap<String, Variant>> = con
            .raw_query(format!("SELECT DeviceID FROM Win32_Volume WHERE DriveLetter = '{letter}'"))
            .ok()?;
        let device_id = match vols.first()?.get("DeviceID")? {
            Variant::String(s) => s.clone(),
            _ => return None,
        };
        let guid = volume_guid(&device_id)?;
        let rows: Vec<HashMap<String, Variant>> =
            con.raw_query("SELECT UsedSpace, Volume FROM Win32_ShadowStorage").ok()?;
        let mut total = None;
        for r in rows {
            let vol = match r.get("Volume") {
                Some(Variant::String(s)) => s.clone(),
                _ => continue,
            };
            if volume_guid(&vol).as_deref() != Some(guid.as_str()) {
                continue;
            }
            let used = match r.get("UsedSpace") {
                Some(Variant::UI8(n)) => *n,
                Some(Variant::I8(n)) => *n as u64,
                Some(Variant::String(s)) => s.parse().ok()?,
                _ => continue,
            };
            *total.get_or_insert(0) += used;
        }
        // Non-admin queries return no rows; that is "unknown", not zero.
        total
    }

    /// Extracts "{guid}" from a volume DeviceID or a WMI reference string.
    fn volume_guid(s: &str) -> Option<String> {
        let start = s.find("Volume{")? + "Volume".len();
        let end = s[start..].find('}')? + start + 1;
        Some(s[start..end].to_ascii_lowercase())
    }

    /// Size of $MFT from FSCTL_GET_NTFS_VOLUME_DATA. Usually needs admin.
    fn mft_size(letter: &str) -> Option<u64> {
        let path: Vec<u16> = std::ffi::OsStr::new(&format!("\\\\.\\{letter}"))
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: valid NUL-terminated path; null security attributes and template are allowed.
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut data: NTFS_VOLUME_DATA_BUFFER = unsafe { std::mem::zeroed() };
        let mut returned = 0u32;
        // SAFETY: `h` is a valid handle; the out buffer has the size passed.
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_GET_NTFS_VOLUME_DATA,
                std::ptr::null(),
                0,
                (&mut data as *mut NTFS_VOLUME_DATA_BUFFER).cast(),
                std::mem::size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        unsafe { CloseHandle(h) };
        (ok != 0 && data.MftValidDataLength > 0).then_some(data.MftValidDataLength as u64)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_drive_letter_and_guid() {
            assert_eq!(drive_letter("C:\\").as_deref(), Some("C:"));
            assert_eq!(drive_letter("/mnt"), None);
            let reference = r#"Win32_Volume.DeviceID="\\\\?\\Volume{AbC-1}\\""#;
            assert_eq!(volume_guid(reference).as_deref(), Some("{abc-1}"));
            assert_eq!(volume_guid(r"\\?\Volume{abc-1}\").as_deref(), Some("{abc-1}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vss_item_requires_admin_when_not_elevated() {
        let i = vss_item(None, false, false);
        assert!(i.requires_admin);
        assert_eq!(i.confidence, Confidence::Unknown);
        assert_eq!(vss_item(Some(10), false, false).bytes, Some(10));
        assert!(vss_item(Some(10), true, false).outside_scan);
        assert!(!vss_item(Some(10), true, true).outside_scan, "inside a file-table scan");
    }

    #[test]
    fn ntfs_meta_measured_when_known() {
        let i = ntfs_meta_item(Some(1 << 20), true);
        assert_eq!(i.bytes, Some(1 << 20));
        assert!(!i.requires_admin);
        assert!(i.outside_scan);
    }

    #[test]
    fn winsxs_item_only_when_present() {
        assert!(winsxs_item(None).is_none());
        let i = winsxs_item(Some(8 << 30)).unwrap();
        assert!(!i.outside_scan);
    }

    #[test]
    fn system_files_sum() {
        let i = system_files_item(&[("hiberfil.sys".into(), 100), ("pagefile.sys".into(), 50)]).unwrap();
        assert_eq!(i.bytes, Some(150));
        assert!(system_files_item(&[]).is_none());
    }
}
