// Typed wrappers around the Tauri commands and events in src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  GhostReport,
  PermissionStatus,
  ScanDone,
  ScanFailed,
  ScanInfo,
  ScanProgress,
  SizeMode,
  VizNode,
  VolumeInfo,
} from "./types";

export const listVolumes = () => invoke<VolumeInfo[]>("list_volumes");
export const startScan = (root: string) => invoke<number>("start_scan", { root });
export const cancelScan = (scanId: number) => invoke<void>("cancel_scan", { scanId });

export const getView = (
  scanId: number,
  nodeId: number | null,
  depth: number,
  minFraction: number,
  sizeMode: SizeMode,
) => invoke<VizNode>("get_view", { scanId, nodeId, depth, minFraction, sizeMode });

export const getAncestors = (scanId: number, nodeId: number) =>
  invoke<[number, string][]>("get_ancestors", { scanId, nodeId });

export const getGhostReport = (scanId: number) => invoke<GhostReport>("get_ghost_report", { scanId });
export const getScanInfo = (scanId: number) => invoke<ScanInfo>("get_scan_info", { scanId });
export const nodePath = (scanId: number, nodeId: number) => invoke<string>("node_path", { scanId, nodeId });
export const moveToTrash = (scanId: number, nodeId: number) => invoke<void>("move_to_trash", { scanId, nodeId });
export const permissionsStatus = () => invoke<PermissionStatus>("permissions_status");
export const relaunchElevated = () => invoke<void>("relaunch_elevated");
export const openFullDiskAccessSettings = () => invoke<void>("open_full_disk_access_settings");

export const onScanProgress = (cb: (p: ScanProgress) => void): Promise<UnlistenFn> =>
  listen<ScanProgress>("scan-progress", (e) => cb(e.payload));
export const onScanDone = (cb: (p: ScanDone) => void): Promise<UnlistenFn> =>
  listen<ScanDone>("scan-done", (e) => cb(e.payload));
export const onScanFailed = (cb: (p: ScanFailed) => void): Promise<UnlistenFn> =>
  listen<ScanFailed>("scan-failed", (e) => cb(e.payload));
