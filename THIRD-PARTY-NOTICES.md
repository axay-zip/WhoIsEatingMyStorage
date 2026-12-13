# Third-party notices

This project's own code is MIT-licensed ([LICENSE](LICENSE)). It uses the
open source components below. Versions are the exact pinned versions in
`Cargo.toml` / `package.json` (locked in `Cargo.lock` / `package-lock.json`).
Licenses were read from each package's own metadata (`cargo metadata`,
`package.json`). Anything not checked that way is marked **VERIFY**.

"Bundled" means the component's code ends up inside the shipped app.
"Dependency" means it is installed by Cargo/npm and not committed to this repo.
No third-party source code is committed to this repository; the license texts
in [licenses/](licenses/) are copied verbatim from the installed packages.

## Rust crates (direct dependencies)

| Name | Version | Used for | License | URL | Bundled in app? | License text |
|---|---|---|---|---|---|---|
| tauri | 2.13.0 | App shell, IPC, window | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri | Yes (dependency) | licenses/tauri--* |
| tauri-build | 2.8.0 | Build-time code generation | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri | No (build only) | same as tauri |
| tauri-plugin-dialog | 2.9.0 | Folder picker | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) | licenses/tauri-plugin-dialog--* |
| tauri-plugin-opener | 2.7.3 | "Show in file manager" | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) | licenses/tauri-plugin-opener--* |
| rayon | 1.12.0 | Parallel directory walk | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon | Yes (dependency) | licenses/rayon--* |
| serde | 1.0.230 | Serialization | MIT OR Apache-2.0 | https://github.com/serde-rs/serde | Yes (dependency) | licenses/serde--* |
| serde_json | 1.0.157 | JSON for IPC and tests | MIT OR Apache-2.0 | https://github.com/serde-rs/json | Yes (dependency) | licenses/serde_json--* |
| bitflags | 2.13.2 | Node flags | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags | Yes (dependency) | licenses/bitflags--* |
| sysinfo | 0.40.5 | List mounted drives | MIT | https://github.com/GuillaumeGomez/sysinfo | Yes (dependency) | licenses/sysinfo--LICENSE.txt |
| windows-sys | 0.61.2 | Win32 bindings (Windows only) | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs | Yes, Windows (dependency) | licenses/windows-sys--* |
| wmi | 0.18.4 | Shadow copy size via WMI (Windows only) | MIT OR Apache-2.0 | https://github.com/ohadravid/wmi-rs | Yes, Windows (dependency) | licenses/wmi--* |
| plist | 1.10.5 | Parse `diskutil` plist (used on macOS) | MIT | https://github.com/ebarnard/rust-plist | Yes (dependency) | licenses/plist--LICENCE.txt |
| trash | 5.4.0 | Move to Recycle Bin / Trash | MIT | https://github.com/ArturKovacs/trash | Yes (dependency) | licenses/trash--LICENSE.txt |
| libc | 0.2.191 | Unix system calls | MIT OR Apache-2.0 | https://github.com/rust-lang/libc | Yes, Unix (dependency) | licenses/libc--* |
| tauri-plugin-single-instance | 2.5.5 | Focus the running app instead of starting a second copy | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) | licenses/tauri-plugin-single-instance--* |
| tauri-plugin-clipboard-manager | 2.5.0 | Copy chart image to the clipboard | Apache-2.0 OR MIT | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) | licenses/tauri-plugin-clipboard-manager--* |
| arboard | 3.7.0 | Clipboard backend of the clipboard plugin (transitive) | MIT OR Apache-2.0 | https://github.com/1Password/arboard | Yes (dependency) | licenses/arboard--* |
| flate2 | 1.1.11 | Gzip-compressing saved scans | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs | Yes (dependency) | licenses/flate2--* |
| miniz_oxide | 0.8.9 | Deflate backend of flate2 (transitive) | MIT OR Zlib OR Apache-2.0 | https://github.com/Frommi/miniz_oxide | Yes (dependency) | licenses/miniz_oxide--* |
| base64 | 0.22.1 | Passing chart images from the UI to Rust | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 | Yes (dependency) | licenses/base64--* |
| tempfile | 3.27.0 | Temporary folders in tests | MIT OR Apache-2.0 | https://github.com/Stebalien/tempfile | No (tests only) | — |

