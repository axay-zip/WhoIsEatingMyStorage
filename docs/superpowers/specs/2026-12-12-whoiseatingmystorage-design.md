# whoiseatingmystorage — Design

**Date:** 2026-12-12
**Status:** Draft for review

## 1. Product

A cross-platform disk usage analyzer that scans a volume or folder and shows where
space goes in a visually pleasing, interactive chart. The user can choose between three
views of the same data:

| View | Best for |
|---|---|
| **Zoomable sunburst** | Overview, "what is the shape of my disk" |
| **Squarified treemap** (cushion shaded) | Spotting single huge files |
| **Icicle / flame** (toggle: root on top / root at bottom) | Deep paths, reading long chains of folders |

All three views share one data model, one selection, one zoom root, one colour mode and one
synced tree table. Switching views keeps the zoom position and selection.

### Hero feature A — Ghost Space Explainer (Phase 1)

Reconciles "what the OS says is used" against "what the scan found" and explains the gap
item by item (shadow copies, APFS snapshots, purgeable space, reserved blocks, deleted-but-open
files, folders the scan could not read, NTFS metadata, hardlink double counting …). Anything
left over is shown honestly as "Unexplained". Only shown when the scan root is a volume root.

### Hero feature B — "Who is eating it?" (Phases 2–4)

1. **Scan history + growth diff** — every scan is saved as a compact snapshot; the user can
   diff any two scans and see what grew/shrank, rendered in any of the three views with
   growth colouring.
2. **Forecast** — "C: will be full in ~23 days at the current rate", from sampled volume usage.
3. **Smart reclaim** — known regenerable locations (node_modules, Docker, package-manager
   caches, Xcode DerivedData, WinSxS cleanup via DISM …) with a safety label and the tool's
   own cleanup command.
4. **Process attribution** — a privileged helper records which process wrote how many bytes
   where (ETW on Windows, Endpoint Security / `fs_usage` on macOS, fanotify on Linux).

## 2. Platforms

- **Phase 1:** Windows 10/11, macOS 13+, Linux (x86_64 + arm64) desktop.
- **Phase 6:** Android (full app, limited by scoped storage), iOS (viewer for desktop scans only —
  iOS does not allow scanning the device).

## 3. Architecture

```
┌──────────────────────── Tauri 2 app ────────────────────────┐
│  UI (Svelte 5 + TS, Canvas 2D, d3-hierarchy layouts)        │
│    ▲ invoke() commands / events (pruned VizNode trees only) │
│  src-tauri (commands, app state, events)                    │
│    ├── crates/scanner  – parallel walk → arena Tree         │
│    ├── crates/volumes  – list volumes, used/free/total      │
│    └── crates/ghost    – gap reconciliation + detectors     │
└─────────────────────────────────────────────────────────────┘
Phase 2+: crates/history (snapshots, diff, forecast), crates/reclaim (rules),
          helper/ (privileged attribution daemon, separate binary).
```

Key decisions:

- **The full tree never crosses into the UI.** The Rust side holds the arena `Tree`
  (millions of nodes); the UI asks for a *pruned view* (`depth`, `min_fraction`) of the
  current zoom root. Small siblings are folded into one "N smaller items" node. This keeps
  IPC and rendering bounded regardless of disk size.
- **Read metadata only.** The scanner never opens file contents, never follows symlinks,
  junctions or mount points, and never hydrates cloud placeholder files.
- **Two sizes per node:** logical (`len`) and allocated (on-disk). Default display is
  allocated; the user can switch.
- **Deletion = move to Trash/Recycle Bin**, always behind a confirmation dialog.
- **No network calls.** Ever, in Phase 1.
- **Unprivileged by default.** The app explains what elevated rights / Full Disk Access would
  add and offers to relaunch elevated (Windows) or opens the right settings pane (macOS).

## 4. Privileges & known limits (Phase 1)

| OS | Without privileges | With privileges |
|---|---|---|
| Windows | Most of C:; some system dirs denied | Admin: VSS shadow storage, NTFS metadata size, more dirs |
| macOS | Home dir minus TCC-protected folders | Full Disk Access: Mail, Safari, Messages, other users… |
| Linux | Own home + world-readable | root: everything, all /proc fds for deleted-open files |

Known Phase 1 limits:
- Windows hardlinks (e.g. WinSxS) are counted once per link (std directory enumeration does not
  give link counts cheaply). The ghost panel explains this; the NTFS MFT fast scanner in a later
  phase fixes it.
- Scan speed is a parallel directory walk; the WizTree-style MFT reader and macOS
  `getattrlistbulk` backend are a later phase.

## 5. Phase roadmap

| Phase | Scope | Plan |
|---|---|---|
| 1 | Scanner, volumes, three views + view switcher, tree table, Ghost Space, trash/reveal, permission UX | `plans/2026-12-12-phase1-scanner-views-ghost.md` |
| 2 | Scan history, snapshot diff, growth colouring, forecast, tray (no scheduled scans, by decision) | `plans/2026-12-13-phase2-history-growth-forecast.md` — done in 0.2.0 |
| 3 | Smart reclaim rule engine, themes, sidebar layout | `plans/2026-12-13-phase3-reclaim-themes-sidebar.md` — done in 0.3.0 |
| 4 | Which apps write to disk: per-app totals without admin rights (privileged per-folder tracing left out by decision) | `plans/2026-12-13-phase4-app-writers.md` — done in 0.4.0 |
| 5 | Fast NTFS file-table scan with Windows hardlink dedupe (macOS getattrlistbulk postponed until it can be tested) | `plans/2026-12-13-phase5-fast-scan.md` — done in 0.5.0 |
| 6 | Android app, iOS viewer | later |
