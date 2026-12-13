//! Parallel, metadata-only directory walk.
//!
//! Each folder is listed once with `read_dir`; sub-folders are walked in
//! parallel with rayon. Results come back as a nested [`DirResult`] and are
//! inserted into the [`Tree`] on one thread at the end.
//!
//! Rules (see the design doc): never follow symlinks/junctions, never cross
//! into another filesystem, never open file contents, keep going when a
//! folder cannot be read.

use std::collections::HashSet;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;

use crate::size::{allocated_size, cluster_size, is_cloud_placeholder};
use crate::tree::{NewEntry, NodeFlags, NodeId, NodeKind, Tree};

/// Options for [`scan`].
#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// Descend into other filesystems mounted below the root (Unix only).
    pub cross_devices: bool,
}

/// Live counters, read by the UI layer about ten times per second.
#[derive(Debug, Default)]
pub struct ScanCounters {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    /// Allocated bytes found so far.
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    /// A recently visited folder, for display only.
    pub current: Mutex<PathBuf>,
    /// (name, allocated bytes) of each top-level folder once it is finished,
    /// so the UI can draw growing bars while the scan runs.
    pub top_level: Mutex<Vec<(String, u64)>>,
}

#[derive(Debug)]
pub enum ScanError {
    Cancelled,
    RootUnreadable(io::Error),
}

impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScanError::Cancelled => write!(f, "scan cancelled"),
            ScanError::RootUnreadable(e) => write!(f, "cannot read scan root: {e}"),
        }
    }
}

impl std::error::Error for ScanError {}

/// What to do with an error that happened while reading one entry.
#[derive(Debug, PartialEq, Eq)]
pub enum EntryErrorAction {
    /// The entry vanished between listing and reading (temp files): ignore it.
    Skip,
    /// Access denied: keep the node and flag it DENIED.
    Denied,
    /// Anything else: keep the node and flag it ERROR.
    Flag,
}

pub fn classify_entry_error(e: &io::Error) -> EntryErrorAction {
    match e.kind() {
        io::ErrorKind::NotFound => EntryErrorAction::Skip,
        io::ErrorKind::PermissionDenied => EntryErrorAction::Denied,
        _ => EntryErrorAction::Flag,
    }
}

/// Result of listing one folder, including everything below it.
struct DirResult {
    /// Flags for the folder itself (DENIED / ERROR when it could not be listed).
    flags: NodeFlags,
    files: Vec<NewEntry>,
    subdirs: Vec<(NewEntry, DirResult)>,
    /// Allocated bytes in this folder and below (for live top-level bars).
    allocated: u64,
}

impl DirResult {
    fn empty(flags: NodeFlags) -> Self {
        DirResult { flags, files: Vec::new(), subdirs: Vec::new(), allocated: 0 }
    }
}

/// Shared, read-mostly state for one walk.
struct Ctx<'a> {
    cluster: u64,
    #[cfg_attr(not(unix), allow(dead_code))]
    root_dev: Option<u64>,
    opts: &'a ScanOptions,
    counters: &'a ScanCounters,
    cancel: &'a AtomicBool,
    /// (device, inode) of hardlinked files already counted (Unix only).
    #[cfg_attr(not(unix), allow(dead_code))]
    seen_links: Mutex<HashSet<(u64, u64)>>,
}

struct Cancelled;

/// Scans `root` and returns the finalized tree.
pub fn scan(
    root: &Path,
    opts: &ScanOptions,
    counters: &ScanCounters,
    cancel: &AtomicBool,
) -> Result<Tree, ScanError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(ScanError::Cancelled);
    }
    let root_meta = fs::metadata(root).map_err(ScanError::RootUnreadable)?;
    // Fail early (and clearly) when the root itself cannot be listed.
    fs::read_dir(root).map_err(ScanError::RootUnreadable)?;

    let ctx = Ctx {
        cluster: cluster_size(root),
        root_dev: device_of(&root_meta),
        opts,
        counters,
        cancel,
        seen_links: Mutex::new(HashSet::new()),
    };
    let result = walk_dir(&ctx, root, true).map_err(|_| ScanError::Cancelled)?;

    let mut tree = Tree::new(root.to_path_buf());
    let root_id = tree.root();
    tree.set_flags(root_id, result.flags);
    insert(&mut tree, root_id, result);
    tree.finalize();
    Ok(tree)
}

