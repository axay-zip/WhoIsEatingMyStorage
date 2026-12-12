// Sets the app version everywhere it lives, from one command:
//   npm run version:set -- 0.3.0
// package.json is the single source: tauri.conf.json reads it ("version": "../package.json"),
// and this script copies it into package-lock.json and the Cargo workspace.
// Installers use this version to replace older installs (same bundle identifier,
// fixed MSI upgradeCode), so it must only go up.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** MSI only accepts numeric major.minor.patch, so pre-release tags are not allowed. */
export const VERSION_RE = /^(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,4})$/;

/** -1, 0 or 1 comparing two x.y.z versions. */
export function compareVersions(a, b) {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) if (pa[i] !== pb[i]) return pa[i] < pb[i] ? -1 : 1;
  return 0;
}

/** Replaces `version = "..."` inside the [workspace.package] table of Cargo.toml. */
export function setCargoWorkspaceVersion(toml, version) {
  const re = /(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]*(")/;
  if (!re.test(toml)) throw new Error("No version in [workspace.package] of Cargo.toml");
  return toml.replace(re, `$1${version}$2`);
}

function main() {
  const version = process.argv[2];
  const force = process.argv.includes("--allow-lower");
  if (!version || !VERSION_RE.test(version)) {
    console.error("Usage: npm run version:set -- <major.minor.patch>   (numbers only, e.g. 0.3.0)");
    process.exit(1);
  }
  const root = new URL("../", import.meta.url);
  const pkgPath = new URL("package.json", root);
  const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
  if (compareVersions(version, pkg.version) <= 0 && !force) {
    console.error(`New version ${version} must be higher than ${pkg.version} so installers upgrade in place.`);
    process.exit(1);
  }
  pkg.version = version;
  writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");

  const lockPath = new URL("package-lock.json", root);
  const lock = JSON.parse(readFileSync(lockPath, "utf8"));
  lock.version = version;
  if (lock.packages?.[""]) lock.packages[""].version = version;
  writeFileSync(lockPath, JSON.stringify(lock, null, 2) + "\n");

  const cargoPath = new URL("Cargo.toml", root);
  writeFileSync(cargoPath, setCargoWorkspaceVersion(readFileSync(cargoPath, "utf8"), version));
  console.log(`Version set to ${version}. Add a CHANGELOG.md entry, then build: npm run tauri build`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
