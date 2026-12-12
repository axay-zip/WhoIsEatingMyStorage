//! On-disk history: `<dir>/index.json`, `<dir>/snapshots/<id>.json.gz` and
//! `<dir>/samples.json`.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};

use crate::snapshot::Snapshot;

/// Older snapshots of the same root are deleted beyond this count.
pub const MAX_SNAPSHOTS_PER_ROOT: usize = 60;
/// At most this many usage samples are kept per drive.
pub const MAX_SAMPLES: usize = 400;
/// Samples closer together than this are skipped (unless forced).
pub const SAMPLE_INTERVAL_SECS: i64 = 3_600;

/// Index entry for a saved snapshot (everything except the folder list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMeta {
    pub id: String,
    pub root: String,
    pub taken_at: i64,
    pub scanned: u64,
    pub files: u64,
    pub volume_used: Option<u64>,
    pub volume_total: Option<u64>,
}

/// One drive-usage measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Unix seconds.
    pub t: i64,
    pub used: u64,
    pub total: u64,
}

/// True when two scan roots are the same folder (ignores a trailing
/// separator; case-insensitive on Windows).
pub fn same_root(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim_end_matches(['/', '\\']).replace('\\', "/");
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    norm(a) == norm(b)
}

pub struct HistoryStore {
    dir: PathBuf,
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    File::open(path)
        .ok()
        .and_then(|f| serde_json::from_reader(BufReader::new(f)).ok())
        .unwrap_or_default()
}

/// Writes through a temp file and renames, so a crash never leaves half a file.
fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    serde_json::to_writer(BufWriter::new(File::create(&tmp)?), value).map_err(io::Error::other)?;
    fs::rename(tmp, path)
}

impl HistoryStore {
    pub fn new(dir: impl Into<PathBuf>) -> HistoryStore {
        HistoryStore { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    fn snapshot_path(&self, id: &str) -> PathBuf {
        self.dir.join("snapshots").join(format!("{id}.json.gz"))
    }

    fn index(&self) -> Vec<SnapshotMeta> {
        read_json(&self.index_path())
    }

    /// Saves a snapshot (assigning its id) and prunes old ones of the same root.
    pub fn save(&self, mut snap: Snapshot) -> io::Result<SnapshotMeta> {
        fs::create_dir_all(self.dir.join("snapshots"))?;
        let mut index = self.index();
        let mut id = format!("{}-{:08x}", snap.taken_at, fnv32(&snap.root));
        while index.iter().any(|m| m.id == id) {
            id.push('x'); // two scans of one root within a second
        }
        snap.id = id.clone();
        let file = File::create(self.snapshot_path(&id))?;
        let mut gz = GzEncoder::new(BufWriter::new(file), Compression::default());
        serde_json::to_writer(&mut gz, &snap).map_err(io::Error::other)?;
        gz.finish()?;

        let meta = SnapshotMeta {
            id,
            root: snap.root.clone(),
            taken_at: snap.taken_at,
            scanned: snap.scanned,
            files: snap.files,
            volume_used: snap.volume_used,
            volume_total: snap.volume_total,
        };
        index.push(meta.clone());
        // Keep the newest MAX_SNAPSHOTS_PER_ROOT of this root.
        let mut same: Vec<&SnapshotMeta> = index.iter().filter(|m| same_root(&m.root, &snap.root)).collect();
        same.sort_by_key(|m| std::cmp::Reverse(m.taken_at));
        let drop: Vec<String> = same.iter().skip(MAX_SNAPSHOTS_PER_ROOT).map(|m| m.id.clone()).collect();
        for id in &drop {
            let _ = fs::remove_file(self.snapshot_path(id));
        }
        index.retain(|m| !drop.contains(&m.id));
        write_json(&self.index_path(), &index)?;
        Ok(meta)
    }

    /// Snapshots of `root`, newest first.
    pub fn list(&self, root: &str) -> Vec<SnapshotMeta> {
        let mut v: Vec<SnapshotMeta> = self.index().into_iter().filter(|m| same_root(&m.root, root)).collect();
        v.sort_by_key(|m| std::cmp::Reverse(m.taken_at));
        v
    }

    /// Every scanned root, for sampling and the history overview.
    pub fn roots(&self) -> Vec<String> {
        let mut roots: Vec<String> = Vec::new();
        for m in self.index() {
            if !roots.iter().any(|r| same_root(r, &m.root)) {
                roots.push(m.root);
            }
        }
        roots
    }

    pub fn load(&self, id: &str) -> io::Result<Snapshot> {
        if id.contains(['/', '\\', '.']) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad snapshot id"));
        }
        let gz = GzDecoder::new(BufReader::new(File::open(self.snapshot_path(id))?));
        serde_json::from_reader(gz).map_err(io::Error::other)
    }

    pub fn delete(&self, id: &str) -> io::Result<()> {
        let mut index = self.index();
        index.retain(|m| m.id != id);
        if !id.contains(['/', '\\', '.']) {
            let _ = fs::remove_file(self.snapshot_path(id));
        }
        write_json(&self.index_path(), &index)
    }

    /// Records drive usage for `mount`. Skipped (returns false) when the last
    /// sample is newer than [`SAMPLE_INTERVAL_SECS`], unless `force`.
    pub fn add_sample(&self, mount: &str, s: Sample, force: bool) -> io::Result<bool> {
        fs::create_dir_all(&self.dir)?;
        let path = self.dir.join("samples.json");
        let mut all: HashMap<String, Vec<Sample>> = read_json(&path);
        let key = all.keys().find(|k| same_root(k, mount)).cloned().unwrap_or_else(|| mount.to_string());
        let list = all.entry(key).or_default();
        if !force && list.last().is_some_and(|l| s.t - l.t < SAMPLE_INTERVAL_SECS) {
            return Ok(false);
        }
        list.push(s);
        if list.len() > MAX_SAMPLES {
            let extra = list.len() - MAX_SAMPLES;
            list.drain(..extra);
        }
        write_json(&path, &all)?;
        Ok(true)
    }

    pub fn samples(&self, mount: &str) -> Vec<Sample> {
        let all: HashMap<String, Vec<Sample>> = read_json(&self.dir.join("samples.json"));
        all.into_iter().find(|(k, _)| same_root(k, mount)).map(|(_, v)| v).unwrap_or_default()
    }
}

/// FNV-1a: a tiny stable hash for ids (std's hasher may change between Rust versions).
fn fnv32(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::snapshot_from_tree;
    use crate::snapshot::tests::sample_tree;

    #[test]
    fn save_list_load_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(d.path());
        let snap = snapshot_from_tree(&sample_tree(), 100, Some(1), Some(2));
        let meta = store.save(snap.clone()).unwrap();
        let later = store.save(snapshot_from_tree(&sample_tree(), 200, None, None)).unwrap();
        let list = store.list("root/");
        assert_eq!(list.iter().map(|m| m.taken_at).collect::<Vec<_>>(), vec![200, 100]);
        let loaded = store.load(&meta.id).unwrap();
        assert_eq!(loaded.folders, snap.folders);
        assert_ne!(meta.id, later.id);
        assert_eq!(store.roots(), vec!["root".to_string()]);
    }

