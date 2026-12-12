//! Developer tool: scan a folder and print what Smart Reclaim finds.
//! Usage: cargo run -p wie-reclaim --example reclaim --release -- <folder>

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use wie_reclaim::{Os, find};
use wie_scanner::{ScanCounters, ScanOptions, scan};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let tree = scan(&root, &ScanOptions::default(), &ScanCounters::default(), &AtomicBool::new(false)).expect("scan failed");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let r = find(&tree, Os::current(), now);
    let gib = |b: u64| b as f64 / (1u64 << 30) as f64;
    println!("regenerable {:.2} GiB, probably safe {:.2} GiB, review first {:.2} GiB",
        gib(r.totals.regenerable), gib(r.totals.probably_safe), gib(r.totals.review_first));
    for g in &r.groups {
        println!("{:>8.2} GiB  {:<12?} {} ({} places)", gib(g.total), g.safety, g.title, g.items.len());
    }
}
