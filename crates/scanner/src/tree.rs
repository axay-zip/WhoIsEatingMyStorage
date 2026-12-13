//! Arena tree that holds the result of one scan.
//!
//! Every file and folder is one [`Node`] in a flat `Vec`, addressed by a
//! [`NodeId`] (`u32`). Parents are always inserted before their children, so
//! iterating ids in reverse is a valid post-order. [`Tree::finalize`] uses that
//! to sum sizes bottom-up without recursion, which keeps very deep folder
//! chains from overflowing the stack.

use std::path::{Path, PathBuf};

use bitflags::bitflags;
use serde::Serialize;

/// Index of a node inside [`Tree`].
pub type NodeId = u32;

/// What kind of filesystem entry a node represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Dir,
    File,
    /// Symlinks, Windows junctions and other name-surrogate reparse points.
    /// Never followed; counted with size 0.
    Symlink,
    /// Sockets, devices, FIFOs and anything else.
    Other,
}

bitflags! {
    /// Per-node markers that the UI shows as badges and that feed Ghost Space.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct NodeFlags: u8 {
        /// The folder could not be listed (permission denied).
        const DENIED = 1;
        /// Online-only cloud file (OneDrive, iCloud, Dropbox ...). Not downloaded.
        const CLOUD_PLACEHOLDER = 2;
        /// Another hardlink to the same data was already counted.
        const HARDLINK_DUP = 4;
        /// A different filesystem is mounted here; not descended into.
        const MOUNT_BOUNDARY = 8;
        /// Some other I/O error happened while reading this entry.
        const ERROR = 16;
    }
}

/// One file or folder.
#[derive(Debug, Clone)]
pub struct Node {
    pub name: Box<str>,
    pub parent: Option<NodeId>,
    pub kind: NodeKind,
    pub flags: NodeFlags,
    /// Size of the contents in bytes (`metadata.len()`); summed for folders.
    pub logical: u64,
    /// Space taken on disk in bytes; summed for folders.
    pub allocated: u64,
    /// Number of files at or below this node.
    pub files: u64,
    /// Last modification time, Unix seconds. Folders: newest descendant.
    pub modified: Option<i64>,
    pub children: Vec<NodeId>,
}

/// Data for a node that is about to be inserted.
#[derive(Debug, Clone)]
pub struct NewEntry {
    pub name: Box<str>,
    pub kind: NodeKind,
    pub flags: NodeFlags,
    pub logical: u64,
    pub allocated: u64,
    pub modified: Option<i64>,
}

/// How a tree was built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ScanMethod {
    /// Listing every folder (all OSes; no special rights).
    #[default]
    Walk,
    /// Reading the NTFS file table directly (Windows, administrator).
    NtfsMft,
}

/// Totals over the whole tree, used by the UI and Ghost Space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStats {
    pub files: u64,
    pub dirs: u64,
    pub denied_dirs: u64,
    pub placeholders: u64,
    pub placeholder_logical: u64,
    pub hardlink_dups: u64,
    pub errors: u64,
    pub method: ScanMethod,
}

/// The arena. Node 0 is the scan root.
#[derive(Debug, Clone)]
pub struct Tree {
    nodes: Vec<Node>,
    root_path: PathBuf,
    method: ScanMethod,
}

impl Tree {
    /// Creates a tree whose root (id 0) is a folder named after `root_path`.
    pub fn new(root_path: PathBuf) -> Tree {
        let root = Node {
            name: root_path.to_string_lossy().into(),
            parent: None,
            kind: NodeKind::Dir,
            flags: NodeFlags::empty(),
            logical: 0,
            allocated: 0,
            files: 0,
            modified: None,
            children: Vec::new(),
        };
        Tree { nodes: vec![root], root_path, method: ScanMethod::Walk }
    }

    pub fn root(&self) -> NodeId {
        0
    }

    pub fn method(&self) -> ScanMethod {
        self.method
    }

