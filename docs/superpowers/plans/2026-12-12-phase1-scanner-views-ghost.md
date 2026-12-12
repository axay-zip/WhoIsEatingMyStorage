# Phase 1 — Scanner, Three Views, Ghost Space: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A desktop app (Windows/macOS/Linux) that scans a volume or folder, shows usage as a zoomable sunburst, squarified treemap or icicle/flame chart (user's choice), and explains the gap between OS-reported and scanned usage (Ghost Space).

**Architecture:** Cargo workspace with three pure-Rust library crates (`scanner`, `volumes`, `ghost`) and a Tauri 2 shell (`src-tauri`). The Rust side keeps the full arena tree; the Svelte UI only ever receives pruned `VizNode` subtrees and renders them on a Canvas 2D via one shared `ViewRenderer` interface implemented three times.

**Tech Stack:** Rust (stable ≥ 1.85, edition 2024), rayon, serde, bitflags, sysinfo, tempfile (dev), windows crate, libc, wmi (Windows), plist (macOS), objc2-foundation (macOS), trash; Tauri 2 + tauri-plugin-dialog + tauri-plugin-opener; Svelte 5 + TypeScript + Vite; d3-hierarchy, d3-interpolate; vitest.

**Spec:** `docs/superpowers/specs/2026-12-12-whoiseatingmystorage-design.md`

## Global Constraints

- Rust stable ≥ 1.85, edition 2024. Node ≥ 20, npm (pnpm is not installed).
- Tauri 2.x, Svelte 5 (runes), TypeScript strict.
- Crate names: `wie-scanner`, `wie-volumes`, `wie-ghost`, app crate `wie-app`.
- Scanner reads **metadata only**: never opens file contents, never follows symlinks/junctions/reparse points, never crosses into another device/mount, never hydrates cloud placeholders.
- The UI never receives the full tree — only `VizNode` views from `get_view`.
- Deletion only through `trash` (Recycle Bin / Trash) after a UI confirmation dialog.
- No network calls of any kind.
- App runs unprivileged by default.
- View modes are exactly `'sunburst' | 'treemap' | 'icicle'`; icicle has orientation `'icicle' | 'flame'`.
- Default view request: `depth = 6`, `min_fraction = 0.002`; size mode default `allocated`.
- Persisted UI prefs in `localStorage` keys `wie.viewMode`, `wie.icicleOrientation`, `wie.colorMode`, `wie.sizeMode`.

## Review Focus

1. **Huge volumes (1M+ files)** — scan memory stays reasonable and `get_view` stays bounded (< 5 000 nodes) no matter how many children a folder has. → test `view_is_bounded_for_wide_dirs` in Task 4.
2. **Cloud placeholders (OneDrive / iCloud / Dropbox)** must not be downloaded and must report allocated ≈ 0 with a flag. → test `classify_cloud_attributes` in Task 3.
3. **Unreadable folders mid-scan** must not abort the scan; they are flagged and counted. → test `denied_dir_is_flagged_and_scan_continues` in Task 3.
4. **Scan root is not a volume root** → Ghost report must say "not applicable", not show a bogus gap. → test `report_not_applicable_for_subfolder` in Task 7.
5. **Files vanishing during the scan** (temp files, browser caches) are skipped and counted as errors, not fatal. → test `vanished_entry_is_not_fatal` in Task 3.

---

## File Structure

```
Cargo.toml                       workspace: crates/*, src-tauri
package.json, vite.config.ts, tsconfig.json, svelte.config.js
crates/scanner/src/
  lib.rs        pub API re-exports
  tree.rs       Node, NodeId, NodeKind, NodeFlags, Tree (arena), finalize, path_of
  size.rs       allocated_size(), is_cloud_placeholder() — per-OS
  walk.rs       scan(): parallel walk, counters, cancel, hardlinks, denied, mounts
  view.rs       VizNode, SizeMode, Tree::view() pruning + "other" folding
crates/volumes/src/lib.rs        VolumeInfo, list_volumes(), usage(), volume_root_of()
crates/ghost/src/
  lib.rs        GhostItem, GhostReport, Confidence, reconcile()
  common.rs     detectors from scan stats (denied, placeholders, hardlinks)
  windows.rs    VSS shadow storage (WMI), NTFS metadata, WinSxS hardlink note
  macos.rs      APFS snapshots (tmutil), container siblings (diskutil plist), purgeable
  linux.rs      reserved blocks, deleted-but-open files
  tests/fixtures/  tmutil.txt, diskutil_apfs_list.plist, proc_fd/ samples
src-tauri/src/
  main.rs, lib.rs    builder, plugins, command registration
  state.rs           AppState, ScanSlot, ScanId
  commands.rs        all #[tauri::command]s
  permissions.rs     is_elevated(), full_disk_access(), relaunch_elevated()
src/                             (frontend)
  App.svelte
  lib/types.ts                   TS mirrors of Rust DTOs
  lib/api.ts                     typed invoke/listen wrappers
  lib/stores.svelte.ts           app state (runes): scan, zoom, selection, hover, prefs
  lib/viz/renderer.ts            Shape, ViewRenderer, LayoutOpts, DrawStyle
  lib/viz/colors.ts              colorFor(), extension categories, age buckets
  lib/viz/tween.ts               interpolateShapes()
  lib/viz/sunburst.ts            sunburstRenderer
  lib/viz/treemap.ts             treemapRenderer
  lib/viz/icicle.ts              icicleRenderer (orientation)
  lib/viz/CanvasView.svelte      canvas host: DPR, resize, RAF, hover/click, transitions
  lib/components/VolumePicker.svelte, ScanProgress.svelte, ViewSwitcher.svelte,
                 Breadcrumbs.svelte, TreeTable.svelte, Tooltip.svelte,
                 GhostPanel.svelte, ConfirmTrash.svelte, PermissionBanner.svelte
  lib/viz/*.test.ts, lib/*.test.ts   vitest
```

