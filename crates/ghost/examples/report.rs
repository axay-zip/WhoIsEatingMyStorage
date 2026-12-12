//! Developer tool: scan a drive and print its Ghost Space report as JSON.
//! Usage: cargo run -p wie-ghost --example report --release -- <mount point>

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wie_ghost::{DetectCtx, build_report};
use wie_scanner::{ScanCounters, ScanOptions, scan};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/".into()));
    let tree = scan(&root, &ScanOptions::default(), &ScanCounters::default(), &AtomicBool::new(false))
        .expect("scan failed");
    let stats = tree.stats();
    let volume = wie_volumes::volume_for(&root).expect("no volume for this path");
    let ctx = DetectCtx { tree: &tree, stats: &stats, volume: &volume, elevated: false };
    let report = build_report(&ctx, wie_volumes::is_volume_root(&root));
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
