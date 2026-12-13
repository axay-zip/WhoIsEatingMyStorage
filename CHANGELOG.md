# Changelog

All notable changes to this project. Versions follow `major.minor.patch`; each
release must have a higher version than the last so installers upgrade in place.

## [0.5.0] — Phase 5

### Added
- **Fast NTFS scan:** on Windows, running as administrator, scanning a whole NTFS drive reads its file table ($MFT) directly. Measured on a 330 GB system drive with 1,059,286 files: 3.6 s instead of 125.8 s. Falls back to the normal scanner automatically (not admin, not a drive root, not NTFS, or any read problem).
- The fast scan includes folders the normal scan cannot open (for example System Volume Information, 18 GB of restore points on the test drive) and counts hardlinked files once (65,544 duplicate links on the test drive, mostly in Windows\WinSxS).
- "fast NTFS scan" label in Explore; a Drives-page tip to restart as administrator on Windows.
- Developer tool `ntfs_compare` comparing both scanners.

### Changed
- Ghost Space: for fast scans, restore points count as part of the scan and the WinSxS over-count note is no longer shown.

### Postponed
- The macOS bulk-attribute (`getattrlistbulk`) scanner: it cannot be tested on the development machine yet.

## [0.4.0] — Phase 4

### Added
- **Writers page:** apps ranked by bytes written to disk today, in 7 days or in 30 days, with daily sparklines. Measured from each process's own counter about once a minute while the app runs (window or tray). No admin rights, no background service. Daily totals per app are kept for 60 days in the app's data folder.
- **"Probably written by …"** hints next to History's "Grew the most" folders, matched by folder and app names. Shown as a guess.
- Settings switch to turn write tracking off.

### Notes
- Windows counters include all of an app's I/O (some network and pipe traffic too), so Windows numbers are an upper bound.
- Per-folder write tracing (ETW, fanotify, Endpoint Security) was left out on purpose: it needs admin rights or a privileged helper.

## [0.3.0] — Phase 3

### Added
- **Smart Reclaim** page: 46 built-in rules for Windows, macOS and Linux (dependency and build folders, package-manager caches, browser caches, temporary files, crash dumps, old installers in Downloads, Docker and WSL disks, Windows Update leftovers …). Each finding has a safety label; trash-type findings can be ticked and moved to the Recycle Bin / Trash after a confirmation, others show the command or steps to run. Nothing is counted twice.
- **Themes:** System, Light, Dark and Sea Glass, plus three trend-inspired themes that change elements, not just colours: **Funky 90s** (Memphis confetti background, black outlines, hard offset shadows, poster type, emoji icons, outlined charts), **Brutalist** (square corners, 3 px black borders, monospace text, upper-case headings, inverted selections) and **Clay** (claymorphism: very round, puffy surfaces, bouncy press feedback). The window title bar and charts follow the theme.
- Press feedback on buttons, nav items and theme cards (off with reduced motion).
- **New layout:** a sidebar with Drives, Explore, Reclaim, History, Ghost Space and Settings pages, and a drive-fill gauge. The Drives page lists folders scanned before.

### Changed
- Settings moved from a dialog to its own page.

## [0.2.0] — Phase 2

### Added
- **Scan history.** Every finished scan is saved as a compact snapshot (folders of 1 MiB or more) in the app's data folder.
- **Compare with an older scan.** New "Growth" colour mode (red = grew, blue = shrank) and a "What grew" list that points at the deepest folder responsible.
- **Disk-full forecast** from drive-usage samples, with a usage sparkline. Samples are taken after each scan and at most hourly while the app runs. No automatic scans.
- **Settings:** the close button can quit the app or keep it running in the system tray / menu bar.
- **Export chart image:** save the current chart as PNG or copy it to the clipboard.
- **Versioning:** one version in `package.json`, `npm run version:set -- x.y.z`, version shown in Settings.
- Installing a newer version replaces the old one (fixed MSI upgrade code, per-user NSIS install, single running instance).

## [0.1.0] — Phase 1

### Added
- Parallel metadata-only scanner; sunburst, treemap and icicle/flame views; synced folder table; Ghost Space explainer; Move to Trash; permission help.
