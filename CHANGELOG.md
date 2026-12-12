# Changelog

All notable changes to this project. Versions follow `major.minor.patch`; each
release must have a higher version than the last so installers upgrade in place.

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
