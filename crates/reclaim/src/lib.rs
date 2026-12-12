//! `wie-reclaim`: Smart Reclaim. Finds space that can be freed (dependency
//! folders, build output, caches, temp files, old installers), labels how
//! safe it is, and says how to clean it.
//!
//! The crate only *finds*. Removing is done by the app, always through the
//! Recycle Bin / Trash and only after the user confirms; command-based
//! cleanups are shown for the user to run.

mod find;
mod rules;

pub use find::{MIN_ITEM_BYTES, ReclaimGroup, ReclaimItem, ReclaimReport, SafetyTotals, find};
pub use rules::{Cleanup, Matcher, Os, RULES, Rule, Safety};
