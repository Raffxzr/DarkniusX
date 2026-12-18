// Copyright (C) 2026-2027 Zexshia
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Frametime stats from sysdaemon's `API/current_frametime`.
//!
//! Line contract (cumulative per `gen`): `<epoch_ms> <gen> <source> <frames> <sum_us> <hist>`,
//! where `source` is `uprobe|sf|none` and `hist` is `"-"` or sparse `idx:count` 100 us buckets (5000 = >= 500 ms).

use super::Session;
use std::collections::BTreeMap;

pub const BUCKET_US: u64 = 100;
pub const OVERFLOW_IDX: u32 = 5000;
pub const HIST_LEN: usize = 5001;
pub const STALE_MS: i64 = 3000;
pub const MIN_FRAMES_LOW1: u64 = 100;
pub const MIN_FRAMES_LOW01: u64 = 1000;

/// Missing-value sentinel for `ft_avg_tenths` / `ft_max_tenths`.
pub const FT_MISSING: i64 = -1;
/// `ft_max` sentinel: the worst second hit the >= 500 ms overflow bucket.
pub const FT_OVERFLOW: i64 = -2;

#[derive(Debug, Clone, PartialEq)]
pub struct FrametimeSnapshot {
    pub epoch_ms: u64,
    pub gen_id: u64,
    pub source: String,
    pub frames: u64,
    pub sum_us: u64,
    /// Sparse `(bucket idx, cumulative count)` pairs, as published.
    pub hist: Vec<(u32, u64)>,
}

/// Per-tick frametime delta between two snapshots of the same generation.
#[derive(Debug, Clone, PartialEq)]
pub struct Delta {
    pub dt_frames: u64,
    pub dt_sum_us: u64,
    /// Non-zero `(idx, count)` pairs in this interval.
    pub buckets: Vec<(u32, u64)>,
}

impl Delta {
    pub fn hist_total(&self) -> u64 {
        self.buckets.iter().map(|(_, c)| *c).sum()
    }
    pub fn max_idx(&self) -> Option<u32> {
        self.buckets.iter().map(|(i, _)| *i).max()
    }
}

/// Why a tick has no frametime delta. `Ok` is the only value that yields
/// real `ft_avg` / `ft_max`; every other variant maps to `-1`/`-1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FtReason {
    Ok,
    /// File missing, empty, or unreadable.
    Missing,
    Unparsable,
    /// Source label is `none` (rate-only source).
    SourceNone,
    Stale,
    /// First snapshot of the session: no baseline yet.
    NoBaseline,
    /// `gen` changed (source restart/switch/failure/gate reopen).
    GenChange,
    CounterDecrease,
    /// Same snapshot as the previous tick: no new frames in this interval.
    ZeroFrames,
}

impl FtReason {
    pub fn as_str(self) -> &'static str {
        match self {
            FtReason::Ok => "ok",
            FtReason::Missing => "missing",
            FtReason::Unparsable => "unparsable",
            FtReason::SourceNone => "none",
            FtReason::Stale => "stale",
            FtReason::NoBaseline => "no_baseline",
            FtReason::GenChange => "gen_change",
            FtReason::CounterDecrease => "counter_decrease",
            FtReason::ZeroFrames => "zero_frames",
        }
    }
}

/// Per-tick frametime result plus snapshot metadata for diagnostic logging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FtUpdate {
    pub ft_avg_tenths: i64,
    pub ft_max_tenths: i64,
    pub reason: FtReason,
    pub gen_id: u64,
    pub epoch_ms: u64,
}

impl FtUpdate {
    fn missing(reason: FtReason) -> Self {
        FtUpdate {
            ft_avg_tenths: FT_MISSING,
            ft_max_tenths: FT_MISSING,
            reason,
            gen_id: 0,
            epoch_ms: 0,
        }
    }

    fn from_snapshot(reason: FtReason, snap: &FrametimeSnapshot) -> Self {
        FtUpdate {
            ft_avg_tenths: FT_MISSING,
            ft_max_tenths: FT_MISSING,
            reason,
            gen_id: snap.gen_id,
            epoch_ms: snap.epoch_ms,
        }
    }
}

