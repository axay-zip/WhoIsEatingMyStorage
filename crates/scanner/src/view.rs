//! Prun            ext: if n.kind == NodeKind::File { file_ext(&n.name) } else { None },d views of the tree for the UI.
//!
//! The UI never receives the whole tree. It asks for a view of one node,
//! a few levels deep, where siblings smaller than `min_fraction` of the view
//! root are folded into one "N smaller items" node and the total node count
//! is capped at [`MAX_VIEW_NODES`].

use std::collections::{HashMap, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::tree::{Node, NodeId, NodeKind, Tree};

/// Hard cap on nodes in one view, so IPC and drawing stay fast.
pub const MAX_VIEW_NODES: usize = 5000;

/// Which size the charts use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SizeMode {
    /// Space on disk (default).
    #[default]
    Allocated,
    /// Size of the contents.
    Logical,
}

/// One node of a pruned view, sent to the UI as camelCase JSON.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VizNode {
    /// `None` for a folded "N smaller items" node.
    pub id: Option<NodeId>,
    pub name: String,
    pub kind: NodeKind,
    /// The size in the requested [`SizeMode`].
    pub size: u64,
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
    pub modified: Option<i64>,
    /// Raw `NodeFlags` bits.
    pub flags: u8,
    /// Lower-case file extension (files only).
    pub ext: Option<String>,
    /// Folders: extension of the file reached by following the largest child
    /// down the full tree. Lets the UI colour folders by "what they mostly are"
    /// even when their contents are not in this view.
    pub dominant_ext: Option<String>,
    /// True when the node has children, even if they are not in this view.
    pub has_children: bool,
    /// For folded nodes: how many siblings were folded.
    pub folded_count: u32,
    /// Growth in on-disk bytes since a compared snapshot (folders only;
    /// `None` when not comparing or unknown).
    pub delta: Option<i64>,
    pub children: Vec<VizNode>,
}

/// Lower-case extension of a file name.
fn file_ext(name: &str) -> Option<String> {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase())
}

fn size_of(n: &Node, mode: SizeMode) -> u64 {
    match mode {
        SizeMode::Allocated => n.allocated,
        SizeMode::Logical => n.logical,
    }
}

/// Which children of an expanded node are kept, and what was folded.
struct Expansion {
    kept: Vec<NodeId>,
    folded_count: u32,
    folded_size: u64,
    folded_logical: u64,
    folded_allocated: u64,
    folded_files: u64,
}

impl Tree {
    /// Builds a pruned view rooted at `root`.
    ///
    /// Expansion is breadth-first so that, when the node budget runs out, the
    /// upper levels are complete and only the deepest ones get folded.
    pub fn view(&self, root: NodeId, max_depth: u8, min_fraction: f64, mode: SizeMode) -> VizNode {
        self.view_with(root, max_depth, min_fraction, mode, &|_| None)
    }

    /// Like [`Tree::view`], filling [`VizNode::delta`] from `delta`.
    pub fn view_with(
        &self,
        root: NodeId,
        max_depth: u8,
        min_fraction: f64,
        mode: SizeMode,
        delta: &dyn Fn(NodeId) -> Option<i64>,
    ) -> VizNode {
        let root_size = size_of(self.node(root), mode);
        let threshold = (min_fraction.max(0.0) * root_size as f64).ceil() as u64;
        let mut budget = MAX_VIEW_NODES.saturating_sub(1); // the root itself
        let mut expanded: HashMap<NodeId, Expansion> = HashMap::new();
        let mut queue = VecDeque::from([(root, 0u8)]);

        while let Some((id, depth)) = queue.pop_front() {
            if depth >= max_depth || budget == 0 {
                continue;
            }
            let mut children: Vec<NodeId> = self.node(id).children.clone();
            if mode == SizeMode::Logical {
                children.sort_by_key(|c| std::cmp::Reverse(self.node(*c).logical));
            }
            if children.is_empty() {
                continue;
            }
            let mut kept: Vec<NodeId> =
                children.iter().copied().take_while(|c| size_of(self.node(*c), mode) >= threshold).collect();
            // Reserve one slot for the folded node when anything is folded.
            let will_fold = kept.len() < children.len();
            let room = budget.saturating_sub(usize::from(will_fold));
            if kept.len() > room {
                kept.truncate(room.saturating_sub(1)); // room for the fold node too
            }
            let folded = &children[kept.len()..];
            let mut exp = Expansion {
                kept: kept.clone(),
                folded_count: folded.len() as u32,
                folded_size: 0,
                folded_logical: 0,
                folded_allocated: 0,
                folded_files: 0,
            };
            for f in folded {
                let n = self.node(*f);
                exp.folded_size += size_of(n, mode);
                exp.folded_logical += n.logical;
                exp.folded_allocated += n.allocated;
                exp.folded_files += n.files;
            }
            budget = budget.saturating_sub(kept.len() + usize::from(!folded.is_empty()));
            for k in &kept {
                if !self.node(*k).children.is_empty() {
                    queue.push_back((*k, depth + 1));
                }
            }
            expanded.insert(id, exp);
        }
        self.build_viz(root, mode, &mut expanded, delta)
    }

    /// Follows the largest child down to a file and returns its extension.
    fn dominant_ext(&self, id: NodeId) -> Option<String> {
        let mut cur = id;
        for _ in 0..256 {
            let n = self.node(cur);
            if n.kind == NodeKind::File {
                return file_ext(&n.name);
            }
            cur = *n.children.first()?;
        }
        None
    }

