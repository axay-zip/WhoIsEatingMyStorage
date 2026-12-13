//! Fast NTFS scanning by reading the volume's file table ($MFT) directly.
//!
//! Much faster than listing every folder, and it sees folders the normal
//! walk cannot open and counts hardlinks once. Needs administrator rights
//! and works only on the root of an NTFS volume; [`crate::scan_auto`]
//! falls back to the normal walker otherwise.

pub mod build;
pub mod parse;
#[cfg(windows)]
pub mod windows;

use std::fmt;

#[derive(Debug)]
pub enum NtfsError {
    NotVolumeRoot,
    NeedsAdmin,
    NotNtfs,
    Unsupported(&'static str),
    Cancelled,
    Io(std::io::Error),
    Parse(parse::ParseError),
}

impl fmt::Display for NtfsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NtfsError::NotVolumeRoot => write!(f, "fast scan works only on a whole drive"),
            NtfsError::NeedsAdmin => write!(f, "fast scan needs administrator rights"),
            NtfsError::NotNtfs => write!(f, "drive is not NTFS"),
            NtfsError::Unsupported(why) => write!(f, "fast scan not supported here: {why}"),
            NtfsError::Cancelled => write!(f, "scan cancelled"),
            NtfsError::Io(e) => write!(f, "could not read the drive: {e}"),
            NtfsError::Parse(e) => write!(f, "could not read the file table: {e}"),
        }
    }
}
