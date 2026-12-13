//! Long-lived app services: scan history, usage sampling, settings and the
//! tray icon.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use wie_history::{HistoryStore, Sample, snapshot_from_tree};
use wie_scanner::Tree;
use wie_volumes::VolumeInfo;
use wie_writers::{SysinfoSource, Tracker, WriterLog, WritersReport};

use crate::settings::{CloseBehavior, Settings};

/// How often the background thread checks drive usage. Samples are stored
/// at most once an hour per drive (see `wie_history::SAMPLE_INTERVAL_SECS`).
const SAMPLE_CHECK_EVERY: Duration = Duration::from_secs(10 * 60);
const TRAY_ID: &str = "main";

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// How often per-app write counters are read.
const WRITER_SAMPLE_EVERY: Duration = Duration::from_secs(60);
/// The writers log is saved every this many samples (and pruned).
const WRITER_SAVE_EVERY: u32 = 5;

/// Per-app write tracking state (Phase 4).
struct Writers {
    source: SysinfoSource,
    tracker: Tracker,
    log: WriterLog,
    unsaved: u32,
}

pub struct Services {
    pub history: HistoryStore,
    config_dir: PathBuf,
    settings: Mutex<Settings>,
    writers: Mutex<Writers>,
    writers_path: PathBuf,
}

impl Services {
    pub fn new(data_dir: &Path, config_dir: &Path) -> Services {
        let writers_path = data_dir.join("history").join("writers.json");
        Services {
            history: HistoryStore::new(data_dir.join("history")),
            config_dir: config_dir.to_path_buf(),
            settings: Mutex::new(Settings::load(config_dir)),
            writers: Mutex::new(Writers {
                source: SysinfoSource::default(),
                tracker: Tracker::default(),
                log: WriterLog::load(&writers_path),
                unsaved: 0,
            }),
            writers_path,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().expect("settings poisoned").clone()
    }

    pub fn set_settings(&self, s: Settings) -> std::io::Result<()> {
        s.save(&self.config_dir)?;
        if !s.track_writers {
            // Forget baselines so turning tracking back on does not count the gap.
            let mut w = self.writers.lock().expect("writers poisoned");
            w.tracker = Tracker::default();
            let _ = w.log.save(&self.writers_path);
            w.unsaved = 0;
        }
        *self.settings.lock().expect("settings poisoned") = s;
        Ok(())
    }

    /// One writer sample: read every process's write counter and add the
    /// differences to today's totals. Does nothing when tracking is off.
    pub fn sample_writers(&self) {
        if !self.settings().track_writers {
            return;
        }
        let now = now_secs();
        let mut w = self.writers.lock().expect("writers poisoned");
        let readings = w.source.read();
        let deltas = w.tracker.observe(&readings, now);
        w.log.add(now, &deltas);
        w.unsaved += 1;
        if w.unsaved >= WRITER_SAVE_EVERY {
            w.log.prune(now);
            if let Err(e) = w.log.save(&self.writers_path) {
                eprintln!("writers: could not save: {e}");
            }
            w.unsaved = 0;
        }
    }

    /// Top writers over the last `days` days.
    pub fn writers_report(&self, days: u32) -> WritersReport {
        self.writers.lock().expect("writers poisoned").log.top(now_secs(), days, 30)
    }

    /// Saves a snapshot of a finished scan and a forced usage sample.
    /// Failures are logged and ignored: history must never break a scan.
    pub fn record_scan(&self, tree: &Tree, volume: Option<&VolumeInfo>) {
        let t = now_secs();
        let snap = snapshot_from_tree(tree, t, volume.map(|v| v.used), volume.map(|v| v.total));
        if let Err(e) = self.history.save(snap) {
            eprintln!("history: could not save snapshot: {e}");
        }
        if let Some(v) = volume {
            let s = Sample { t, used: v.used, total: v.total };
            if let Err(e) = self.history.add_sample(&v.mount.to_string_lossy(), s, true) {
                eprintln!("history: could not save sample: {e}");
            }
        }
    }

    /// One pass of background sampling: every drive that has been scanned
    /// before gets a usage sample (rate-limited to one per hour). No scanning.
    pub fn sample_known_drives(&self) {
        let vols = wie_volumes::list_volumes();
        let mut done: Vec<PathBuf> = Vec::new();
        for root in self.history.roots() {
            let Some(mount) = wie_volumes::longest_mount_prefix(
                &vols.iter().map(|v| v.mount.clone()).collect::<Vec<_>>(),
                Path::new(&root),
            ) else {
                continue;
            };
            if done.contains(&mount) {
                continue;
            }
            if let Some(v) = vols.iter().find(|v| v.mount == mount) {
                let s = Sample { t: now_secs(), used: v.used, total: v.total };
                let _ = self.history.add_sample(&v.mount.to_string_lossy(), s, false);
            }
            done.push(mount);
        }
    }
}

/// Starts the background sampling threads (they run while the app runs,
/// including in the tray): drive usage for the forecast, and per-app writes.
pub fn start_sampler(services: Arc<Services>) {
    let drives = services.clone();
    thread::spawn(move || {
        loop {
            drives.sample_known_drives();
            thread::sleep(SAMPLE_CHECK_EVERY);
        }
    });
    thread::spawn(move || {
        loop {
            services.sample_writers();
            thread::sleep(WRITER_SAMPLE_EVERY);
        }
    });
}

/// Shows, un-minimises and focuses the main window.
pub fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Creates or removes the tray icon to match the close behaviour.
pub fn sync_tray(app: &AppHandle, behavior: CloseBehavior) -> tauri::Result<()> {
    match (behavior, app.tray_by_id(TRAY_ID)) {
        (CloseBehavior::Tray, None) => {
            let open = MenuItem::with_id(app, "open", "Open whoiseatingmystorage", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut builder = TrayIconBuilder::with_id(TRAY_ID)
                .tooltip("whoiseatingmystorage")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            builder.build(app)?;
        }
        (CloseBehavior::Quit, Some(_)) => {
            let _ = app.remove_tray_by_id(TRAY_ID);
        }
        _ => {}
    }
    Ok(())
}
