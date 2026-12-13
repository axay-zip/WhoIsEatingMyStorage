//! `wie-writers`: which apps write the most to disk, without admin rights.
//!
//! The OS keeps a running "bytes written" total per process. Sampling those
//! totals regularly and taking differences gives bytes written per app per
//! day. See `docs/superpowers/plans/2026-12-13-phase4-app-writers.md`.
//!
//! * [`Tracker`] turns cumulative per-process totals into per-app deltas.
//! * [`WriterLog`] keeps daily totals per app and answers "top N for a period".
//! * [`SysinfoSource`] reads the totals from the OS (via `sysinfo`).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Days of history kept.
pub const KEEP_DAYS: i64 = 60;
const DAY: i64 = 86_400;

/// One process's cumulative counter at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcReading {
    pub pid: u32,
    /// Process start time (Unix seconds); with `pid` it identifies one process run.
    pub start: u64,
    /// App key: lower-case executable file name, e.g. `chrome.exe`.
    pub key: String,
    /// Name shown to the user, e.g. `chrome`.
    pub display: String,
    /// Bytes written since the process started.
    pub total_written: u64,
}

/// Bytes an app wrote since the previous sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    pub key: String,
    pub display: String,
    pub bytes: u64,
}

/// Turns cumulative per-process totals into deltas between samples.
#[derive(Debug, Default)]
pub struct Tracker {
    last: HashMap<(u32, u64), u64>,
    last_sample: Option<i64>,
}

impl Tracker {
    /// Records `readings` taken at `now` and returns what each app wrote since
    /// the previous call, grouped by app.
    ///
    /// * Known process: its counter increase.
    /// * New process that started after the previous sample: its whole total
    ///   (everything it wrote happened since we last looked).
    /// * New process that was already running (including everything on the
    ///   very first call): nothing yet — measured from now on, so lifetime
    ///   totals of long-running apps are not dumped into one moment.
    pub fn observe(&mut self, readings: &[ProcReading], now: i64) -> Vec<Delta> {
        let mut by_app: BTreeMap<String, (String, u64)> = BTreeMap::new();
        let mut next = HashMap::with_capacity(readings.len());
        for r in readings {
            let id = (r.pid, r.start);
            let wrote = match self.last.get(&id) {
                Some(prev) => r.total_written.saturating_sub(*prev),
                None => match self.last_sample {
                    Some(ls) if r.start as i64 >= ls => r.total_written,
                    _ => 0,
                },
            };
            next.insert(id, r.total_written);
            if wrote > 0 {
                let e = by_app.entry(r.key.clone()).or_insert_with(|| (r.display.clone(), 0));
                e.1 += wrote;
            }
        }
        self.last = next; // processes that exited are forgotten
        self.last_sample = Some(now);
        by_app.into_iter().map(|(key, (display, bytes))| Delta { key, display, bytes }).collect()
    }
}

/// Daily bytes written per app, persisted as JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriterLog {
    /// Unix day number -> app key -> bytes.
    pub days: BTreeMap<i64, BTreeMap<String, u64>>,
    /// App key -> display name.
    pub names: BTreeMap<String, String>,
    /// First and latest sample (Unix seconds), to tell the user what period is covered.
    pub first_sample: Option<i64>,
    pub last_sample: Option<i64>,
}

/// One app in a report.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriterStat {
    pub key: String,
    pub display: String,
    pub bytes: u64,
    /// Share of all bytes written in the period, 0..1.
    pub share: f64,
    /// Bytes per day over the period, oldest first (for a sparkline).
    pub daily: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WritersReport {
    pub days: u32,
    pub total: u64,
    pub apps: Vec<WriterStat>,
    pub first_sample: Option<i64>,
    pub last_sample: Option<i64>,
    /// True on Windows, where counters include all I/O (some network/pipe traffic too).
    pub includes_all_io: bool,
}

impl WriterLog {
    pub fn add(&mut self, now: i64, deltas: &[Delta]) {
        self.first_sample.get_or_insert(now);
        self.last_sample = Some(now);
        if deltas.is_empty() {
            return;
        }
        let day = self.days.entry(now.div_euclid(DAY)).or_default();
        for d in deltas {
            *day.entry(d.key.clone()).or_default() += d.bytes;
            self.names.insert(d.key.clone(), d.display.clone());
        }
    }

    /// Drops days older than [`KEEP_DAYS`] and names no longer used.
    pub fn prune(&mut self, now: i64) {
        let oldest = now.div_euclid(DAY) - KEEP_DAYS + 1;
        self.days.retain(|d, _| *d >= oldest);
        let used: std::collections::BTreeSet<&String> = self.days.values().flat_map(|m| m.keys()).collect();
        self.names.retain(|k, _| used.contains(k));
    }

    /// The `limit` apps that wrote the most in the last `days` days (today included).
    pub fn top(&self, now: i64, days: u32, limit: usize) -> WritersReport {
        let days = days.clamp(1, KEEP_DAYS as u32);
        let today = now.div_euclid(DAY);
        let first = today - i64::from(days) + 1;
        let mut totals: HashMap<&String, (u64, Vec<u64>)> = HashMap::new();
        for (day, apps) in self.days.range(first..=today) {
            let idx = (day - first) as usize;
            for (k, b) in apps {
                let e = totals.entry(k).or_insert_with(|| (0, vec![0; days as usize]));
                e.0 += b;
                e.1[idx] += b;
            }
        }
        let total: u64 = totals.values().map(|(b, _)| b).sum();
        let mut apps: Vec<WriterStat> = totals
            .into_iter()
            .map(|(k, (bytes, daily))| WriterStat {
                key: k.clone(),
                display: self.names.get(k).cloned().unwrap_or_else(|| k.clone()),
                bytes,
                share: if total > 0 { bytes as f64 / total as f64 } else { 0.0 },
                daily,
            })
            .collect();
        apps.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.key.cmp(&b.key)));
        apps.truncate(limit);
        WritersReport {
            days,
            total,
            apps,
            first_sample: self.first_sample,
            last_sample: self.last_sample,
            includes_all_io: cfg!(windows),
        }
    }

    /// Loads a log; a missing or damaged file gives an empty log.
    pub fn load(path: &Path) -> WriterLog {
        fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Saves through a temp file so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec(self).map_err(io::Error::other)?)?;
        fs::rename(tmp, path)
    }
}

