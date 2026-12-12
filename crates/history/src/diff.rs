//! Comparing the current tree with an older snapshot.

use std::collections::HashMap;

use serde::Serialize;
use wie_scanner::{NodeId, NodeKind, Tree};

use crate::snapshot::Snapshot;

/// Path of a node relative to the scan root, `/`-separated (`""` = root).
pub fn rel_key(tree: &Tree, id: NodeId) -> String {
    let anc = tree.ancestors(id);
    anc.iter().skip(1).map(|(_, name)| name.as_str()).collect::<Vec<_>>().join("/")
}

fn parent_key(key: &str) -> Option<&str> {
    if key.is_empty() {
        None
    } else {
        Some(key.rfind('/').map_or("", |i| &key[..i]))
    }
}

/// Folder sizes from an older snapshot, keyed by relative path.
#[derive(Debug, Clone)]
pub struct Baseline {
    pub taken_at: i64,
    sizes: HashMap<String, u64>,
}

impl Baseline {
    pub fn from_snapshot(s: &Snapshot) -> Baseline {
        Baseline { taken_at: s.taken_at, sizes: s.folders.iter().map(|f| (f.path.clone(), f.allocated)).collect() }
    }

    /// On-disk growth of folder `id` since the snapshot.
    ///
    /// * Folder in the snapshot: `now - then`.
    /// * Folder not in the snapshot but its parent is: treated as new
    ///   (`then = 0`). It may have existed below the 1 MiB storage limit, so
    ///   this can overstate growth by up to that limit.
    /// * Otherwise (files, folders under unknown parents): `None`.
    pub fn delta(&self, tree: &Tree, id: NodeId) -> Option<i64> {
        let n = tree.node(id);
        if n.kind != NodeKind::Dir {
            return None;
        }
        let key = rel_key(tree, id);
        self.delta_for_key(&key, n.allocated)
    }

    fn delta_for_key(&self, key: &str, now: u64) -> Option<i64> {
        match self.sizes.get(key) {
            Some(then) => Some(now as i64 - *then as i64),
            None => parent_key(key).filter(|p| self.sizes.contains_key(*p)).map(|_| now as i64),
        }
    }
}

/// A folder that grew (or shrank) the most.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grower {
    pub id: NodeId,
    /// Relative path from the scan root.
    pub path: String,
    pub delta: i64,
    pub now: u64,
}

/// The `n` folders with the largest growth (`grew = true`) or shrinkage.
///
/// A folder is left out when one of its own sub-folders explains at least
/// 80 % of its change, so the list points at the deepest folder that
/// actually changed instead of every ancestor of it.
pub fn top_changes(tree: &Tree, base: &Baseline, n: usize, grew: bool) -> Vec<Grower> {
    const EXPLAINS: f64 = 0.8;
    let sign = if grew { 1 } else { -1 };
    // Delta per folder, computed top-down so each key is built once.
    let mut deltas: HashMap<NodeId, i64> = HashMap::new();
    let mut keys: Vec<(NodeId, String)> = vec![(tree.root(), String::new())];
    let mut out: Vec<Grower> = Vec::new();
    while let Some((id, key)) = keys.pop() {
        let node = tree.node(id);
        if let Some(d) = base.delta_for_key(&key, node.allocated) {
            deltas.insert(id, d);
        } else if !key.is_empty() {
            continue; // unknown here means unknown below too
        }
        for c in &node.children {
            if tree.node(*c).kind == NodeKind::Dir {
                let name = &*tree.node(*c).name;
                let ck = if key.is_empty() { name.to_string() } else { format!("{key}/{name}") };
                keys.push((*c, ck));
            }
        }
    }
    for (&id, &d) in &deltas {
        if d * sign <= 0 || id == tree.root() {
            continue;
        }
        let best_child = tree
            .node(id)
            .children
            .iter()
            .filter_map(|c| deltas.get(c))
            .map(|cd| cd * sign)
            .max()
            .unwrap_or(0);
        if best_child as f64 >= EXPLAINS * (d * sign) as f64 {
            continue;
        }
        out.push(Grower { id, path: rel_key(tree, id), delta: d, now: tree.node(id).allocated });
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.delta * sign));
    out.truncate(n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::snapshot_from_tree;
    use crate::snapshot::tests::{dir, file, sample_tree};
    use std::path::PathBuf;

    const MIB: u64 = 1024 * 1024;

    fn child(t: &Tree, p: NodeId, name: &str) -> NodeId {
        *t.node(p).children.iter().find(|c| &*t.node(**c).name == name).unwrap()
    }

    #[test]
    fn rel_key_joins_names() {
        let t = sample_tree();
        let a = child(&t, 0, "a");
        let b = child(&t, a, "b");
        assert_eq!(rel_key(&t, 0), "");
        assert_eq!(rel_key(&t, b), "a/b");
    }

    /// Old: root/a/b/c with 5 MiB. New: c grew to 25 MiB and a new folder a/new (3 MiB) appeared.
    fn grown() -> (Tree, Baseline) {
        let old = snapshot_from_tree(&sample_tree(), 0, None, None);
        let mut t = Tree::new(PathBuf::from("root"));
        let a = t.add(0, dir("a"));
        let b = t.add(a, dir("b"));
        let c = t.add(b, dir("c"));
        t.add(c, file("big", 25 * MIB));
        let n = t.add(a, dir("new"));
        t.add(n, file("x", 3 * MIB));
        t.finalize();
        (t, Baseline::from_snapshot(&old))
    }

    #[test]
    fn delta_for_existing_new_and_unknown_folders() {
        let (t, base) = grown();
        let a = child(&t, 0, "a");
        let b = child(&t, a, "b");
        let c = child(&t, b, "c");
        let new = child(&t, a, "new");
        // Old c also held a 1-byte file in c/d, which is gone now.
        assert_eq!(base.delta(&t, c), Some((20 * MIB) as i64 - 1));
        assert_eq!(base.delta(&t, new), Some((3 * MIB) as i64));
        assert_eq!(base.delta(&t, child(&t, c, "big")), None); // files have no history
    }

    #[test]
    fn top_growers_point_at_the_deepest_cause() {
        let (t, base) = grown();
        let g = top_changes(&t, &base, 10, true);
        let paths: Vec<&str> = g.iter().map(|x| x.path.as_str()).collect();
        // a and a/b are explained by a/b/c; a/new is its own cause.
        assert_eq!(paths, vec!["a/b/c", "a/new"]);
        assert!(top_changes(&t, &base, 10, false).is_empty());
    }
}
