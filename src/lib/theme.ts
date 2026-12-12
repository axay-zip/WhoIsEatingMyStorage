// Themes. Colours live in app.css under [data-theme="…"]; this file lists
// the themes, which base (light/dark) each one uses for the charts, and
// applies the choice to the page and the window title bar.
import { getCurrentWindow } from "@tauri-apps/api/window";

export type ThemeId = "system" | "light" | "dark" | "seaglass" | "funky" | "brutalist" | "clay";
export type Base = "light" | "dark";

export interface ThemeDef {
  id: ThemeId;
  label: string;
  description: string;
  /** Chart palette and title bar follow this. "system" follows the OS. */
  base: Base | "system";
  /** Sidebar icons: thin line drawings, or emoji (Funky 90s). */
  icons: "line" | "emoji";
  /** Three colours for the picker preview: background, surface, accent. */
  swatch: [string, string, string];
}

// The last three change shapes, borders, shadows, type and icons too, inspired by
// the "Funky 90s", "Brutalism" and claymorphism UI trends.
export const THEMES: ThemeDef[] = [
  { id: "system", label: "System", description: "Follows your computer's light or dark setting.", base: "system", icons: "line", swatch: ["#EEF1F5", "#171C23", "#2D6CDF"] },
  { id: "light", label: "Light", description: "Cool, quiet greys.", base: "light", icons: "line", swatch: ["#EEF1F5", "#FFFFFF", "#2D6CDF"] },
  { id: "dark", label: "Dark", description: "Easy on the eyes at night.", base: "dark", icons: "line", swatch: ["#0F1318", "#171C23", "#5B8DEF"] },
  { id: "seaglass", label: "Sea Glass", description: "Calm teal and frosted mint.", base: "light", icons: "line", swatch: ["#E3F1EE", "#F7FBFA", "#0F7C78"] },
  { id: "funky", label: "Funky 90s", description: "Memphis confetti, black outlines, hard shadows and emoji.", base: "light", icons: "emoji", swatch: ["#EDE4FF", "#FFFFFF", "#FF3D8B"] },
  { id: "brutalist", label: "Brutalist", description: "Black and white, square corners, heavy borders, loud type.", base: "light", icons: "line", swatch: ["#FFFFFF", "#000000", "#0000EE"] },
  { id: "clay", label: "Clay", description: "Soft, puffy shapes that squish when you press them.", base: "light", icons: "line", swatch: ["#E6E2FF", "#F4F2FF", "#7C5CFF"] },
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