/// Parse one `current_frametime` line; returns `None` on malformed input.
/// `source == "none"` still parses as `Some` so the caller can classify it separately.
pub fn parse_line(line: &str) -> Option<FrametimeSnapshot> {
    let mut it = line.split_whitespace();
    let epoch_ms: u64 = it.next()?.parse().ok()?;
    let gen_id: u64 = it.next()?.parse().ok()?;
    let source = it.next()?.to_string();
    let frames: u64 = it.next()?.parse().ok()?;
    let sum_us: u64 = it.next()?.parse().ok()?;
    let hist_raw = it.next()?;
    // Reject trailing junk rather than silently ignoring half a line.
    if it.next().is_some() {
        return None;
    }
    let hist = if hist_raw == "-" {
        Vec::new()
    } else {
        let mut out = Vec::new();
        for part in hist_raw.split(',') {
            if part.is_empty() {
                return None;
            }
            let mut kv = part.split(':');
            let idx: u32 = kv.next()?.parse().ok()?;
            let count: u64 = kv.next()?.parse().ok()?;
            if kv.next().is_some() {
                return None;
            }
            // Clamp out-of-range indices into the overflow bucket.
            let idx = idx.min(OVERFLOW_IDX);
            out.push((idx, count));
        }
        out
    };
    Some(FrametimeSnapshot { epoch_ms, gen_id, source, frames, sum_us, hist })
}

/// Stale when `epoch_ms == 0` (never published) or older than `STALE_MS`, matching `current_fps`.
pub fn is_stale(epoch_ms: u64, now_ms: i64) -> bool {
    if epoch_ms == 0 {
        return true;
    }
    let diff = now_ms as i128 - epoch_ms as i128;
    diff > STALE_MS as i128
}

/// Diff `cur` against `prev` within the same generation, returning the failure reason for logging.
pub fn diff_reason(prev: &FrametimeSnapshot, cur: &FrametimeSnapshot) -> Result<Delta, FtReason> {
    if prev.gen_id != cur.gen_id {
        return Err(FtReason::GenChange);
    }
    if cur.frames < prev.frames || cur.sum_us < prev.sum_us {
        return Err(FtReason::CounterDecrease);
    }
    let dt_frames = cur.frames - prev.frames;
    let dt_sum_us = cur.sum_us - prev.sum_us;
    if dt_frames == 0 {
        return Err(FtReason::ZeroFrames);
    }
    let prev_map: BTreeMap<u32, u64> = prev.hist.iter().copied().collect();
    let cur_map: BTreeMap<u32, u64> = cur.hist.iter().copied().collect();
    // Missing or smaller buckets mean counters reset without a gen bump; caller rebases.
    for (idx, p) in &prev_map {
        match cur_map.get(idx) {
            Some(c) if c >= p => {}
            _ => return Err(FtReason::CounterDecrease),
        }
    }
    let mut buckets = Vec::new();
    for (idx, c) in &cur_map {
        let p = prev_map.get(idx).copied().unwrap_or(0);
        if c < &p {
            return Err(FtReason::CounterDecrease);
        }
        let d = c - p;
        if d > 0 {
            buckets.push((*idx, d));
        }
    }
    if buckets.is_empty() {
        return Err(FtReason::ZeroFrames);
    }
    Ok(Delta { dt_frames, dt_sum_us, buckets })
}

/// Diff `cur` against `prev`; `None` signals the caller to rebase without emitting a delta.
pub fn diff(prev: &FrametimeSnapshot, cur: &FrametimeSnapshot) -> Option<Delta> {
    diff_reason(prev, cur).ok()
}

/// `ft_avg` for a tick in tenths of a ms (-1 when there is no data).
pub fn delta_ft_avg_tenths(d: &Delta) -> i64 {
    if d.dt_frames == 0 {
        return FT_MISSING;
    }
    let avg_ms = (d.dt_sum_us as f64) / (d.dt_frames as f64) / 1000.0;
    (avg_ms * 10.0).round() as i64
}

/// Upper edge of the highest non-empty bucket in tenths of a ms,
/// `FT_OVERFLOW` (-2) for >= 500 ms, or `FT_MISSING` if empty.
pub fn delta_ft_max_tenths(d: &Delta) -> i64 {
    match d.max_idx() {
        None => FT_MISSING,
        Some(i) if i >= OVERFLOW_IDX => FT_OVERFLOW,
        // Bucket i covers [i*100, (i+1)*100) us, so its upper edge in tenths of a ms is i + 1.
        Some(i) => (i + 1) as i64,
    }
}

/// Bucket midpoint in ms. The overflow bucket reports 500.0 ms as a
/// conservative lower bound (true intervals there are >= 500 ms).
pub fn bucket_midpoint_ms(idx: u32) -> f64 {
    if idx >= OVERFLOW_IDX {
        500.0
    } else {
        (idx as f64 * BUCKET_US as f64 + 50.0) / 1000.0
    }
}

