// The contract every chart view implements. One data model (VizNode), three
// drawings of it: sunburst, treemap and icicle/flame.
import type { ColorMode, IcicleOrientation, ViewMode, VizNode } from "../types";

export interface Shape {
  /** Stable across views and zoom levels: node id, or `${parentKey}/other`. */
  key: string;
  parentKey: string | null;
  node: VizNode;
  /** Depth below the view root (root = 0). */
  depth: number;
  geom: "arc" | "rect";
  /** rect: pixels. arc: x = angle in radians (0 = 12 o'clock, clockwise), y = radius in px. */
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  /** Opacity used during transitions (default 1). */
  alpha?: number;
}

export interface LayoutOpts {
  width: number;
  height: number;
  orientation?: IcicleOrientation;
}

export interface DrawStyle {
  colorMode: ColorMode;
  hoveredKey: string | null;
  selectedKey: string | null;
  dark: boolean;
  nowSecs: number;
  /** Theme colours: chart background (used for gaps) and neutral fill for the view root. */
  surface: string;
  track: string;
  ink: string;
  muted: string;
  /** Gap between slices/cells: colour and width in px (themes make it bold). */
  gap: string;
  gapW: number;
}

export interface ViewRenderer {
  mode: ViewMode;
  layout(root: VizNode, o: LayoutOpts): Shape[];
  draw(ctx: CanvasRenderingContext2D, shapes: Shape[], o: LayoutOpts, s: DrawStyle): void;
  hitTest(shapes: Shape[], p: { x: number; y: number }, o: LayoutOpts): Shape | null;
}

/** Key of a node: its id, or a per-parent key for folded "smaller items". */
export function keyOf(node: VizNode, parentKey: string | null): string {
  return node.id != null ? String(node.id) : `${parentKey ?? "root"}/other`;
}

/** Fits `text` into `maxWidth` px, adding "…" when cut. Returns "" if nothing fits. */
export function fitText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (maxWidth <= 8) return "";
  if (ctx.measureText(text).width <= maxWidth) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (ctx.measureText(text.slice(0, mid) + "…").width <= maxWidth) lo = mid;
    else hi = mid - 1;
  }
  return lo === 0 ? "" : text.slice(0, lo) + "…";
}
