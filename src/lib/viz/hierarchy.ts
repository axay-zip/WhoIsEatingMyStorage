// Shared d3-hierarchy setup for all three layouts.
import { hierarchy, type HierarchyNode } from "d3-hierarchy";
import type { VizNode } from "../types";
import { keyOf, type Shape } from "./renderer";

/** Leaves carry their own size; folders are the sum of their children. */
export function toHierarchy(root: VizNode): HierarchyNode<VizNode> {
  return hierarchy(root, (n) => (n.children.length ? n.children : null))
    .sum((n) => (n.children.length ? 0 : Math.max(0, n.size)))
    .sort((a, b) => (b.value ?? 0) - (a.value ?? 0));
}

/** Number of levels to draw (view root counts as one), capped at `max`. */
export function levelCount(h: HierarchyNode<VizNode>, max: number): number {
  return Math.min(h.height + 1, max);
}

/** Stable keys for each node: walk once, assigning parent keys first. */
export function keysFor(h: HierarchyNode<VizNode>): Map<HierarchyNode<VizNode>, { key: string; parentKey: string | null }> {
  const keys = new Map<HierarchyNode<VizNode>, { key: string; parentKey: string | null }>();
  h.each((n) => {
    const parentKey = n.parent ? keys.get(n.parent)!.key : null;
    keys.set(n, { key: keyOf(n.data, parentKey), parentKey });
  });
  return keys;
}

export function makeShape(
  n: HierarchyNode<VizNode>,
  k: { key: string; parentKey: string | null },
  geom: Shape["geom"],
  x0: number,
  x1: number,
  y0: number,
  y1: number,
): Shape {
  return { key: k.key, parentKey: k.parentKey, node: n.data, depth: n.depth, geom, x0, x1, y0, y1 };
}
