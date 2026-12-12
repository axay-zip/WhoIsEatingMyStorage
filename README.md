# whoiseatingmystorage

A cross-platform disk usage analyzer. It scans a drive or folder, shows where
the space goes as a **zoomable sunburst**, a **squarified treemap** or an
**icicle / flame chart**, and explains the space a normal scan can't see with
**Ghost Space**.

> Status: Phase 1 (desktop). Tested on Windows 11 and on Linux (Ubuntu 24.04
> under WSL, library tests and Ghost Space report). macOS support is written
> but not yet tested.

<!-- Add a screenshot here, e.g. docs/screenshot.png. Use a scan of a demo folder, not your real disk. -->

## Features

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
git clone <your-fork-url> whoiseatingmystorage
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
```

## Configuration

The app needs **no environment variables** and no config file. View preferences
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
| Windows | Most of the drive; some system folders are denied | **Administrator**: shadow copy storage, NTFS table size, more folders |
| macOS | Home folder minus privacy-protected folders | **Full Disk Access** (System Settings › Privacy & Security): Mail, Messages, Safari, other users |
| Linux | Your files and world-readable folders | **root**: everything, including other users' open deleted files |

Known Phase 1 limits:

- Windows hardlinks (mainly `Windows\WinSxS`) are counted once per link, so the
  Windows folder can look bigger than it is. Ghost Space flags this.
- The Mac App Store and Flatpak/Snap sandboxes block whole-disk scans, so builds
  are shipped as MSI/NSIS, DMG, AppImage and deb instead.

## Project structure

```
crates/scanner   parallel metadata-only walker, arena tree, pruned views
crates/volumes   drive list and OS-reported used/free space
crates/ghost     Ghost Space reconciliation and per-OS detectors
src-tauri        Tauri app: commands, scan lifecycle, permissions
src              Svelte UI: views (src/lib/viz), components, state
docs/superpowers design doc and implementation plan
licenses         license texts of bundled third-party libraries
```

## Roadmap

Phase 2: scan history and growth diff, "disk full in N days" forecast · Phase 3:
smart reclaim suggestions · Phase 4: which app wrote the data (process
attribution) · Phase 5: faster scanners (NTFS MFT, macOS bulk attributes) ·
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
- [libc](https://github.com/rust-lang/libc) — Unix system calls
- [Vitest](https://vitest.dev), [TypeScript](https://www.typescriptlang.org), [svelte-check](https://github.com/sveltejs/language-tools), [tempfile](https://github.com/Stebalien/tempfile) — testing and type checking

Full list with versions and licenses: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## License

[MIT](LICENSE) for this project's own code. Third-party components keep their
own licenses. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) and [licenses/](licenses/).
