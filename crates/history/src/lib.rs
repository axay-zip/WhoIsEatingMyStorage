//! `wie-history`: scan history, growth diffs and the disk-full forecast.
//!
//! * A [`Snapshot`] is a compact copy of one scan: folders only (no files),
//!   keeping folders of at least [`MIN_FOLDER_BYTES`] or near the root.
//! * [`HistoryStore`] saves snapshots (gzip JSON) and cheap drive-usage
//!   samples in the app's data folder. Nothing leaves the machine.
//! * [`Baseline`] compares the current tree with an older snapshot.
//! * [`forecast`] fits a line through usage samples to estimate when a
//!   drive fills up.

mod diff;
mod forecast;
mod snapshot;
mod store;

pub use diff::{Baseline, Grower, rel_key, top_changes};
pub use forecast::{Forecast, forecast};
pub use snapshot::{FolderRec, MIN_FOLDER_BYTES, Snapshot, snapshot_from_tree};
pub use store::{HistoryStore, MAX_SAMPLES, MAX_SNAPSHOTS_PER_ROOT, SAMPLE_INTERVAL_SECS, Sample, SnapshotMeta, same_root};