---

### Task 1: Toolchain, repo and workspace scaffold

**Files:**
- Create: `.gitignore`, `Cargo.toml`, `crates/{scanner,volumes,ghost}/Cargo.toml` + `src/lib.rs`, Tauri app via template (`src-tauri/`, `src/`, `package.json`, …)

**Interfaces:**
- Produces: workspace that builds; `npm run tauri dev` opens an empty window; `npm test` runs vitest; `cargo test --workspace` runs.

- [ ] **Step 1: Install prerequisites (Windows dev box)** — Rust is not installed.

Run: `winget install Rustlang.Rustup` then `rustup default stable`; ensure "Desktop development with C++" (MSVC build tools) is installed; WebView2 ships with Windows 11.
Expected: `cargo --version` prints ≥ 1.85.

- [ ] **Step 2: `git init`** and add `.gitignore` (`target/`, `node_modules/`, `dist/`, `src-tauri/gen/`).

- [ ] **Step 3: Scaffold Tauri + Svelte-TS into the repo root**

Run: `npm create tauri-app@latest . -- --template svelte-ts --manager npm --identifier dev.wie.app`
Then: rename the Rust package in `src-tauri/Cargo.toml` to `wie-app`; add root `Cargo.toml` with `[workspace] members = ["crates/*", "src-tauri"]`, `resolver = "3"`, `edition = "2024"` in `[workspace.package]`.

- [ ] **Step 4: Create the three empty library crates** (`wie-scanner`, `wie-volumes`, `wie-ghost`) and add them as path deps of `wie-app`. Add `vitest` dev dep and `"test": "vitest run"` script; add `d3-hierarchy`, `d3-interpolate` + their `@types`.

- [ ] **Step 5: Verify**

Run: `cargo test --workspace` → PASS (0 tests). `npm test -- --passWithNoTests` → PASS. `npm run tauri dev` → window opens.

- [ ] **Step 6: Commit** — `git commit -m "scaffold tauri workspace with scanner, volumes, ghost crates"`

---

### Task 2: Arena tree model (`crates/scanner/src/tree.rs`)

**Interfaces:**
- Produces:
```rust
pub type NodeId = u32;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "camelCase")]
pub enum NodeKind { Dir, File, Symlink, Other }
bitflags! { #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
  pub struct NodeFlags: u8 { const DENIED = 1; const CLOUD_PLACEHOLDER = 2;
    const HARDLINK_DUP = 4; const MOUNT_BOUNDARY = 8; const ERROR = 16; } }
pub struct Node { pub name: Box<str>, pub parent: Option<NodeId>, pub kind: NodeKind,
  pub flags: NodeFlags, pub logical: u64, pub allocated: u64, pub files: u64,
  pub modified: Option<i64> /* unix secs */, pub children: Vec<NodeId> }
pub struct NewEntry { pub name: Box<str>, pub kind: NodeKind, pub flags: NodeFlags,
  pub logical: u64, pub allocated: u64, pub modified: Option<i64> }
pub struct ScanStats { pub files: u64, pub dirs: u64, pub denied_dirs: u64,
  pub placeholders: u64, pub placeholder_logical: u64, pub hardlink_dups: u64, pub errors: u64 }
impl Tree {
  pub fn new(root_path: PathBuf) -> Tree;            // root node id 0, kind Dir
  pub fn root(&self) -> NodeId;
  pub fn add(&mut self, parent: NodeId, e: NewEntry) -> NodeId;
  pub fn finalize(&mut self);  // bottom-up sums of logical/allocated/files; dir.modified = max child; children sorted by allocated desc
  pub fn node(&self, id: NodeId) -> &Node;
  pub fn path_of(&self, id: NodeId) -> PathBuf;
  pub fn root_path(&self) -> &Path;
  pub fn stats(&self) -> ScanStats;
  pub fn len(&self) -> usize;
}
```

- [ ] **Step 1: Write failing tests** in `tree.rs` `#[cfg(test)]`:
  - `finalize_sums_sizes_bottom_up`: root/a(dir)/{x:100/4096, y:50/4096}, root/z file 10/4096 → root.logical 160, root.allocated 12288, root.files 3, a.files 2.
  - `children_sorted_by_allocated_desc`: after finalize root.children order is [a, z].
  - `path_of_rebuilds_full_path`: path_of(x) == root_path.join("a").join("x").
  - `dir_modified_is_max_of_children`.
  - `stats_counts_flags`: one DENIED dir, one CLOUD_PLACEHOLDER file (logical 1000) → denied_dirs 1, placeholders 1, placeholder_logical 1000.