    fn build_viz(
        &self,
        id: NodeId,
        mode: SizeMode,
        expanded: &mut HashMap<NodeId, Expansion>,
        delta: &dyn Fn(NodeId) -> Option<i64>,
    ) -> VizNode {
        let n = self.node(id);
        let mut out = VizNode {
            id: Some(id),
            name: n.name.to_string(),
            kind: n.kind,
            size: size_of(n, mode),
            logical: n.logical,
            allocated: n.allocated,
            files: n.files,
            modified: n.modified,
            flags: n.flags.bits(),
            ext: if n.kind == NodeKind::File {
                Path::new(&*n.name).extension().map(|e| e.to_string_lossy().to_lowercase())
            } else {
                None
            },
            dominant_ext: if n.kind == NodeKind::Dir { self.dominant_ext(id) } else { None },
            has_children: !n.children.is_empty(),
            folded_count: 0,
            delta: delta(id),
            children: Vec::new(),
        };
        if let Some(exp) = expanded.remove(&id) {
            for k in &exp.kept {
                out.children.push(self.build_viz(*k, mode, expanded, delta));
            }
            if exp.folded_count > 0 {
                out.children.push(VizNode {
                    id: None,
                    name: format!("{} smaller items", exp.folded_count),
                    kind: NodeKind::Other,
                    size: exp.folded_size,
                    logical: exp.folded_logical,
                    allocated: exp.folded_allocated,
                    files: exp.folded_files,
                    modified: None,
                    flags: 0,
                    ext: None,
                    dominant_ext: None,
                    has_children: false,
                    folded_count: exp.folded_count,
                    delta: None,
                    children: Vec::new(),
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::{dir, file};
    use crate::tree::NodeFlags;
    use std::path::PathBuf;

    fn count(v: &VizNode) -> usize {
        1 + v.children.iter().map(count).sum::<usize>()
    }

    #[test]
    fn view_folds_small_children() {
        let mut t = Tree::new(PathBuf::from("r"));
        for (n, s) in [("big", 900), ("mid", 90), ("s1", 5), ("s2", 5)] {
            t.add(0, file(n, s, s));
        }
        t.finalize();
        let v = t.view(0, 6, 0.01, SizeMode::Allocated);
        let sizes: Vec<u64> = v.children.iter().map(|c| c.size).collect();
        assert_eq!(sizes, vec![900, 90, 10]);
        let other = &v.children[2];
        assert_eq!(other.id, None);
        assert_eq!(other.folded_count, 2);
    }

    #[test]
    fn view_respects_depth() {
        let mut t = Tree::new(PathBuf::from("r"));
        let a = t.add(0, dir("a"));
        t.add(a, file("x", 10, 10));
        t.finalize();
        let v = t.view(0, 1, 0.0, SizeMode::Allocated);
        assert_eq!(v.children.len(), 1);
        assert!(v.children[0].children.is_empty());
        assert!(v.children[0].has_children);
    }

    #[test]
    fn view_uses_size_mode() {
        let mut t = Tree::new(PathBuf::from("r"));
        let mut c = file("cloud.docx", 1000, 0);
        c.flags = NodeFlags::CLOUD_PLACEHOLDER;
        t.add(0, c);
        t.finalize();
        assert_eq!(t.view(0, 2, 0.0, SizeMode::Allocated).children[0].size, 0);
        let v = t.view(0, 2, 0.0, SizeMode::Logical);
        assert_eq!(v.children[0].size, 1000);
        assert_eq!(v.children[0].ext.as_deref(), Some("docx"));
    }

    #[test]
    fn view_is_bounded_for_wide_dirs() {
        let mut t = Tree::new(PathBuf::from("r"));
        let a = t.add(0, dir("wide"));
        for i in 0..200_000 {
            t.add(a, file(&format!("f{i}"), 1, 1));
        }
        t.finalize();
        let v = t.view(0, 6, 0.0, SizeMode::Allocated);
        assert!(count(&v) <= MAX_VIEW_NODES, "count {}", count(&v));
        let wide = &v.children[0];
        assert_eq!(wide.children.iter().map(|c| c.size).sum::<u64>(), 200_000);
    }

    #[test]
    fn dirs_carry_dominant_ext_beyond_depth() {
        let mut t = Tree::new(PathBuf::from("r"));
        let a = t.add(0, dir("a"));
        let b = t.add(a, dir("b"));
        t.add(b, file("movie.MKV", 900, 900));
        t.add(b, file("note.txt", 10, 10));
        t.finalize();
        let v = t.view(0, 1, 0.0, SizeMode::Allocated);
        assert_eq!(v.dominant_ext.as_deref(), Some("mkv"));
        assert_eq!(v.children[0].dominant_ext.as_deref(), Some("mkv"));
    }

    #[test]
    fn view_with_fills_delta() {
        let mut t = Tree::new(PathBuf::from("r"));
        let a = t.add(0, dir("a"));
        t.add(a, file("x", 1, 1));
        t.finalize();
        let v = t.view_with(0, 2, 0.0, SizeMode::Allocated, &|id| (id == a).then_some(42));
        assert_eq!(v.delta, None);
        assert_eq!(v.children[0].delta, Some(42));
    }

    #[test]
    fn view_serializes_camel_case() {
        let mut t = Tree::new(PathBuf::from("r"));
        t.add(0, file("x", 1, 1));
        t.finalize();
        let j = serde_json::to_value(t.view(0, 2, 0.0, SizeMode::Allocated)).unwrap();
        assert!(j.get("hasChildren").is_some());
        assert!(j.get("foldedCount").is_some());
        assert_eq!(j["kind"], "dir");
    }
}