**Transitive Rust crates.** About 500 more crates come in through the crates above,
mostly Tauri. All are permissive (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0,
Unlicense-or-MIT) except those flagged below. Run
`cargo metadata --format-version 1` to list them. For a release, generate a complete
notice file with a tool such as `cargo-about` (**VERIFY** before relying on it).

## npm packages

| Name | Version | Used for | License | URL | Bundled in app? |
|---|---|---|---|---|---|
| @tauri-apps/api | 2.13.0 | JS side of Tauri IPC | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri | Yes (dependency) |
| @tauri-apps/plugin-dialog | 2.9.0 | Folder picker (JS) | MIT OR Apache-2.0 | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) |
| @tauri-apps/plugin-opener | 2.7.3 | Reveal in file manager (JS) | MIT OR Apache-2.0 | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) |
| @tauri-apps/plugin-clipboard-manager | 2.5.0 | Copy chart image (JS) | MIT OR Apache-2.0 | https://github.com/tauri-apps/plugins-workspace | Yes (dependency) |
| d3-hierarchy | 3.1.3 | Partition and treemap layouts | ISC | https://github.com/d3/d3-hierarchy | Yes (dependency) |
| svelte | 5.60.2 | UI framework (runtime compiled into the bundle) | MIT | https://github.com/sveltejs/svelte | Yes (dependency) |
| vite | 8.4.2 | Dev server and bundler | MIT | https://github.com/vitejs/vite | No (build only) |
| @sveltejs/vite-plugin-svelte | 7.3.3 | Svelte compiler integration | MIT | https://github.com/sveltejs/vite-plugin-svelte | No (build only) |
| @tauri-apps/cli | 2.13.0 | `tauri dev` / `tauri build` | Apache-2.0 OR MIT | https://github.com/tauri-apps/tauri | No (build only) |
| typescript | 6.0.3 | Type checking | Apache-2.0 | https://github.com/microsoft/TypeScript | No (dev only) |
| svelte-check | 4.8.0 | Svelte type checking | MIT | https://github.com/sveltejs/language-tools | No (dev only) |
| vitest | 5.1.2 | Unit tests | MIT | https://github.com/vitest-dev/vitest | No (dev only) |
| @tsconfig/svelte | 5.0.9 | Base tsconfig | MIT | https://github.com/tsconfig/bases | No (dev only) |
| @types/d3-hierarchy | 3.1.7 | Type definitions | MIT | https://github.com/DefinitelyTyped/DefinitelyTyped | No (dev only) |

License texts for the bundled npm packages are in `licenses/npm-*`.
The Tauri JS plugins ship only an SPDX file; their full MIT/Apache texts are the same
as the Rust plugin crates' (`licenses/tauri-plugin-*--LICENSE_*`).

## Copyleft and other non-permissive licenses (flagged)

| Component | License | Where it comes from | Effect on this project |
|---|---|---|---|
| cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, selectors 0.41.0 | MPL-2.0 | `tauri-utils` → `tauri-codegen` → `tauri-macros` (a proc-macro) | Checked with `cargo tree -e normal -i <crate>`: reached **only through a compile-time proc-macro**, so they run during the build and are **not in the shipped binary**. No obligation for releases. |
| option-ext 0.2.0 | MPL-2.0 | `tauri` → `dirs` → `dirs-sys` | **Compiled into the app.** MPL-2.0 is *file-level* weak copyleft: using it unmodified does not change the license of your own code. When you ship binaries, keep its notice ([licenses/option-ext--LICENSE-MPL-2.0.txt](licenses/option-ext--LICENSE-MPL-2.0.txt)) and tell users where its source is: https://crates.io/crates/option-ext (version 0.2.0). If you ever modify its files, those files stay MPL-2.0. |
| lightningcss (+ platform binaries) | MPL-2.0 | Vite's CSS tooling, npm dev dependency | Build tool only; not shipped in the app. No obligation for the app. |
| r-efi 5.3.0 / 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | via `getrandom` (UEFI targets only) | Triple-licensed; this project uses it under MIT. Not compiled for desktop targets. |
| aho-corasick, memchr, byteorder, walkdir, same-file, winapi-util, jiff* | Unlicense OR MIT | various | Dual-licensed; used under MIT. |
| WebKitGTK, GTK 3 and related system libraries | LGPL-2.1 (WebKitGTK also BSD parts) — **VERIFY** exact versions | Linux system libraries the app links to dynamically | Dynamic linking to LGPL libraries is fine for an MIT app. **The AppImage bundles these libraries**: when you distribute an AppImage you must include their license texts and offer their source (for example, link to the exact upstream/distribution source packages). The `.deb` uses the system's copies and has no such obligation. |

