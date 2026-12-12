import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeImage: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const { defaultFileName, exportLayout, toBase64 } = await import("./export");

describe("export", () => {
  it("layout wraps the chart with header, legend and footer", () => {
    const l = exportLayout(800, 600, 9);
    expect(l.width).toBe(856);
    expect(l.chartY).toBeGreaterThan(0);
    expect(l.legendRows).toBe(2);
    expect(l.height).toBeGreaterThan(l.chartY + 600 + 2 * 22);
  });

  it("default file name is safe and dated", () => {
    const d = new Date("2026-12-13T10:00:00Z");
    expect(defaultFileName("C:\\Users\\Some One", d)).toBe("disk-usage-Some-One-2026-12-13.png");
    expect(defaultFileName("C:\\", d)).toBe("disk-usage-C-2026-12-13.png");
    expect(defaultFileName("/", d)).toBe("disk-usage-drive-2026-12-13.png");
  });

  it("base64 matches btoa for small input", () => {
    expect(toBase64(new Uint8Array([104, 105]))).toBe("aGk=");
  });
});
