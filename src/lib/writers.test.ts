import { describe, expect, it } from "vitest";
import type { WriterStat } from "./types";
import { likelyWriter } from "./writers";

const w = (key: string, bytes: number): WriterStat => ({ key, display: key.replace(/\.exe$/, ""), bytes, share: 0, daily: [] });

describe("likelyWriter", () => {
  const writers = [w("msedge.exe", 900), w("chrome.exe", 500), w("vmmemwsl", 5000), w("code.exe", 50)];

  it("matches by alias, by name and picks the biggest writer", () => {
    expect(likelyWriter("Users/me/AppData/Local/Microsoft/Edge/User Data", writers)?.key).toBe("msedge.exe");
    expect(likelyWriter("Users/me/AppData/Local/Google/Chrome", writers)?.key).toBe("chrome.exe");
    expect(likelyWriter("Users/me/AppData/Local/Docker/wsl", writers)?.key).toBe("vmmemwsl");
  });

  it("returns null when nothing matches or the app wrote nothing", () => {
    expect(likelyWriter("Users/me/Pictures/2024", writers)).toBeNull();
    expect(likelyWriter("Users/me/AppData/Local/Google/Chrome", [w("chrome.exe", 0)])).toBeNull();
  });

  it("does not match very short names inside other words", () => {
    expect(likelyWriter("Users/me/Documents/Recode", [w("code.exe", 10)])?.key).toBe("code.exe"); // 4 letters: allowed
    expect(likelyWriter("Users/me/Downloads/explorer-notes", [w("exp.exe", 10)])).toBeNull();
  });
});
