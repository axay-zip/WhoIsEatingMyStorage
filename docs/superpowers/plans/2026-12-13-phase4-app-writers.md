# Phase 4 — Which apps write to the disk (per-app totals)

> Execute inline with superpowers:executing-plans. Logic is test-first.

**Goal:** Rank apps by how many bytes they write to disk over time, without admin rights, on Windows, macOS and Linux; connect that to where space grew.

**Scope decision (user, 2026-12-13):** per-app totals only. No privileged helper, no per-folder tracing (ETW / fanotify / Endpoint Security are out of scope).

## How it works
- Every 60 s while the app runs (window or tray), read each process's cumulative "bytes written" via `sysinfo` (`Process::disk_usage().total_written_bytes`):
  - Linux: `/proc/<pid>/io` `write_bytes` (own processes; root sees all).
  - macOS: `proc_pid_rusage` disk bytes written.
  - Windows: `GetProcessIoCounters` — counts **all** I/O including some network/pipe traffic, so numbers are an upper bound (shown in the UI).
- `Tracker` turns cumulative totals into deltas per process (`pid` + start time). A process first seen after the previous sample, and started after it, counts in full; processes already running at the first look are only measured from then on (no lifetime totals dumped at once).
- Deltas are grouped by app (executable file name, case-insensitive, `.exe` dropped for display) into **daily buckets** kept for 60 days in `<app data>/history/writers.json`, saved every 10 samples.
- Setting `trackWriters` (default on) turns sampling on or off.
- "Grew the most" folders show a *probable* writer: an app whose name matches a folder name in the path (plus a small alias table, e.g. `msedge` ↔ `Edge`, `vmmem`/`vmmemwsl` ↔ WSL disks). Always labelled as a guess.

## Tasks
1. Crate `wie-writers`: `Tracker`, `WriterLog` (add, prune, top N for a period with daily series, load/save), `SysinfoSource`. Tests: new vs existing process rule, restarts (pid reuse with new start time), grouping, pruning, top-N ordering, roundtrip.
2. App: settings field, sampler thread in services, commands `get_writers(days)`.
3. UI: "Writers" page (Today / 7 days / 30 days, ranked list with bars and daily sparkline, honest notes), Settings toggle, "probably <app>" hint in History (`likelyWriter` in TS, tested).
4. Verify in the app, docs, notices, version 0.4.0.