/// Scans `root` the fastest way available: on Windows, a whole NTFS drive is
/// read straight from its file table when running as administrator;
/// otherwise, or if that fails for any reason, the normal walker runs.
pub fn scan_auto(
    root: &Path,
    opts: &ScanOptions,
    counters: &ScanCounters,
    cancel: &AtomicBool,
) -> Result<Tree, ScanError> {
    #[cfg(windows)]
    {
        if crate::ntfs::windows::drive_letter_root(root).is_some() {
            match crate::ntfs::windows::scan_ntfs(root, counters, cancel) {
                Ok(tree) => return Ok(tree),
                Err(crate::ntfs::NtfsError::Cancelled) => return Err(ScanError::Cancelled),
                Err(_) => {
                    // Fall back to the walker with fresh counters.
                    counters.files.store(0, Ordering::Relaxed);
                    counters.dirs.store(0, Ordering::Relaxed);
                    counters.bytes.store(0, Ordering::Relaxed);
                    counters.errors.store(0, Ordering::Relaxed);
                }
            }
        }
    }
    scan(root, opts, counters, cancel)
}

/// Inserts a DirResult under `parent` without recursion (deep trees are fine).
fn insert(tree: &mut Tree, parent: NodeId, result: DirResult) {
    let mut stack = vec![(parent, result)];
    while let Some((pid, r)) = stack.pop() {
        for f in r.files {
            tree.add(pid, f);
        }
        for (entry, sub) in r.subdirs {
            let mut entry = entry;
            entry.flags |= sub.flags;
            let id = tree.add(pid, entry);
            stack.push((id, sub));
        }
    }
}

fn walk_dir(ctx: &Ctx, path: &Path, is_root: bool) -> Result<DirResult, Cancelled> {
    if ctx.cancel.load(Ordering::Relaxed) {
        return Err(Cancelled);
    }
    ctx.counters.dirs.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut cur) = ctx.counters.current.try_lock() {
        cur.clear();
        cur.push(path);
    }

    let listing = match fs::read_dir(path) {
        Ok(l) => l,
        Err(e) => {
            return Ok(match classify_entry_error(&e) {
                EntryErrorAction::Denied => DirResult::empty(NodeFlags::DENIED),
                _ => {
                    ctx.counters.errors.fetch_add(1, Ordering::Relaxed);
                    DirResult::empty(NodeFlags::ERROR)
                }
            });
        }
    };

    let mut out = DirResult::empty(NodeFlags::empty());
    let mut pending_dirs: Vec<(NewEntry, PathBuf)> = Vec::new();

    for item in listing {
        let entry = match item {
            Ok(e) => e,
            Err(_) => {
                ctx.counters.errors.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        match read_entry(ctx, &entry) {
            Ok(Some(Entry::Dir(mut e))) => {
                let p = entry.path();
                if !ctx.opts.cross_devices && cfg!(target_os = "macos") && is_macos_data_volume_alias(&p) {
                    e.flags |= NodeFlags::MOUNT_BOUNDARY;
                }
                pending_dirs.push((e, p));
            }
            Ok(Some(Entry::Leaf(e))) => {
                out.allocated += e.allocated;
                out.files.push(e);
            }
            Ok(None) => {}
            Err(e) => match classify_entry_error(&e) {
                EntryErrorAction::Skip => {
                    ctx.counters.errors.fetch_add(1, Ordering::Relaxed);
                }
                action => {
                    if action == EntryErrorAction::Flag {
                        ctx.counters.errors.fetch_add(1, Ordering::Relaxed);
                    }
                    let flag = if action == EntryErrorAction::Denied {
                        NodeFlags::DENIED
                    } else {
                        NodeFlags::ERROR
                    };
                    out.files.push(NewEntry {
                        name: entry.file_name().to_string_lossy().into(),
                        kind: NodeKind::Other,
                        flags: flag,
                        logical: 0,
                        allocated: 0,
                        modified: None,
                    });
                }
            },
        }
    }

    let subdirs: Vec<Result<(NewEntry, DirResult), Cancelled>> = pending_dirs
        .into_par_iter()
        .map(|(e, p)| {
            if e.flags.contains(NodeFlags::MOUNT_BOUNDARY) {
                return Ok((e, DirResult::empty(NodeFlags::empty())));
            }
            let sub = walk_dir(ctx, &p, false)?;
            if is_root {
                if let Ok(mut top) = ctx.counters.top_level.lock() {
                    top.push((e.name.to_string(), sub.allocated));
                }
            }
            Ok((e, sub))
        })
        .collect();
    for s in subdirs {
        let (e, sub) = s?;
        out.allocated += sub.allocated;
        out.subdirs.push((e, sub));
    }
    Ok(out)
}

enum Entry {
    Dir(NewEntry),
    Leaf(NewEntry),
}

/// Reads one directory entry's metadata (never its contents).
fn read_entry(ctx: &Ctx, entry: &DirEntry) -> io::Result<Option<Entry>> {
    let name: Box<str> = entry.file_name().to_string_lossy().into();
    // DirEntry::metadata does not follow symlinks. On Windows it comes from
    // the directory listing itself, so no file is opened.
    let meta = entry.metadata()?;
    let ft = meta.file_type();
    let modified = modified_secs(&meta);

    if ft.is_symlink() {
        return Ok(Some(Entry::Leaf(NewEntry {
            name,
            kind: NodeKind::Symlink,
            flags: NodeFlags::empty(),
            logical: 0,
            allocated: 0,
            modified,
        })));
    }

    if ft.is_dir() {
        let mut flags = NodeFlags::empty();
        if !ctx.opts.cross_devices && is_other_device(ctx, &meta) {
            flags |= NodeFlags::MOUNT_BOUNDARY;
        }
        return Ok(Some(Entry::Dir(NewEntry {
            name,
            kind: NodeKind::Dir,
            flags,
            logical: 0,
            allocated: 0,
            modified,
        })));
    }

    let kind = if ft.is_file() { NodeKind::File } else { NodeKind::Other };
    let mut flags = NodeFlags::empty();
    let logical = meta.len();
    let mut allocated = allocated_size(&meta, &entry.path(), ctx.cluster);
    if is_cloud_placeholder(&meta) {
        flags |= NodeFlags::CLOUD_PLACEHOLDER;
    }
    if kind == NodeKind::File && is_duplicate_link(ctx, &meta) {
        flags |= NodeFlags::HARDLINK_DUP;
        allocated = 0;
    }
    if kind == NodeKind::File {
        ctx.counters.files.fetch_add(1, Ordering::Relaxed);
    }
    ctx.counters.bytes.fetch_add(allocated, Ordering::Relaxed);
    Ok(Some(Entry::Leaf(NewEntry { name, kind, flags, logical, allocated, modified })))
}

fn modified_secs(meta: &Metadata) -> Option<i64> {
    let t = meta.modified().ok()?;
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => Some(d.as_secs() as i64),
        Err(e) => Some(-(e.duration().as_secs() as i64)),
    }
}

