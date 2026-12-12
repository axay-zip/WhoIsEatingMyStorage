// Generates Tauri's build-time context (config, capabilities, icons).
// From the create-tauri-app template (MIT OR Apache-2.0, see THIRD-PARTY-NOTICES.md).
fn main() {
    // The app version comes from package.json (tauri.conf.json: "version": "../package.json"),
    // so rebuild when it changes; otherwise a version bump can be missed.
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build()
}
