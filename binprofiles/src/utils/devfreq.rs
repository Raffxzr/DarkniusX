//! Devfreq frequency pinning and unlocking helpers (GPU, MIF, DRAM).

use crate::utils::freq::{which_maxfreq, which_midfreq, which_minfreq};
use crate::utils::sysfs::{write_lock, write_unlock};
use std::path::Path;

/// Restore full `[min, max]` frequency range without locking sysfs nodes.
pub fn devfreq_unlock(path: &str) {
    let avail = format!("{}/available_frequencies", path);
    if !Path::new(&avail).exists() { return; }

    if let (Some(max_freq), Some(min_freq)) = (which_maxfreq(&avail), which_minfreq(&avail)) {
        write_unlock(&max_freq.to_string(), &format!("{}/max_freq", path));
        write_unlock(&min_freq.to_string(), &format!("{}/min_freq", path));
    }
}

/// Pin and lock both `min_freq` and `max_freq` to the highest frequency.
pub fn devfreq_max_perf(path: &str) {
    let avail = format!("{}/available_frequencies", path);
    if !Path::new(&avail).exists() { return; }

    if let Some(max_freq) = which_maxfreq(&avail) {
        write_lock(&max_freq.to_string(), &format!("{}/max_freq", path));
        write_lock(&max_freq.to_string(), &format!("{}/min_freq", path));
    }
}

/// Lock `min_freq` to the middle frequency and `max_freq` to the highest.
pub fn devfreq_mid_perf(path: &str) {
    let avail = format!("{}/available_frequencies", path);
    if !Path::new(&avail).exists() { return; }

    if let (Some(max_freq), Some(mid_freq)) = (which_maxfreq(&avail), which_midfreq(&avail)) {
        write_lock(&max_freq.to_string(), &format!("{}/max_freq", path));
        write_lock(&mid_freq.to_string(), &format!("{}/min_freq", path));
    }
}

/// Pin and lock both `min_freq` and `max_freq` to the lowest frequency.
pub fn devfreq_min_perf(path: &str) {
    let avail = format!("{}/available_frequencies", path);
    if !Path::new(&avail).exists() { return; }

    if let Some(freq) = which_minfreq(&avail) {
        write_lock(&freq.to_string(), &format!("{}/min_freq", path));
        write_lock(&freq.to_string(), &format!("{}/max_freq", path));
    }
}
