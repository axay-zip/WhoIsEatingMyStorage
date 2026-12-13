// Guessing which app probably wrote into a folder, from names alone.
// Used as a hint next to "Grew the most" folders; always shown as a guess.
import type { WriterStat } from "./types";

/** Folder names that belong to an app whose process name differs. */
const ALIASES: Record<string, string[]> = {
  edge: ["msedge"],
  chrome: ["chrome"],
  brave: ["brave"],
  firefox: ["firefox"],
  mozilla: ["firefox", "thunderbird"],
  code: ["code"],
  docker: ["com.docker.backend", "docker desktop", "dockerd", "vmmem", "vmmemwsl"],
  wsl: ["vmmemwsl", "vmmem", "wslservice"],
  steam: ["steam", "steamwebhelper"],
  steamapps: ["steam", "steamwebhelper"],
  onedrive: ["onedrive"],
  dropbox: ["dropbox"],
  gradle: ["java", "gradle"],
  ".gradle": ["java", "gradle"],
  npm: ["node", "npm"],
  "npm-cache": ["node", "npm"],
  node_modules: ["node", "npm", "pnpm", "yarn"],
  pip: ["python", "python3", "pip"],
  ".cargo": ["cargo", "rustc"],
  target: ["cargo", "rustc"],
  deriveddata: ["xcodebuild", "xcode"],
};

const norm = (s: string) => s.toLowerCase().replace(/\.exe$/, "");

/**
 * The app among `writers` that most likely wrote into `path`, or null.
 * A folder name matches an app when it equals the app's name, contains it
 * (names of 4+ letters), or is listed in the alias table. The biggest writer
 * wins when several match.
 */
export function likelyWriter(path: string, writers: WriterStat[]): WriterStat | null {
  const parts = path.split(/[\\/]+/).map((p) => p.toLowerCase()).filter(Boolean);
  let best: WriterStat | null = null;
  for (const w of writers) {
    if (w.bytes <= 0) continue;
    const name = norm(w.key);
    const hit = parts.some((p) => {
      if (p === name) return true;
      if (name.length >= 4 && p.includes(name)) return true;
      return (ALIASES[p] ?? []).some((a) => a === name);
    });
    if (hit && (!best || w.bytes > best.bytes)) best = w;
  }
  return best;
}
