// Zoomable sunburst: the view root is the centre disc, each level is a ring.
// Clicking the centre zooms out; clicking a folder arc zooms into it.
import { partition } from "d3-hierarchy";
import { formatBytes } from "../format";
import { colorFor, SURFACE } from "./colors";
import { keysFor, levelCount, makeShape, toHierarchy } from "./hierarchy";
import { fitText, type DrawStyle, type LayoutOpts, type Shape, type ViewRenderer } from "./renderer";

const MAX_LEVELS = 7; // centre + 6 rings
const MIN_ANGLE = 0.002; // radians; smaller arcs are not drawn (still counted in their parent)
const TAU = Math.PI * 2;

function geometry(o: LayoutOpts) {
  return { cx: o.width / 2, cy: o.height / 2, radius: Math.max(10, Math.min(o.width, o.height) / 2 - 8) };
}

export const sunburstRenderer: ViewRenderer = {
  mode: "sunburst",

  layout(root, o) {
    const h = toHierarchy(root);
    const levels = levelCount(h, MAX_LEVELS);
    const ring = geometry(o).radius / levels;
    const p = partition<typeof root>().size([TAU, h.height + 1])(h);
    const keys = keysFor(p);
    const shapes: Shape[] = [];
    p.each((n) => {
      if (n.depth >= levels) return;
      if (n.depth > 0 && n.x1 - n.x0 < MIN_ANGLE) return;
      shapes.push(makeShape(n, keys.get(n)!, "arc", n.x0, n.x1, n.y0 * ring, n.y1 * ring));
    });
    return shapes;
  },

  draw(ctx, shapes, o, s: DrawStyle) {
    const { cx, cy } = geometry(o);
    const surface = s.dark ? SURFACE.dark : SURFACE.light;
    ctx.lineJoin = "round";
    for (const sh of shapes) {
      ctx.globalAlpha = sh.alpha ?? 1;
      ctx.beginPath();
      if (sh.depth === 0 && sh.y0 === 0) {
        ctx.arc(cx, cy, sh.y1, 0, TAU);
      } else {
        ctx.arc(cx, cy, sh.y1, sh.x0 - Math.PI / 2, sh.x1 - Math.PI / 2);
        ctx.arc(cx, cy, sh.y0, sh.x1 - Math.PI / 2, sh.x0 - Math.PI / 2, true);
        ctx.closePath();
      }
      const hovered = sh.key === s.hoveredKey;
      ctx.fillStyle = sh.depth === 0 ? (s.dark ? "#22252c" : "#f1f2f4") : colorFor(sh.node, sh.depth, s.colorMode, s.nowSecs, s.dark);
      ctx.fill();
      ctx.lineWidth = 1.5; // surface gap between neighbouring arcs
      ctx.strokeStyle = surface;
      ctx.stroke();
      if (hovered || sh.key === s.selectedKey) {
        ctx.lineWidth = 2.5;
        ctx.strokeStyle = s.dark ? "#ffffff" : "#111111";
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;
    drawLabels(ctx, shapes, cx, cy, s);
  },

  hitTest(shapes, p, o) {
    const { cx, cy } = geometry(o);
    const dx = p.x - cx;
    const dy = p.y - cy;
    const r = Math.hypot(dx, dy);
    let a = Math.atan2(dx, -dy); // 0 at 12 o'clock, clockwise
    if (a < 0) a += TAU;
    for (let i = shapes.length - 1; i >= 0; i--) {
      const sh = shapes[i];
      if (r >= sh.y0 && r < sh.y1 && (sh.depth === 0 || (a >= sh.x0 && a < sh.x1))) return sh;
    }
    return null;
  },
};

function drawLabels(ctx: CanvasRenderingContext2D, shapes: Shape[], cx: number, cy: number, s: DrawStyle) {
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  for (const sh of shapes) {
    if ((sh.alpha ?? 1) < 0.9) continue;
    if (sh.depth === 0) {
      ctx.fillStyle = s.dark ? "#efefef" : "#191919";
      ctx.font = "600 13px system-ui, sans-serif";
      const w = sh.y1 * 1.6;
      ctx.fillText(fitText(ctx, sh.node.name.split(/[\\/]/).filter(Boolean).pop() ?? sh.node.name, w), cx, cy - 9);
      ctx.font = "12px system-ui, sans-serif";
      ctx.fillStyle = s.dark ? "#9c9c9c" : "#666666";
      ctx.fillText(formatBytes(sh.node.size), cx, cy + 9);
      continue;
    }
    const mid = (sh.x0 + sh.x1) / 2;
    const r = (sh.y0 + sh.y1) / 2;
    const arcLen = (sh.x1 - sh.x0) * r;
    const ringW = sh.y1 - sh.y0;
    if (arcLen < 40 || ringW < 14) continue;
    ctx.save();
    ctx.translate(cx + Math.sin(mid) * r, cy - Math.cos(mid) * r);
    // Text runs along the ring; flipped on the lower half so it is never upside down.
    let rot = mid;
    if (mid > Math.PI / 2 && mid < (3 * Math.PI) / 2) rot += Math.PI;
    ctx.rotate(rot);
    ctx.font = "11px system-ui, sans-serif";
    ctx.fillStyle = s.dark ? "#f4f4f4" : "#111111";
    ctx.fillText(fitText(ctx, sh.node.name, arcLen - 8), 0, 0);
    ctx.restore();
  }
}
