import { describe, expect, it } from "vitest";
// @ts-expect-error plain ESM script without type declarations
import { compareVersions, setCargoWorkspaceVersion, VERSION_RE } from "./set-version.mjs";

describe("set-version", () => {
  it("accepts only numeric x.y.z", () => {
    expect(VERSION_RE.test("1.2.3")).toBe(true);
    expect(VERSION_RE.test("1.2.3-beta")).toBe(false);
    expect(VERSION_RE.test("01.2.3")).toBe(false);
  });

  it("compares versions numerically", () => {
    expect(compareVersions("0.10.0", "0.9.9")).toBe(1);
    expect(compareVersions("1.0.0", "1.0.0")).toBe(0);
    expect(compareVersions("1.0.0", "1.0.1")).toBe(-1);
  });

  it("updates only the workspace.package version", () => {
    const toml = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.1.0"\nedition = "2024"\n\n[profile.release]\nlto = true\n';
    const out = setCargoWorkspaceVersion(toml, "0.2.0");
    expect(out).toContain('[workspace.package]\nversion = "0.2.0"');
    expect(() => setCargoWorkspaceVersion("[package]\nversion = \"1\"", "2.0.0")).toThrow();
  });
});
