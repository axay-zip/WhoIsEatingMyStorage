//! Developer tool (Windows, run as administrator): scan a drive with the
//! normal walker and with the NTFS file-table reader and compare.
//! Usage: cargo run -p wie-scanner --example ntfs_compare --release -- C:\ [output.txt]

// The comparison only exists on Windows; elsewhere the helpers are unused.
#![cfg_attr(not(windows), allow(unused))]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use wie_scanner::{ScanCounters, ScanOptions, Tree, scan};

fn gib(b: u64) -> f64 {
    b as f64 / (1u64 << 30) as f64
}

fn summary(out: &mut String, label: &str, t: &Tree, secs: f64) {
    let r = t.node(t.root());
    let s = t.stats();
    let _ = writeln!(out, "{label}: {secs:.1}s, {:.2} GiB on disk, {:.2} GiB content, {} files, {} folders, {} denied, {} hardlink dups",
        gib(r.allocated), gib(r.logical), s.files, s.dirs, s.denied_dirs, s.hardlink_dups);
}

fn top(t: &Tree) -> Vec<(String, u64)> {
    t.node(t.root()).children.iter().map(|c| (t.node(*c).name.to_lowercase(), t.node(*c).allocated)).collect()
}

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| r"C:\".into()));
    let out_path = std::env::args().nth(2);
    let mut out = String::new();
    let cancel = AtomicBool::new(false);

    #[cfg(windows)]
    {
        let t0 = Instant::now();
        match wie_scanner::ntfs::windows::scan_ntfs(&root, &ScanCounters::default(), &cancel) {
            Ok(mft) => {
                summary(&mut out, "NTFS file table", &mft, t0.elapsed().as_secs_f64());
                let t1 = Instant::now();
                let walk = scan(&root, &ScanOptions::default(), &ScanCounters::default(), &cancel).expect("walk failed");
                summary(&mut out, "Folder walk    ", &walk, t1.elapsed().as_secs_f64());
                let _ = writeln!(out, "\nTop-level differences (MFT minus walk), largest first:");
                let w = top(&walk);
                let mut diffs: Vec<(String, i64)> = top(&mft)
                    .into_iter()
                    .map(|(n, b)| {
                        let wb = w.iter().find(|(wn, _)| *wn == n).map(|x| x.1).unwrap_or(0);
                        (n, b as i64 - wb as i64)
                    })
                    .collect();
                diffs.sort_by_key(|(_, d)| std::cmp::Reverse(d.abs()));
                for (n, d) in diffs.iter().take(12) {
                    let _ = writeln!(out, "{:>10.2} GiB  {n}", *d as f64 / (1u64 << 30) as f64);
                }
            }
            Err(e) => {
                let _ = writeln!(out, "NTFS file table scan failed: {e}");
            }
        }
    }
    #[cfg(not(windows))]
    let _ = writeln!(out, "This tool only works on Windows.");

    print!("{out}");
    if let Some(p) = out_path {
        std::fs::write(p, out).expect("could not write output");
    }
}
