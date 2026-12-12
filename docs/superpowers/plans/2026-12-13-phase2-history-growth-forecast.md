# Phase 2 — History, Growth Diff, Forecast (+ versioning, close-to-tray, image export)

> **For agentic workers:** execute inline with superpowers:executing-plans. Steps are TDD where logic is involved.

**Goal:** Add "Who is eating it?" part 1 — scan history, growth diff with growth colouring and a "what grew" list, and a disk-full forecast — plus app versioning with upgrade-in-place installers, a close-button setting (quit or keep running in the tray) and exporting the chart as an image.

**Spec:** `docs/superpowers/specs/2026-12-12-whoiseatingmystorage-design.md` (Phase 2 row), adjusted by the user's decisions on 2026-12-13:
- Bundle identifier stays `dev.wie.app` and must never change (upgrades depend on it).
- **No scheduled scans.** History grows only from scans the user starts. While the app runs (window or tray) it samples drive usage (cheap, no scan) to feed the forecast.

## Global constraints
- Single version source: `package.json` `version`. `tauri.conf.json` points at it; `scripts/bump-version.mjs` keeps the Cargo workspace version in sync.
- Windows MSI `upgradeCode` fixed forever: `6f7c2a5e-3b1d-4c8e-9a40-2d5b8e1f7c93`.
- History lives in the app data dir (`<app_data>/history/`); nothing leaves the machine.
- Snapshot = folders only (files are not stored), folders kept when `allocated >= 1 MiB` or depth ≤ 2. Gzip-compressed JSON.
- Usage samples: one per drive per hour at most; 400 samples max per drive.
- Growth colours: diverging red (grew) ↔ blue (shrank) with a neutral grey midpoint.
- Settings stored in `<app_config>/settings.json`; `closeBehavior` ∈ `"quit" | "tray"`, default `"quit"`.
- New deps must be permissive: `flate2`, `base64`, `tauri-plugin-single-instance`, `tauri-plugin-clipboard-manager`, tauri features `tray-icon`, `image-png`.

## Tasks
1. **Versioning & installers** — `tauri.conf.json` `version: "../package.json"`, fixed WiX `upgradeCode`, NSIS per-user install; `scripts/bump-version.mjs` + `npm run version:set -- x.y.z`; `app_info` command (name, version); CHANGELOG.md. Test: bump script unit test (pure `bumpCargoToml(text, v)`).
2. **Settings + tray** — `settings.rs` (`Settings { close_behavior }`, load/save, tested with temp dir); `get_settings`/`set_settings` commands; tray icon (Open / Quit); `CloseRequested` → hide when `tray`; single-instance plugin focuses the existing window.
3. **Chart image export** — `exportImage(canvas, meta)` composes title, path, size, date and legend over the chart onto a PNG; "Save image…" (save dialog → `save_png` command, `.png` only) and "Copy image" (clipboard plugin). Test: `exportLayout()` pure sizing.
4. **History store** — new crate `wie-history`: `Snapshot { root, taken_at, used, total, scanned, folders: Vec<FolderRec { path, allocated, files }> }`, `snapshot_from_tree(&Tree, …)`, `HistoryStore { save, list(root), load(id), add_sample(mount, used, total, t), samples(mount) }`. Tests with tempdir.
5. **Diff & forecast** — `wie-history`: `diff_map(&Snapshot) -> HashMap<path, (allocated, files)>`; `top_growers(current: &Tree, base: &Snapshot, n)` with ancestor collapsing rule (drop a folder when one listed descendant explains ≥ 80 % of its growth); `forecast(samples, total) -> Option<Forecast { days_to_full, bytes_per_day }>` (least squares over the last 30 days, needs ≥ 2 samples spanning ≥ 12 h, None when slope ≤ 0). Scanner `VizNode` gains `delta: Option<i64>` filled by `Tree::view_with(…, compare: Option<&dyn Fn(&Path)->Option<u64>>)`.
6. **UI** — colour mode `growth`; History panel (past scans of this root, "Compare with…", top growers, usage sparkline, forecast line); header shows forecast; Settings dialog (close behaviour, version, data folder); export buttons in the toolbar.
7. **Verify** — all tests; release build; install v0.1.0 then v0.2.0 with the NSIS installer silently (per-user) and confirm one installed entry with the new version, then uninstall; README/notices update.
