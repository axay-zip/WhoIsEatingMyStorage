# Phase 3 — Smart Reclaim, Light/Dark Themes, Sidebar Layout

> Execute inline with superpowers:executing-plans. Logic is test-first.

**Goal:** Find space that can be safely reclaimed (caches, build output, temp files, old installers) with a safety label and the right way to clean each; add a System / Light / Dark theme switch; replace the single page with a sidebar and separate pages.

**Spec:** design doc Phase 3 row ("Smart reclaim rule engine") + user request 2026-12-13 (themes, sidebar).

## Reclaim rules
- New crate `wie-reclaim`. A `Rule` has `id`, `title`, `explanation`, `safety` (`regenerable` | `probablySafe` | `reviewFirst`), `os` filter, a matcher and a cleanup.
- Matchers (names compared case-insensitively on Windows and macOS):
  - `DirName { name, sibling }` — folder named `name` anywhere; `sibling` = a file or folder that must exist next to it (e.g. `node_modules` + `package.json`, `target` + `Cargo.toml`).
  - `PathSuffix(&[..])` — folder whose path ends with these names (e.g. `AppData/Local/Temp`, `Library/Caches`).
  - `OldFilesIn { dir, exts, days }` — files in a folder named `dir` (e.g. `Downloads`) with one of `exts`, not modified for `days` days.
- Cleanups: `TrashFolder`, `TrashContents` (children only — never the folder itself, e.g. Temp), `TrashFiles` (for `OldFilesIn`), `Command { text }` (shown with a Copy button — the app never runs commands), `Manual { text }`.
- Matching walks the tree once; once a folder matches, nothing below it is matched again (no double counting).
- The app never deletes permanently: every removal goes to the Recycle Bin / Trash after a confirmation listing count and size.

## Themes
- Pref `wie.theme` ∈ `system | light | dark` (default `system`) → `data-theme` on `<html>`; CSS tokens for both; canvas colours follow; window title bar follows via `setTheme`.

## Design tokens
| Token | Light | Dark |
|---|---|---|
| bg | #EEF1F5 | #0F1318 |
| surface | #FFFFFF | #171C23 |
| sidebar | #E3E8EF | #12161C |
| line | #D5DBE3 | #262D37 |
| ink / muted | #17212B / #5A6573 | #E6EAF0 / #96A0AE |
| accent | #2D6CDF | #5B8DEF |
Safety colours: regenerable #1F8A4C / #3DBE74, probablySafe #B7791F / #E0A640, reviewFirst #C2413B / #EB6263 — always with a text label.

Layout: fixed 220 px sidebar (Drives, Explore, Ghost Space, History, Reclaim; Settings and version at the bottom; a drive-fill meter for the scanned drive is the one bold element). Pages are left-aligned, max line length ~75 ch, lists instead of card grids. Below 980 px the sidebar collapses to icons.

## Tasks
1. `wie-reclaim`: rules, matcher, `find(tree, os, now) -> ReclaimReport`; tests per matcher, no-double-count, OS filter, Windows case-insensitivity, Downloads age rule.
2. Commands `get_reclaim(scan_id)` and `reclaim(scan_id, items)` (trash folder / contents / files; returns freed bytes and failures; updates the tree).
3. Theme pref + tokens + canvas colours + title bar.
4. Sidebar shell + pages: Drives (volumes + recent scans), Explore, Ghost Space, History, Reclaim, Settings (page, not dialog).
5. Reclaim page: total by safety, groups with expandable items, checkboxes, Move to Trash with confirm, Copy command.
6. Verify in the app (both themes, every page), docs, notices, `version:set 0.3.0`.
