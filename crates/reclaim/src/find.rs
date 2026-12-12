//! Matching the rules against a scanned tree.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

use serde::Serialize;
use wie_scanner::{NodeFlags, NodeId, NodeKind, Tree};

use crate::rules::{Cleanup, Matcher, Os, RULES, Rule, Safety};

/// Findings smaller than this are not shown.
pub const MIN_ITEM_BYTES: u64 = 1024 * 1024;

/// One place a rule found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReclaimItem {
    /// The matched folder or file (for "old files" rules: their folder).
    pub node_id: NodeId,
    pub path: String,
    /// Bytes on disk this item would free.
    pub size: u64,
    pub modified: Option<i64>,
    /// Number of files involved.
    pub files: u64,
    /// What the app would move to the Trash for this item.
    #[serde(skip)]
    pub targets: Vec<NodeId>,
}

/// Everything one rule found.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReclaimGroup {
    pub rule_id: &'static str,
    pub title: &'static str,
    pub explanation: &'static str,
    pub safety: Safety,
    pub cleanup: Cleanup,
    pub total: u64,
    pub items: Vec<ReclaimItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyTotals {
    pub regenerable: u64,
    pub probably_safe: u64,
    pub review_first: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReclaimReport {
    /// Largest groups first.
    pub groups: Vec<ReclaimGroup>,
    pub totals: SafetyTotals,
}

fn eq(a: &str, b: &str, ci: bool) -> bool {
    if ci { a.eq_ignore_ascii_case(b) } else { a == b }
}

fn ext_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(ext)
}

fn has_child(tree: &Tree, id: NodeId, name: &str, ci: bool) -> bool {
    tree.node(id).children.iter().any(|c| eq(&tree.node(*c).name, name, ci))
}

/// Names of the root path itself (so suffix rules work when the scan starts
/// inside the matched path, e.g. scanning `C:\Users\me\AppData`).
fn root_components(root: &Path) -> Vec<String> {
    root.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect()
}

struct Hit {
    rule: &'static Rule,
    node: NodeId,
}

