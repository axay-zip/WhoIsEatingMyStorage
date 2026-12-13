//! Reading the $MFT of an NTFS volume (Windows, administrator only).

use std::fs::File;
use std::io;
use std::os::windows::fs::FileExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, Prefix};
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{FSCTL_GET_NTFS_VOLUME_DATA, NTFS_VOLUME_DATA_BUFFER};

use super::build::{build_tree, store};
use super::parse::{apply_fixups, parse_record};
use super::NtfsError;
use crate::tree::Tree;
use crate::walk::ScanCounters;

/// Bytes read from the volume per request.
const CHUNK: u64 = 8 * 1024 * 1024;

/// `C:\` → `C`. `None` for anything that is not exactly a drive root.
pub fn drive_letter_root(root: &Path) -> Option<char> {
    let mut comps = root.components();
    let letter = match comps.next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(l) | Prefix::VerbatimDisk(l) => l as char,
            _ => return None,
        },
        _ => return None,
    };
    matches!(comps.next(), Some(Component::RootDir)).then_some(())?;
    comps.next().is_none().then_some(letter)
}

fn volume_data(vol: &File) -> io::Result<NTFS_VOLUME_DATA_BUFFER> {
    let mut data: NTFS_VOLUME_DATA_BUFFER = unsafe { std::mem::zeroed() };
    let mut returned = 0u32;
    // SAFETY: valid volume handle; output buffer is a NTFS_VOLUME_DATA_BUFFER of the size passed.
    let ok = unsafe {
        DeviceIoControl(
            vol.as_raw_handle() as _,
            FSCTL_GET_NTFS_VOLUME_DATA,
            std::ptr::null(),
            0,
            (&mut data as *mut NTFS_VOLUME_DATA_BUFFER).cast(),
            std::mem::size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(data) }
}

/// Scans an NTFS volume root by reading its file table directly.
pub fn scan_ntfs(root: &Path, counters: &ScanCounters, cancel: &AtomicBool) -> Result<Tree, NtfsError> {
    let letter = drive_letter_root(root).ok_or(NtfsError::NotVolumeRoot)?;
    let vol = File::open(format!(r"\\.\{letter}:")).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => NtfsError::NeedsAdmin,
        _ => NtfsError::Io(e),
    })?;
    let vd = volume_data(&vol).map_err(|_| NtfsError::NotNtfs)?;
    let cluster = u64::from(vd.BytesPerCluster);
    let rec_size = u64::from(vd.BytesPerFileRecordSegment);
    if cluster == 0 || rec_size == 0 || rec_size > 64 * 1024 {
        return Err(NtfsError::NotNtfs);
    }
    let total_records = vd.MftValidDataLength as u64 / rec_size;

    // Record 0 describes the $MFT itself: where its pieces are on disk.
    let mut rec0 = vec![0u8; rec_size as usize];
    vol.seek_read(&mut rec0, vd.MftStartLcn as u64 * cluster).map_err(NtfsError::Io)?;
    apply_fixups(&mut rec0).map_err(NtfsError::Parse)?;
    let mft = parse_record(&rec0, 0, true).map_err(NtfsError::Parse)?.ok_or(NtfsError::NotNtfs)?;
    let covered: u64 = mft.runs.iter().map(|r| r.clusters * cluster).sum();
    if mft.runs.is_empty() || covered < total_records * rec_size {
        // The $MFT continues in an extension record: rare; use the normal scanner.
        return Err(NtfsError::Unsupported("fragmented $MFT run list"));
    }

    *counters.current.lock().expect("poisoned") = root.to_path_buf();
    let mut records = Vec::with_capacity(total_records as usize);
    let mut next: u64 = 0;
    let chunk = (CHUNK / rec_size).max(1) * rec_size;
    let mut buf = vec![0u8; chunk as usize];
    'runs: for run in &mft.runs {
        let run_bytes = run.clusters * cluster;
        let Some(lcn) = run.lcn else {
            next += run_bytes / rec_size; // sparse part of the table: no records
            continue;
        };
        let mut done = 0;
        while done < run_bytes {
            if cancel.load(Ordering::Relaxed) {
                return Err(NtfsError::Cancelled);
            }
            let want = chunk.min(run_bytes - done) as usize;
            let read = vol.seek_read(&mut buf[..want], lcn * cluster + done).map_err(NtfsError::Io)?;
            if read == 0 {
                break;
            }
            for rec in buf[..read].chunks_exact_mut(rec_size as usize) {
                if next >= total_records {
                    break 'runs;
                }
                let number = next;
                next += 1;
                if apply_fixups(rec).is_err() {
                    counters.errors.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                match parse_record(rec, number, false) {
                    Ok(Some(r)) => store(&mut records, r),
                    Ok(None) | Err(_) => {} // unused or blank record
                }
            }
            done += read as u64;
        }
    }
    Ok(build_tree(&records, root.to_path_buf(), counters))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_drive_roots_qualify() {
        assert_eq!(drive_letter_root(Path::new(r"C:\")), Some('C'));
        assert_eq!(drive_letter_root(Path::new(r"d:\")), Some('D'));
        assert_eq!(drive_letter_root(Path::new(r"C:\Users")), None);
        assert_eq!(drive_letter_root(Path::new(r"\\server\share\")), None);
        assert_eq!(drive_letter_root(Path::new("C:")), None);
    }

    #[test]
    fn without_admin_it_fails_cleanly() {
        // Test runs unelevated: either NeedsAdmin, or (if elevated) a full scan.
        let r = scan_ntfs(Path::new(r"C:\"), &ScanCounters::default(), &AtomicBool::new(true));
        assert!(matches!(r, Err(NtfsError::NeedsAdmin) | Err(NtfsError::Cancelled)));
    }
}
