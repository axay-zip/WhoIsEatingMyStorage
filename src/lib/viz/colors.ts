// Colour rules for the charts.
//
// Palette values are the validated reference palette of the "dataviz" design
// method (categorical slots 1-8, light and dark steps, blue sequential ramp,
// neutral greys). They are plain colour values chosen for this project.
import type { ColorMode, VizNode } from "../types";

export type Category =
  | "video"
  | "image"
  | "audio"
  | "archive"
  | "code"
  | "document"
  | "executable"
  | "system"
  | "other";

/** Fixed category order = fixed categorical slot order (never cycled). */
export const CATEGORIES: Exclude<Category, "other">[] = [
  "video",
  "image",
  "audio",
  "archive",
  "code",
  "document",
  "executable",
  "system",
];

const CATEGORICAL_LIGHT = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"];
const CATEGORICAL_DARK = ["#338ced", "#e76624", "#00a888", "#d28e05", "#e24d8b", "#0aac23", "#9887ef", "#eb6263"];
const NEUTRAL_LIGHT = "#b8b8b8";
const NEUTRAL_DARK = "#5c5c5c";
/** Blue sequential ramp, steps 150..650 (light -> dark). */
const BLUE_RAMP = ["#b6d5f8", "#84b9f3", "#519ced", "#257de0", "#1b64be", "#0f4a96"];

const EXT: Record<string, Exclude<Category, "other">> = {};
const add = (cat: Exclude<Category, "other">, exts: string) => exts.split(" ").forEach((e) => (EXT[e] = cat));
add("video", "mp4 mkv mov avi wmv webm m4v flv mpg mpeg ts vob 3gp");
add("image", "jpg jpeg png gif bmp tif tiff webp heic heif raw cr2 nef arw dng psd svg ico avif");
add("audio", "mp3 wav flac aac ogg m4a wma opus aiff mid midi");
add("archive", "zip rar 7z tar gz tgz bz2 xz zst iso dmg img cab wim vhd vhdx vmdk qcow2 jar apk");
add("code", "js ts jsx tsx mjs cjs json rs py java c cc cpp h hpp cs go rb php swift kt scala sh ps1 bat css scss html xml yml yaml toml lock map wasm o obj pdb lib a class pyc");
add("document", "pdf doc docx xls xlsx ppt pptx odt ods odp txt md rtf csv epub mobi pages numbers key log");
add("executable", "exe msi dll so dylib app appx msix deb rpm pkg bin sys drv efi");
add("system", "dat db sqlite sqlite3 ldb cache tmp bak swp etl evtx mui cat manifest blob pak idx");

export function categoryOf(ext: string | null): Category {
  if (!ext) return "other";
  return EXT[ext.toLowerCase()] ?? "other";
}

export function categoryColor(cat: Category, dark: boolean): string {
  if (cat === "other") return dark ? NEUTRAL_DARK : NEUTRAL_LIGHT;
  return (dark ? CATEGORICAL_DARK : CATEGORICAL_LIGHT)[CATEGORIES.indexOf(cat)];
}

/** Age buckets: <7d, <30d, <180d, <1y, <3y, older. */
const AGE_LIMITS_DAYS = [7, 30, 180, 365, 3 * 365];

export function ageBucket(modified: number | null, nowSecs: number): number {
  if (modified == null) return AGE_LIMITS_DAYS.length;
  const days = (nowSecs - modified) / 86400;
  const i = AGE_LIMITS_DAYS.findIndex((limit) => days < limit);
  return i === -1 ? AGE_LIMITS_DAYS.length : i;
}

export const AGE_LABELS = ["< 1 week", "< 1 month", "< 6 months", "< 1 year", "< 3 years", "older"];

/** Recent = darkest (hot), old = lightest (cold). */
export function ageColor(bucket: number): string {
  return BLUE_RAMP[BLUE_RAMP.length - 1 - Math.min(bucket, BLUE_RAMP.length - 1)];
}

export function depthColor(depth: number, dark: boolean): string {
  const ramp = dark ? [...BLUE_RAMP].reverse() : BLUE_RAMP;
  return ramp[Math.min(depth, ramp.length - 1)];
}

/** Category a folder "is mostly": its dominant file extension, computed on the Rust side. */
export function dominantCategory(node: VizNode): Category {
  return node.kind === "file" ? categoryOf(node.ext) : categoryOf(node.dominantExt);
}

/** Mixes a hex colour toward `toward` by `t` (0..1). */
export function mix(hex: string, toward: string, t: number): string {
  const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const a = p(hex);
  const b = p(toward);
  const c = a.map((v, i) => Math.round(v + (b[i] - v) * t));
  return "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
}

export const SURFACE = { light: "#ffffff", dark: "#16181d" };

/** Fill colour for a node in the chosen colour mode. Folders are a softer tint of their colour. */
export function colorFor(node: VizNode, depth: number, mode: ColorMode, nowSecs: number, dark: boolean): string {
  if (node.id == null) return dark ? NEUTRAL_DARK : NEUTRAL_LIGHT; // folded "smaller items"
  let base: string;
  if (mode === "type") base = categoryColor(node.kind === "file" ? categoryOf(node.ext) : dominantCategory(node), dark);
  else if (mode === "age") base = ageColor(ageBucket(node.modified, nowSecs));
  else base = depthColor(depth, dark);
  if (node.kind === "dir" && mode !== "depth") return mix(base, dark ? SURFACE.dark : SURFACE.light, 0.35);
  return base;
}