/// Count frames in buckets whose lower edge meets 2x the refresh period (conservative).
/// Returns 0 when `refresh_hz <= 0`; the caller tracks whether jank is known.
pub fn count_jank(buckets: &[(u32, u64)], refresh_hz: i64) -> u64 {
    if refresh_hz <= 0 {
        return 0;
    }
    let threshold_us = 2_000_000u64 / (refresh_hz as u64);
    buckets
        .iter()
        .filter(|(idx, _)| (*idx as u64) * BUCKET_US >= threshold_us)
        .map(|(_, c)| *c)
        .sum()
}

/// Session-level summary computed at stop from the merged histogram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSummary {
    pub low1: Option<f64>,
    pub low01: Option<f64>,
    /// `None` when no frametime data or usable refresh rate was observed.
    pub jank: Option<u64>,
    pub total_frames: u64,
}

/// Mean FPS of the worst `ceil(total * frac)` frames using bucket midpoints and partial cutoffs.
/// Returns `None` when `total < min_frames`.
pub fn low_fps(hist: &[u64], total: u64, frac: f64, min_frames: u64) -> Option<f64> {
    if total < min_frames {
        return None;
    }
    let need = (total as f64 * frac).ceil() as u64;
    if need == 0 {
        return None;
    }
    let mut remaining = need;
    let mut weighted_ms = 0.0;
    for i in (0..hist.len()).rev() {
        let count = hist[i];
        if count == 0 {
            continue;
        }
        let take = count.min(remaining);
        weighted_ms += take as f64 * bucket_midpoint_ms(i as u32);
        remaining -= take;
        if remaining == 0 {
            break;
        }
    }
    if remaining != 0 {
        return None;
    }
    let mean_ms = weighted_ms / need as f64;
    if mean_ms <= 0.0 {
        return None;
    }
    Some(1000.0 / mean_ms)
}

pub fn summarize(hist: &[u64], total: u64, jank: u64, has: bool, jank_known: bool) -> FrameSummary {
    if !has || total == 0 {
        return FrameSummary { low1: None, low01: None, jank: None, total_frames: total };
    }
    FrameSummary {
        low1: low_fps(hist, total, 0.01, MIN_FRAMES_LOW1),
        low01: low_fps(hist, total, 0.001, MIN_FRAMES_LOW01),
        jank: if jank_known { Some(jank) } else { None },
        total_frames: total,
    }
}

/// Read `current_frametime`, update session aggregates on a valid same-gen delta,
/// or return `FT_MISSING` and rebase without modifying aggregates.
pub fn update_session(sess: &mut Session, refresh_hz: i64, now_ms: i64) -> FtUpdate {
    let raw = match std::fs::read_to_string(super::CURRENT_FRAMETIME_PATH) {
        Ok(raw) => raw,
        Err(_) => return FtUpdate::missing(FtReason::Missing),
    };
    let line = match raw.lines().next().map(str::trim) {
        Some(l) if !l.is_empty() => l,
        _ => return FtUpdate::missing(FtReason::Missing),
    };
    let cur = match parse_line(line) {
        Some(c) => c,
        None => return FtUpdate::missing(FtReason::Unparsable),
    };
    if cur.source == "none" {
        return FtUpdate::from_snapshot(FtReason::SourceNone, &cur);
    }
    if is_stale(cur.epoch_ms, now_ms) {
        return FtUpdate::from_snapshot(FtReason::Stale, &cur);
    }
    let prev = match sess.prev_frametime.clone() {
        Some(p) => p,
        None => {
            sess.prev_frametime = Some(cur.clone());
            return FtUpdate::from_snapshot(FtReason::NoBaseline, &cur);
        }
    };
    if prev.gen_id != cur.gen_id {
        sess.prev_frametime = Some(cur.clone());
        return FtUpdate::from_snapshot(FtReason::GenChange, &cur);
    }
    let delta = match diff_reason(&prev, &cur) {
        Ok(d) => d,
        Err(reason) => {
            sess.prev_frametime = Some(cur.clone());
            return FtUpdate::from_snapshot(reason, &cur);
        }
    };
    let ft_avg = delta_ft_avg_tenths(&delta);
    let ft_max = delta_ft_max_tenths(&delta);
    for (idx, c) in &delta.buckets {
        let i = (*idx as usize).min(HIST_LEN - 1);
        sess.session_hist[i] += *c;
    }
    let hist_total = delta.hist_total();
    sess.session_frames += hist_total;
    if refresh_hz > 0 {
        sess.session_jank += count_jank(&delta.buckets, refresh_hz);
        sess.session_jank_known = true;
    }
    sess.has_frametime = true;
    let out = FtUpdate {
        ft_avg_tenths: ft_avg,
        ft_max_tenths: ft_max,
        reason: FtReason::Ok,
        gen_id: cur.gen_id,
        epoch_ms: cur.epoch_ms,
    };
    sess.prev_frametime = Some(cur);
    out
}

