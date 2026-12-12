// Themes. Colours live in app.css under [data-theme="…"]; this file lists
// the themes, which base (light/dark) each one uses for the charts, and
// applies the choice to the page and the window title bar.
import { getCurrentWindow } from "@tauri-apps/api/window";

export type ThemeId = "system" | "light" | "dark" | "funky" | "seaglass";
export type Base = "light" | "dark";

export interface ThemeDef {
  id: ThemeId;
  label: string;
  description: string;
  /** Chart palette and title bar follow this. "system" follows the OS. */
  base: Base | "system";
  /** Three colours for the picker preview: background, surface, accent. */
  swatch: [string, string, string];
}

export const THEMES: ThemeDef[] = [
  { id: "system", label: "System", description: "Follows your computer's light or dark setting.", base: "system", swatch: ["#EEF1F5", "#171C23", "#2D6CDF"] },
  { id: "light", label: "Light", description: "Cool, quiet greys.", base: "light", swatch: ["#EEF1F5", "#FFFFFF", "#2D6CDF"] },
  { id: "dark", label: "Dark", description: "Easy on the eyes at night.", base: "dark", swatch: ["#0F1318", "#171C23", "#5B8DEF"] },
  { id: "funky", label: "Funky", description: "Grape, hot pink and sunshine.", base: "dark", swatch: ["#1B0F2E", "#2A174A", "#FF4FA3"] },
  { id: "seaglass", label: "Sea Glass", description: "Calm teal and frosted mint.", base: "light", swatch: ["#E3F1EE", "#F7FBFA", "#0F7C78"] },
];

export const THEME_IDS = THEMES.map((t) => t.id);

/** The light/dark base a theme resolves to right now. */
export function resolveBase(id: ThemeId, systemDark: boolean): Base {
  const t = THEMES.find((x) => x.id === id) ?? THEMES[0];
  return t.base === "system" ? (systemDark ? "dark" : "light") : t.base;
}

/** The CSS theme name to put on <html data-theme>. */
export function cssTheme(id: ThemeId, systemDark: boolean): Exclude<ThemeId, "system"> {
  return id === "system" ? (systemDark ? "dark" : "light") : id;
}

/** Applies a theme to the document and the native title bar. */
export function applyTheme(id: ThemeId, systemDark: boolean): Base {
  document.documentElement.dataset.theme = cssTheme(id, systemDark);
  const base = resolveBase(id, systemDark);
  // null = let the OS decide the title bar for "system".
  void getCurrentWindow()
    .setTheme(id === "system" ? null : base)
    .catch(() => {});
  return base;
}

/** Reads a CSS custom property of the active theme (for canvas drawing). */
export function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}