- [ ] **Step 2:** `cargo test -p wie-scanner` → FAIL (types missing).
- [ ] **Step 3:** Implement. Finalize iterates node ids in **reverse insertion order** (children are always added after parents, so reverse order is a valid post-order) — no recursion, safe for deep trees.
- [ ] **Step 4:** `cargo test -p wie-scanner` → PASS.
- [ ] **Step 5: Commit** — `"scanner: arena tree model"`

---

### Task 3: Per-OS sizes and the parallel walker (`size.rs`, `walk.rs`)

**Interfaces:**
- Consumes: `Tree`, `NewEntry`, `NodeFlags` (Task 2).
- Produces:
```rust
// size.rs
pub fn allocated_size(meta: &Metadata, path: &Path, cluster: u64) -> u64;
pub fn cluster_size(root: &Path) -> u64;          // Windows: GetDiskFreeSpaceW; unix: 512 (st_blocks unit)
pub fn is_cloud_placeholder_attrs(win_attrs: u32) -> bool;   // pure, testable on all OSes
pub fn is_cloud_placeholder(meta: &Metadata) -> bool;
// walk.rs
#[derive(Default)] pub struct ScanOptions { pub cross_devices: bool }
#[derive(Default)] pub struct ScanCounters { pub files: AtomicU64, pub dirs: AtomicU64,
  pub bytes: AtomicU64, pub errors: AtomicU64, pub current: Mutex<PathBuf>,
  pub top_level: Mutex<Vec<(String, u64)>> }   // filled as each top-level child dir finishes (live fill-in)
pub enum ScanError { Cancelled, RootUnreadable(std::io::Error) }
pub fn scan(root: &Path, opts: &ScanOptions, counters: &ScanCounters, cancel: &AtomicBool) -> Result<Tree, ScanError>;
```

Rules the walker must implement:
- Use `symlink_metadata` / `DirEntry::metadata` (on Windows this comes from the directory enumeration and does not open the file). `file_type().is_symlink()` (covers Windows junctions) → `NodeKind::Symlink`, size 0, not descended.
- Unix: child dir with `dev() != root dev` and `!cross_devices` → `MOUNT_BOUNDARY`, not descended.
- Allocated: unix `blocks() * 512`; Windows `GetCompressedFileSizeW` rounded up to `cluster`; macOS the same as unix.
- Cloud placeholder: Windows attrs `& (0x0040_0000 RECALL_ON_DATA_ACCESS | 0x0004_0000 RECALL_ON_OPEN | 0x1000 OFFLINE)`; macOS `st_flags() & 0x4000_0000` (SF_DATALESS). Placeholder → flag set, allocated as reported (≈0), logical kept.
- Unix hardlinks: `nlink() > 1` → insert `(dev, ino)` into a shared `Mutex<HashSet>`; already present → `HARDLINK_DUP`, allocated 0.
- `read_dir` PermissionDenied on a dir → node kept with `DENIED`, scan continues. Entry `NotFound` between listing and metadata → skipped, `errors += 1`. Any other per-entry error → `ERROR` flag, `errors += 1`.
- Parallelism: rayon; each directory is read into a `DirResult { entries: Vec<NewEntry>, subdirs: Vec<(NewEntry, DirResult)> }` recursively with `par_iter` over subdirs, then inserted into the `Tree` single-threaded, then `finalize()`. Check `cancel` before each `read_dir` → `Err(Cancelled)`.
- Root `read_dir` failure → `Err(RootUnreadable)`.

- [ ] **Step 1: Write failing tests** (`walk.rs` tests using `tempfile::tempdir`):
  - `scans_files_and_dirs`: 2 dirs, 3 files of known lengths → root.logical == sum, stats.files == 3.
  - `allocated_is_cluster_multiple`: 1-byte file → allocated > 0 and `% cluster_size == 0`.
  - `#[cfg(unix)] sparse_file_allocated_less_than_logical`: `set_len(10 MiB)` → allocated < logical.
  - `#[cfg(unix)] hardlink_counted_once`: file + hard_link → total allocated == one file; one node has `HARDLINK_DUP`.
  - `symlink_not_followed_and_loop_safe`: dir with symlink to its parent (unix `symlink`, Windows `symlink_dir`, skip test if creation fails for lack of privilege) → scan terminates, node kind Symlink.
  - `#[cfg(unix)] denied_dir_is_flagged_and_scan_continues`: chmod 000 subdir (skip if running as root) → node has DENIED, sibling files still counted, `Ok`.
  - `vanished_entry_is_not_fatal`: unit test of the helper `fn classify_entry_error(e: &io::Error) -> EntryErrorAction` → `NotFound` → `Skip`, `PermissionDenied` → `Denied`, other → `Flag`.
  - `classify_cloud_attributes`: `is_cloud_placeholder_attrs(0x0040_0000)` true, `(0x0004_0000)` true, `(0x1000)` true, `(0x20 ARCHIVE)` false.
  - `cancel_returns_cancelled`: cancel flag set before scan → `Err(Cancelled)`.
  - `counters_report_progress`: after scan `counters.files == 3`, `top_level` has an entry per top-level dir.
