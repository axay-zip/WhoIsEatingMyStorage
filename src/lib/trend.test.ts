import { describe, expect, it } from "vitest";
import { forecastText, sparklinePoints } from "./trend";

describe("trend", () => {
  it("sparkline spans the width and puts full at the top", () => {
    const pts = sparklinePoints(
      [
        { t: 0, used: 0, total: 100 },
        { t: 10, used: 100, total: 100 },
      ],
      100,
      200,
      50,
    );
    expect(pts[0].x).toBe(4);
    expect(pts[1].x).toBe(196);
    expect(pts[1].y).toBe(4); // full = top
    expect(pts[0].y).toBe(46);
    expect(sparklinePoints([], 100, 200, 50)).toEqual([]);
  });

  it("forecast sentences", () => {
    expect(forecastText(null, 1)).toMatch(/at least two/);
    expect(forecastText({ bytesPerDay: 1024 ** 3, daysToFull: 22.6, samples: 5, spanDays: 3 }, 5)).toBe(
      "At +1.0 GB/day, the drive would be full in about 23 days.",
    );
    expect(forecastText({ bytesPerDay: -1024, daysToFull: null, samples: 5, spanDays: 2 }, 5)).toMatch(/Not filling up/);
  });
});
