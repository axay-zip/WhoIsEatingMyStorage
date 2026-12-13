//! Parsing NTFS file records ($MFT entries). Pure code: no I/O, so it is
//! tested on every OS with hand-built records.
//!
//! Layout references: the NTFS on-disk format as documented by the Linux
//! kernel / ntfs-3g projects and Microsoft's public structure definitions
//! (FILE_RECORD_SEGMENT_HEADER, ATTRIBUTE_RECORD_HEADER, FILE_NAME,
//! STANDARD_INFORMATION). No code was copied from those projects.

use std::fmt;

pub const ATTR_STANDARD_INFORMATION: u32 = 0x10;
pub const ATTR_FILE_NAME: u32 = 0x30;
pub const ATTR_DATA: u32 = 0x80;
pub const ATTR_REPARSE_POINT: u32 = 0xC0;
const ATTR_END: u32 = 0xFFFF_FFFF;

/// Record header flags.
const FLAG_IN_USE: u16 = 0x0001;
const FLAG_DIRECTORY: u16 = 0x0002;
/// Attribute header flags.
const ATTR_FLAG_COMPRESSED: u16 = 0x0001;
const ATTR_FLAG_SPARSE: u16 = 0x8000;
/// FILE_NAME namespaces: 0 POSIX, 1 Win32, 2 DOS (8.3 short name only), 3 Win32 + DOS.
const NAMESPACE_DOS: u8 = 2;
/// Fix-ups protect the last two bytes of every 512-byte block of a record.
const FIXUP_STRIDE: usize = 512;
/// Low 48 bits of a file reference are the record number.
const REF_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    BadSignature,
    BadFixup,
    Truncated,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::BadSignature => write!(f, "not a FILE record"),
            ParseError::BadFixup => write!(f, "record failed its update-sequence check"),
            ParseError::Truncated => write!(f, "record is truncated"),
        }
    }
}

/// One name of a file: its parent folder's record number and the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub parent: u64,
    pub name: Box<str>,
}

/// A contiguous run of clusters of a non-resident attribute. `lcn` is
/// `None` for sparse runs (no clusters on disk).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub lcn: Option<u64>,
    pub clusters: u64,
}

/// What the scanner needs from one file record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MftRecord {
    pub number: u64,
    /// Record number of the base record, or `None` if this is a base record.
    pub base: Option<u64>,
    pub is_dir: bool,
    pub links: Vec<Link>,
    /// Size of the unnamed data stream (content size).
    pub logical: Option<u64>,
    /// Space it takes on disk (0 for data stored inside the record).
    pub allocated: Option<u64>,
    /// Last-modified time, Unix seconds.
    pub modified: Option<i64>,
    /// Windows file attributes from $STANDARD_INFORMATION.
    pub attributes: Option<u32>,
    pub reparse_tag: Option<u32>,
    /// Cluster runs of the unnamed $DATA stream (only collected on request).
    pub runs: Vec<Run>,
}

fn u16_at(b: &[u8], o: usize) -> Result<u16, ParseError> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or(ParseError::Truncated)
}
fn u32_at(b: &[u8], o: usize) -> Result<u32, ParseError> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or(ParseError::Truncated)
}
fn u64_at(b: &[u8], o: usize) -> Result<u64, ParseError> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap())).ok_or(ParseError::Truncated)
}

/// FILETIME (100 ns ticks since 1601) to Unix seconds.
pub fn filetime_to_unix(ft: u64) -> i64 {
    (ft / 10_000_000) as i64 - 11_644_473_600
}

