import { describe, expect, it } from "vitest";
import { formatBytes, ghostBarSegments, middleEllipsis, relativeTime } from "./format";
import type { GhostReport } from "./types";

describe("format", () => {
  it("formatBytes uses binary units", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(-2048)).toBe("-2.0 KB");
  });

  it("middleEllipsis keeps both ends", () => {
    const s = middleEllipsis("C:/a/very/long/path", 12);
    expect(s.length).toBe(12);
    expect(s.startsWith("C:/a/")).toBe(true);
    expect(s.endsWith("path")).toBe(true);
    expect(middleEllipsis("short", 12)).toBe("short");
  });

  it("relativeTime buckets", () => {
    expect(relativeTime(null)).toBe("—");
    expect(relativeTime(1000 - 3 * 86400, 1000)).toBe("3 days ago");
  });

  it("ghostBarSegments widths sum to 1", () => {
    const r: GhostReport = {
      type: "report",
      volumeUsed: 1000,
      scanned: 700,
      gap: 300,
      unexplained: 100,
      items: [
        { id: "vss", label: "vss", bytes: 200, confidence: "measured", explanation: "", requiresAdmin: false, outsideScan: true },
        { id: "info", label: "info", bytes: 50, confidence: "measured", explanation: "", requiresAdmin: false, outsideScan: false },
      ],
    };
    const segs = ghostBarSegments(r);
    expect(segs.map((s) => s.key)).toEqual(["scanned", "vss", "unexplained"]);
    expect(segs.reduce((a, s) => a + s.width, 0)).toBeCloseTo(1);
    expect(ghostBarSegments({ type: "notApplicable", reason: "x" })).toEqual([]);
  });
});