#[cfg(unix)]
fn device_of(meta: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.dev())
}

#[cfg(not(unix))]
fn device_of(_meta: &Metadata) -> Option<u64> {
    None
}

/// Unix: a folder on another device is a mount point. Windows mount points
/// are junctions and are already handled as symlinks.
fn is_other_device(ctx: &Ctx, meta: &Metadata) -> bool {
    match (ctx.root_dev, device_of(meta)) {
        (Some(root), Some(dev)) => root != dev,
        _ => false,
    }
}

/// macOS: the startup disk's Data volume, mounted at `/System/Volumes/Data`.
///
/// On macOS `/` is a read-only system volume joined to the Data volume by
/// firmlinks: `/Users`, `/Applications`, `/Library` … are the same folders as
/// `/System/Volumes/Data/Users` and so on. `stat` reports the Data volume's
/// device for `/` too, so the device check does not see a mount here, and
/// walking both paths would count every user file twice. The scan treats this
/// folder as a mount boundary and counts the files through the firmlinks.
/// Pure so it can be tested on every OS.
pub fn is_macos_data_volume_alias(path: &Path) -> bool {
    path == Path::new("/System/Volumes/Data")
}

/// True when this inode was already counted through another hardlink.
#[cfg(unix)]
fn is_duplicate_link(ctx: &Ctx, meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    if meta.nlink() <= 1 {
        return false;
    }
    let mut seen = ctx.seen_links.lock().expect("hardlink set poisoned");
    !seen.insert((meta.dev(), meta.ino()))
}

