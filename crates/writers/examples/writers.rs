//! Developer tool: sample per-app disk writes twice and print the top writers.
//! Usage: cargo run -p wie-writers --example writers --release -- [seconds]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wie_writers::{SysinfoSource, Tracker, WriterLog};

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(15);
    let (mut src, mut tracker, mut log) = (SysinfoSource::default(), Tracker::default(), WriterLog::default());
    tracker.observe(&src.read(), now());
    std::thread::sleep(Duration::from_secs(secs));
    let t = now();
    log.add(t, &tracker.observe(&src.read(), t));
    let r = log.top(t, 1, 10);
    println!("{} bytes written in {secs}s (all I/O on Windows: {})", r.total, r.includes_all_io);
    for a in r.apps {
        println!("{:>12} B  {:>5.1}%  {}", a.bytes, a.share * 100.0, a.display);
    }
}