pub fn ft_avg_csv(tenths: i64) -> String {
    if tenths < 0 {
        "-1".to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths.abs() % 10)
    }
}

/// Renders `FT_OVERFLOW` as `>=500.0` to distinguish it from bucket 4999's `500.0` edge.
pub fn ft_max_csv(tenths: i64) -> String {
    if tenths == FT_OVERFLOW {
        ">=500.0".to_string()
    } else if tenths < 0 {
        "-1".to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths.abs() % 10)
    }
}

pub fn low_json(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{:.1}", x),
        None => "null".to_string(),
    }
}

pub fn jank_json(v: Option<u64>) -> String {
    match v {
        Some(x) => x.to_string(),
        None => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(epoch_ms: u64, gen_id: u64, source: &str, frames: u64, sum_us: u64, hist: Vec<(u32, u64)>) -> FrametimeSnapshot {
        FrametimeSnapshot { epoch_ms, gen_id, source: source.to_string(), frames, sum_us, hist }
    }

    fn hist_of(pairs: &[(u32, u64)]) -> Vec<u64> {
        let mut h = vec![0u64; HIST_LEN];
        for (i, c) in pairs {
            h[*i as usize] += *c;
        }
        h
    }

    #[test]
    fn parse_contract() {
        let s = parse_line("1700000000000 3 uprobe 12345 206000000 166:10000,167:2000,5000:5").unwrap();
        assert_eq!(s.epoch_ms, 1_700_000_000_000);
        assert_eq!(s.gen_id, 3);
        assert_eq!(s.frames, 12345);
        assert_eq!(s.sum_us, 206_000_000);
        assert_eq!(s.hist, vec![(166, 10000), (167, 2000), (5000, 5)]);
        let none = parse_line("1700000000000 1 none 0 0 -").unwrap();
        assert_eq!(none.source, "none");
        assert!(none.hist.is_empty());
        assert!(parse_line("garbage").is_none());
        assert!(parse_line("1700000000000 1 uprobe 10 100000").is_none()); // hist missing
        assert!(parse_line("1700000000000 1 uprobe 10 100000 10:1 trailing").is_none());
        assert!(parse_line("1700000000000 1 uprobe 10 100000 10:1,broken").is_none());
    }

    #[test]
    fn stale_boundary() {
        let now = 1_700_000_010_000i64;
        assert!(!is_stale(1_700_000_009_000, now)); // 1s old
        assert!(!is_stale(1_700_000_007_000, now)); // exactly 3s old -> fresh
        assert!(is_stale(1_700_000_006_999, now)); // just over 3s -> stale
        assert!(is_stale(0, now));
    }

    #[test]
    fn diff_basic_and_ft_values() {
        let prev = snap(1, 7, "uprobe", 100, 1_700_000, vec![(166, 100)]);
        let cur = snap(2, 7, "uprobe", 160, 1_700_000 + 50 * 16_700 + 10 * 33_400, vec![(166, 150), (334, 10)]);
        let d = diff(&prev, &cur).unwrap();
        assert_eq!(d.dt_frames, 60);
        assert_eq!(d.dt_sum_us, 50 * 16_700 + 10 * 33_400);
        assert_eq!(d.buckets, vec![(166, 50), (334, 10)]);
        // avg = (835000 + 334000)/60 us -> 19.4833 ms -> 194 or 195 tenths
        let avg = delta_ft_avg_tenths(&d);
        assert!((194 - avg).abs() <= 1, "avg tenths {}", avg);
        // highest bucket 334 -> upper edge 33.5 ms -> 335 tenths
        assert_eq!(delta_ft_max_tenths(&d), 335);
        assert_eq!(d.max_idx(), Some(334));
        assert_eq!(d.hist_total(), 60);
    }

    #[test]
    fn diff_gen_reset_rebases() {
        let prev = snap(1, 1, "uprobe", 100, 1_700_000, vec![(166, 100)]);
        let cur = snap(2, 2, "uprobe", 10, 167_000, vec![(166, 10)]);
        assert!(diff(&prev, &cur).is_none());
    }

    #[test]
    fn diff_backward_counter_rebases() {
        let prev = snap(1, 1, "uprobe", 100, 1_700_000, vec![(166, 80), (167, 20)]);
        let cur = snap(2, 1, "uprobe", 50, 800_000, vec![(166, 50)]);
        assert!(diff(&prev, &cur).is_none());
        let cur2 = snap(2, 1, "uprobe", 110, 1_900_000, vec![(166, 70), (167, 30)]);
        assert!(diff(&prev, &cur2).is_none());
        let same = snap(2, 1, "uprobe", 100, 1_700_000, vec![(166, 80), (167, 20)]);
        assert!(diff(&prev, &same).is_none());
    }

    #[test]
    fn diff_reason_names_each_rebase_cause() {
        let prev = snap(1, 7, "uprobe", 100, 1_700_000, vec![(166, 80), (167, 20)]);
        let gen_snap = snap(2, 8, "uprobe", 10, 167_000, vec![(166, 10)]);
        assert_eq!(diff_reason(&prev, &gen_snap), Err(FtReason::GenChange));
        let back = snap(2, 7, "uprobe", 50, 800_000, vec![(166, 50)]);
        assert_eq!(diff_reason(&prev, &back), Err(FtReason::CounterDecrease));
        let same = snap(2, 7, "uprobe", 100, 1_700_000, vec![(166, 80), (167, 20)]);
        assert_eq!(diff_reason(&prev, &same), Err(FtReason::ZeroFrames));
        // Frames advanced without histogram entries still yield no delta.
        let no_hist = snap(2, 7, "uprobe", 110, 1_800_000, vec![(166, 80), (167, 20)]);
        assert_eq!(diff_reason(&prev, &no_hist), Err(FtReason::ZeroFrames));
        let ok = snap(2, 7, "uprobe", 160, 1_700_000 + 50 * 16_700 + 10 * 33_400,
            vec![(166, 130), (167, 20), (334, 10)]);
        let d = diff_reason(&prev, &ok).unwrap();
        assert_eq!(d.dt_frames, 60);
        assert_eq!(d.buckets, vec![(166, 50), (334, 10)]);
    }

    #[test]
    fn stutter_spikes_max_and_low() {
        // 990 frames at ~16.7 ms (idx 166), 10 frames at ~200 ms (idx 2000).
        let h = hist_of(&[(166, 990), (2000, 10)]);
        let s = summarize(&h, 1000, 10, true, true);
        // Worst 1% = 10 frames at 200.05 ms midpoint -> ~5.0 fps.
        let low1 = s.low1.unwrap();
        assert!((low1 - 1000.0 / 200.05).abs() < 0.15, "low1 {}", low1);
        assert!(low1 < 6.0, "low1 must expose the stutter, got {}", low1);
        assert!(s.low01.is_some());
        let d = Delta { dt_frames: 10, dt_sum_us: 10 * 200_000, buckets: vec![(2000, 10)] };
        assert_eq!(delta_ft_max_tenths(&d), 2001);
        let ov = Delta { dt_frames: 1, dt_sum_us: 600_000, buckets: vec![(OVERFLOW_IDX, 1)] };
        assert_eq!(delta_ft_max_tenths(&ov), FT_OVERFLOW);
        assert_eq!(ft_max_csv(FT_OVERFLOW), ">=500.0");
    }

    #[test]
    fn all_equal_intervals() {
        let h = hist_of(&[(166, 2000)]);
        let s = summarize(&h, 2000, 0, true, true);
        // Every frame has 16.65 ms midpoint -> ~60.06 fps for both lows.
        assert!((s.low1.unwrap() - 1000.0 / 16.65).abs() < 0.1);
        assert!((s.low01.unwrap() - 1000.0 / 16.65).abs() < 0.1);
        assert_eq!(s.jank, Some(0));
        // 16.7 ms is below 2x period at both 120 Hz (16.67 ms) and 60 Hz (33.33 ms); 33.4 ms+ is jank.
        assert_eq!(count_jank(&[(166, 50)], 60), 0);
        assert_eq!(count_jank(&[(166, 50)], 120), 0);
        assert_eq!(count_jank(&[(334, 50)], 60), 50);
        assert_eq!(count_jank(&[(334, 50)], 120), 50);
        assert_eq!(count_jank(&[(166, 50)], 0), 0);
    }

    #[test]
    fn too_short_session_nulls() {
        let h = hist_of(&[(166, 99)]);
        let s = summarize(&h, 99, 0, true, true);
        assert_eq!(s.low1, None);
        assert_eq!(s.low01, None);
        let h2 = hist_of(&[(166, 150)]);
        let s2 = summarize(&h2, 150, 0, true, true);
        assert!(s2.low1.is_some());
        assert_eq!(s2.low01, None);
        let empty = vec![0u64; HIST_LEN];
        let s3 = summarize(&empty, 0, 0, false, false);
        assert_eq!(s3.low1, None);
        assert_eq!(s3.low01, None);
        assert_eq!(s3.jank, None);
        let s4 = summarize(&empty, 0, 0, true, false);
        assert_eq!(s4.jank, None);
    }

    #[test]
    fn partial_bucket_cutoff() {
        // Worst 1% (10 frames) falls entirely within the 50 ms bucket -> ~20 fps.
        let h = hist_of(&[(100, 980), (500, 20)]);
        let low1 = low_fps(&h, 1000, 0.01, MIN_FRAMES_LOW1).unwrap();
        assert!((low1 - 1000.0 / 50.05).abs() < 0.1, "low1 {}", low1);
        // Worst 1% straddles two buckets (5 at 50.05 ms + 5 at 20.05 ms -> 35.05 ms mean).
        let h2 = hist_of(&[(100, 990), (200, 5), (500, 5)]);
        let low1b = low_fps(&h2, 1000, 0.01, MIN_FRAMES_LOW1).unwrap();
        assert!((low1b - 1000.0 / 35.05).abs() < 0.2, "low1b {}", low1b);
        // Partial take from the second bucket: 6 at 50.05 ms + 4 at 10.05 ms.
        let h3 = hist_of(&[(100, 994), (500, 6)]);
        let low1c = low_fps(&h3, 1000, 0.01, MIN_FRAMES_LOW1).unwrap();
        let expect = (6.0 * 50.05 + 4.0 * 10.05) / 10.0;
        assert!((low1c - 1000.0 / expect).abs() < 0.2, "low1c {}", low1c);
    }

    #[test]
    fn gen_reset_mid_session_merges_only_valid_deltas() {
        let mut hist = vec![0u64; HIST_LEN];
        let mut total = 0u64;
        let p1 = snap(1, 1, "sf", 0, 0, vec![]);
        let c1 = snap(2, 1, "sf", 100, 1_670_000, vec![(166, 100)]);
        let d1 = diff(&p1, &c1).unwrap();
        for (i, c) in &d1.buckets { hist[*i as usize] += *c; }
        total += d1.hist_total();
        let p2 = snap(3, 2, "sf", 500, 9_000_000, vec![(166, 500)]);
        let c2 = snap(4, 2, "sf", 560, 9_000_000 + 60 * 16_700, vec![(166, 560)]);
        assert!(diff(&c1, &p2).is_none());
        let d2 = diff(&p2, &c2).unwrap();
        for (i, c) in &d2.buckets { hist[*i as usize] += *c; }
        total += d2.hist_total();
        assert_eq!(total, 160);
        assert_eq!(hist[166], 160);
        let s = summarize(&hist, total, 0, true, true);
        assert!(s.low1.is_some());
        assert_eq!(s.low01, None);
    }

    #[test]
    fn invalid_ticks_source_none_stale_unparsable() {
        let n = parse_line("1700000010000 9 none 0 0 -").unwrap();
        assert_eq!(n.source, "none");
        assert!(n.source == "none" || is_stale(n.epoch_ms, 1_700_000_010_000));
        let old = parse_line("1700000000000 9 uprobe 10 167000 166:10").unwrap();
        assert!(is_stale(old.epoch_ms, 1_700_000_010_000));
        assert!(parse_line("").is_none());
        assert!(parse_line("not a line").is_none());
        assert!(parse_line("1700000010000 9 uprobe 10").is_none());
    }

    #[test]
    fn csv_render() {
        assert_eq!(ft_avg_csv(-1), "-1");
        assert_eq!(ft_avg_csv(167), "16.7");
        assert_eq!(ft_avg_csv(200), "20.0");
        assert_eq!(ft_avg_csv(0), "0.0");
        assert_eq!(ft_max_csv(-1), "-1");
        assert_eq!(ft_max_csv(335), "33.5");
        assert_eq!(low_json(Some(53.24)), "53.2");
        assert_eq!(low_json(None), "null");
        assert_eq!(jank_json(Some(7)), "7");
        assert_eq!(jank_json(None), "null");
    }
}
