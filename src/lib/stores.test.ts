import { beforeEach, describe, expect, it, vi } from "vitest";

// In-memory localStorage stand-in for the Node test environment.
const mem = new Map<string, string>();
vi.stubGlobal("localStorage", {
  getItem: (k: string) => mem.get(k) ?? null,
  setItem: (k: string, v: string) => void mem.set(k, v),
  removeItem: (k: string) => void mem.delete(k),
});

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const { app, loadPrefs, setPref, zoomOut } = await import("./stores.svelte");

describe("stores", () => {
  beforeEach(() => {
    mem.clear();
    invoke.mockReset();
  });

  it("setPref persists to localStorage", () => {
    setPref("viewMode", "treemap");
    expect(mem.get("wie.viewMode")).toBe("treemap");
    expect(app.prefs.viewMode).toBe("treemap");
  });

  it("loadPrefs falls back to defaults on garbage", () => {
    mem.set("wie.viewMode", "pie");
    mem.set("wie.colorMode", "age");
    loadPrefs();
    expect(app.prefs.viewMode).toBe("sunburst");
    expect(app.prefs.colorMode).toBe("age");
  });

  it("zoomOut goes to the parent crumb", async () => {
    app.scanId = 1;
    app.crumbs = [
      [0, "root"],
      [5, "a"],
      [9, "b"],
    ];
    invoke.mockImplementation((cmd: string, args: { nodeId: number }) =>
      cmd === "get_view"
        ? Promise.resolve({ id: args.nodeId, children: [] })
        : Promise.resolve([
            [0, "root"],
            [5, "a"],
          ]),
    );
    await zoomOut();
    expect(invoke).toHaveBeenCalledWith("get_view", expect.objectContaining({ nodeId: 5 }));
    expect(app.zoomId).toBe(5);
  });
});