/// Windows: link counts are not available from a directory listing, so
/// hardlinks are counted once per link (documented Phase 1 limit).
#[cfg(not(unix))]
fn is_duplicate_link(_ctx: &Ctx, _meta: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn write(path: &Path, bytes: usize) {
        let mut f = File::create(path).unwrap();
        f.write_all(&vec![b'x'; bytes]).unwrap();
    }

    fn run(root: &Path) -> (Tree, ScanCounters) {
        let c = ScanCounters::default();
        let t = scan(root, &ScanOptions::default(), &c, &AtomicBool::new(false)).unwrap();
        (t, c)
    }

    fn child(t: &Tree, parent: NodeId, name: &str) -> NodeId {
        *t.node(parent)
            .children
            .iter()
            .find(|c| &*t.node(**c).name == name)
            .unwrap_or_else(|| panic!("{name} not found"))
    }

    #[test]
    fn macos_data_volume_alias_is_only_that_folder() {
        assert!(is_macos_data_volume_alias(Path::new("/System/Volumes/Data")));
        assert!(!is_macos_data_volume_alias(Path::new("/System/Volumes")));
        assert!(!is_macos_data_volume_alias(Path::new("/System/Volumes/Data/Users")));
        assert!(!is_macos_data_volume_alias(Path::new("/Volumes/Data")));
    }

    #[test]
    fn scans_files_and_dirs() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("a")).unwrap();
        fs::create_dir(d.path().join("b")).unwrap();
        write(&d.path().join("a/one"), 100);
        write(&d.path().join("a/two"), 200);
        write(&d.path().join("b/three"), 300);
        let (t, _) = run(d.path());
        assert_eq!(t.node(0).logical, 600);
        assert_eq!(t.stats().files, 3);
        assert_eq!(t.stats().dirs, 3);
    }

    #[test]
    fn allocated_is_cluster_multiple() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("tiny"), 1);
        let (t, _) = run(d.path());
        let n = t.node(child(&t, 0, "tiny"));
        assert!(n.allocated > 0);
        assert_eq!(n.allocated % cluster_size(d.path()), 0);
    }

    #[cfg(unix)]
    #[test]
    fn sparse_file_allocated_less_than_logical() {
        let d = tempfile::tempdir().unwrap();
        let f = File::create(d.path().join("sparse")).unwrap();
        f.set_len(10 * 1024 * 1024).unwrap();
        let (t, _) = run(d.path());
        let n = t.node(child(&t, 0, "sparse"));
        assert_eq!(n.logical, 10 * 1024 * 1024);
        assert!(n.allocated < n.logical);
    }

    #[cfg(unix)]
    #[test]
    fn hardlink_counted_once() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("orig"), 8192);
        fs::hard_link(d.path().join("orig"), d.path().join("link")).unwrap();
        let (t, _) = run(d.path());
        let one = t.node(child(&t, 0, "orig")).allocated.max(t.node(child(&t, 0, "link")).allocated);
        assert_eq!(t.node(0).allocated, one);
        assert_eq!(t.stats().hardlink_dups, 1);
    }

    #[test]
    fn symlink_not_followed_and_loop_safe() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("sub")).unwrap();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(d.path(), d.path().join("sub/loop")).is_ok();
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(d.path(), d.path().join("sub/loop")).is_ok();
        if !made {
            eprintln!("skipping: cannot create symlinks here (needs Developer Mode or admin on Windows)");
            return;
        }
        let (t, _) = run(d.path());
        let sub = child(&t, 0, "sub");
        assert_eq!(t.node(child(&t, sub, "loop")).kind, NodeKind::Symlink);
    }

    #[cfg(unix)]
    #[test]
    fn denied_dir_is_flagged_and_scan_continues() {
        use std::os::unix::fs::PermissionsExt;
        if unsafe { libc::geteuid() } == 0 {
            eprintln!("skipping: root can read everything");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let locked = d.path().join("locked");
        fs::create_dir(&locked).unwrap();
        write(&locked.join("hidden"), 10);
        write(&d.path().join("visible"), 20);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let c = ScanCounters::default();
        let r = scan(d.path(), &ScanOptions::default(), &c, &AtomicBool::new(false));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let t = r.unwrap();
        assert!(t.node(child(&t, 0, "locked")).flags.contains(NodeFlags::DENIED));
        assert_eq!(t.node(child(&t, 0, "visible")).logical, 20);
    }

    #[test]
    fn vanished_entry_is_not_fatal() {
        let nf = io::Error::from(io::ErrorKind::NotFound);
        let pd = io::Error::from(io::ErrorKind::PermissionDenied);
        let other = io::Error::other("boom");
        assert_eq!(classify_entry_error(&nf), EntryErrorAction::Skip);
        assert_eq!(classify_entry_error(&pd), EntryErrorAction::Denied);
        assert_eq!(classify_entry_error(&other), EntryErrorAction::Flag);
    }

    #[test]
    fn cancel_returns_cancelled() {
        let d = tempfile::tempdir().unwrap();
        let r = scan(d.path(), &ScanOptions::default(), &ScanCounters::default(), &AtomicBool::new(true));
        assert!(matches!(r, Err(ScanError::Cancelled)));
    }

    #[test]
    fn unreadable_root_is_an_error() {
        let d = tempfile::tempdir().unwrap();
        let missing = d.path().join("nope");
        let r = scan(&missing, &ScanOptions::default(), &ScanCounters::default(), &AtomicBool::new(false));
        assert!(matches!(r, Err(ScanError::RootUnreadable(_))));
    }

    #[test]
    fn counters_report_progress() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("a")).unwrap();
        fs::create_dir(d.path().join("b")).unwrap();
        write(&d.path().join("a/1"), 1);
        write(&d.path().join("a/2"), 1);
        write(&d.path().join("b/3"), 1);
        let (_, c) = run(d.path());
        assert_eq!(c.files.load(Ordering::Relaxed), 3);
        let mut names: Vec<String> = c.top_level.lock().unwrap().iter().map(|(n, _)| n.clone()).collect();
        names.sort();
        assert_eq!(names, vec!["a", "b"]);
    }
}