No GPL, AGPL or "non-commercial" licensed component was found.

## Platform components (not bundled)

| Component | License | Notes |
|---|---|---|
| Microsoft Edge WebView2 Runtime | Microsoft proprietary (**VERIFY** terms) | Preinstalled on Windows 10/11; the Tauri installer may download the bootstrapper if it is missing. |
| macOS WKWebView, `tmutil`, `diskutil` | Apple, part of macOS | Called at runtime; not bundled. |
| Windows WMI, `ShellExecuteW` and other Win32 APIs | Part of Windows | Called at runtime; not bundled. |

## Tools used in development and CI (not bundled)

| Tool | License | URL |
|---|---|---|
| Rust toolchain (rustc, cargo) | MIT OR Apache-2.0 | https://www.rust-lang.org |
| Node.js / npm | MIT (Node.js), Artistic-2.0 (npm) — **VERIFY** | https://nodejs.org |
| GitHub Actions: actions/checkout, actions/setup-node, actions/upload-artifact | MIT — **VERIFY** | https://github.com/actions |
| dtolnay/rust-toolchain | MIT OR Apache-2.0 — **VERIFY** | https://github.com/dtolnay/rust-toolchain |
| Swatinem/rust-cache | LGPL-3.0 — **VERIFY** | https://github.com/Swatinem/rust-cache |

`Swatinem/rust-cache` runs only inside CI to cache builds. It is not part of the app
or the repository, so its license does not affect your code. Remove it from
`.github/workflows/ci.yml` if you prefer to avoid it.

## Code from templates and other sources

| What | Source | License | Where in this repo |
|---|---|---|---|
| Release profile, `build.rs`, `main.rs` console-window comment, `_lib` crate naming, Vite port/HMR settings | Generated by `create-tauri-app` (svelte-ts template) | MIT OR Apache-2.0 — **VERIFY** | `Cargo.toml` `[profile.release]`, `src-tauri/build.rs`, `src-tauri/src/main.rs`, `src-tauri/Cargo.toml`, `vite.config.ts` (each has a comment naming the template) |
| Chart colour values (8 categorical hues, blue sequential ramp, neutral greys) | Reference palette of the "dataviz" chart design method used while building the UI | Colour values only; no code copied — **VERIFY** if you need a formal source | `src/lib/viz/colors.ts` |

| NTFS on-disk structures (record, attribute, run-list layout) | Public format documentation (Microsoft structure definitions; Linux NTFS / ntfs-3g documentation) | Facts only; no code copied | `crates/scanner/src/ntfs/parse.rs` (comment at the top names the sources) |

No other code was copied from other projects or websites.

## Fonts and icons

- **Fonts:** none bundled. The UI uses fonts that come with the operating system: `system-ui`, and in some
  themes Impact, Trebuchet MS, Arial Black and the system monospace font. If a font is missing, the next one
  in the list (or the system font) is used.
- **Emoji** (Funky 90s sidebar icons) are the operating system's emoji font; none are bundled.
- **Funky 90s background pattern:** original SVG drawn for this project (in `src/app.css`), MIT.
- **App icon:** original artwork made for this project ([assets/app-icon.svg](assets/app-icon.svg)), MIT like the rest
  of the project. The platform icon files in `src-tauri/icons/` were generated from it with `tauri icon`.