- [ ] **Step 2:** `cargo test -p wie-scanner` → new tests FAIL.
- [ ] **Step 3:** Implement `size.rs` (cfg-gated; `windows` crate features `Win32_Storage_FileSystem`) and `walk.rs` per the rules above.
- [ ] **Step 4:** `cargo test -p wie-scanner` → PASS. Also run once against a real folder: add `examples/scan.rs` printing top 10 children + stats; `cargo run -p wie-scanner --example scan --release -- C:\Users` → completes, numbers plausible vs Explorer.
- [ ] **Step 5: Commit** — `"scanner: parallel metadata-only walker"`

---

### Task 4: Pruned view (`crates/scanner/src/view.rs`)

**Interfaces:**
- Consumes: `Tree` (Task 2).
- Produces (all `Serialize`, `#[serde(rename_all = "camelCase")]`):
```rust
#[derive(Clone, Copy, Deserialize)] #[serde(rename_all = "camelCase")]
pub enum SizeMode { Allocated, Logical }
pub struct VizNode { pub id: Option<NodeId> /* None = folded "other" */, pub name: String,
  pub kind: NodeKind, pub size: u64, pub logical: u64, pub allocated: u64, pub files: u64,
  pub modified: Option<i64>, pub flags: u8, pub ext: Option<String> /* lowercase, files only */,
  pub has_children: bool, pub folded_count: u32, pub children: Vec<VizNode> }
impl Tree { pub fn view(&self, root: NodeId, max_depth: u8, min_fraction: f64, mode: SizeMode) -> VizNode; }
pub const MAX_VIEW_NODES: usize = 5000;
```
Pruning: a child is kept if `size >= min_fraction * view_root.size`; the rest of the siblings are folded into one `VizNode { id: None, name: "{n} smaller items", folded_count: n, size: sum }`. Stop descending at `max_depth`. Build breadth-first and stop expanding once `MAX_VIEW_NODES` is reached (remaining children folded). `has_children` is true for dirs with children even if not expanded (UI shows they can be drilled into).

- [ ] **Step 1: Failing tests:**
  - `view_folds_small_children`: root with children 900, 90, 5, 5 and min_fraction 0.01 → 3 children: 900, 90, `{ id: None, folded_count: 2, size: 10 }`.
  - `view_respects_depth`: depth 1 → grandchildren vector empty, `has_children == true`.
  - `view_uses_size_mode`: placeholder file logical 1000 allocated 0 → `size` 0 in Allocated, 1000 in Logical.
  - `view_is_bounded_for_wide_dirs`: one dir with 200 000 equal files, min_fraction 0 → total node count ≤ `MAX_VIEW_NODES + depth` and sizes still sum to root size.
  - `view_serializes_camel_case`: `serde_json::to_value` has keys `hasChildren`, `foldedCount`.
- [ ] **Step 2:** `cargo test -p wie-scanner view` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** → PASS.
- [ ] **Step 5: Commit** — `"scanner: pruned VizNode views"`

---

### Task 5: Volumes (`crates/volumes`)

**Interfaces:**
- Produces:
```rust
#[derive(Clone, Serialize)] #[serde(rename_all = "camelCase")]
pub struct VolumeInfo { pub mount: PathBuf, pub label: String, pub fs_type: String,
  pub total: u64, pub free: u64 /* incl. reserved */, pub available: u64 /* to this user */,
  pub used: u64 /* total - free */, pub removable: bool, pub network: bool }
pub fn list_volumes() -> Vec<VolumeInfo>;
pub fn usage(mount: &Path) -> std::io::Result<(u64 /*total*/, u64 /*free*/, u64 /*available*/)>;
pub fn volume_root_of(path: &Path) -> Option<PathBuf>;   // longest matching mount prefix
pub fn is_volume_root(path: &Path) -> bool;
```
Enumerate mounts with `sysinfo::Disks`; compute numbers with `usage()` (unix `statvfs`: total = f_blocks·f_frsize, free = f_bfree·f_frsize, available = f_bavail·f_frsize; Windows `GetDiskFreeSpaceExW`). Linux: drop pseudo filesystems (`proc, sysfs, tmpfs, devtmpfs, overlay, squashfs, cgroup*`).

- [ ] **Step 1: Failing tests:** `usage_of_temp_dir_is_sane` (total ≥ free ≥ available… on Windows free ≥ available), `volume_root_of_nested_path` (pure helper `longest_mount_prefix(&[PathBuf], &Path)` with fixtures `["/", "/home", "/home/x"]` and `/home/x/y` → `/home/x`), `list_volumes_not_empty`.
- [ ] **Step 2:** `cargo test -p wie-volumes` → FAIL.  **Step 3:** Implement.  **Step 4:** → PASS.
- [ ] **Step 5: Commit** — `"volumes: list and usage"`

