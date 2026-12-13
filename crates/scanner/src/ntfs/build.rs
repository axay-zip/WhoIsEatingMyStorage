//! Building the scan [`Tree`] from parsed NTFS records.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::parse::MftRecord;
use crate::size::is_cloud_placeholder_attrs;
use crate::tree::{NewEntry, NodeFlags, NodeId, NodeKind, ScanMethod, Tree};
use crate::walk::ScanCounters;

/// Record number of the volume's root folder.
pub const ROOT_RECORD: u64 = 5;
/// Records below this number are NTFS metadata ($MFT, $LogFile, $Bitmap,
/// $Extend …). They are left out; Ghost Space reports the table separately.
pub const FIRST_USER_RECORD: u64 = 24;
/// Reparse tags with this bit are "name surrogates": symlinks, junctions and
/// mount points. They are shown but never followed.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Adds an extension record's attributes to its base record.
pub fn merge_extension(base: &mut MftRecord, ext: MftRecord) {
    for l in ext.links {
        if !base.links.contains(&l) {
            base.links.push(l);
        }
    }
    if base.logical.is_none() {
        base.logical = ext.logical;
        base.allocated = ext.allocated;
    }
    if base.reparse_tag.is_none() {
        base.reparse_tag = ext.reparse_tag;
    }
}

/// Stores a parsed record into `records` (indexed by record number),
/// merging extension records into their base.
pub fn store(records: &mut Vec<Option<MftRecord>>, rec: MftRecord) {
    let slot = |records: &mut Vec<Option<MftRecord>>, n: u64| {
        let n = n as usize;
        if records.len() <= n {
            records.resize_with(n + 1, || None);
        }
        n
    };
    match rec.base {
        Some(b) => {
            let i = slot(records, b);
            match records[i].as_mut() {
                Some(base) => merge_extension(base, rec),
                // Extension seen before its base: keep it as a stand-in base
                // (the real base merges into it when it arrives).
                None => {
                    let mut stand_in = rec;
                    stand_in.number = b;
                    stand_in.base = None;
                    records[i] = Some(stand_in);
                }
            }
        }
        None => {
            let i = slot(records, rec.number);
            match records[i].take() {
                Some(early_ext) => {
                    let mut base = rec;
                    merge_extension(&mut base, early_ext);
                    records[i] = Some(base);
                }
                None => records[i] = Some(rec),
            }
        }
    }
}

