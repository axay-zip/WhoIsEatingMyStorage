# whoiseatingmystorage

[![CI](https://github.com/axay-zip/WhoIsEatingMyStorage/actions/workflows/ci.yml/badge.svg)](https://github.com/axay-zip/WhoIsEatingMyStorage/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A cross-platform disk usage analyzer. It scans a drive or folder, shows where
the space goes as a **zoomable sunburst**, a **squarified treemap** or an
**icicle / flame chart**, and explains the space a normal scan can't see with
**Ghost Space**.

> Status: version 0.5.0 — Phase 5 (desktop). Tested on Windows 11 and on Linux (Ubuntu 24.04
> under WSL, library tests and Ghost Space report). macOS support is written
> but not yet tested.

<!-- Add a screenshot here, e.g. docs/screenshot.png. Use a scan of a demo folder, not your real disk. -->

## Features

- **Sidebar layout.** Drives, Explore, Reclaim, History and Ghost Space each have their own page;
  the sidebar shows how full the scanned drive is.
- **Fast NTFS scan** (Phase 5). On Windows, when the app runs as administrator and you scan a
  whole NTFS drive, it reads the drive's file table directly instead of listing every folder.
  On a 330 GB system drive with 1 million files: 3.6 seconds instead of about 2 minutes. It also
  includes protected folders such as System Volume Information and counts hardlinks once, so the
  Windows folder is no longer over-counted. In every other case the normal scanner runs.
- **Who's writing to your disk** (Phase 4). The Writers page ranks apps by how many bytes they
  wrote today, in the last 7 days or 30 days, with a daily sparkline. It reads each app's own
  "bytes written" counter about once a minute while the app is open or in the tray, without admin
  rights. On Windows those counters include all of an app's I/O, so the numbers are an upper bound.
  History's "Grew the most" list adds a guess like *probably Docker* when a folder name matches an
  app that wrote a lot. Turn it off in Settings.
- **Smart Reclaim** (Phase 3). Finds caches, build output (`node_modules`, `target`, Gradle `build`),
  temporary files, crash dumps, browser caches and old installers in Downloads. Each finding is
  labelled *Rebuilt automatically*, *Probably safe* or *Review first*. Tick items and move them to the
  Recycle Bin / Trash, or copy the tool's own cleanup command (for example `npm cache clean --force`).
  The app never runs those commands and never deletes permanently.
- **Seven themes** (Settings › Theme). System, Light, Dark and Sea Glass are calm colour themes.
  Funky 90s, Brutalist and Clay, inspired by current UI trends, also change shapes, borders,
  shadows, fonts and icons: Memphis confetti with black outlines, hard shadows and emoji (Funky 90s);
  square black-and-white blocks with loud type (Brutalist); and soft, puffy shapes (Clay).
  Buttons and menu items respond to presses in each theme's own way, which is turned off when
  your system asks for reduced motion.
- **Three views, one model.** Switch between sunburst, treemap and icicle/flame
  (keys `1` `2` `3`, `F` flips icicle ↔ flame). The zoom position, selection and
  colours stay the same when you switch.
- **Zoom with animation.** Click a folder to zoom in. Click the centre, the top
  row or press `Backspace`/`Esc` to zoom out. Breadcrumbs show where you are.
- **Synced folder table.** Hovering a row highlights its shape and the other way round.
- **Colour by** file type, last-modified age or folder depth. The legend is always shown.
- **Two sizes.** *On disk* (allocated) or *content size* (logical). Sparse,
  compressed and cloud-only files show the difference.
- **Ghost Space** (hero feature). Compares the space the OS reports as used with
  what the scan found, and lists the reasons for the gap:

  | OS | What it checks |
  |---|---|
  | Windows | Shadow copies, the NTFS file table ($MFT), hibernation and page files, WinSxS hardlinks |
  | macOS | APFS local snapshots, other volumes in the same APFS container |
  | Linux | Blocks reserved for root, deleted files still held open by a program |
  | All | Folders that could not be read, online-only cloud files, hardlinks |

  Whatever is left over is shown honestly as "Unexplained".
- **History and growth** (Phase 2). Every scan is saved as a compact snapshot.
  Pick an earlier scan in the **History** tab to compare: folders turn red (grew)
  or blue (shrank), and a "Grew the most" list points at the deepest folder
  responsible.
- **Disk-full forecast.** Drive usage is sampled after each scan and about once an
  hour while the app runs (no scanning). With at least 12 hours of samples the app
  estimates when the drive fills up.
- **Share the chart.** *Save image…* or *Copy image* exports the current chart as a
  PNG with the folder path, size, date and legend. The image includes the folder
  path, so check it before sharing.
- **Run in the background.** Settings › *When I close the window*: quit, or keep
  running in the system tray / menu bar.
- **Safe actions.** *Show in Explorer/Finder/Files* and *Move to Trash*. Moving
  to the Trash always asks first and never deletes permanently.
- **Safe scanning.** The scanner reads only file metadata: never file contents.
  It never follows symlinks or junctions, never crosses into other mounted
  drives, and never downloads OneDrive/iCloud online-only files.
- **Private.** No network access and no telemetry.
- **Fast enough for big disks.** The scan runs in parallel. The UI only ever
  receives a trimmed view of at most 5,000 items, so the charts stay fast even
  with millions of files.

## Requirements

| Tool | Version |
|---|---|
| Rust (via rustup) | 1.94 or newer |
| Node.js | 20 or newer (with npm) |
| Windows | Microsoft C++ Build Tools ("Desktop development with C++"); WebView2 (preinstalled on Windows 10/11) |
| macOS | Xcode Command Line Tools |
| Linux (Debian/Ubuntu) | `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` |

See the Tauri prerequisites guide for other Linux distributions:
<https://tauri.app/start/prerequisites/>

## Installation

```bash
git clone https://github.com/axay-zip/WhoIsEatingMyStorage.git whoiseatingmystorage
cd whoiseatingmystorage
npm ci
```

On Debian/Ubuntu, install the system libraries first:

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

## Running

```bash
npm run tauri dev        # development build with hot reload
npm run tauri build      # release installers in target/release/bundle/
```

Tests and checks:

```bash
cargo test --workspace   # Rust: scanner, volumes, Ghost Space, app commands
npm test                 # TypeScript: layouts, colours, tweening, state
npm run check            # Svelte/TypeScript type check
```

Developer tools that skip the UI:

```bash
# Print the ten largest children of a folder
cargo run -p wie-scanner --example scan --release -- /path/to/folder
# Print the Ghost Space report of a whole drive as JSON
cargo run -p wie-ghost --example report --release -- /
# Print what Smart Reclaim finds in a folder
cargo run -p wie-reclaim --example reclaim --release -- /path/to/folder
# Windows, as administrator: compare the NTFS file-table scan with the folder walk
cargo run -p wie-scanner --example ntfs_compare --release -- C:\
# Print which apps wrote the most in the next 15 seconds
cargo run -p wie-writers --example writers --release -- 15
```

## Versions and updates

The version lives in one place, `package.json`. `tauri.conf.json` reads it from there,
and the Cargo workspace is kept in step by a script:

```bash
npm run version:set -- 0.3.0     # refuses versions that are not higher than the current one
npm run tauri build
```

Installing a newer build replaces the old one instead of adding a second copy:

- **Windows NSIS** (`*-setup.exe`): installs per user into `%LOCALAPPDATA%\whoiseatingmystorage`.
  A newer installer upgrades in place. If the app is running, the installer asks to close it first.
  Verified: install 0.1.0, then 0.2.0 → one entry, version 0.2.0.
- **Windows MSI**: a fixed `upgradeCode` in `tauri.conf.json` makes a newer MSI replace the older one.
  Pick **one** installer type for your users: NSIS and MSI installs do not replace each other.
- **macOS DMG**: drag the new app over the old one in Applications.
- **Linux deb**: `sudo apt install ./whoiseatingmystorage_x.y.z_amd64.deb` upgrades the installed package.
  AppImage: replace the file.

Upgrades depend on three things that must **never change** after your first release:
the bundle identifier (`dev.wie.app`), the product name, and the MSI `upgradeCode`.
Versions must be plain numbers (`major.minor.patch`) because MSI does not accept tags like `-beta`.
Only one copy of the app runs at a time. Starting it again brings the running window forward,
including when it is hidden in the tray.

History, usage samples and settings are kept in the app's data and config folders
(shown in Settings) and survive upgrades.

## Configuration

The app needs **no environment variables**. Settings (close-button behaviour) are saved in
`settings.json` in the app's config folder, and scan history in `history/` in its data folder. View preferences
(chart type, orientation, colour mode, size mode) are saved in the app's local
storage under the keys `wie.viewMode`, `wie.icicleOrientation`, `wie.colorMode` and `wie.sizeMode`.

Optional build-time variables are listed in [.env.example](.env.example):

| Variable | Used for |
|---|---|
| `TAURI_DEV_HOST` | Dev server host when developing against another device |
| `APPLE_SIGNING_IDENTITY`, `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` | macOS code signing (release builds) — VERIFY names in Tauri docs |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | macOS notarization (release builds) — VERIFY names in Tauri docs |

Before publishing your own builds, change the bundle identifier `dev.wie.app` in
[src-tauri/tauri.conf.json](src-tauri/tauri.conf.json) to a reverse domain you control.

## Usage example

1. Start the app and click a drive card, for example `C:\` or `/`.
2. Watch the live counters while it scans. Finished top-level folders appear as growing bars.
3. In the sunburst, hover a slice to see its size, file count and age. Click `Users` to zoom in.
4. Press `2` for the treemap to spot single huge files. Press `3` and then `F` for the flame view.
5. Open **Ghost Space** on the right. For example, on Windows it may say
   *"113 folders could not be read · needs admin"*. Click **Restart as admin**
   to measure shadow copies and the NTFS table too.
6. Right-click a large folder you no longer need, choose **Move to Trash…**, and confirm.

## Privileges

The app runs as a normal user. More access lets it see more:

| OS | Without extra rights | With extra rights |
|---|---|---|
| Windows | Most of the drive; some system folders are denied | **Administrator**: fast NTFS file-table scan of whole drives (all folders, hardlinks counted once), shadow copy storage, NTFS table size |
| macOS | Home folder minus privacy-protected folders | **Full Disk Access** (System Settings › Privacy & Security): Mail, Messages, Safari, other users |
| Linux | Your files and world-readable folders | **root**: everything, including other users' open deleted files |

Known Phase 1 limits:

- Without administrator rights, Windows hardlinks (mainly `Windows\WinSxS`) are counted once per
  link, so the Windows folder can look bigger than it is. Ghost Space flags this. The fast NTFS scan
  (as administrator) counts them once.
- The Mac App Store and Flatpak/Snap sandboxes block whole-disk scans, so builds
  are shipped as MSI/NSIS, DMG, AppImage and deb instead.

## Project structure

```
crates/scanner   parallel metadata-only walker, arena tree, pruned views
crates/volumes   drive list and OS-reported used/free space
crates/ghost     Ghost Space reconciliation and per-OS detectors
crates/history   scan snapshots, growth diff, usage samples, forecast
crates/reclaim   Smart Reclaim rules and matching
crates/writers   per-app disk-write tracking (Phase 4)
scripts          version:set script
src-tauri        Tauri app: commands, scan lifecycle, permissions
src              Svelte UI: pages (src/lib/pages), charts (src/lib/viz), components, themes
docs/superpowers design doc and implementation plan
licenses         license texts of bundled third-party libraries
```

## Roadmap

~~Phase 2: scan history and growth diff, "disk full in N days" forecast~~ (done in 0.2.0) · ~~Phase 3: smart reclaim suggestions~~ (done in 0.3.0) · ~~Phase 4: which apps write the data~~ (per-app totals,
done in 0.4.0; per-folder tracing left out by choice) · ~~Phase 5: faster scanners~~ (NTFS file table,
done in 0.5.0; the macOS bulk-attribute scanner is postponed until it can be tested on a Mac) ·
Phase 6: Android app and iOS viewer. See the [design doc](docs/superpowers/specs/2026-12-12-whoiseatingmystorage-design.md).

## Acknowledgements

This project is built on these open source projects. Thank you to their authors.

- [Tauri](https://tauri.app) and its [dialog and opener plugins](https://github.com/tauri-apps/plugins-workspace) — app shell and native dialogs
- [Svelte](https://svelte.dev) — UI framework
- [Vite](https://vite.dev) — dev server and bundler
- [d3-hierarchy](https://d3js.org/d3-hierarchy/) — partition and squarified treemap layouts
- [rayon](https://github.com/rayon-rs/rayon) — parallel directory walking
- [serde](https://serde.rs) and [serde_json](https://github.com/serde-rs/json) — data exchange with the UI
- [bitflags](https://github.com/bitflags/bitflags) — node flags
- [sysinfo](https://github.com/GuillaumeGomez/sysinfo) — mounted drive list
- [windows-rs / windows-sys](https://github.com/microsoft/windows-rs) — Win32 API bindings
- [wmi-rs](https://github.com/ohadravid/wmi-rs) — shadow copy storage via WMI
- [rust-plist](https://github.com/ebarnard/rust-plist) — parsing `diskutil` output on macOS
- [trash](https://github.com/ArturKovacs/trash) — moving items to the Recycle Bin / Trash
- [flate2](https://github.com/rust-lang/flate2-rs) — compressing saved scans
- [arboard](https://github.com/1Password/arboard) (via the Tauri clipboard plugin) — copying chart images
- Tauri [single-instance and clipboard-manager plugins](https://github.com/tauri-apps/plugins-workspace)
- [libc](https://github.com/rust-lang/libc) — Unix system calls
- [Vitest](https://vitest.dev), [TypeScript](https://www.typescriptlang.org), [svelte-check](https://github.com/sveltejs/language-tools), [tempfile](https://github.com/Stebalien/tempfile) — testing and type checking

Full list with versions and licenses: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Contributing and security

Bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).
Please report security problems privately as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE) for this project's own code. Third-party components keep their
own licenses. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) and [licenses/](licenses/).
