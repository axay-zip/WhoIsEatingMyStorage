// Squarified treemap with cushion-style shading. Folders get a header strip
// with their name when there is room.
import { treemap, treemapSquarify } from "d3-hierarchy";
import { colorFor, mix } from "./colors";
import { keysFor, makeShape, toHierarchy } from "./hierarchy";
import { fitText, type DrawStyle, type ViewRenderer } from "./renderer";

const HEADER = 16; // px header strip for folders tall enough to show it
const MIN_SIDE = 2; // rects smaller than 2x2 px are not drawn

export const treemapRenderer: ViewRenderer = {
  mode: "treemap",

  layout(root, o) {
    const h = toHierarchy(root);
    const t = treemap<typeof root>()
      .tile(treemapSquarify.ratio(1.618))
      .size([o.width, o.height])
      .paddingInner(1)
      .paddingOuter(1)
      .paddingTop((n) => (n.depth > 0 && n.children && (n.y1 - n.y0) > 2 * HEADER ? HEADER : 1))
      .round(false)(h);
    const keys = keysFor(t);
    const shapes = [];
    for (const n of t.descendants()) {
      if (n.depth === 0) continue; // the view root fills the whole area
      if (n.x1 - n.x0 < MIN_SIDE || n.y1 - n.y0 < MIN_SIDE) continue;
      shapes.push(makeShape(n, keys.get(n)!, "rect", n.x0, n.x1, n.y0, n.y1));
    }
    return shapes;
  },

  draw(ctx, shapes, _o, s: DrawStyle) {
    for (const sh of shapes) {
      const w = sh.x1 - sh.x0;
      const h = sh.y1 - sh.y0;
      if (w <= 0 || h <= 0) continue;
      ctx.globalAlpha = sh.alpha ?? 1;
      const base = colorFor(sh.node, sh.depth, s.colorMode, s.nowSecs, s.dark);
      const isLeaf = sh.node.children.length === 0;
      if (isLeaf) {
        // Cushion shading: lighter top-left, darker bottom-right.
        const g = ctx.createLinearGradient(sh.x0, sh.y0, sh.x1, sh.y1);
        g.addColorStop(0, mix(base, "#ffffff", 0.18));
        g.addColorStop(1, mix(base, "#000000", 0.18));
        ctx.fillStyle = g;
      } else {
        ctx.fillStyle = s.dark ? mix(base, "#000000", 0.45) : mix(base, "#ffffff", 0.55);
      }
      ctx.fillRect(sh.x0, sh.y0, w, h);
      if (s.gapW >= 2 && w > 4 && h > 4) {
        // Bold outlines for themes that ask for them (Funky 90s, Brutalist).
        ctx.lineWidth = s.gapW / 2;
        ctx.strokeStyle = s.gap;
        ctx.strokeRect(sh.x0, sh.y0, w, h);
      }
      if (sh.key === s.hoveredKey || sh.key === s.selectedKey) {
        ctx.lineWidth = 2;
        ctx.strokeStyle = s.ink;
        ctx.strokeRect(sh.x0 + 1, sh.y0 + 1, w - 2, h - 2);
      }
      // Labels: folder names in the header strip, file names inside large leaves.
      ctx.globalAlpha = 1;
      ctx.textBaseline = "middle";
      ctx.textAlign = "left";
      if (!isLeaf && h > 2 * HEADER && w > 30) {
        ctx.font = "600 11px system-ui, sans-serif";
        ctx.fillStyle = s.ink;
        ctx.fillText(fitText(ctx, sh.node.name, w - 8), sh.x0 + 4, sh.y0 + HEADER / 2 + 1);
      } else if (isLeaf && w > 40 && h > 18) {
        ctx.font = "11px system-ui, sans-serif";
        ctx.fillStyle = "#ffffff";
        ctx.fillText(fitText(ctx, sh.node.name, w - 8), sh.x0 + 4, sh.y0 + 10);
      }
    }
    ctx.globalAlpha = 1;
  },

  hitTest(shapes, p) {
    // descendants() order is breadth-first, so the last hit is the deepest.
    for (let i = shapes.length - 1; i >= 0; i--) {
      const sh = shapes[i];
      if (p.x >= sh.x0 && p.x < sh.x1 && p.y >= sh.y0 && p.y < sh.y1) return sh;
    }
    return null;
  },
};