/// Checks and undoes the update-sequence fix-ups of a record in place.
pub fn apply_fixups(buf: &mut [u8]) -> Result<(), ParseError> {
    let usa_ofs = u16_at(buf, 4)? as usize;
    let usa_count = u16_at(buf, 6)? as usize;
    if usa_count == 0 {
        return Err(ParseError::BadFixup);
    }
    let usn = u16_at(buf, usa_ofs)?;
    for i in 1..usa_count {
        let pos = i * FIXUP_STRIDE - 2;
        if pos + 2 > buf.len() {
            break; // record smaller than the array claims: ignore the rest
        }
        if u16_at(buf, pos)? != usn {
            return Err(ParseError::BadFixup);
        }
        let fix = u16_at(buf, usa_ofs + 2 * i)?;
        buf[pos..pos + 2].copy_from_slice(&fix.to_le_bytes());
    }
    Ok(())
}

/// Decodes an NTFS run list (mapping pairs).
pub fn decode_runs(data: &[u8]) -> Result<Vec<Run>, ParseError> {
    let mut runs = Vec::new();
    let mut i = 0;
    let mut lcn: i64 = 0;
    while i < data.len() && data[i] != 0 {
        let header = data[i];
        let len_size = (header & 0x0F) as usize;
        let off_size = (header >> 4) as usize;
        i += 1;
        if len_size == 0 || len_size > 8 || off_size > 8 || i + len_size + off_size > data.len() {
            return Err(ParseError::Truncated);
        }
        let mut clusters: u64 = 0;
        for k in 0..len_size {
            clusters |= u64::from(data[i + k]) << (8 * k);
        }
        i += len_size;
        if off_size == 0 {
            runs.push(Run { lcn: None, clusters });
            continue;
        }
        let mut delta: i64 = 0;
        for k in 0..off_size {
            delta |= i64::from(data[i + k]) << (8 * k);
        }
        // Sign-extend the offset.
        let shift = 64 - 8 * off_size as u32;
        delta = (delta << shift) >> shift;
        i += off_size;
        lcn += delta;
        runs.push(Run { lcn: Some(lcn as u64), clusters });
    }
    Ok(runs)
}

