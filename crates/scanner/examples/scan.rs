//! Developer tool: scan a folder and print the ten largest children.
//! Usage: cargo run -p wie-scanner --example scan --release -- <folder>

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use wie_scanner::{ScanCounters, ScanOptions, scan};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let start = Instant::now();
    let tree = scan(&root, &ScanOptions::default(), &ScanCounters::default(), &AtomicBool::new(false))
        .expect("scan failed");
    let gib = |b: u64| b as f64 / (1u64 << 30) as f64;
    let r = tree.node(tree.root());
    println!("{} in {:.1?}: {:.2} GiB on disk, {:.2} GiB logical, {} nodes",
        root.display(), start.elapsed(), gib(r.allocated), gib(r.logical), tree.len());
    println!("{:?}", tree.stats());
    for c in r.children.iter().take(10) {
        let n = tree.node(*c);
        println!("{:>10.2} GiB  {}", gib(n.allocated), n.name);
    }
}
