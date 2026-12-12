// App state (Svelte 5 runes) and the actions that change it.
import * as api from "./api";
import type {
  ColorMode,
  GhostReport,
  IcicleOrientation,
  ScanInfo,
  ScanProgress,
  SizeMode,
  ViewMode,
  VizNode,
} from "./types";

/** View request defaults (see the plan's Global Constraints). */
export const VIEW_DEPTH = 6;
export const MIN_FRACTION = 0.002;

export interface Prefs {
  viewMode: ViewMode;
  icicleOrientation: IcicleOrientation;
  colorMode: ColorMode;
  sizeMode: SizeMode;
}

const DEFAULT_PREFS: Prefs = { viewMode: "sunburst", icicleOrientation: "icicle", colorMode: "type", sizeMode: "allocated" };

/** Allowed values per pref, used to reject garbage from localStorage. */
const ALLOWED: { [K in keyof Prefs]: readonly Prefs[K][] } = {
  viewMode: ["sunburst", "treemap", "icicle"],
  icicleOrientation: ["icicle", "flame"],
  colorMode: ["type", "age", "depth"],
  sizeMode: ["allocated", "logical"],
};

export const app = $state({
  phase: "pick" as "pick" | "scanning" | "ready",
  scanId: null as number | null,
  progress: null as ScanProgress | null,
  error: null as string | null,
  info: null as ScanInfo | null,
  ghost: null as GhostReport | null,
  zoomId: null as number | null,
  view: null as VizNode | null,
  crumbs: [] as [number, string][],
  hoveredKey: null as string | null,
  selectedId: null as number | null,
  prefs: { ...DEFAULT_PREFS } as Prefs,
});

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/** Loads prefs from localStorage (`wie.<key>`), falling back to defaults on bad values. */
export function loadPrefs(): void {
  const s = storage();
  const next = { ...DEFAULT_PREFS };
  for (const k of Object.keys(ALLOWED) as (keyof Prefs)[]) {
    const v = s?.getItem(`wie.${k}`);
    if (v != null && (ALLOWED[k] as readonly string[]).includes(v)) (next as Record<string, string>)[k] = v;
  }
  app.prefs = next;
}

export function setPref<K extends keyof Prefs>(k: K, v: Prefs[K]): void {
  app.prefs[k] = v;
  storage()?.setItem(`wie.${k}`, String(v));
  if (k === "sizeMode" && app.phase === "ready") void zoomTo(app.zoomId);
}

/** Loads the view rooted at `id` (null = scan root) and its breadcrumbs. */
export async function zoomTo(id: number | null): Promise<void> {
  if (app.scanId == null) return;
  const scanId = app.scanId;
  const view = await api.getView(scanId, id, VIEW_DEPTH, MIN_FRACTION, app.prefs.sizeMode);
  const crumbs = view.id != null ? await api.getAncestors(scanId, view.id) : [];
  if (app.scanId !== scanId) return; // a new scan started meanwhile
  app.view = view;
  app.zoomId = view.id;
  app.crumbs = crumbs;
  app.hoveredKey = null;
}

/** Zooms to the parent of the current view root. */
export async function zoomOut(): Promise<void> {
  if (app.crumbs.length < 2) return;
  await zoomTo(app.crumbs[app.crumbs.length - 2][0]);
}

export async function beginScan(root: string): Promise<void> {
  app.error = null;
  app.progress = null;
  app.view = null;
  app.ghost = null;
  app.info = null;
  app.crumbs = [];
  app.selectedId = null;
  app.phase = "scanning";
  try {
    app.scanId = await api.startScan(root);
  } catch (e) {
    app.phase = "pick";
    app.error = String(e);
  }
}

/** Called on the `scan-done` event. */
export async function finishScan(scanId: number): Promise<void> {
  if (scanId !== app.scanId) return;
  const [info, ghost] = await Promise.all([api.getScanInfo(scanId), api.getGhostReport(scanId)]);
  app.info = info;
  app.ghost = ghost;
  await zoomTo(null);
  app.phase = "ready";
}

export function backToPicker(): void {
  if (app.phase === "scanning" && app.scanId != null) void api.cancelScan(app.scanId);
  app.phase = "pick";
  app.scanId = null;
  app.view = null;
}