/// Parses one record (fix-ups must already be applied). Returns `None` for
/// records that are not in use. `want_runs` collects the $DATA run list
/// (needed only for the $MFT's own record).
pub fn parse_record(buf: &[u8], number: u64, want_runs: bool) -> Result<Option<MftRecord>, ParseError> {
    if buf.get(0..4) != Some(b"FILE") {
        return Err(ParseError::BadSignature);
    }
    let flags = u16_at(buf, 0x16)?;
    if flags & FLAG_IN_USE == 0 {
        return Ok(None);
    }
    let first_attr = u16_at(buf, 0x14)? as usize;
    let used = (u32_at(buf, 0x18)? as usize).min(buf.len());
    let base_ref = u64_at(buf, 0x20)? & REF_MASK;
    let mut rec = MftRecord {
        number,
        base: (base_ref != 0).then_some(base_ref),
        is_dir: flags & FLAG_DIRECTORY != 0,
        ..Default::default()
    };

    let mut off = first_attr;
    while off + 8 <= used {
        let kind = u32_at(buf, off)?;
        if kind == ATTR_END {
            break;
        }
        let len = u32_at(buf, off + 4)? as usize;
        if len < 16 || off + len > used {
            return Err(ParseError::Truncated);
        }
        let attr = &buf[off..off + len];
        let non_resident = attr[8] != 0;
        let name_len = attr[9];
        let aflags = u16_at(attr, 0x0C)?;
        let value = || -> Result<&[u8], ParseError> {
            let vlen = u32_at(attr, 0x10)? as usize;
            let voff = u16_at(attr, 0x14)? as usize;
            attr.get(voff..voff + vlen).ok_or(ParseError::Truncated)
        };
        match kind {
            ATTR_STANDARD_INFORMATION if !non_resident => {
                let v = value()?;
                rec.modified = Some(filetime_to_unix(u64_at(v, 0x08)?));
                rec.attributes = Some(u32_at(v, 0x20)?);
            }
            ATTR_FILE_NAME if !non_resident => {
                let v = value()?;
                let parent = u64_at(v, 0)? & REF_MASK;
                let n = *v.get(0x40).ok_or(ParseError::Truncated)? as usize;
                let ns = *v.get(0x41).ok_or(ParseError::Truncated)?;
                if ns != NAMESPACE_DOS {
                    let raw = v.get(0x42..0x42 + 2 * n).ok_or(ParseError::Truncated)?;
                    let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    let name: Box<str> = String::from_utf16_lossy(&units).into();
                    if !rec.links.iter().any(|l| l.parent == parent && l.name == name) {
                        rec.links.push(Link { parent, name });
                    }
                }
            }
            ATTR_DATA if name_len == 0 => {
                if non_resident {
                    let lowest_vcn = u64_at(attr, 0x10)?;
                    if lowest_vcn == 0 {
                        rec.logical = Some(u64_at(attr, 0x30)?);
                        let compressed_or_sparse = aflags & (ATTR_FLAG_COMPRESSED | ATTR_FLAG_SPARSE) != 0;
                        rec.allocated = Some(if compressed_or_sparse && len >= 0x48 {
                            u64_at(attr, 0x40)?
                        } else {
                            u64_at(attr, 0x28)?
                        });
                    }
                    if want_runs {
                        let runs_off = u16_at(attr, 0x20)? as usize;
                        rec.runs.extend(decode_runs(attr.get(runs_off..).ok_or(ParseError::Truncated)?)?);
                    }
                } else {
                    rec.logical = Some(value()?.len() as u64);
                    rec.allocated = Some(0); // stored inside the file record itself
                }
            }
            ATTR_REPARSE_POINT if !non_resident => {
                rec.reparse_tag = value()?.get(0..4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
            }
            _ => {}
        }
        off += len;
    }
    Ok(Some(rec))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a 1 KiB record with valid fix-ups from (type, attribute body) pairs.
    pub(crate) struct RecordBuilder {
        flags: u16,
        base: u64,
        attrs: Vec<Vec<u8>>,
    }

    impl RecordBuilder {
        pub(crate) fn new(dir: bool) -> Self {
            RecordBuilder { flags: FLAG_IN_USE | if dir { FLAG_DIRECTORY } else { 0 }, base: 0, attrs: Vec::new() }
        }
        pub(crate) fn unused(mut self) -> Self {
            self.flags &= !FLAG_IN_USE;
            self
        }
        pub(crate) fn extension_of(mut self, base: u64) -> Self {
            self.base = base | (1 << 48); // sequence number in the high bits must be ignored
            self
        }
        fn resident(kind: u32, name: &[u16], value: &[u8]) -> Vec<u8> {
            let name_off = 0x18usize;
            let voff = (name_off + name.len() * 2 + 7) & !7;
            let len = (voff + value.len() + 7) & !7;
            let mut a = vec![0u8; len];
            a[0..4].copy_from_slice(&kind.to_le_bytes());
            a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
            a[9] = name.len() as u8;
            a[0x0A..0x0C].copy_from_slice(&(name_off as u16).to_le_bytes());
            a[0x10..0x14].copy_from_slice(&(value.len() as u32).to_le_bytes());
            a[0x14..0x16].copy_from_slice(&(voff as u16).to_le_bytes());
            for (i, u) in name.iter().enumerate() {
                a[name_off + 2 * i..name_off + 2 * i + 2].copy_from_slice(&u.to_le_bytes());
            }
            a[voff..voff + value.len()].copy_from_slice(value);
            a
        }
        pub(crate) fn std_info(mut self, mtime_ft: u64, attributes: u32) -> Self {
            let mut v = vec![0u8; 0x48];
            v[0x08..0x10].copy_from_slice(&mtime_ft.to_le_bytes());
            v[0x20..0x24].copy_from_slice(&attributes.to_le_bytes());
            self.attrs.push(Self::resident(ATTR_STANDARD_INFORMATION, &[], &v));
            self
        }
        pub(crate) fn file_name(mut self, parent: u64, name: &str, namespace: u8) -> Self {
            let units: Vec<u16> = name.encode_utf16().collect();
            let mut v = vec![0u8; 0x42 + units.len() * 2];
            v[0..8].copy_from_slice(&(parent | (7 << 48)).to_le_bytes());
            v[0x40] = units.len() as u8;
            v[0x41] = namespace;
            for (i, u) in units.iter().enumerate() {
                v[0x42 + 2 * i..0x44 + 2 * i].copy_from_slice(&u.to_le_bytes());
            }
            self.attrs.push(Self::resident(ATTR_FILE_NAME, &[], &v));
            self
        }
        pub(crate) fn resident_data(mut self, len: usize, stream_name: &str) -> Self {
            let name: Vec<u16> = stream_name.encode_utf16().collect();
            self.attrs.push(Self::resident(ATTR_DATA, &name, &vec![0xAB; len]));
            self
        }
        pub(crate) fn nonresident_data(mut self, lowest_vcn: u64, alloc: u64, size: u64, compressed: Option<u64>, runs: &[u8]) -> Self {
            let runs_off = if compressed.is_some() { 0x48 } else { 0x40 };
            let len = (runs_off + runs.len() + 1 + 7) & !7;
            let mut a = vec![0u8; len];
            a[0..4].copy_from_slice(&ATTR_DATA.to_le_bytes());
            a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
            a[8] = 1;
            if compressed.is_some() {
                a[0x0C..0x0E].copy_from_slice(&ATTR_FLAG_SPARSE.to_le_bytes());
            }
            a[0x10..0x18].copy_from_slice(&lowest_vcn.to_le_bytes());
            a[0x20..0x22].copy_from_slice(&(runs_off as u16).to_le_bytes());
            a[0x28..0x30].copy_from_slice(&alloc.to_le_bytes());
            a[0x30..0x38].copy_from_slice(&size.to_le_bytes());
            if let Some(c) = compressed {
                a[0x40..0x48].copy_from_slice(&c.to_le_bytes());
            }
            a[runs_off..runs_off + runs.len()].copy_from_slice(runs);
            self.attrs.push(a);
            self
        }
        pub(crate) fn reparse(mut self, tag: u32) -> Self {
            self.attrs.push(Self::resident(ATTR_REPARSE_POINT, &[], &tag.to_le_bytes()));
            self
        }
        /// Raw bytes as on disk (fix-ups applied, i.e. sector tails replaced by the USN).
        pub(crate) fn build(self) -> Vec<u8> {
            let mut b = vec![0u8; 1024];
            b[0..4].copy_from_slice(b"FILE");
            b[4..6].copy_from_slice(&0x30u16.to_le_bytes()); // usa offset
            b[6..8].copy_from_slice(&3u16.to_le_bytes()); // usn + 2 sectors
            b[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
            b[0x16..0x18].copy_from_slice(&self.flags.to_le_bytes());
            b[0x20..0x28].copy_from_slice(&self.base.to_le_bytes());
            let mut off = 0x38;
            for a in &self.attrs {
                b[off..off + a.len()].copy_from_slice(a);
                off += a.len();
            }
            b[off..off + 4].copy_from_slice(&ATTR_END.to_le_bytes());
            off += 8;
            b[0x18..0x1C].copy_from_slice(&(off as u32).to_le_bytes());
            b[0x1C..0x20].copy_from_slice(&1024u32.to_le_bytes());
            // Fix-ups: move the real sector tails into the array, write the USN there.
            let usn: u16 = 0x0042;
            b[0x30..0x32].copy_from_slice(&usn.to_le_bytes());
            for i in 1..3 {
                let pos = i * 512 - 2;
                let real = [b[pos], b[pos + 1]];
                b[0x30 + 2 * i..0x32 + 2 * i].copy_from_slice(&real);
                b[pos..pos + 2].copy_from_slice(&usn.to_le_bytes());
            }
            b
        }
    }

    /// FILETIME for a Unix time.
    pub(crate) fn ft(unix: i64) -> u64 {
        ((unix + 11_644_473_600) as u64) * 10_000_000
    }

    fn parse(mut raw: Vec<u8>) -> Option<MftRecord> {
        apply_fixups(&mut raw).unwrap();
        parse_record(&raw, 42, true).unwrap()
    }

    #[test]
    fn fixups_restore_sector_tails_and_detect_damage() {
        let mut raw = RecordBuilder::new(false).file_name(5, "a.txt", 1).build();
        let mut damaged = raw.clone();
        apply_fixups(&mut raw).unwrap();
        damaged[1022] ^= 0xFF; // torn write
        assert_eq!(apply_fixups(&mut damaged), Err(ParseError::BadFixup));
    }

    #[test]
    fn parses_names_times_and_resident_data() {
        let r = parse(
            RecordBuilder::new(false)
                .std_info(ft(1_700_000_000), 0x20)
                .file_name(5, "SHORT~1.TXT", NAMESPACE_DOS)
                .file_name(5, "a long name.txt", 1)
                .resident_data(300, "")
                .resident_data(50, "Zone.Identifier") // named stream: ignored
                .build(),
        )
        .unwrap();
        assert_eq!(r.modified, Some(1_700_000_000));
        assert_eq!(r.links, vec![Link { parent: 5, name: "a long name.txt".into() }]);
        assert_eq!(r.logical, Some(300));
        assert_eq!(r.allocated, Some(0));
        assert!(!r.is_dir);
        assert_eq!(r.base, None);
    }

    #[test]
    fn nonresident_and_sparse_sizes() {
        let r = parse(RecordBuilder::new(false).nonresident_data(0, 8192, 5000, None, &[0x11, 0x02, 0x10]).build()).unwrap();
        assert_eq!((r.logical, r.allocated), (Some(5000), Some(8192)));
        assert_eq!(r.runs, vec![Run { lcn: Some(0x10), clusters: 2 }]);
        let s = parse(RecordBuilder::new(false).nonresident_data(0, 1 << 30, 1 << 30, Some(4096), &[]).build()).unwrap();
        assert_eq!(s.allocated, Some(4096));
        // A later extent (lowest VCN > 0) does not carry the sizes.
        let e = parse(RecordBuilder::new(false).nonresident_data(100, 1, 1, None, &[]).build()).unwrap();
        assert_eq!(e.logical, None);
    }

    #[test]
    fn unused_records_extension_records_and_reparse_tags() {
        let mut raw = RecordBuilder::new(false).unused().build();
        apply_fixups(&mut raw).unwrap();
        assert_eq!(parse_record(&raw, 1, false).unwrap(), None);
        let x = parse(RecordBuilder::new(false).extension_of(77).file_name(9, "link2", 0).build()).unwrap();
        assert_eq!(x.base, Some(77));
        let j = parse(RecordBuilder::new(true).reparse(0xA000_0003).build()).unwrap();
        assert_eq!(j.reparse_tag, Some(0xA000_0003));
        assert!(j.is_dir);
    }

    #[test]
    fn run_list_decoding() {
        // 0x21: 1-byte length, 2-byte offset. Runs: 16 clusters at 0x1000, then 8 at -0x100 relative, then sparse 4.
        let runs = decode_runs(&[0x21, 0x10, 0x00, 0x10, 0x21, 0x08, 0x00, 0xFF, 0x01, 0x04, 0x00]).unwrap();
        assert_eq!(
            runs,
            vec![
                Run { lcn: Some(0x1000), clusters: 16 },
                Run { lcn: Some(0x0F00), clusters: 8 },
                Run { lcn: None, clusters: 4 },
            ]
        );
        assert!(decode_runs(&[0x21, 0x10]).is_err());
    }

    #[test]
    fn rejects_non_file_records() {
        assert_eq!(parse_record(&[0u8; 1024], 0, false), Err(ParseError::BadSignature));
    }

    #[test]
    fn filetime_epoch() {
        assert_eq!(filetime_to_unix(ft(0)), 0);
        assert_eq!(filetime_to_unix(ft(1_000)), 1_000);
    }
}
