//! Compact copies of scans.

use serde::{Deserialize, Serialize};
use wie_scanner::{NodeId, NodeKind, Tree};

use crate::diff::rel_key;

/// Folders smaller than this are not stored (unless near the root).
pub const MIN_FOLDER_BYTES: u64 = 1024 * 1024;
/// Folders at this depth or shallower are always stored.
const ALWAYS_KEEP_DEPTH: usize = 2;

/// One folder in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRec {
    /// Path relative to the scan root, `/`-separated; `""` is the root.
    pub path: String,
    pub allocated: u64,
    pub files: u64,
}

/// A saved scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    /// Scan root as the user picked it.
    pub root: String,
    /// Unix seconds.
    pub taken_at: i64,
    pub volume_used: Option<u64>,
    pub volume_total: Option<u64>,
    /// Allocated bytes found by the scan.
    pub scanned: u64,
    pub files: u64,
    pub folders: Vec<FolderRec>,
}

/// Builds a snapshot of `tree`. `id` is filled in by [`crate::HistoryStore::save`].
pub fn snapshot_from_tree(tree: &Tree, taken_at: i64, volume_used: Option<u64>, volume_total: Option<u64>) -> Snapshot {
    let mut folders = Vec::new();
    // Depth-first from the root, carrying depth; small deep folders are skipped
    // together with everything below them (their children are smaller still).
    let mut stack: Vec<(NodeId, usize)> = vec![(tree.root(), 0)];
    while let Some((id, depth)) = stack.pop() {
        let n = tree.node(id);
        if n.kind != NodeKind::Dir {
            continue;
        }
        if depth > ALWAYS_KEEP_DEPTH && n.allocated < MIN_FOLDER_BYTES {
            continue;
        }
        folders.push(FolderRec { path: rel_key(tree, id), allocated: n.allocated, files: n.files });
        stack.extend(n.children.iter().map(|c| (*c, depth + 1)));
    }
    let root = tree.node(tree.root());
    Snapshot {
        id: String::new(),
        root: tree.root_path().to_string_lossy().into(),
        taken_at,
        volume_used,
        volume_total,
        scanned: root.allocated,
        files: root.files,
        folders,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;
    use wie_scanner::{NewEntry, NodeFlags};

    pub(crate) fn dir(name: &str) -> NewEntry {
        NewEntry { name: name.into(), kind: NodeKind::Dir, flags: NodeFlags::empty(), logical: 0, allocated: 0, modified: None }
    }

    pub(crate) fn file(name: &str, size: u64) -> NewEntry {
        NewEntry { name: name.into(), kind: NodeKind::File, flags: NodeFlags::empty(), logical: size, allocated: size, modified: None }
    }

    const MIB: u64 = 1024 * 1024;

    /// root/{a/{b/{c/{big 5MiB, d/{tiny 1 byte}}}}, small 1 byte}
    pub(crate) fn sample_tree() -> Tree {
        let mut t = Tree::new(PathBuf::from("root"));
        let a = t.add(0, dir("a"));
        let b = t.add(a, dir("b"));
        let c = t.add(b, dir("c"));
        t.add(c, file("big", 5 * MIB));
        let d = t.add(c, dir("d"));
        t.add(d, file("tiny", 1));
        t.add(0, file("small", 1));
        t.finalize();
        t
    }

    #[test]
    fn snapshot_keeps_big_and_shallow_folders_only() {
        let s = snapshot_from_tree(&sample_tree(), 100, Some(10), Some(20));
        let mut paths: Vec<&str> = s.folders.iter().map(|f| f.path.as_str()).collect();
        paths.sort();
        // "a/b/c/d" is deep and tiny, so it is dropped.
        assert_eq!(paths, vec!["", "a", "a/b", "a/b/c"]);
        assert_eq!(s.scanned, 5 * MIB + 2);
        assert_eq!(s.files, 3);
        assert_eq!(s.volume_used, Some(10));
    }
}
