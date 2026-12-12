// Small pure helpers for display text.
import type { GhostReport } from "./types";

const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

/** 1536 -> "1.5 KB" (binary units, matching the Rust side). */
export function formatBytes(bytes: number): string {
  const neg = bytes < 0;
  let v = Math.abs(bytes);
  let u = 0;
  while (v >= 1024 && u < UNITS.length - 1) {
    v /= 1024;
    u++;
  }
  const s = u === 0 ? `${v} B` : `${v.toFixed(1)} ${UNITS[u]}`;
  return neg ? `-${s}` : s;
}

/** 12345 -> "12,345". */
export const formatCount = (n: number) => n.toLocaleString("en-US");

/** Shortens long paths in the middle: "C:/Users/…/file.txt". */
export function middleEllipsis(text: string, max: number): string {
  if (text.length <= max) return text;
  if (max <= 1) return "…";
  const keep = max - 1;
  const head = Math.ceil(keep / 2);
  const tail = Math.floor(keep / 2);
  return text.slice(0, head) + "…" + text.slice(text.length - tail);
}

/** "3 days ago" style relative time from Unix seconds. */
export function relativeTime(secs: number | null, nowSecs = Date.now() / 1000): string {
  if (secs == null) return "—";
  const d = Math.max(0, nowSecs - secs);
  const day = 86400;
  if (d < 3600) return "just now";
  if (d < day) return `${Math.floor(d / 3600)} h ago`;
  if (d < 60 * day) return `${Math.floor(d / day)} days ago`;
  if (d < 730 * day) return `${Math.floor(d / (30 * day))} months ago`;
  return `${Math.floor(d / (365 * day))} years ago`;
}

export interface GhostSegment {
  key: string;
  label: string;
  /** Fraction of the bar, 0..1. */
  width: number;
  kind: "scanned" | "item" | "unexplained";
}

/**
 * Splits OS-reported "used" into: scanned | each measured outside-scan item | unexplained.
 * Widths always sum to 1. Negative leftovers (scan over-counted) get no segment.
 */
export function ghostBarSegments(report: GhostReport): GhostSegment[] {
  if (report.type !== "report") return [];
  const items = report.items.filter((i) => i.outsideScan && (i.bytes ?? 0) > 0);
  const parts: GhostSegment[] = [
    { key: "scanned", label: "Found by scan", width: report.scanned, kind: "scanned" },
    ...items.map((i) => ({ key: i.id, label: i.label, width: i.bytes ?? 0, kind: "item" as const })),
  ];
  if (report.unexplained > 0) {
    parts.push({ key: "unexplained", label: "Unexplained", width: report.unexplained, kind: "unexplained" });
  }
  const total = parts.reduce((s, p) => s + Math.max(0, p.width), 0);
  if (total <= 0) return [];
  return parts.filter((p) => p.width > 0).map((p) => ({ ...p, width: p.width / total }));
}
