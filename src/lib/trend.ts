// Pure helpers for the drive-usage sparkline and the forecast sentence.
import { formatBytes } from "./format";
import type { Forecast, Sample } from "./types";

/** Maps samples to SVG points: x by time, y by used/total (top = full). */
export function sparklinePoints(samples: Sample[], total: number, w: number, h: number): { x: number; y: number }[] {
  if (samples.length === 0 || total <= 0) return [];
  const t0 = samples[0].t;
  const t1 = samples[samples.length - 1].t;
  const span = Math.max(1, t1 - t0);
  const pad = 4;
  return samples.map((s) => ({
    x: samples.length === 1 ? w / 2 : pad + ((s.t - t0) / span) * (w - 2 * pad),
    y: pad + (1 - Math.min(1, s.used / total)) * (h - 2 * pad),
  }));
}

/** "Full in about 23 days at +1.2 GB/day" and friends. */
export function forecastText(f: Forecast | null, sampleCount: number): string {
  if (!f) {
    return sampleCount < 2
      ? "The forecast needs at least two usage samples at least 12 hours apart."
      : "Not enough history yet for a forecast (samples need to span at least 12 hours).";
  }
  const rate = `${f.bytesPerDay >= 0 ? "+" : "−"}${formatBytes(Math.abs(f.bytesPerDay))}/day`;
  if (f.daysToFull == null) return `Not filling up (${rate} over ${f.spanDays.toFixed(1)} days).`;
  const days = f.daysToFull;
  const when = days < 1 ? "within a day" : days > 3650 ? "in more than 10 years" : `in about ${Math.round(days)} days`;
  return `At ${rate}, the drive would be full ${when}.`;
}
