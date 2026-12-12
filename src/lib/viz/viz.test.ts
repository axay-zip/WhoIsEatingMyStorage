import { describe, expect, it } from "vitest";
import type { VizNode } from "../types";
import { ageBucket, categoryOf, colorFor } from "./colors";
import { icicleRenderer } from "./icicle";
import { sunburstRenderer } from "./sunburst";
import { treemapRenderer } from "./treemap";
import { interpolateShapes } from "./tween";
import type { Shape } from "./renderer";

let nextId = 1;
function node(name: string, size: number, children: VizNode[] = [], kind: VizNode["kind"] = children.length ? "dir" : "file"): VizNode {
  return {
    id: nextId++,
    name,
    kind,
    size,
    logical: size,
    allocated: size,
    files: 1,
    modified: 0,
    flags: 0,
    ext: kind === "file" ? name.split(".").pop() ?? null : null,
    dominantExt: null,
    delta: null,
    hasChildren: children.length > 0,
    foldedCount: 0,
    children,
  };
}

function sample(): VizNode {
  return node("root", 100, [node("a", 60, [node("a1.mp4", 40), node("a2.png", 20)]), node("b.zip", 30), node("c.txt", 10)]);
}

const opts = { width: 400, height: 400 };

describe("colors", () => {
  it("categoryOf maps extensions case-insensitively", () => {
    expect(categoryOf("MP4")).toBe("video");
    expect(categoryOf(null)).toBe("other");
    expect(categoryOf("weird")).toBe("other");
  });

  it("age bucket boundaries", () => {
    const now = 100 * 86400;
    expect(ageBucket(now - 6 * 86400, now)).toBe(0);
    expect(ageBucket(now - 8 * 86400, now)).toBe(1);
    expect(ageBucket(null, now)).toBe(5);
  });

  it("folded node is neutral grey", () => {
    const other = { ...node("3 smaller items", 5), id: null, kind: "other" as const };
    expect(colorFor(other, 1, "type", 0, true)).toBe("#5c5c5c");
  });
});

describe("tween", () => {
  const a: Shape = { key: "1", parentKey: null, node: sample(), depth: 0, geom: "rect", x0: 0, x1: 10, y0: 0, y1: 10 };
  const b: Shape = { ...a, x1: 20 };
  const child: Shape = { ...a, key: "2", parentKey: "1", x0: 5, x1: 15, y0: 10, y1: 20 };

  it("t=0 equals from and t=1 equals to", () => {
    expect(interpolateShapes([a], [b], 0)[0].x1).toBe(10);
    expect(interpolateShapes([a], [b], 1)[0].x1).toBe(20);
  });

  it("entering shape starts at zero width inside its parent", () => {
    const [, c] = interpolateShapes([a], [b, child], 0);
    expect(c.x1 - c.x0).toBe(0);
    expect(c.x0).toBe(a.x0);
    expect(c.alpha).toBe(0);
  });
});

describe("sunburst", () => {
  it("angles of children sum to parent", () => {
    const shapes = sunburstRenderer.layout(sample(), opts);
    const root = shapes.find((s) => s.depth === 0)!;
    const kids = shapes.filter((s) => s.parentKey === root.key);
    expect(kids.reduce((t, s) => t + (s.x1 - s.x0), 0)).toBeCloseTo(Math.PI * 2);
  });

  it("root is the centre disc", () => {
    const root = sunburstRenderer.layout(sample(), opts).find((s) => s.depth === 0)!;
    expect(root.y0).toBe(0);
  });

  it("hitTest at centre returns root, at a known angle returns that child", () => {
    const shapes = sunburstRenderer.layout(sample(), opts);
    expect(sunburstRenderer.hitTest(shapes, { x: 200, y: 200 }, opts)!.depth).toBe(0);
    const a = shapes.find((s) => s.node.name === "a")!;
    const mid = (a.x0 + a.x1) / 2;
    const r = (a.y0 + a.y1) / 2;
    const hit = sunburstRenderer.hitTest(shapes, { x: 200 + Math.sin(mid) * r, y: 200 - Math.cos(mid) * r }, opts);
    expect(hit!.node.name).toBe("a");
  });
});

describe("treemap", () => {
  it("areas are proportional to size", () => {
    const shapes = treemapRenderer.layout(sample(), { width: 1000, height: 1000 });
    const area = (n: string) => {
      const s = shapes.find((x) => x.node.name === n)!;
      return (s.x1 - s.x0) * (s.y1 - s.y0);
    };
    expect(area("b.zip") / area("c.txt")).toBeCloseTo(3, 0);
  });

  it("aspect ratios are mostly near square", () => {
    const kids = Array.from({ length: 50 }, (_, i) => node(`f${i}.bin`, 1 + ((i * 37) % 97)));
    const root = node("r", kids.reduce((t, k) => t + k.size, 0), kids);
    const ratios = treemapRenderer
      .layout(root, { width: 800, height: 600 })
      .map((s) => Math.max(s.x1 - s.x0, s.y1 - s.y0) / Math.min(s.x1 - s.x0, s.y1 - s.y0))
      .sort((x, y) => x - y);
    expect(ratios[Math.floor(ratios.length / 2)]).toBeLessThanOrEqual(3);
  });

  it("hitTest returns the deepest rect and tiny rects are skipped", () => {
    const shapes = treemapRenderer.layout(sample(), { width: 1000, height: 1000 });
    const f = shapes.find((s) => s.node.name === "a1.mp4")!;
    expect(treemapRenderer.hitTest(shapes, { x: (f.x0 + f.x1) / 2, y: (f.y0 + f.y1) / 2 }, opts)!.node.name).toBe("a1.mp4");
    const tiny = node("r", 1_000_001, [node("big", 1_000_000), node("tiny", 1)]);
    expect(treemapRenderer.layout(tiny, { width: 100, height: 100 }).some((s) => s.node.name === "tiny")).toBe(false);
  });
});

describe("icicle", () => {
  it("children widths sum to parent width", () => {
    const shapes = icicleRenderer.layout(sample(), opts);
    const kids = shapes.filter((s) => s.depth === 1);
    expect(kids.reduce((t, s) => t + (s.x1 - s.x0), 0)).toBeCloseTo(400);
  });

  it("flame flips y so the root row is at the bottom", () => {
    const root = icicleRenderer.layout(sample(), { ...opts, orientation: "flame" }).find((s) => s.depth === 0)!;
    expect(root.y1).toBeCloseTo(400);
  });

  it("hitTest on the root row returns root", () => {
    const shapes = icicleRenderer.layout(sample(), opts);
    expect(icicleRenderer.hitTest(shapes, { x: 10, y: 5 }, opts)!.depth).toBe(0);
  });
});

describe("growth colours", () => {
  it("steps by magnitude and sign", async () => {
    const { growthStep, growthColor } = await import("./colors");
    const MIB = 1024 * 1024;
    expect(growthStep(null)).toBe(0);
    expect(growthStep(MIB / 2)).toBe(0);
    expect(growthStep(5 * MIB)).toBe(1);
    expect(growthStep(-20 * 1024 * MIB)).toBe(4);
    expect(growthColor(5 * MIB, false)).not.toBe(growthColor(-5 * MIB, false));
    expect(growthColor(0, true)).toBe(growthColor(null, true));
  });
});