---

### Task 6: Ghost model + reconciliation (`crates/ghost/src/lib.rs`, `common.rs`)

**Interfaces:**
- Consumes: `ScanStats`, `Tree` (Task 2), `VolumeInfo` (Task 5).
- Produces:
```rust
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
pub enum Confidence { Measured, Estimated, Unknown }
pub struct GhostItem { pub id: String, pub label: String,
  pub bytes: Option<i64> /* negative = scan over-counted */, pub confidence: Confidence,
  pub explanation: String, pub requires_admin: bool, pub outside_scan: bool }
pub enum GhostReport {
  NotApplicable { reason: String },
  Report { volume_used: u64, scanned: u64, gap: i64, items: Vec<GhostItem>, unexplained: i64 } }
pub struct DetectCtx<'a> { pub tree: &'a Tree, pub stats: &'a ScanStats, pub volume: &'a VolumeInfo, pub elevated: bool }
pub trait Detector { fn detect(&self, ctx: &DetectCtx) -> Vec<GhostItem>; }
pub fn detectors() -> Vec<Box<dyn Detector>>;  // common + cfg(target_os) set
pub fn build_report(ctx: &DetectCtx, scan_root_is_volume_root: bool) -> GhostReport;
pub fn reconcile(volume_used: u64, scanned: u64, items: Vec<GhostItem>) -> GhostReport;
```
`reconcile`: `gap = used - scanned`; `unexplained = gap - Σ bytes of items with outside_scan && bytes.is_some()`. Items sorted by `|bytes|` desc, `Unknown` last.
Common detectors (`common.rs`): `denied` (“{n} folders could not be read”, bytes None, Unknown, outside_scan true, requires_admin true), `cloud_placeholders` (informational: logical size of online-only files, outside_scan false), `hardlinks` (unix: “{n} hardlinked files counted once”, informational).

- [ ] **Step 1: Failing tests:**
  - `reconcile_subtracts_measured_outside_items`: used 1000, scanned 700, items [vss 200 Measured outside, info 50 outside=false] → gap 300, unexplained 100.
  - `reconcile_negative_gap` (scan over-counted): used 500, scanned 600 → gap −100, unexplained −100.
  - `report_not_applicable_for_subfolder`: `build_report(ctx, false)` → `NotApplicable`.
  - `denied_detector_reports_count`: stats.denied_dirs 3 → one item id `"denied"`, label contains `"3"`.
- [ ] **Step 2:** `cargo test -p wie-ghost` → FAIL.  **Step 3:** Implement.  **Step 4:** → PASS.
- [ ] **Step 5: Commit** — `"ghost: model, reconciliation, common detectors"`

---

### Task 7: Per-OS ghost detectors (`windows.rs`, `macos.rs`, `linux.rs`)

**Interfaces:**
- Consumes: `Detector`, `GhostItem`, `DetectCtx` (Task 6).
- Produces: detectors registered by `detectors()`. Each has a **pure parse/compute function** tested on all OSes from fixtures, plus a thin cfg-gated `detect` that gathers live data.

| id | OS | Source | Pure function to test |
|---|---|---|---|
| `vss` | Windows | WMI `Win32_ShadowStorage.UsedSpace` for the volume (needs admin; when not elevated → bytes None, requires_admin) | `vss_item(used: Option<u64>, elevated: bool) -> GhostItem` |
| `ntfs_meta` | Windows | `FSCTL_GET_NTFS_VOLUME_DATA` → `MftValidDataLength` (admin) | `ntfs_meta_item(mft_bytes: Option<u64>, elevated: bool) -> GhostItem` |
| `winsxs_links` | Windows | tree node `Windows\WinSxS` present → Unknown, negative-direction explanation | `winsxs_item(winsxs_allocated: Option<u64>) -> Option<GhostItem>` |
| `apfs_snapshots` | macOS | `tmutil listlocalsnapshots /` | `parse_tmutil_snapshots(&str) -> Vec<String>` |
| `apfs_siblings` | macOS | `diskutil apfs list -plist` → other volumes in same container (`CapacityInUse`) | `parse_apfs_siblings(&[u8], data_volume_mount: &str) -> Vec<(String, u64)>` |
| `purgeable` | macOS | `NSURLVolumeAvailableCapacityForImportantUsageKey` − statfs available | `purgeable_item(important: u64, available: u64) -> Option<GhostItem>` |
| `reserved` | Linux | statvfs `(f_bfree − f_bavail) · f_frsize` | `reserved_item(free: u64, available: u64) -> Option<GhostItem>` |
| `deleted_open` | Linux | walk `/proc/*/fd`, `readlink` ends with ` (deleted)` and lives on this volume's dev, sum `metadata().len()` (de-dup by inode) | `parse_deleted_link(&str) -> Option<PathBuf>` |

Commands are run with `std::process::Command`, fixed arguments, no shell, 5 s timeout; failure → item with bytes None.