/// App key and display name from an executable or process name.
pub fn app_names(name: &str) -> (String, String) {
    let key = name.to_lowercase();
    let display = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name).to_string();
    (key, display)
}

/// Reads per-process write totals from the OS.
/// Reads nothing if the OS process list cannot be opened.
pub struct SysinfoSource {
    sys: Option<sysinfo::System>,
}

impl Default for SysinfoSource {
    fn default() -> Self {
        SysinfoSource { sys: sysinfo::System::new().ok() }
    }
}

impl SysinfoSource {
    pub fn read(&mut self) -> Vec<ProcReading> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
        let Some(sys) = self.sys.as_mut() else { return Vec::new() };
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_disk_usage().without_tasks(),
        );
        sys.processes()
            .values()
            .filter(|p| p.thread_kind().is_none()) // Linux lists threads as processes
            .map(|p| {
                let (key, display) = app_names(&p.name().to_string_lossy());
                ProcReading {
                    pid: p.pid().as_u32(),
                    start: p.start_time(),
                    key,
                    display,
                    total_written: p.disk_usage().total_written_bytes,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(pid: u32, start: u64, name: &str, total: u64) -> ProcReading {
        let (key, display) = app_names(name);
        ProcReading { pid, start, key, display, total_written: total }
    }

    #[test]
    fn first_look_only_sets_baselines() {
        let mut t = Tracker::default();
        assert!(t.observe(&[r(1, 10, "chrome.exe", 5_000)], 100).is_empty());
        let d = t.observe(&[r(1, 10, "chrome.exe", 5_300)], 160);
        assert_eq!(d, vec![Delta { key: "chrome.exe".into(), display: "chrome".into(), bytes: 300 }]);
    }

    #[test]
    fn new_process_counts_fully_only_if_it_started_after_last_sample() {
        let mut t = Tracker::default();
        t.observe(&[], 100);
        // Started at 120 (after the sample at 100): all 700 bytes are new.
        // Started at 50 but never seen (e.g. we could not read it before): baseline only.
        let d = t.observe(&[r(2, 120, "cargo", 700), r(3, 50, "old", 9_999)], 160);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].bytes, 700);
    }

    #[test]
    fn processes_of_one_app_are_summed_and_pid_reuse_is_a_new_process() {
        let mut t = Tracker::default();
        t.observe(&[r(1, 10, "Code.exe", 100), r(2, 11, "Code.exe", 100)], 100);
        let d = t.observe(&[r(1, 10, "Code.exe", 150), r(2, 11, "Code.exe", 175)], 160);
        assert_eq!(d[0].bytes, 125);
        assert_eq!(d[0].display, "Code");
        // pid 1 exits and is reused by a different process started at 170.
        let d = t.observe(&[r(1, 170, "other", 40)], 200);
        assert_eq!(d, vec![Delta { key: "other".into(), display: "other".into(), bytes: 40 }]);
    }

    #[test]
    fn counter_going_down_is_not_negative() {
        let mut t = Tracker::default();
        t.observe(&[r(1, 10, "x", 500)], 100);
        assert!(t.observe(&[r(1, 10, "x", 400)], 160).is_empty());
    }

    fn delta(key: &str, bytes: u64) -> Delta {
        Delta { key: key.into(), display: key.into(), bytes }
    }

    #[test]
    fn top_ranks_by_period_with_daily_series() {
        let mut log = WriterLog::default();
        let day0 = 20_000 * DAY;
        log.add(day0, &[delta("a", 10), delta("b", 50)]);
        log.add(day0 + DAY, &[delta("a", 100)]);
        log.add(day0 + 2 * DAY, &[delta("b", 5)]);
        let now = day0 + 2 * DAY + 10;
        let week = log.top(now, 7, 10);
        assert_eq!(week.apps.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(week.total, 165);
        assert_eq!(week.apps[0].daily.len(), 7);
        assert_eq!(&week.apps[0].daily[4..], &[10, 100, 0]);
        let today = log.top(now, 1, 10);
        assert_eq!(today.apps.len(), 1);
        assert_eq!(today.apps[0].key, "b");
        assert!((today.apps[0].share - 1.0).abs() < 1e-9);
    }

    #[test]
    fn prune_drops_old_days_and_unused_names() {
        let mut log = WriterLog::default();
        log.add(0, &[delta("old", 1)]);
        log.add(100 * DAY, &[delta("new", 1)]);
        log.prune(100 * DAY);
        assert_eq!(log.days.len(), 1);
        assert!(!log.names.contains_key("old"));
    }

    #[test]
    fn save_and_load_roundtrip_and_bad_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("writers.json");
        let mut log = WriterLog::default();
        log.add(5 * DAY, &[delta("a", 7)]);
        log.save(&p).unwrap();
        assert_eq!(WriterLog::load(&p), log);
        fs::write(&p, b"{broken").unwrap();
        assert_eq!(WriterLog::load(&p), WriterLog::default());
    }

    #[test]
    fn source_reads_this_process() {
        let mut s = SysinfoSource::default();
        let me = std::process::id();
        assert!(s.read().iter().any(|p| p.pid == me));
    }
}
