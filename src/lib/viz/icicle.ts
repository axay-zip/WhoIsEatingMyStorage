// Icicle (root row on top) and flame (root row at the bottom) views.
// Each level is a row; widths are proportional to size.
import { partition } from "d3-hierarchy";
import { formatBytes } from "../format";
import { colorFor } from "./colors";
import { keysFor, levelCount, makeShape, toHierarchy } from "./hierarchy";
import { fitText, type DrawStyle, type ViewRenderer } from "./renderer";

const MAX_LEVELS = 7;
const MIN_WIDTH = 1; // px

export const icicleRenderer: ViewRenderer = {
  mode: "icicle",

  layout(root, o) {
    const h = toHierarchy(root);
    const levels = levelCount(h, MAX_LEVELS);
    const rowH = o.height / levels;
    const p = partition<typeof root>().size([o.width, h.height + 1])(h);
    const keys = keysFor(p);
    const flame = o.orientation === "flame";
    const shapes = [];
    for (const n of p.descendants()) {
      if (n.depth >= levels || n.x1 - n.x0 < MIN_WIDTH) continue;
      const y0 = n.depth * rowH;
      const y1 = y0 + rowH;
      shapes.push(
        makeShape(n, keys.get(n)!, "rect", n.x0, n.x1, flame ? o.height - y1 : y0, flame ? o.height - y0 : y1),
      );
    }
    return shapes;
  },

  draw(ctx, shapes, _o, s: DrawStyle) {
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    for (const sh of shapes) {
      const w = sh.x1 - sh.x0;
      const h = sh.y1 - sh.y0;
      ctx.globalAlpha = sh.alpha ?? 1;
      ctx.fillStyle = sh.depth === 0 ? s.track : colorFor(sh.node, sh.depth, s.colorMode, s.nowSecs, s.dark);
      // 1px surface gap on the right and bottom of every cell.
      ctx.fillRect(sh.x0, sh.y0, Math.max(0, w - 1), Math.max(0, h - 1));
      if (s.gapW >= 2 && w > 4) {
        ctx.lineWidth = s.gapW / 2;
        ctx.strokeStyle = s.gap;
        ctx.strokeRect(sh.x0, sh.y0, Math.max(0, w - 1), Math.max(0, h - 1));
      }
      if (sh.key === s.hoveredKey || sh.key === s.selectedKey) {
        ctx.lineWidth = 2;
        ctx.strokeStyle = s.ink;
        ctx.strokeRect(sh.x0 + 1, sh.y0 + 1, w - 3, h - 3);
      }
      if (w > 30 && h > 14 && (sh.alpha ?? 1) > 0.9) {
        ctx.globalAlpha = 1;
        ctx.font = sh.depth === 0 ? "600 12px system-ui, sans-serif" : "11px system-ui, sans-serif";
        ctx.fillStyle = sh.depth === 0 ? s.ink : s.dark ? "#f4f4f4" : "#111111";
        const label = sh.depth === 0 ? `${sh.node.name}  ·  ${formatBytes(sh.node.size)}` : sh.node.name;
        ctx.fillText(fitText(ctx, label, w - 8), sh.x0 + 4, (sh.y0 + sh.y1) / 2);
      }
    }
    ctx.globalAlpha = 1;
  },

  hitTest(shapes, p) {
    for (let i = shapes.length - 1; i >= 0; i--) {
      const sh = shapes[i];
      if (p.x >= sh.x0 && p.x < sh.x1 && p.y >= sh.y0 && p.y < sh.y1) return sh;
    }
    return null;
  },
};
