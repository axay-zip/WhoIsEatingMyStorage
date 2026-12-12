# Changelog

All notable changes to this project. Versions follow `major.minor.patch`; each
release must have a higher version than the last so installers upgrade in place.

## [0.3.0] — Phase 3

### Added
- **Smart Reclaim** page: about 50 built-in rules for Windows, macOS and Linux (dependency and build folders, package-manager caches, browser caches, temporary files, crash dumps, old installers in Downloads, Docker and WSL disks, Windows Update leftovers …). Each finding has a safety label; trash-type findings can be ticked and moved to the Recycle Bin / Trash after a confirmation, others show the command or steps to run. Nothing is counted twice.
- **Themes:** System, Light, Dark, Funky and Sea Glass. The window title bar and charts follow the theme.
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