/// Finds everything the rules for `os` match in `tree`.
/// `now` (Unix seconds) is used by age-based rules.
pub fn find(tree: &Tree, os: Os, now: i64) -> ReclaimReport {
    let ci = os.case_insensitive();
    let rules: Vec<&'static Rule> = RULES.iter().filter(|r| r.os == Os::Any || r.os == os).collect();
    let mut hits: Vec<Hit> = Vec::new();
    let mut old_files: Vec<(&'static Rule, NodeId, Vec<NodeId>)> = Vec::new();

    // Depth-first walk. `path` holds the names from the scan root's own path
    // down to the current node; `base` is how many of them belong to the root.
    let mut path: Vec<String> = root_components(tree.root_path());
    let base = path.len();
    let mut stack: Vec<(NodeId, usize)> = vec![(tree.root(), 0)];
    while let Some((id, depth)) = stack.pop() {
        let node = tree.node(id);
        path.truncate(base + depth.saturating_sub(1));
        if depth > 0 {
            path.push(node.name.to_string());
        }
        if node.flags.contains(NodeFlags::DENIED) {
            continue;
        }

        let mut descend = node.kind == NodeKind::Dir;
        for &rule in &rules {
            let matched = match rule.matcher {
                Matcher::DirName { name, siblings, child } => {
                    node.kind == NodeKind::Dir
                        && depth > 0
                        && eq(&node.name, name, ci)
                        && (siblings.is_empty()
                            || node.parent.is_some_and(|p| siblings.iter().any(|s| has_child(tree, p, s, ci))))
                        && child.is_none_or(|c| has_child(tree, id, c, ci))
                }
                Matcher::DirUnder { names, ancestor } => {
                    node.kind == NodeKind::Dir
                        && depth > 0
                        && names.iter().any(|n| eq(&node.name, n, ci))
                        && path[..path.len() - 1].iter().any(|p| eq(p, ancestor, ci))
                }
                Matcher::PathSuffix(suffix) => {
                    node.kind == NodeKind::Dir
                        && path.len() >= suffix.len()
                        && path[path.len() - suffix.len()..].iter().zip(suffix.iter()).all(|(a, b)| *b == "*" || eq(a, b, ci))
                        // Do not match the scan root itself for TrashContents-style rules
                        // unless the user scanned that exact folder (still fine: contents only).
                        && (depth > 0 || rule.cleanup == Cleanup::TrashContents || rule.container)
                }
                Matcher::FileName(name) => node.kind == NodeKind::File && eq(&node.name, name, ci),
                Matcher::OldFilesIn { dir, exts, days } => {
                    if node.kind == NodeKind::Dir && eq(&node.name, dir, ci) {
                        let cutoff = now - i64::from(days) * 86_400;
                        let files: Vec<NodeId> = node
                            .children
                            .iter()
                            .copied()
                            .filter(|c| {
                                let n = tree.node(*c);
                                n.kind == NodeKind::File
                                    && n.modified.is_some_and(|m| m < cutoff)
                                    && ext_of(&n.name).is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
                            })
                            .collect();
                        if !files.is_empty() {
                            old_files.push((rule, id, files));
                        }
                    }
                    false // never stops the walk
                }
            };
            if matched {
                hits.push(Hit { rule, node: id });
                if !rule.container {
                    descend = false; // nothing below an exclusive match is matched again
                }
                break;
            }
        }
        if descend {
            for c in node.children.iter().rev() {
                if tree.node(*c).kind == NodeKind::Dir || matches!(tree.node(*c).kind, NodeKind::File) {
                    stack.push((*c, depth + 1));
                }
            }
        }
    }

    // Nodes that are a match or contain one: container rules skip these children.
    let mut contains_match: HashSet<NodeId> = HashSet::new();
    for h in hits.iter().filter(|h| !h.rule.container) {
        let mut cur = Some(h.node);
        while let Some(c) = cur {
            if !contains_match.insert(c) {
                break;
            }
            cur = tree.node(c).parent;
        }
    }
    for (_, _, files) in &old_files {
        for f in files {
            contains_match.insert(*f);
        }
    }

    let mut groups: HashMap<&'static str, ReclaimGroup> = HashMap::new();
    let mut push = |rule: &'static Rule, item: ReclaimItem| {
        if item.size < MIN_ITEM_BYTES {
            return;
        }
        let g = groups.entry(rule.id).or_insert_with(|| ReclaimGroup {
            rule_id: rule.id,
            title: rule.title,
            explanation: rule.explanation,
            safety: rule.safety,
            cleanup: rule.cleanup,
            total: 0,
            items: Vec::new(),
        });
        g.total += item.size;
        g.items.push(item);
    };

    for h in &hits {
        let n = tree.node(h.node);
        let (targets, size, files): (Vec<NodeId>, u64, u64) = match h.rule.cleanup {
            Cleanup::TrashContents if h.rule.container => {
                let kids: Vec<NodeId> = n.children.iter().copied().filter(|c| !contains_match.contains(c)).collect();
                let size = kids.iter().map(|c| tree.node(*c).allocated).sum();
                let files = kids.iter().map(|c| tree.node(*c).files).sum();
                (kids, size, files)
            }
            Cleanup::TrashContents => (n.children.clone(), n.allocated, n.files),
            Cleanup::TrashFolder | Cleanup::TrashFiles => (vec![h.node], n.allocated, n.files.max(1)),
            Cleanup::Command { .. } | Cleanup::Manual { .. } => (Vec::new(), n.allocated, n.files.max(1)),
        };
        push(h.rule, ReclaimItem {
            node_id: h.node,
            path: tree.path_of(h.node).to_string_lossy().into(),
            size,
            modified: n.modified,
            files,
            targets,
        });
    }
    for (rule, dir, files) in old_files {
        let size = files.iter().map(|f| tree.node(*f).allocated).sum();
        push(rule, ReclaimItem {
            node_id: dir,
            path: tree.path_of(dir).to_string_lossy().into(),
            size,
            modified: files.iter().filter_map(|f| tree.node(*f).modified).max(),
            files: files.len() as u64,
            targets: files,
        });
    }

    let mut groups: Vec<ReclaimGroup> = groups.into_values().collect();
    for g in &mut groups {
        g.items.sort_by_key(|i| std::cmp::Reverse(i.size));
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.total));
    let mut totals = SafetyTotals::default();
    for g in &groups {
        match g.safety {
            Safety::Regenerable => totals.regenerable += g.total,
            Safety::ProbablySafe => totals.probably_safe += g.total,
            Safety::ReviewFirst => totals.review_first += g.total,
        }
    }
    ReclaimReport { groups, totals }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use wie_scanner::NewEntry;

    const MIB: u64 = 1024 * 1024;
    const DAY: i64 = 86_400;

    fn dir(name: &str) -> NewEntry {
        NewEntry { name: name.into(), kind: NodeKind::Dir, flags: NodeFlags::empty(), logical: 0, allocated: 0, modified: None }
    }
    fn file(name: &str, size: u64, modified: i64) -> NewEntry {
        NewEntry { name: name.into(), kind: NodeKind::File, flags: NodeFlags::empty(), logical: size, allocated: size, modified: Some(modified) }
    }

    fn group<'a>(r: &'a ReclaimReport, id: &str) -> Option<&'a ReclaimGroup> {
        r.groups.iter().find(|g| g.rule_id == id)
    }

    /// root/proj/{package.json, node_modules/{a/node_modules/{x 3MiB}, y 2MiB}}
    fn js_project() -> Tree {
        let mut t = Tree::new(PathBuf::from("/home/u"));
        let p = t.add(0, dir("proj"));
        t.add(p, file("package.json", 1, 0));
        let nm = t.add(p, dir("node_modules"));
        let a = t.add(nm, dir("a"));
        t.add(a, file("package.json", 1, 0));
        let inner = t.add(a, dir("node_modules"));
        t.add(inner, file("x", 3 * MIB, 0));
        t.add(nm, file("y", 2 * MIB, 0));
        // A folder named node_modules without package.json next to it is not matched.
        let other = t.add(0, dir("node_modules"));
        t.add(other, file("z", 9 * MIB, 0));
        t.finalize();
        t
    }

    #[test]
    fn node_modules_needs_package_json_and_is_counted_once() {
        let r = find(&js_project(), Os::Linux, 0);
        let g = group(&r, "node_modules").unwrap();
        assert_eq!(g.items.len(), 1, "nested node_modules must not be counted again");
        assert_eq!(g.total, 5 * MIB + 1);
        assert_eq!(r.totals.regenerable, 5 * MIB + 1);
    }

    #[test]
    fn os_filter_and_windows_case_insensitivity() {
        let mut t = Tree::new(PathBuf::from(r"C:\Users\me"));
        let a = t.add(0, dir("appdata"));
        let l = t.add(a, dir("local"));
        let tmp = t.add(l, dir("TEMP"));
        t.add(tmp, file("junk.tmp", 4 * MIB, 0));
        t.finalize();
        assert!(group(&find(&t, Os::Windows, 0), "win_user_temp").is_some());
        assert!(group(&find(&t, Os::Linux, 0), "win_user_temp").is_none());
    }

    #[test]
    fn container_size_leaves_out_inner_matches() {
        // ~/.cache/{pip (8 MiB, own rule), thumbnails (3 MiB)}; a project's own .cache is not matched.
        let mut t = Tree::new(PathBuf::from("/home/u"));
        let proj = t.add(0, dir("proj"));
        let pc = t.add(proj, dir(".cache"));
        t.add(pc, file("p", 5 * MIB, 0));
        let c = t.add(0, dir(".cache"));
        let pip = t.add(c, dir("pip"));
        t.add(pip, file("wheel", 8 * MIB, 0));
        let th = t.add(c, dir("thumbnails"));
        t.add(th, file("t", 3 * MIB, 0));
        t.finalize();
        let r = find(&t, Os::Linux, 0);
        let cache = group(&r, "linux_cache").unwrap();
        assert_eq!(cache.total, 3 * MIB);
        assert_eq!(cache.items[0].targets, vec![th], "pip is handled by its own rule");
        assert_eq!(group(&r, "linux_pip_cache").unwrap().total, 8 * MIB);
        assert_eq!(r.totals.probably_safe + r.totals.regenerable, 11 * MIB);
    }

    #[test]
    fn suffix_rule_matches_when_scan_starts_inside_the_path() {
        // Scanning ~/.cache directly: its contents are offered, the folder is kept.
        let mut t = Tree::new(PathBuf::from("/home/u/.cache"));
        let th = t.add(0, dir("thumbnails"));
        t.add(th, file("t", 3 * MIB, 0));
        t.finalize();
        let g = find(&t, Os::Linux, 0).groups.into_iter().find(|g| g.rule_id == "linux_cache").unwrap();
        assert_eq!(g.items[0].targets, vec![th]);
    }

    #[test]
    fn old_downloads_by_extension_and_age() {
        let now = 1000 * DAY;
        let mut t = Tree::new(PathBuf::from("/home/u"));
        let d = t.add(0, dir("Downloads"));
        let old_iso = t.add(d, file("distro.iso", 5 * MIB, now - 200 * DAY));
        t.add(d, file("new.zip", 5 * MIB, now - 10 * DAY)); // too new
        t.add(d, file("photo.jpg", 5 * MIB, now - 400 * DAY)); // not an installer
        t.finalize();
        let g = find(&t, Os::Linux, now).groups.into_iter().find(|g| g.rule_id == "old_downloads").unwrap();
        assert_eq!(g.items[0].targets, vec![old_iso]);
        assert_eq!(g.items[0].files, 1);
        assert_eq!(g.safety, Safety::ReviewFirst);
    }

    #[test]
    fn small_findings_are_hidden_and_denied_folders_skipped() {
        let mut t = Tree::new(PathBuf::from("/home/u"));
        let p = t.add(0, dir("p"));
        t.add(p, file("Cargo.toml", 1, 0));
        let target = t.add(p, dir("target"));
        t.add(target, file("tiny", 10, 0));
        let mut locked = dir("locked");
        locked.flags = NodeFlags::DENIED;
        t.add(0, locked);
        t.finalize();
        assert!(find(&t, Os::Linux, 0).groups.is_empty());
    }
}