    pub fn set_method(&mut self, m: ScanMethod) {
        self.method = m;
    }

    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Appends `e` as the last child of `parent` and returns its id.
    pub fn add(&mut self, parent: NodeId, e: NewEntry) -> NodeId {
        let id = self.nodes.len() as NodeId;
        self.nodes.push(Node {
            name: e.name,
            parent: Some(parent),
            kind: e.kind,
            flags: e.flags,
            logical: e.logical,
            allocated: e.allocated,
            files: u64::from(e.kind == NodeKind::File),
            modified: e.modified,
            children: Vec::new(),
        });
        self.nodes[parent as usize].children.push(id);
        id
    }

    /// Sets the root's own flags (for example DENIED when the root itself fails).
    pub fn set_flags(&mut self, id: NodeId, flags: NodeFlags) {
        self.nodes[id as usize].flags |= flags;
    }

    /// Sums sizes, file counts and newest-modified time bottom-up, then sorts
    /// every folder's children by allocated size, largest first.
    pub fn finalize(&mut self) {
        // Folder totals start from zero so finalize() can be called again.
        for n in self.nodes.iter_mut() {
            if n.kind == NodeKind::Dir {
                n.logical = 0;
                n.allocated = 0;
                n.files = 0;
                n.modified = None;
            }
        }
        for id in (1..self.nodes.len()).rev() {
            let (logical, allocated, files, modified, parent) = {
                let n = &self.nodes[id];
                (n.logical, n.allocated, n.files, n.modified, n.parent)
            };
            if let Some(p) = parent {
                let p = &mut self.nodes[p as usize];
                p.logical += logical;
                p.allocated += allocated;
                p.files += files;
                p.modified = p.modified.max(modified);
            }
        }
        // Sort children by allocated desc; ties by name for stable output.
        let sizes: Vec<(u64, Box<str>)> =
            self.nodes.iter().map(|n| (n.allocated, n.name.clone())).collect();
        for n in self.nodes.iter_mut() {
            n.children.sort_by(|a, b| {
                let (sa, na) = &sizes[*a as usize];
                let (sb, nb) = &sizes[*b as usize];
                sb.cmp(sa).then_with(|| na.cmp(nb))
            });
        }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    /// Full path of a node, rebuilt from its ancestors.
    pub fn path_of(&self, id: NodeId) -> PathBuf {
        let mut parts = Vec::new();
        let mut cur = id;
        while let Some(p) = self.nodes[cur as usize].parent {
            parts.push(&*self.nodes[cur as usize].name);
            cur = p;
        }
        let mut path = self.root_path.clone();
        for part in parts.into_iter().rev() {
            path.push(part);
        }
        path
    }

    /// Ancestors from the root down to and including `id`, as (id, name).
    pub fn ancestors(&self, id: NodeId) -> Vec<(NodeId, String)> {
        let mut out = Vec::new();
        let mut cur = Some(id);
        while let Some(c) = cur {
            out.push((c, self.nodes[c as usize].name.to_string()));
            cur = self.nodes[c as usize].parent;
        }
        out.reverse();
        out
    }

    /// Removes a node (and so its subtree) from its parent and subtracts its
    /// sizes from every ancestor. Used after moving an item to the Trash.
    /// The arena slots stay allocated but become unreachable.
    pub fn remove(&mut self, id: NodeId) {
        let Some(parent) = self.nodes[id as usize].parent else {
            return; // the root cannot be removed
        };
        let (logical, allocated, files) = {
            let n = &self.nodes[id as usize];
            (n.logical, n.allocated, n.files)
        };
        self.nodes[parent as usize].children.retain(|c| *c != id);
        let mut cur = Some(parent);
        while let Some(c) = cur {
            let n = &mut self.nodes[c as usize];
            n.logical = n.logical.saturating_sub(logical);
            n.allocated = n.allocated.saturating_sub(allocated);
            n.files = n.files.saturating_sub(files);
            cur = n.parent;
        }
    }

    /// Counts over all nodes reachable from the root.
    pub fn stats(&self) -> ScanStats {
        let mut s = ScanStats { method: self.method, ..Default::default() };
        let mut stack = vec![self.root()];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            match n.kind {
                NodeKind::Dir => s.dirs += 1,
                NodeKind::File => s.files += 1,
                _ => {}
            }
            if n.flags.contains(NodeFlags::DENIED) {
                s.denied_dirs += 1;
            }
            if n.flags.contains(NodeFlags::CLOUD_PLACEHOLDER) {
                s.placeholders += 1;
                s.placeholder_logical += n.logical;
            }
            if n.flags.contains(NodeFlags::HARDLINK_DUP) {
                s.hardlink_dups += 1;
            }
            if n.flags.contains(NodeFlags::ERROR) {
                s.errors += 1;
            }
            stack.extend(n.children.iter().copied());
        }
        s
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn file(name: &str, logical: u64, allocated: u64) -> NewEntry {
        NewEntry {
            name: name.into(),
            kind: NodeKind::File,
            flags: NodeFlags::empty(),
            logical,
            allocated,
            modified: Some(1_000),
        }
    }

    pub(crate) fn dir(name: &str) -> NewEntry {
        NewEntry {
            name: name.into(),
            kind: NodeKind::Dir,
            flags: NodeFlags::empty(),
            logical: 0,
            allocated: 0,
            modified: None,
        }
    }

    /// root/a/{x:100, y:50}, root/z:10 — all allocated 4096.
    fn sample() -> (Tree, NodeId, NodeId, NodeId) {
        let mut t = Tree::new(PathBuf::from("root"));
        let a = t.add(0, dir("a"));
        let x = t.add(a, file("x", 100, 4096));
        t.add(a, file("y", 50, 4096));
        let z = t.add(0, file("z", 10, 4096));
        t.finalize();
        (t, a, x, z)
    }

    #[test]
    fn finalize_sums_sizes_bottom_up() {
        let (t, a, _, _) = sample();
        assert_eq!(t.node(0).logical, 160);
        assert_eq!(t.node(0).allocated, 12288);
        assert_eq!(t.node(0).files, 3);
        assert_eq!(t.node(a).files, 2);
    }

    #[test]
    fn children_sorted_by_allocated_desc() {
        let (t, a, _, z) = sample();
        assert_eq!(t.node(0).children, vec![a, z]);
    }

    #[test]
    fn path_of_rebuilds_full_path() {
        let (t, _, x, _) = sample();
        assert_eq!(t.path_of(x), PathBuf::from("root").join("a").join("x"));
    }

    #[test]
    fn dir_modified_is_max_of_children() {
        let mut t = Tree::new(PathBuf::from("r"));
        let mut old = file("old", 1, 1);
        old.modified = Some(5);
        let mut new = file("new", 1, 1);
        new.modified = Some(99);
        t.add(0, old);
        t.add(0, new);
        t.finalize();
        assert_eq!(t.node(0).modified, Some(99));
    }

    #[test]
    fn stats_counts_flags() {
        let mut t = Tree::new(PathBuf::from("r"));
        let mut d = dir("locked");
        d.flags = NodeFlags::DENIED;
        t.add(0, d);
        let mut c = file("cloud", 1000, 0);
        c.flags = NodeFlags::CLOUD_PLACEHOLDER;
        t.add(0, c);
        t.finalize();
        let s = t.stats();
        assert_eq!(s.denied_dirs, 1);
        assert_eq!(s.placeholders, 1);
        assert_eq!(s.placeholder_logical, 1000);
    }

    #[test]
    fn remove_subtracts_from_ancestors() {
        let (mut t, a, x, _) = sample();
        t.remove(x);
        assert_eq!(t.node(a).logical, 50);
        assert_eq!(t.node(0).logical, 60);
        assert_eq!(t.node(0).files, 2);
        assert!(!t.node(a).children.contains(&x));
    }

    #[test]
    fn ancestors_root_first() {
        let (t, a, x, _) = sample();
        let ids: Vec<NodeId> = t.ancestors(x).into_iter().map(|(i, _)| i).collect();
        assert_eq!(ids, vec![0, a, x]);
    }
}
