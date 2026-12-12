import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setTheme: () => Promise.resolve() }) }));
const { cssTheme, resolveBase, THEMES } = await import("./theme");

describe("theme", () => {
  it("system follows the OS; named themes have a fixed base", () => {
    expect(resolveBase("system", true)).toBe("dark");
    expect(resolveBase("system", false)).toBe("light");
    expect(resolveBase("funky", false)).toBe("dark");
    expect(resolveBase("seaglass", true)).toBe("light");
    expect(cssTheme("system", true)).toBe("dark");
    expect(cssTheme("funky", false)).toBe("funky");
  });

  it("offers five themes including Funky and Sea Glass", () => {
    expect(THEMES.map((t) => t.label)).toEqual(["System", "Light", "Dark", "Funky", "Sea Glass"]);
  });
});
