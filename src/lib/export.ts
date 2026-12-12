// Turns the current chart into a shareable PNG: a header (title, folder,
// size, date), the chart itself and the colour legend, on a solid background.
import { save } from "@tauri-apps/plugin-dialog";
import { writeImage } from "@tauri-apps/plugin-clipboard-manager";
import { savePng } from "./api";


export interface LegendItem {
  label: string;
  color: string;
}

export interface ExportMeta {
  /** e.g. "C:\\Users" */
  path: string;
  /** e.g. "216.4 GB on disk · Sunburst" */
  subtitle: string;
  /** e.g. "Compared with 3 Dec 2026" (optional) */
  note?: string;
  legend: LegendItem[];
  dark: boolean;
  /** Theme colours (defaults follow `dark`). */
  background?: string;
  ink?: string;
  muted?: string;
}

const PAD = 28;
const HEADER = 78;
const LEGEND_ROW = 22;
const FOOTER = 26;
const LEGEND_PER_ROW = 6;

/** Positions of the parts of the exported image, in CSS pixels. */
export function exportLayout(chartW: number, chartH: number, legendCount: number) {
  const legendRows = Math.ceil(legendCount / LEGEND_PER_ROW);
  const width = Math.round(chartW + PAD * 2);
  const chartX = PAD;
  const chartY = PAD + HEADER;
  const legendY = chartY + chartH + 14;
  const height = Math.round(legendY + legendRows * LEGEND_ROW + FOOTER + PAD / 2);
  return { width, height, chartX, chartY, legendY, legendRows };
}

/** Draws header + chart + legend onto a new canvas and returns PNG bytes. */
export async function composeImage(chart: HTMLCanvasElement, meta: ExportMeta): Promise<Uint8Array> {
  const scale = chart.width / chart.clientWidth || window.devicePixelRatio || 1;
  const cw = chart.clientWidth;
  const ch = chart.clientHeight;
  const L = exportLayout(cw, ch, meta.legend.length);
  const out = document.createElement("canvas");
  out.width = Math.round(L.width * scale);
  out.height = Math.round(L.height * scale);
  const ctx = out.getContext("2d")!;
  ctx.scale(scale, scale);

  const bg = meta.background || (meta.dark ? "#16181d" : "#ffffff");
  const text = meta.ink || (meta.dark ? "#efefef" : "#191919");
  const muted = meta.muted || (meta.dark ? "#a9adb5" : "#555a63");
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, L.width, L.height);

  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = muted;
  ctx.font = "600 12px system-ui, sans-serif";
  ctx.fillText("Who is eating my storage?", PAD, PAD + 12);
  ctx.fillStyle = text;
  ctx.font = "600 20px system-ui, sans-serif";
  ctx.fillText(meta.path, PAD, PAD + 40, L.width - PAD * 2);
  ctx.fillStyle = muted;
  ctx.font = "13px system-ui, sans-serif";
  ctx.fillText([meta.subtitle, meta.note].filter(Boolean).join(", "), PAD, PAD + 62, L.width - PAD * 2);

  ctx.drawImage(chart, L.chartX, L.chartY, cw, ch);

  ctx.font = "12px system-ui, sans-serif";
  const colW = (L.width - PAD * 2) / LEGEND_PER_ROW;
  meta.legend.forEach((item, i) => {
    const x = PAD + (i % LEGEND_PER_ROW) * colW;
    const y = L.legendY + Math.floor(i / LEGEND_PER_ROW) * LEGEND_ROW;
    ctx.fillStyle = item.color;
    ctx.fillRect(x, y, 10, 10);
    ctx.fillStyle = muted;
    ctx.fillText(item.label, x + 16, y + 10, colW - 20);
  });

  ctx.fillStyle = muted;
  ctx.font = "11px system-ui, sans-serif";
  ctx.fillText(`Created ${new Date().toLocaleString()}`, PAD, L.height - PAD / 2);

  const blob = await new Promise<Blob>((res, rej) => out.toBlob((b) => (b ? res(b) : rej(new Error("Could not create image"))), "image/png"));
  return new Uint8Array(await blob.arrayBuffer());
}

/** Base64 of bytes, in chunks so large images do not overflow the call stack. */
export function toBase64(bytes: Uint8Array): string {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

/** File-name-safe default like "disk-usage-Users-2026-12-13.png". */
export function defaultFileName(path: string, now = new Date()): string {
  const last = path.split(/[\\/]/).filter(Boolean).pop() ?? "drive";
  const safe = last.replace(/[^A-Za-z0-9._-]+/g, "-").replace(/^-+|-+$/g, "") || "drive";
  const d = now.toISOString().slice(0, 10);
  return `disk-usage-${safe}-${d}.png`;
}

/** Asks where to save, then writes the PNG. Returns the path, or null when cancelled. */
export async function saveImage(bytes: Uint8Array, path: string): Promise<string | null> {
  const target = await save({ defaultPath: defaultFileName(path), filters: [{ name: "PNG image", extensions: ["png"] }] });
  if (!target) return null;
  const withExt = /\.png$/i.test(target) ? target : `${target}.png`;
  await savePng(withExt, toBase64(bytes));
  return withExt;
}

export async function copyImage(bytes: Uint8Array): Promise<void> {
  await writeImage(bytes);
}
