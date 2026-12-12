//! "Disk full in N days": a straight-line fit through recent usage samples.

use serde::Serialize;

use crate::store::Sample;

/// Only samples from the last 30 days are used.
const WINDOW_SECS: i64 = 30 * 86_400;
/// The samples must cover at least 12 hours.
const MIN_SPAN_SECS: i64 = 12 * 3_600;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    /// Average growth (negative = shrinking), bytes per day.
    pub bytes_per_day: f64,
    /// Days until the drive is full at that rate; `None` when not growing.
    pub days_to_full: Option<f64>,
    /// Number of samples used.
    pub samples: usize,
    /// Days covered by those samples.
    pub span_days: f64,
}

/// Least-squares line through `(time, used)` of the samples in the last 30
/// days (relative to the newest). `None` when there is not enough data.
pub fn forecast(samples: &[Sample], total: u64) -> Option<Forecast> {
    let newest = samples.iter().map(|s| s.t).max()?;
    let recent: Vec<&Sample> = samples.iter().filter(|s| newest - s.t <= WINDOW_SECS).collect();
    let oldest = recent.iter().map(|s| s.t).min()?;
    if recent.len() < 2 || newest - oldest < MIN_SPAN_SECS {
        return None;
    }
    let n = recent.len() as f64;
    // Centre the values to keep the arithmetic well conditioned.
    let mt = recent.iter().map(|s| (s.t - oldest) as f64).sum::<f64>() / n;
    let mu = recent.iter().map(|s| s.used as f64).sum::<f64>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for s in &recent {
        let dx = (s.t - oldest) as f64 - mt;
        sxy += dx * (s.used as f64 - mu);
        sxx += dx * dx;
    }
    if sxx == 0.0 {
        return None;
    }
    let per_sec = sxy / sxx;
    let latest = recent.iter().max_by_key(|s| s.t)?.used;
    let days_to_full = (per_sec > 0.0).then(|| total.saturating_sub(latest) as f64 / per_sec / 86_400.0);
    Some(Forecast {
        bytes_per_day: per_sec * 86_400.0,
        days_to_full,
        samples: recent.len(),
        span_days: (newest - oldest) as f64 / 86_400.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: i64, used: u64) -> Sample {
        Sample { t, used, total: 1000 }
    }

    #[test]
    fn growing_drive_gets_days_to_full() {
        // +10 bytes per day, 900 used of 1000 -> 10 days left.
        let f = forecast(&[s(0, 880), s(86_400, 890), s(2 * 86_400, 900)], 1000).unwrap();
        assert!((f.bytes_per_day - 10.0).abs() < 1e-6);
        assert!((f.days_to_full.unwrap() - 10.0).abs() < 1e-6);
        assert_eq!(f.samples, 3);
    }

    #[test]
    fn shrinking_drive_has_no_full_date() {
        let f = forecast(&[s(0, 900), s(86_400, 800)], 1000).unwrap();
        assert!(f.bytes_per_day < 0.0);
        assert_eq!(f.days_to_full, None);
    }

    #[test]
    fn too_little_data_is_none() {
        assert!(forecast(&[], 1000).is_none());
        assert!(forecast(&[s(0, 1)], 1000).is_none());
        assert!(forecast(&[s(0, 1), s(3_600, 2)], 1000).is_none()); // only 1 hour
    }

    #[test]
    fn old_samples_are_ignored() {
        // A sample 60 days back would pull the slope down; only the last 30 days count.
        let f = forecast(&[s(0, 0), s(60 * 86_400, 500), s(61 * 86_400, 510)], 1000).unwrap();
        assert!((f.bytes_per_day - 10.0).abs() < 1e-6);
    }
}
