// TypeScript mirrors of the Rust DTOs (camelCase JSON from serde).
// Keep in sync with crates/scanner/src/view.rs, crates/ghost/src/lib.rs,
// crates/volumes/src/lib.rs and src-tauri/src/commands.rs.

export type NodeKind = "dir" | "file" | "symlink" | "other";
export type SizeMode = "allocated" | "logical";
export type ViewMode = "sunburst" | "treemap" | "icicle";
export type IcicleOrientation = "icicle" | "flame";
export type ColorMode = "type" | "age" | "depth";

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