/// Builds the tree rooted at the volume's root folder.
///
/// A file with several names (hardlinks) appears under each parent; only
/// the first counts its on-disk size, the others are flagged
/// `HARDLINK_DUP` with size 0, like the Unix walker.
pub fn build_tree(records: &[Option<MftRecord>], root_path: PathBuf, counters: &ScanCounters) -> Tree {
    let n = records.len();
    // Children per folder record: (child record, link index).
    let mut children: Vec<Vec<(u32, u16)>> = vec![Vec::new(); n];
    for (i, r) in records.iter().enumerate() {
        let Some(r) = r else { continue };
        if (i as u64) < FIRST_USER_RECORD {
            continue;
        }
        for (li, l) in r.links.iter().enumerate() {
            let p = l.parent as usize;
            if p < n && p != i {
                children[p].push((i as u32, li as u16));
            }
        }
    }

    let mut tree = Tree::new(root_path);
    tree.set_method(ScanMethod::NtfsMft);
    let mut counted = vec![false; n]; // file sizes counted once (hardlinks)
    let mut visited_dir = vec![false; n]; // guards against cycles in damaged volumes
    let mut stack: Vec<(usize, NodeId)> = vec![(ROOT_RECORD as usize, tree.root())];
    if (ROOT_RECORD as usize) < n {
        visited_dir[ROOT_RECORD as usize] = true;
    }
    while let Some((dir, node)) = stack.pop() {
        if dir >= n {
            continue;
        }
        counters.dirs.fetch_add(1, Ordering::Relaxed);
        for &(child, li) in &children[dir] {
            let ci = child as usize;
            let Some(r) = &records[ci] else { continue };
            let name = r.links[li as usize].name.clone();
            let attrs = r.attributes.unwrap_or(0);
            let surrogate = r.reparse_tag.is_some_and(|t| t & NAME_SURROGATE != 0);
            let mut flags = NodeFlags::empty();
            let (kind, logical, mut allocated) = if surrogate {
                (NodeKind::Symlink, 0, 0)
            } else if r.is_dir {
                (NodeKind::Dir, 0, 0)
            } else {
                (NodeKind::File, r.logical.unwrap_or(0), r.allocated.unwrap_or(0))
            };
            if kind == NodeKind::File {
                if is_cloud_placeholder_attrs(attrs) {
                    flags |= NodeFlags::CLOUD_PLACEHOLDER;
                }
                if counted[ci] {
                    flags |= NodeFlags::HARDLINK_DUP;
                    allocated = 0;
                } else {
                    counted[ci] = true;
                }
                counters.files.fetch_add(1, Ordering::Relaxed);
                counters.bytes.fetch_add(allocated, Ordering::Relaxed);
            }
            let id = tree.add(node, NewEntry { name, kind, flags, logical, allocated, modified: r.modified });
            if kind == NodeKind::Dir && !visited_dir[ci] {
                visited_dir[ci] = true;
                stack.push((ci, id));
            }
        }
    }
    tree.finalize();
    tree
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntfs::parse::Link;

    fn rec(number: u64, dir: bool, links: &[(u64, &str)], size: u64) -> MftRecord {
        MftRecord {
            number,
            is_dir: dir,
            links: links.iter().map(|(p, n)| Link { parent: *p, name: (*n).into() }).collect(),
            logical: (!dir).then_some(size),
            allocated: (!dir).then_some(size),
            modified: Some(1_000),
            ..Default::default()
        }
    }

    fn volume(extra: Vec<MftRecord>) -> Vec<Option<MftRecord>> {
        let mut v: Vec<Option<MftRecord>> = Vec::new();
        store(&mut v, rec(0, false, &[(5, "$MFT")], 1 << 20)); // metafile: left out
        store(&mut v, rec(5, true, &[(5, ".")], 0));
        for r in extra {
            store(&mut v, r);
        }
        v
    }

    fn names(t: &Tree, id: NodeId) -> Vec<String> {
        let mut v: Vec<String> = t.node(id).children.iter().map(|c| t.node(*c).name.to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn builds_folders_and_skips_metafiles() {
        let v = volume(vec![rec(30, true, &[(5, "Users")], 0), rec(31, false, &[(30, "a.bin")], 4096), rec(32, false, &[(5, "pagefile.sys")], 8192)]);
        let t = build_tree(&v, "C:\\".into(), &ScanCounters::default());
        assert_eq!(names(&t, 0), vec!["Users", "pagefile.sys"]);
        assert_eq!(t.node(0).allocated, 4096 + 8192);
        assert_eq!(t.method(), ScanMethod::NtfsMft);
    }

    #[test]
    fn hardlinks_count_once() {
        let v = volume(vec![
            rec(30, true, &[(5, "WinSxS")], 0),
            rec(31, true, &[(5, "System32")], 0),
            rec(40, false, &[(30, "x.dll"), (31, "x.dll")], 10_000),
        ]);
        let t = build_tree(&v, "C:\\".into(), &ScanCounters::default());
        assert_eq!(t.node(0).allocated, 10_000);
        assert_eq!(t.stats().hardlink_dups, 1);
        assert_eq!(t.stats().files, 2);
    }

    #[test]
    fn junctions_are_not_followed_and_placeholders_flagged() {
        let mut j = rec(30, true, &[(5, "Documents and Settings")], 0);
        j.reparse_tag = Some(0xA000_0003); // mount point / junction
        let mut cloud = rec(31, false, &[(5, "report.docx")], 0);
        cloud.reparse_tag = Some(0x9000_601A); // cloud file (not a name surrogate)
        cloud.attributes = Some(0x0040_0000); // recall on data access
        cloud.logical = Some(50_000);
        let child_of_junction = rec(32, false, &[(30, "ghost.txt")], 1);
        let t = build_tree(&volume(vec![j, cloud, child_of_junction]), "C:\\".into(), &ScanCounters::default());
        let kinds: Vec<(String, NodeKind)> = t.node(0).children.iter().map(|c| (t.node(*c).name.to_string(), t.node(*c).kind)).collect();
        assert!(kinds.contains(&("Documents and Settings".into(), NodeKind::Symlink)));
        assert_eq!(t.stats().placeholders, 1);
        assert_eq!(t.node(0).logical, 50_000, "the junction's child is not reached");
    }

    #[test]
    fn extension_records_merge_in_any_order() {
        let mut v: Vec<Option<MftRecord>> = Vec::new();
        let mut ext = rec(90, false, &[(31, "second-name")], 0);
        ext.base = Some(40);
        ext.logical = None;
        ext.allocated = None;
        store(&mut v, ext); // extension arrives first
        store(&mut v, rec(40, false, &[(30, "first-name")], 777));
        let r = v[40].as_ref().unwrap();
        assert_eq!(r.links.len(), 2);
        assert_eq!(r.allocated, Some(777));
        assert!(v.get(90).is_none_or(|x| x.is_none()));
    }

    #[test]
    fn orphans_and_cycles_do_not_break_the_build() {
        let a = rec(30, true, &[(31, "a")], 0);
        let b = rec(31, true, &[(30, "b")], 0); // a and b point at each other, unreachable from root
        let orphan = rec(32, false, &[(999, "lost")], 5);
        let t = build_tree(&volume(vec![a, b, orphan]), "C:\\".into(), &ScanCounters::default());
        assert!(t.node(0).children.is_empty());
    }
}
