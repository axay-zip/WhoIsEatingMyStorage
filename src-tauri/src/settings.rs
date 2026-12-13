//! User settings, stored as `<app config dir>/settings.json`.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// What the window's close button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CloseBehavior {
    /// Quit the app (default).
    #[default]
    Quit,
    /// Hide the window and keep running in the system tray / menu bar.
    Tray,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub close_behavior: CloseBehavior,
    /// Sample how many bytes each app writes (Phase 4). On by default.
    pub track_writers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { close_behavior: CloseBehavior::Quit, track_writers: true }
    }
}

const FILE: &str = "settings.json";

impl Settings {
    /// Loads settings; a missing or unreadable file gives the defaults.
    pub fn load(dir: &Path) -> Settings {
        fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join("settings.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
        fs::rename(tmp, dir.join(FILE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_bad_file_gives_defaults() {
        let d = std::env::temp_dir().join(format!("wie-settings-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        assert_eq!(Settings::load(&d), Settings::default());
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FILE), b"{not json").unwrap();
        assert_eq!(Settings::load(&d).close_behavior, CloseBehavior::Quit);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn old_settings_file_turns_writer_tracking_on() {
        let d = std::env::temp_dir().join(format!("wie-settings-old-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FILE), br#"{"closeBehavior":"tray"}"#).unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.close_behavior, CloseBehavior::Tray);
        assert!(s.track_writers);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn save_then_load_roundtrip() {
        let d = std::env::temp_dir().join(format!("wie-settings-rt-{}", std::process::id()));
        let s = Settings { close_behavior: CloseBehavior::Tray, track_writers: false };
        s.save(&d).unwrap();
        assert_eq!(Settings::load(&d), s);
        assert!(String::from_utf8(fs::read(d.join(FILE)).unwrap()).unwrap().contains("\"tray\""));
        let _ = fs::remove_dir_all(&d);
    }
}
