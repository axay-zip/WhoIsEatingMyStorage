// Smooth transitions between two layouts of the same view mode (zoom in/out).
import type { Shape } from "./renderer";

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

/** Cubic ease in/out. */
export const ease = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);

/**
 * Interpolates `from` -> `to` at `t` (0..1), matching shapes by key.
 * Shapes only in `to` grow out of their parent's starting geometry (zero
 * width) and fade in; shapes only in `from` are dropped.
 */
export function interpolateShapes(from: Shape[], to: Shape[], t: number): Shape[] {
  const old = new Map(from.map((s) => [s.key, s]));
  const start = new Map<string, Shape>();
  const out: Shape[] = [];
  for (const s of to) {
    let a = old.get(s.key);
    if (!a) {
      const parent = s.parentKey != null ? start.get(s.parentKey) : undefined;
      a = parent
        ? { ...s, x0: parent.x0, x1: parent.x0, y0: parent.y1, y1: parent.y1, alpha: 0 }
        : { ...s, alpha: 0 };
    }
    start.set(s.key, a);
    out.push({
      ...s,
      x0: lerp(a.x0, s.x0, t),
      x1: lerp(a.x1, s.x1, t),
      y0: lerp(a.y0, s.y0, t),
      y1: lerp(a.y1, s.y1, t),
      alpha: lerp(a.alpha ?? 1, s.alpha ?? 1, t),
    });
  }
  return out;
}