    #[test]
    fn old_snapshots_are_pruned() {
        let d = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(d.path());
        for t in 0..(MAX_SNAPSHOTS_PER_ROOT as i64 + 3) {
            store.save(snapshot_from_tree(&sample_tree(), t, None, None)).unwrap();
        }
        let list = store.list("root");
        assert_eq!(list.len(), MAX_SNAPSHOTS_PER_ROOT);
        assert_eq!(list.last().unwrap().taken_at, 3);
        assert!(store.load(&format!("0-{:08x}", fnv32("root"))).is_err());
    }

    #[test]
    fn load_rejects_path_tricks() {
        let d = tempfile::tempdir().unwrap();
        assert!(HistoryStore::new(d.path()).load("../index").is_err());
    }

    #[test]
    fn samples_are_rate_limited_and_capped() {
        let d = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(d.path());
        let s = |t| Sample { t, used: 1, total: 2 };
        assert!(store.add_sample("C:\\", s(0), false).unwrap());
        assert!(!store.add_sample("C:\\", s(60), false).unwrap()); // too soon
        assert!(store.add_sample("C:\\", s(60), true).unwrap()); // forced (after a scan)
        for i in 0..(MAX_SAMPLES as i64 + 5) {
            store.add_sample("C:\\", s(10_000 + i * SAMPLE_INTERVAL_SECS), false).unwrap();
        }
        assert_eq!(store.samples("C:\\").len(), MAX_SAMPLES);
    }

    #[test]
    fn same_root_ignores_trailing_separator() {
        assert!(same_root("C:\\", "C:"));
        assert!(same_root("/home/x/", "/home/x"));
        assert!(!same_root("/home/x", "/home/y"));
    }
}
