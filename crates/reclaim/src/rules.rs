//! The built-in rule table: places that are usually safe to clean, with how
//! safe they are and how to clean them.
//!
//! Every rule is written for one OS (or all). Cleanup commands are shown to
//! the user to copy; the app never runs them itself.

use serde::Serialize;

/// Which OS a rule applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Os {
    Any,
    Windows,
    MacOs,
    Linux,
}

impl Os {
    /// The OS this binary runs on.
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }

    /// Windows and macOS file systems are case-insensitive by default.
    pub fn case_insensitive(self) -> bool {
        matches!(self, Os::Windows | Os::MacOs)
    }
}

/// How safe it is to remove what a rule finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Safety {
    /// Rebuilt or re-downloaded automatically when needed.
    Regenerable,
    /// Usually fine to remove; an app may need to recreate settings or caches.
    ProbablySafe,
    /// May hold something you want; look before removing.
    ReviewFirst,
}

/// How a rule's findings are cleaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Cleanup {
    /// Move the whole folder to the Trash.
    TrashFolder,
    /// Move everything inside the folder to the Trash, keeping the folder.
    TrashContents,
    /// Move the matched files to the Trash.
    TrashFiles,
    /// A command the user can copy and run (the app never runs it).
    Command { text: &'static str },
    /// Instructions to follow in the OS or another app.
    Manual { text: &'static str },
}

impl Cleanup {
    /// True for cleanups the app performs itself (always via the Trash).
    pub fn is_trash(self) -> bool {
        matches!(self, Cleanup::TrashFolder | Cleanup::TrashContents | Cleanup::TrashFiles)
    }
}

/// What a rule looks for.
#[derive(Debug, Clone, Copy)]
pub enum Matcher {
    /// A folder with this name. If `siblings` is not empty, one of them must
    /// exist next to it; if `child` is set, it must exist inside it.
    DirName { name: &'static str, siblings: &'static [&'static str], child: Option<&'static str> },
    /// A folder named one of `names` that has a folder called `ancestor` above it.
    DirUnder { names: &'static [&'static str], ancestor: &'static str },
    /// A folder whose path ends with these names (`"*"` matches any one name).
    PathSuffix(&'static [&'static str]),
    /// Files in a folder named `dir` with one of `exts`, unmodified for `days` days.
    OldFilesIn { dir: &'static str, exts: &'static [&'static str], days: u32 },
    /// A file with this exact name.
    FileName(&'static str),
}

/// One reclaim rule.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub id: &'static str,
    pub title: &'static str,
    pub explanation: &'static str,
    pub os: Os,
    pub safety: Safety,
    pub matcher: Matcher,
    pub cleanup: Cleanup,
    /// "Container" rules (Temp, Caches) let other rules match inside them;
    /// their own size then leaves out what those rules found.
    pub container: bool,
}

const fn rule(id: &'static str, title: &'static str, explanation: &'static str, os: Os, safety: Safety, matcher: Matcher, cleanup: Cleanup) -> Rule {
    Rule { id, title, explanation, os, safety, matcher, cleanup, container: false }
}

const fn container(id: &'static str, title: &'static str, explanation: &'static str, os: Os, safety: Safety, matcher: Matcher, cleanup: Cleanup) -> Rule {
    Rule { id, title, explanation, os, safety, matcher, cleanup, container: true }
}

use Cleanup::*;
use Matcher::*;
use Os::*;
use Safety::*;

const INSTALLER_EXTS: &[&str] = &["exe", "msi", "dmg", "pkg", "iso", "zip", "7z", "rar", "deb", "rpm", "appimage", "tar", "gz", "xz"];

/// All rules. Order matters only for display.
pub const RULES: &[Rule] = &[
    // ---- Developer build output and dependency folders (any OS) ----
    rule("node_modules", "Node.js dependencies (node_modules)", "Installed packages of a JavaScript project. Reinstall any time with npm install, pnpm install or yarn.", Any, Regenerable, DirName { name: "node_modules", siblings: &["package.json"], child: None }, TrashFolder),
    rule("rust_target", "Rust build output (target)", "Compiled files of a Rust project. Rebuilt by cargo build; cargo clean does the same as removing it.", Any, Regenerable, DirName { name: "target", siblings: &["Cargo.toml"], child: None }, TrashFolder),
    rule("gradle_build", "Gradle build output (build)", "Compiled files of a Gradle/Android project. Rebuilt on the next build.", Any, Regenerable, DirName { name: "build", siblings: &["build.gradle", "build.gradle.kts"], child: None }, TrashFolder),
    rule("next_build", "Next.js build cache (.next)", "Build output of a Next.js app. Rebuilt by next build or next dev.", Any, Regenerable, DirName { name: ".next", siblings: &["package.json"], child: None }, TrashFolder),
    rule("pycache", "Python bytecode (__pycache__)", "Compiled Python files. Python recreates them automatically.", Any, Regenerable, DirName { name: "__pycache__", siblings: &[], child: None }, TrashFolder),
    rule("python_venv", "Python virtual environments", "Packages installed for one Python project. Recreate with python -m venv and reinstall the project's requirements.", Any, ProbablySafe, DirName { name: ".venv", siblings: &[], child: Some("pyvenv.cfg") }, TrashFolder),
    rule("python_venv2", "Python virtual environments", "Packages installed for one Python project. Recreate with python -m venv and reinstall the project's requirements.", Any, ProbablySafe, DirName { name: "venv", siblings: &[], child: Some("pyvenv.cfg") }, TrashFolder),
    rule("gradle_cache", "Gradle download cache", "Libraries Gradle downloaded. They are downloaded again when a project needs them.", Any, Regenerable, PathSuffix(&[".gradle", "caches"]), TrashFolder),
    rule("cargo_cache", "Cargo download cache", "Crate archives Cargo downloaded. Downloaded again when needed.", Any, Regenerable, PathSuffix(&[".cargo", "registry", "cache"]), TrashContents),
    rule("maven_repo", "Maven local repository", "Libraries Maven downloaded. Downloaded again when a project builds.", Any, ProbablySafe, PathSuffix(&[".m2", "repository"]), TrashContents),
    rule("nuget_cache", "NuGet package cache", "Packages .NET downloaded. Clear it with the .NET tool so it stays consistent.", Any, ProbablySafe, PathSuffix(&[".nuget", "packages"]), Command { text: "dotnet nuget locals all --clear" }),
    rule("npm_cache", "npm cache", "Packages npm downloaded before. Clear it with npm so its index stays consistent.", Any, Regenerable, PathSuffix(&[".npm", "_cacache"]), Command { text: "npm cache clean --force" }),
    rule("firefox_cache", "Firefox cache", "Web pages and images Firefox saved to load sites faster. Close Firefox first.", Any, Regenerable, DirName { name: "cache2", siblings: &[], child: None }, TrashContents),
    rule("old_downloads", "Old installers and archives in Downloads", "Installers and archives you downloaded more than 90 days ago. Keep any you still need.", Any, ReviewFirst, OldFilesIn { dir: "Downloads", exts: INSTALLER_EXTS, days: 90 }, TrashFiles),

    // ---- Windows ----
    container("win_user_temp", "Your temporary files", "Files apps left in your Temp folder. Files still in use are skipped.", Windows, ProbablySafe, PathSuffix(&["AppData", "Local", "Temp"]), TrashContents),
    container("win_temp", "Windows temporary files", "Temporary files in the Windows folder. Needs administrator rights; files in use are skipped.", Windows, ProbablySafe, PathSuffix(&["Windows", "Temp"]), TrashContents),
    rule("win_crashdumps", "Crash dumps", "Memory dumps saved when apps crashed. Only useful for reporting those crashes.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "CrashDumps"]), TrashContents),
    rule("win_npm_cache", "npm cache", "Packages npm downloaded before. Clear it with npm so its index stays consistent.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "npm-cache"]), Command { text: "npm cache clean --force" }),
    rule("win_pip_cache", "pip cache", "Python packages pip downloaded before.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "pip", "cache"]), Command { text: "pip cache purge" }),
    rule("win_go_cache", "Go build cache", "Compiled Go packages. Rebuilt when needed.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "go-build"]), Command { text: "go clean -cache" }),
    rule("win_yarn_cache", "Yarn cache", "Packages Yarn downloaded before.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "Yarn", "Cache"]), Command { text: "yarn cache clean" }),
    rule("win_pnpm_store", "pnpm store", "Packages shared by your pnpm projects. Prune removes the ones no project uses.", Windows, Regenerable, PathSuffix(&["AppData", "Local", "pnpm", "store"]), Command { text: "pnpm store prune" }),
    rule("win_browser_cache", "Browser caches (Chrome, Edge, Brave …)", "Web pages and images browsers saved to load sites faster. Close the browser first.", Windows, Regenerable, DirUnder { names: &["Cache", "Code Cache", "GPUCache"], ancestor: "User Data" }, TrashContents),
    rule("win_update_downloads", "Windows Update downloads", "Update files Windows already installed.", Windows, ProbablySafe, PathSuffix(&["Windows", "SoftwareDistribution", "Download"]), Manual { text: "Settings › System › Storage › Temporary files › Windows Update Cleanup." }),
    rule("win_old", "Previous Windows installation", "Kept after a Windows upgrade so you can go back. Removing it makes going back impossible.", Windows, ReviewFirst, DirName { name: "Windows.old", siblings: &[], child: None }, Manual { text: "Settings › System › Storage › Temporary files › Previous Windows installation(s)." }),
    rule("win_winsxs", "Windows component store (WinSxS)", "Old versions of Windows components. Never delete files here by hand; let Windows clean it (administrator command prompt).", Windows, ReviewFirst, PathSuffix(&["Windows", "WinSxS"]), Command { text: "Dism.exe /Online /Cleanup-Image /StartComponentCleanup" }),
    rule("win_recycle", "Recycle Bin", "Files you already deleted. They still use space until the Recycle Bin is emptied.", Windows, ReviewFirst, DirName { name: "$Recycle.Bin", siblings: &[], child: None }, Manual { text: "Right-click the Recycle Bin on the desktop › Empty Recycle Bin." }),
    rule("win_docker", "Docker Desktop data", "Images, containers and volumes of Docker Desktop. Prune removes unused ones; running containers are kept.", Windows, ReviewFirst, PathSuffix(&["AppData", "Local", "Docker", "wsl"]), Command { text: "docker system prune" }),
    rule("win_wsl_disk", "WSL Linux disk image", "The virtual disk of a WSL Linux install. It grows but does not shrink by itself. VERIFY: check the WSL docs for compacting it.", Windows, ReviewFirst, FileName("ext4.vhdx"), Manual { text: "Free space inside Linux first, then run `wsl --shutdown` and compact the disk (see Microsoft's WSL disk-space docs)." }),

    // ---- macOS ----
    container("mac_caches", "App caches", "Data apps saved to work faster. Apps recreate it; quit apps first.", MacOs, ProbablySafe, PathSuffix(&["Library", "Caches"]), TrashContents),
    rule("mac_logs", "App logs", "Log files written by apps.", MacOs, ProbablySafe, PathSuffix(&["Library", "Logs"]), TrashContents),
    rule("mac_derived", "Xcode DerivedData", "Xcode build output and indexes. Rebuilt on the next build.", MacOs, Regenerable, PathSuffix(&["Library", "Developer", "Xcode", "DerivedData"]), TrashContents),
    rule("mac_device_support", "iOS device support files", "Debug symbols for iOS versions. Downloaded again when a device connects.", MacOs, ProbablySafe, PathSuffix(&["Library", "Developer", "Xcode", "iOS DeviceSupport"]), TrashContents),
    rule("mac_xcode_archives", "Xcode archives", "Builds you archived for distribution. Keep the ones you may need to symbolicate crashes.", MacOs, ReviewFirst, PathSuffix(&["Library", "Developer", "Xcode", "Archives"]), TrashContents),
    rule("mac_ios_backups", "iPhone and iPad backups", "Local device backups. Remove only backups you no longer need.", MacOs, ReviewFirst, PathSuffix(&["Library", "Application Support", "MobileSync", "Backup"]), Manual { text: "Finder › your device › Manage Backups…" }),
    rule("mac_trash", "Trash", "Files you already deleted.", MacOs, ReviewFirst, PathSuffix(&[".Trash"]), Manual { text: "Finder › Empty Trash." }),
    rule("mac_docker", "Docker Desktop data", "Images, containers and volumes of Docker Desktop. Prune removes unused ones.", MacOs, ReviewFirst, PathSuffix(&["Library", "Containers", "com.docker.docker"]), Command { text: "docker system prune" }),

    // ---- Linux ----
    container("linux_cache", "App caches (~/.cache)", "Data apps saved to work faster. Apps recreate it; close apps first.", Linux, ProbablySafe, PathSuffix(&["home", "*", ".cache"]), TrashContents),
    rule("linux_pip_cache", "pip cache", "Python packages pip downloaded before.", Linux, Regenerable, PathSuffix(&["home", "*", ".cache", "pip"]), Command { text: "pip cache purge" }),
    rule("linux_go_cache", "Go build cache", "Compiled Go packages. Rebuilt when needed.", Linux, Regenerable, PathSuffix(&["home", "*", ".cache", "go-build"]), Command { text: "go clean -cache" }),
    rule("linux_apt", "APT package downloads", "Package files APT already installed.", Linux, Regenerable, PathSuffix(&["var", "cache", "apt", "archives"]), Command { text: "sudo apt-get clean" }),
    rule("linux_journal", "System journal logs", "Old system logs. Vacuuming keeps the most recent 200 MB.", Linux, ProbablySafe, PathSuffix(&["var", "log", "journal"]), Command { text: "sudo journalctl --vacuum-size=200M" }),
    rule("linux_flatpak", "Unused Flatpak runtimes", "Runtimes no installed Flatpak app uses any more.", Linux, ProbablySafe, PathSuffix(&["var", "lib", "flatpak"]), Command { text: "flatpak uninstall --unused" }),
    rule("linux_snap", "Old Snap revisions", "Snap keeps older versions of each app. List them with snap list --all and remove disabled revisions.", Linux, ReviewFirst, PathSuffix(&["var", "lib", "snapd", "snaps"]), Manual { text: "Run `snap list --all`, then `sudo snap remove <name> --revision=<rev>` for disabled revisions." }),
    rule("linux_trash", "Trash", "Files you already deleted.", Linux, ReviewFirst, PathSuffix(&[".local", "share", "Trash"]), Manual { text: "Empty the Trash in your file manager." }),
    rule("linux_docker", "Docker data", "Images, containers and volumes. Prune removes unused ones.", Linux, ReviewFirst, PathSuffix(&["var", "lib", "docker"]), Command { text: "docker system prune" }),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_ids_are_unique() {
        let mut ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn dangerous_places_are_never_trashed_by_the_app() {
        for id in ["win_winsxs", "win_old", "win_recycle", "mac_ios_backups", "win_wsl_disk"] {
            let r = RULES.iter().find(|r| r.id == id).unwrap();
            assert!(!r.cleanup.is_trash(), "{id} must not be trashed by the app");
        }
    }

    #[test]
    fn temp_and_caches_keep_their_folder() {
        for id in ["win_user_temp", "win_temp", "mac_caches", "linux_cache"] {
            let r = RULES.iter().find(|r| r.id == id).unwrap();
            assert_eq!(r.cleanup, Cleanup::TrashContents);
            assert!(r.container);
        }
    }
}
