// TypeScript mirrors of the Rust DTOs (camelCase JSON from serde).
// Keep in sync with crates/scanner/src/view.rs, crates/ghost/src/lib.rs,
// crates/volumes/src/lib.rs and src-tauri/src/commands.rs.

export type NodeKind = "dir" | "file" | "symlink" | "other";
export type SizeMode = "allocated" | "logical";
export type ViewMode = "sunburst" | "treemap" | "icicle";
export type IcicleOrientation = "icicle" | "flame";
export type ColorMode = "type" | "age" | "depth" | "growth";

/** NodeFlags bits (crates/scanner/src/tree.rs). */
export const FLAG = {
  DENIED: 1,
  CLOUD_PLACEHOLDER: 2,
  HARDLINK_DUP: 4,
  MOUNT_BOUNDARY: 8,
  ERROR: 16,
} as const;

export interface VizNode {
  /** null for a folded "N smaller items" node. */
  id: number | null;
  name: string;
  kind: NodeKind;
  size: number;
  logical: number;
  allocated: number;
  files: number;
  modified: number | null;
  flags: number;
  ext: string | null;
  /** Folders: extension of the file reached by following the largest child down. */
  dominantExt: string | null;
  hasChildren: boolean;
  foldedCount: number;
  /** On-disk growth since the compared scan (folders only), or null. */
  delta: number | null;
  children: VizNode[];
}

export interface VolumeInfo {
  mount: string;
  label: string;
  fsType: string;
  total: number;
  free: number;
  available: number;
  used: number;
  removable: boolean;
  network: boolean;
}

export interface ScanStats {
  files: number;
  dirs: number;
  deniedDirs: number;
  placeholders: number;
  placeholderLogical: number;
  hardlinkDups: number;
  errors: number;
  /** "walk" (folder listing) or "ntfsMft" (fast NTFS file-table read). */
  method: "walk" | "ntfsMft";
}

export interface ScanProgress {
  scanId: number;
  files: number;
  dirs: number;
  bytes: number;
  errors: number;
  current: string;
  topLevel: [string, number][];
}

export interface ScanDone {
  scanId: number;
  stats: ScanStats;
  root: string;
  isVolumeRoot: boolean;
}

export interface ScanFailed {
  scanId: number;
  message: string;
}

export interface ScanInfo {
  root: string;
  volume: VolumeInfo | null;
  stats: ScanStats;
}

export type Confidence = "measured" | "estimated" | "unknown";

export interface GhostItem {
  id: string;
  label: string;
  bytes: number | null;
  confidence: Confidence;
  explanation: string;
  requiresAdmin: boolean;
  outsideScan: boolean;
}

export type GhostReport =
  | { type: "notApplicable"; reason: string }
  | {
      type: "report";
      volumeUsed: number;
      scanned: number;
      gap: number;
      items: GhostItem[];
      unexplained: number;
    };

export interface PermissionStatus {
  elevated: boolean;
  fullDiskAccess: boolean | null;
  os: "windows" | "macos" | "linux" | string;
}

// ---- Phase 2: history, growth, forecast, settings ----

export interface SnapshotMeta {
  id: string;
  root: string;
  takenAt: number;
  scanned: number;
  files: number;
  volumeUsed: number | null;
  volumeTotal: number | null;
}

export interface Grower {
  id: number;
  path: string;
  delta: number;
  now: number;
}

export interface Sample {
  t: number;
  used: number;
  total: number;
}

export interface Forecast {
  bytesPerDay: number;
  daysToFull: number | null;
  samples: number;
  spanDays: number;
}

export interface UsageTrend {
  mount: string;
  total: number;
  samples: Sample[];
  forecast: Forecast | null;
}

export type CloseBehavior = "quit" | "tray";

export interface Settings {
  closeBehavior: CloseBehavior;
  trackWriters: boolean;
}

export interface AppInfo {
  name: string;
  version: string;
  dataDir: string;
}

// ---- Phase 3: Smart Reclaim ----

export type Safety = "regenerable" | "probablySafe" | "reviewFirst";

export type Cleanup =
  | { kind: "trashFolder" }
  | { kind: "trashContents" }
  | { kind: "trashFiles" }
  | { kind: "command"; text: string }
  | { kind: "manual"; text: string };

export interface ReclaimItem {
  nodeId: number;
  path: string;
  size: number;
  modified: number | null;
  files: number;
}

export interface ReclaimGroup {
  ruleId: string;
  title: string;
  explanation: string;
  safety: Safety;
  cleanup: Cleanup;
  total: number;
  items: ReclaimItem[];
}

export interface ReclaimReport {
  groups: ReclaimGroup[];
  totals: { regenerable: number; probablySafe: number; reviewFirst: number };
}

export interface ReclaimResult {
  freed: number;
  moved: number;
  failed: [string, string][];
}

// ---- Phase 4: which apps write to disk ----

export interface WriterStat {
  key: string;
  display: string;
  bytes: number;
  share: number;
  /** Bytes per day, oldest first. */
  daily: number[];
}

export interface WritersReport {
  days: number;
  total: number;
  apps: WriterStat[];
  firstSample: number | null;
  lastSample: number | null;
  /** Windows counters include all I/O, so numbers are an upper bound. */
  includesAllIo: boolean;
}
