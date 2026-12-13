//! `wie-scanner`: metadata-only disk scanner for whoiseatingmystorage.
//!
//! * [`scan`] walks a folder in parallel and returns a [`Tree`].
//! * [`Tree::view`] returns small, pruned [`VizNode`] trees for the UI.

pub mod ntfs;
mod size;
mod tree;
mod view;
mod walk;

pub use size::{allocated_size, cluster_size, is_cloud_placeholder, is_cloud_placeholder_attrs};
pub use tree::{NewEntry, Node, NodeFlags, NodeId, NodeKind, ScanMethod, ScanStats, Tree};
pub use view::{MAX_VIEW_NODES, SizeMode, VizNode};
pub use walk::{EntryErrorAction, ScanCounters, ScanError, ScanOptions, classify_entry_error, scan, scan_auto};