- [ ] **Step 1: Failing tests** with fixtures in `crates/ghost/tests/fixtures/`: `parse_tmutil_three_snapshots`, `parse_apfs_siblings_excludes_data_volume`, `purgeable_none_when_zero`, `reserved_item_bytes`, `parse_deleted_link_strips_suffix`, `vss_item_requires_admin_when_not_elevated`, `winsxs_item_only_when_present`.
- [ ] **Step 2:** `cargo test -p wie-ghost` → FAIL.  **Step 3:** Implement (pure fns uncfg'd; live gatherers `#[cfg(target_os = …)]`).  **Step 4:** → PASS on the dev OS; CI (Task 15) covers the other two.
- [ ] **Step 5: Commit** — `"ghost: per-OS detectors"`

---

### Task 8: Tauri backend — state, commands, events, permissions

**Files:** `src-tauri/src/{lib.rs,state.rs,commands.rs,permissions.rs}`

**Interfaces:**
- Consumes: `scan`, `Tree::view`, `list_volumes`, `is_volume_root`, `build_report`.
- Produces (Tauri commands; TS mirrors in Task 9):
```rust
pub type ScanId = u32;
enum ScanSlot { Running { counters: Arc<ScanCounters>, cancel: Arc<AtomicBool>, root: PathBuf },
                Done { tree: Arc<RwLock<Tree>>, root: PathBuf, volume: Option<VolumeInfo>, ghost: GhostReport },
                Failed(String) }
#[tauri::command] fn list_volumes() -> Vec<VolumeInfo>;
#[tauri::command] fn start_scan(app: AppHandle, state: State<AppState>, root: String) -> Result<ScanId, String>;
#[tauri::command] fn cancel_scan(state, scan_id: ScanId);
#[tauri::command] fn get_view(state, scan_id: ScanId, node_id: Option<NodeId>, depth: u8, min_fraction: f64, size_mode: SizeMode) -> Result<VizNode, String>;
#[tauri::command] fn get_ancestors(state, scan_id, node_id: NodeId) -> Result<Vec<(NodeId, String)>, String>; // breadcrumbs, root first
#[tauri::command] fn get_ghost_report(state, scan_id) -> Result<GhostReport, String>;
#[tauri::command] fn node_path(state, scan_id, node_id) -> Result<String, String>;
#[tauri::command] fn move_to_trash(state, scan_id, node_id) -> Result<(), String>;  // trash::delete, then subtract sizes up the ancestor chain in the tree and remove the node from parent.children
#[tauri::command] fn permissions_status() -> PermissionStatus; // { elevated: bool, fullDiskAccess: Option<bool>, os: String }
#[tauri::command] fn relaunch_elevated(app: AppHandle) -> Result<(), String>; // Windows only: ShellExecuteW "runas" on current exe, then app.exit(0)
```
Events: `scan-progress` `{ scanId, files, dirs, bytes, errors, current, topLevel: [name, bytes][] }` every 100 ms from a ticker thread while Running; `scan-done` `{ scanId, stats }`; `scan-failed` `{ scanId, message }`. Scan runs on `std::thread::spawn`. The tree sits behind a `RwLock` because `move_to_trash` mutates it.
macOS `full_disk_access()`: `Some(read_dir("~/Library/Safari").is_ok())`; others `None`. `is_elevated()`: unix `geteuid() == 0`; Windows token elevation via `GetTokenInformation(TokenElevation)`.
`tree_remove(tree, id)` is a new `Tree` method in `wie-scanner` (`pub fn remove(&mut self, id: NodeId)`), tested there.

- [ ] **Step 1: Failing tests:** in `wie-scanner`: `remove_subtracts_from_ancestors` (remove file 100 → parent and root shrink by 100, node no longer in children). In `wie-app` `state.rs`: `slot_transitions` (Running → Done via `AppState::finish(id, tree, …)`; `get_view` on Running → `Err("scan still running")`).
- [ ] **Step 2:** `cargo test --workspace` → FAIL.  **Step 3:** Implement; register plugins `tauri-plugin-dialog`, `tauri-plugin-opener`; capabilities file allows `dialog:allow-open`, `opener:allow-reveal-item-in-dir`.
- [ ] **Step 4:** `cargo test --workspace` → PASS; `npm run tauri dev` still launches.
- [ ] **Step 5: Commit** — `"app: tauri commands, scan lifecycle, permissions"`

---

### Task 9: Frontend data layer (`types.ts`, `api.ts`, `stores.svelte.ts`)

**Interfaces:**
- Consumes: Task 8 commands/events (camelCase payloads).
- Produces:
```ts
// types.ts — mirrors of VizNode, VolumeInfo, GhostReport, GhostItem, PermissionStatus, ScanProgress, SizeMode ('allocated'|'logical')
export type ViewMode = 'sunburst' | 'treemap' | 'icicle';
export type IcicleOrientation = 'icicle' | 'flame';
export type ColorMode = 'type' | 'age' | 'depth';
// api.ts — one typed function per command + onScanProgress/onScanDone/onScanFailed(cb) => Promise<UnlistenFn>
// stores.svelte.ts
export const app: {
  phase: 'pick' | 'scanning' | 'ready'; scanId: number | null; progress: ScanProgress | null;
  zoomId: number | null; view: VizNode | null; crumbs: [number, string][];
  hoveredKey: string | null; selectedId: number | null;
  prefs: { viewMode: ViewMode; icicleOrientation: IcicleOrientation; colorMode: ColorMode; sizeMode: SizeMode } };
export function zoomTo(id: number | null): Promise<void>;  // fetch view(depth 6, min 0.002) + crumbs
export function zoomOut(): Promise<void>;
export function setPref<K extends keyof typeof app.prefs>(k: K, v: (typeof app.prefs)[K]): void; // persists to localStorage `wie.<k>`, refetches view when sizeMode changes
export function loadPrefs(): void;
```
- [ ] **Step 1: Failing tests** `src/lib/stores.test.ts` (mock `@tauri-apps/api/core` `invoke` with `vi.mock`): `setPref persists to localStorage`, `loadPrefs falls back to defaults on garbage` (`wie.viewMode = "pie"` → `'sunburst'`), `zoomOut goes to parent crumb`.
- [ ] **Step 2:** `npm test` → FAIL.  **Step 3:** Implement.  **Step 4:** → PASS.
- [ ] **Step 5: Commit** — `"ui: typed api and app state"`

---

### Task 10: Shared viz core (`renderer.ts`, `colors.ts`, `tween.ts`, `CanvasView.svelte`)

**Interfaces:**
- Consumes: `VizNode`, `ColorMode` (Task 9).
- Produces:
```ts
export interface Shape { key: string;      // String(node.id) or `${parentKey}/other`
  node: VizNode; depth: number; geom: 'arc' | 'rect';
  x0: number; x1: number; y0: number; y1: number; } // rect: pixels; arc: x = angle (rad), y = radius (px)
export interface LayoutOpts { width: number; height: number; orientation?: IcicleOrientation }
export interface DrawStyle { colorMode: ColorMode; hoveredKey: string | null; selectedKey: string | null; dark: boolean; nowSecs: number }
export interface ViewRenderer { mode: ViewMode;
  layout(root: VizNode, o: LayoutOpts): Shape[];
  draw(ctx: CanvasRenderingContext2D, shapes: Shape[], o: LayoutOpts, s: DrawStyle): void;
  hitTest(shapes: Shape[], p: { x: number; y: number }, o: LayoutOpts): Shape | null; }
export function colorFor(node: VizNode, depth: number, mode: ColorMode, nowSecs: number, dark: boolean): string;
export function categoryOf(ext: string | null): 'video'|'image'|'audio'|'archive'|'code'|'document'|'executable'|'system'|'other';
export function interpolateShapes(from: Shape[], to: Shape[], t: number): Shape[];
```
Colours: one fixed hue per category (folders take the hue of their largest child's category, lightened by depth); age buckets `<7d, <30d, <180d, <1y, <3y, older` on a sequential ramp (hot → cold); depth mode = rainbow-free sequential by depth. Folded "other" nodes are always neutral grey. Run the `dataviz` skill when picking the palette.
`interpolateShapes`: match by `key`; entering shapes start from their parent's geometry collapsed to zero width; exiting shapes collapse into their parent. Only used within the same view mode — switching modes cross-fades (two canvases, 250 ms opacity).
`CanvasView.svelte`: props `renderer`, `root`, `opts`; handles devicePixelRatio, `ResizeObserver`, RAF draw, pointer move → `app.hoveredKey`, click on dir → `zoomTo(id)`, click on centre (sunburst) / root bar (icicle) → `zoomOut()`, 400 ms ease-cubic transitions on root change.

- [ ] **Step 1: Failing tests** `colors.test.ts`: `categoryOf('MP4') === 'video'`, `categoryOf(null) === 'other'`, `age bucket boundaries` (6 days → bucket 0, 8 days → bucket 1), `other node is grey`. `tween.test.ts`: `t=0 equals from`, `t=1 equals to`, `entering shape starts at zero width inside parent`.
- [ ] **Step 2:** `npm test` → FAIL.  **Step 3:** Implement.  **Step 4:** → PASS.
- [ ] **Step 5: Commit** — `"ui: viz core, colours, tweening, canvas host"`

---

### Task 11: Zoomable sunburst (`sunburst.ts`)

**Interfaces:** Consumes `ViewRenderer`, `Shape` (Task 10). Produces `export const sunburstRenderer: ViewRenderer`.

Layout: `d3.partition().size([2π, rings])` on `d3.hierarchy(root, n => n.children).sum(leaf size)`; ring 0 is the centre disc (zoom root, click = zoom out); visible rings = `min(depth, 6)`; radius per ring = `min(w,h)/2 / (rings+1)`; arcs with angle < 0.002 rad are dropped (still counted in parent). Labels drawn along the arc only when arc length > 40 px. Centre shows zoom root name + size.
- [ ] **Step 1: Failing tests** `sunburst.test.ts`: `angles of children sum to parent`, `root is centre disc (y0 = 0)`, `hitTest at centre returns root`, `hitTest at known angle returns that child`.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5: Commit** — `"ui: sunburst view"`

---

### Task 12: Squarified treemap (`treemap.ts`)

**Interfaces:** Produces `export const treemapRenderer: ViewRenderer`.

Layout: `d3.treemap().tile(d3.treemapSquarify.ratio(1.618)).paddingInner(1).paddingTop(d => d.depth > 0 && heightOf(d) > 28 ? 16 : 1)`; dir header strips (16 px) carry the folder name. Cushion shading: each leaf filled with a diagonal linear gradient (+12 % lightness top-left → −12 % bottom-right). Rects < 2×2 px are not drawn.
- [ ] **Step 1: Failing tests:** `areas proportional to size` (±1 %), `aspect ratios mostly near 1` (median ≤ 3 for 50 random sizes), `hitTest returns deepest rect`, `tiny rects skipped in draw list`.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5: Commit** — `"ui: squarified treemap view"`

---

### Task 13: Icicle / flame (`icicle.ts`)

**Interfaces:** Produces `export const icicleRenderer: ViewRenderer` honouring `LayoutOpts.orientation`.

Layout: `d3.partition().size([width, height])` with rows of equal height for `min(depth, 6)+1` levels; `'icicle'` = root row at top; `'flame'` = y flipped (root at bottom). Labels clipped to rect width, shown when width > 30 px. Root row click = zoom out.
- [ ] **Step 1: Failing tests:** `children widths sum to parent width`, `flame flips y` (root `y1 === height`), `hitTest on root row returns root`.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5: Commit** — `"ui: icicle and flame view"`

---

### Task 14: App shell — picker, progress, view switcher, breadcrumbs, tree table, ghost panel, actions

**Files:** `App.svelte` and every component in `src/lib/components/`.

**Interfaces:** Consumes everything in Tasks 9–13.

Behaviour (each bullet is checked in Step 4):
- **VolumePicker:** cards per volume with used/total bar, plus "Choose folder…" (`@tauri-apps/plugin-dialog` `open({ directory: true })`).
- **ScanProgress:** live counters, current path (ellipsised middle), growing bars from `topLevel`, Cancel button.
- **ViewSwitcher:** segmented control `Sunburst | Treemap | Icicle`; when Icicle is active, a second toggle `Icicle ⇅ Flame`; colour-mode select (Type / Age / Depth); size-mode select (On disk / Logical). Keyboard `1`/`2`/`3` switch views, `F` toggles flame.
- **Breadcrumbs:** from `app.crumbs`; click = `zoomTo`. `Backspace`/`Esc` = `zoomOut`.
- **TreeTable:** children of the zoom root, sorted by size, % bar, file count, modified; virtualised (only visible rows rendered); row hover sets `app.hoveredKey` (chart highlights); chart hover scrolls/highlights the row; double-click dir = `zoomTo`.
- **Tooltip:** name, size (both logical and on-disk when they differ), files, modified, flags as badges (Denied, Cloud, Hardlink, Mount).
- **GhostPanel:** collapsible side panel after scan; NotApplicable → one muted line with the reason; Report → stacked bar *Scanned | each measured outside item | Unexplained*, then the item list with confidence badges and an "Needs admin" badge + relaunch button where relevant.
- **ConfirmTrash:** context menu / `Delete` key on selected node → dialog showing full path and size → `move_to_trash`, then refetch view.
- **Reveal:** context menu "Show in Explorer/Finder/Files" → `revealItemInDir(node_path)`.
- **PermissionBanner:** Windows not elevated → "Some folders and Ghost Space items need admin — Restart as admin"; macOS FDA false → "Grant Full Disk Access" button opening `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`; Linux non-root → text hint `pkexec` / `sudo -E`.
- [ ] **Step 1: Failing tests** (`*.test.ts` on extracted pure helpers): `formatBytes` (1536 → "1.5 KB", binary units), `middleEllipsis('C:/a/very/long/path', 12)`, `ghostBarSegments(report)` returns segments whose widths sum to 1.
- [ ] **Step 2–3:** FAIL → implement components and helpers.
- [ ] **Step 4: Verify** — `npm test` PASS; `npm run tauri dev`, scan `C:\` (or `/`), walk every bullet above by hand; also verify 60 fps hover on the treemap with DevTools performance panel.
- [ ] **Step 5: Commit** — `"ui: app shell, view switcher, table, ghost panel, actions"`

---

### Task 15: Packaging and CI

**Files:** `.github/workflows/ci.yml`, `src-tauri/tauri.conf.json` (bundle section)

- [ ] **Step 1:** CI matrix `windows-latest, macos-latest, ubuntu-22.04`: `cargo test --workspace`, `npm ci && npm test`, `npm run tauri build` (Linux needs `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`).
- [ ] **Step 2:** Bundle targets: Windows `msi` + `nsis`; macOS `dmg` (Developer ID signing + notarization secrets documented, not required for CI); Linux `appimage` + `deb`. **Not** Mac App Store, **not** Flatpak/Snap (sandbox blocks whole-disk scans).
- [ ] **Step 3: Verify** — push to a branch, all three jobs green; download each artifact and smoke-test scan + view switch.
- [ ] **Step 4: Commit** — `"ci: test and bundle on three OSes"`
