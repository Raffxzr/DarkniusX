// Copyright (C) 2026 Rianixia & Zexshia
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

// Publishes focused-task FPS and frametime histograms to API/current_fps and API/current_frametime
// via uprobe, SurfaceFlinger timestats, or WindowManager TaskFpsCallback, gated by gameinfo.

use std::collections::BTreeMap;
#[cfg(any(target_pointer_width = "64", test))]
use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::io;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::inotify;
use crate::log::{debug, error, info, warn};
use crate::ndk::{call, class, dump_service, n, service, P, UNKNOWN};

/// Format: "<fps> <epoch_ms>", or `NO_GAME_MARKER` while the gate is closed.
pub(crate) const FPS_FILE: &str = "/data/adb/.config/DarkniusX/API/current_fps";
/// Format: "<epoch_ms> <gen> <source> <frames> <sum_us> <hist>", or `NO_GAME_MARKER` when idle.
/// The `windowmanager` source writes `none` with empty counters (rate only).
pub(crate) const FT_FILE: &str = "/data/adb/.config/DarkniusX/API/current_frametime";
const FPS_DIR: &str = "/data/adb/.config/DarkniusX/API";
/// "<package> <pid> <uid>" while a game runs, "NULL 0 0" otherwise. Watched with inotify.
const GAMEINFO_FILE: &str = "/data/adb/.config/DarkniusX/API/gameinfo";
/// "true" keeps the fps counter on without a game. Watched with inotify.
const ALWAYS_ON_FLAG: &str = "/data/adb/.config/DarkniusX/debug/fps_counter_alwayson";
pub(crate) const NO_GAME_MARKER: &str = "NO_ACTIVE_GAME";
// Frametime histogram contract: 5001 buckets of 100 us; intervals >= 500 ms land in bucket 5000.
const FT_BUCKET_US: u64 = 100;
const FT_OVERFLOW_IDX: usize = 5000;
const FT_HIST_LEN: usize = 5001;
const FT_OVERFLOW_US: u64 = 500_000;
/// Index of `actualPresentTime` in `--latency` rows (frameIdx start end deadline expected actual ready wait).
/// Unverified on-device; the parser logs the first raw row to confirm this index.
const SF_LATENCY_ACTUAL_COL: usize = 5;
/// Pin file (`use_sf`, `use_windmanager`, `use_uprobe`/`use_ebpf`); empty means automatic.
const METHOD_FLAG: &str = "/data/adb/.config/DarkniusX/debug/explicit_fps_mthd";

/// Time a source has to publish its first reading before automatic mode falls back.
const CLIENT_STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
/// Pause before a source is started again after an ordinary exit; cut short when the gate closes.
const RETRY_DELAY: Duration = Duration::from_secs(5);
/// Poll cadence for WindowManager state checks; cut short when the gate closes.
const POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Re-read the pin at most this often while a source is running.
const FLAG_CHECK_INTERVAL: Duration = Duration::from_secs(5);
/// Kept under archdaemon's 1 s poll cadence so loop jitter never misses a tick.
/// The manager treats timestamps older than 3 s as 0 FPS.
const PUBLISH_INTERVAL: Duration = Duration::from_millis(800);
/// Monotonic gap threshold for publish-stall warnings (excludes device suspend).
const PUBLISH_GAP_WARN_MS: u128 = 1500;
const PUBLISH_GAP_WARN_COOLDOWN: Duration = Duration::from_secs(30);
/// Consecutive unusable timestats dumps before the source is declared dead.
const SF_MAX_MISSES: u32 = 5;
const SF_TOTAL_FRAMES: &str = "totalFrames = ";

/// Whether the uprobe source can be compiled in (aya is 64-bit only).
const UPROBE_SUPPORTED: bool = cfg!(target_pointer_width = "64");

/// Active gate state and wakeup condvar, updated only by the inotify threads.
static GATE: (Mutex<Gate>, Condvar) =
    (Mutex::new(Gate { game: false, always_on: false }), Condvar::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    WindowManager,
    Uprobe,
    SurfaceFlinger,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Method::WindowManager => "windowmanager",
            Method::Uprobe => "uprobe",
            Method::SurfaceFlinger => "surfaceflinger",
        }
    }

    /// Auto mode tries frametime-capable sources first: uprobe, surfaceflinger, then windowmanager.
    fn first_auto() -> Self {
        if UPROBE_SUPPORTED {
            Method::Uprobe
        } else {
            Method::SurfaceFlinger
        }
    }

    fn next_auto(self) -> Self {
        match self {
            Method::Uprobe => Method::SurfaceFlinger,
            Method::SurfaceFlinger => Method::WindowManager,
            Method::WindowManager if UPROBE_SUPPORTED => Method::Uprobe,
            Method::WindowManager => Method::SurfaceFlinger,
        }
    }
}

// Activity gate

#[derive(Clone, Copy)]
struct Gate {
    game: bool,
    always_on: bool,
}

impl Gate {
    fn active(self) -> bool {
        self.game || self.always_on
    }
}

fn lock_gate() -> MutexGuard<'static, Gate> {
    GATE.0.lock().unwrap_or_else(|e| e.into_inner())
}

fn active() -> bool {
    lock_gate().active()
}

fn set_game(running: bool) {
    let changed = {
        let mut gate = lock_gate();
        let changed = gate.game != running;
        gate.game = running;
        changed
    };
    if changed {
        GATE.1.notify_all();
        if running {
            info!("gameinfo: game running");
        } else {
            info!("gameinfo: no game running");
        }
    }
}

fn set_always_on(on: bool) {
    let changed = {
        let mut gate = lock_gate();
        let changed = gate.always_on != on;
        gate.always_on = on;
        changed
    };
    if changed {
        GATE.1.notify_all();
        info!("fps_counter_alwayson: {}", if on { "on" } else { "off" });
    }
}

fn wait_for_active() {
    let mut gate = lock_gate();
    while !gate.active() {
        gate = GATE.1.wait(gate).unwrap_or_else(|e| e.into_inner());
    }
}

/// Sleep up to `dur`, waking early if the gate closes; returns whether it is still open.
fn nap(dur: Duration) -> bool {
    let guard = lock_gate();
    let (guard, _) = GATE
        .1
        .wait_timeout_while(guard, dur, |gate| gate.active())
        .unwrap_or_else(|e| e.into_inner());
    guard.active()
}

/// Returns `None` if gameinfo is empty or unreadable (e.g. mid-rewrite) so callers keep
/// the prior state instead of treating a partial write as game exit.
fn read_game() -> Option<bool> {
    match fs::read_to_string(GAMEINFO_FILE) {
        Ok(raw) => {
            let package = raw.lines().next()?.split_whitespace().next()?;
            Some(!package.eq_ignore_ascii_case("null"))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

fn sync_game() {
    if let Some(running) = read_game() {
        set_game(running);
    }
}

fn sync_always_on() {
    let on = fs::read_to_string(ALWAYS_ON_FLAG)
        .is_ok_and(|raw| raw.trim().eq_ignore_ascii_case("true"));
    set_always_on(on);
}

/// Writes `NO_GAME_MARKER` to `FPS_FILE`; caller must stop all sources first.
fn mark_idle() {
    let _ = fs::create_dir_all(FPS_DIR);
    let line = format!("{NO_GAME_MARKER}\n");
    let _ = crate::state::write_atomic(FPS_FILE, &line);
    crate::state::mirror_to_app_api("current_fps", &line);
}

/// Writes `NO_GAME_MARKER` to `FT_FILE` so archdaemon does not treat stale numbers as live.
fn mark_frametime_idle() {
    let _ = fs::create_dir_all(FPS_DIR);
    let _ = crate::state::write_atomic(FT_FILE, &format!("{NO_GAME_MARKER}\n"));
}

// Frametime accumulator: gen_id seeds from wall-clock ms at startup and bumps per source switch
// so archdaemon never sees a reused generation or a decreasing histogram within one gen.

struct FrameTimeInner {
    gen_id: u64,
    frames: u64,
    sum_us: u64,
    hist: [u64; FT_HIST_LEN],
    /// CLOCK_MONOTONIC excludes suspend time from stall detection.
    last_publish: Option<Instant>,
    last_gap_warn: Option<Instant>,
}

/// Interior mutex keeps histogram updates and published snapshots atomic.
struct FrameTime {
    inner: Mutex<FrameTimeInner>,
}

fn ft_bucket_of(interval_us: u64) -> usize {
    if interval_us >= FT_OVERFLOW_US {
        FT_OVERFLOW_IDX
    } else {
        ((interval_us / FT_BUCKET_US) as usize).min(FT_OVERFLOW_IDX)
    }
}

/// Sparse serialization: ascending non-zero "idx:count" pairs, "-" when empty.
fn ft_serialize_hist(hist: &[u64]) -> String {
    let mut out = String::new();
    for (i, c) in hist.iter().enumerate() {
        if *c == 0 {
            continue;
        }
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&i.to_string());
        out.push(':');
        out.push_str(&c.to_string());
    }
    if out.is_empty() {
        "-".to_string()
    } else {
        out
    }
}

fn ft_format_line(
    epoch_ms: u128,
    gen_id: u64,
    source: &str,
    frames: u64,
    sum_us: u64,
    hist: &[u64],
) -> String {
    format!(
        "{} {} {} {} {} {}\n",
        epoch_ms, gen_id, source, frames, sum_us, ft_serialize_hist(hist)
    )
}

/// Updates `last_publish` and returns the stall gap in ms if it exceeds threshold and cooldown.
fn note_publish(g: &mut FrameTimeInner, now: Instant) -> Option<u128> {
    let gap = g
        .last_publish
        .map(|last| now.duration_since(last).as_millis());
    g.last_publish = Some(now);
    let gap = gap?;
    if gap <= PUBLISH_GAP_WARN_MS {
        return None;
    }
    let allowed = match g.last_gap_warn {
        Some(last) if now.duration_since(last) < PUBLISH_GAP_WARN_COOLDOWN => false,
        _ => {
            g.last_gap_warn = Some(now);
            true
        }
    };
    allowed.then_some(gap)
}

impl FrameTime {
    fn new() -> Self {
        FrameTime {
            inner: Mutex::new(FrameTimeInner {
                gen_id: now_ms() as u64,
                frames: 0,
                sum_us: 0,
                hist: [0; FT_HIST_LEN],
                last_publish: None,
                last_gap_warn: None,
            }),
        }
    }

    /// Bumps gen, zeroes counters, and publishes an empty line so archdaemon rebases immediately.
    fn begin_source(&self, source: &str, reason: &str) {
        let (gen_id, line, gap_ms) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.gen_id = g.gen_id.wrapping_add(1);
            if g.gen_id == 0 {
                g.gen_id = 1;
            }
            g.frames = 0;
            g.sum_us = 0;
            g.hist = [0; FT_HIST_LEN];
            let gen_id = g.gen_id;
            let now = Instant::now();
            let gap_ms = note_publish(&mut g, now);
            let line = ft_format_line(now_ms(), gen_id, source, g.frames, g.sum_us, &g.hist);
            (gen_id, line, gap_ms)
        };
        let _ = fs::create_dir_all(FPS_DIR);
        let _ = crate::state::write_atomic(FT_FILE, &line);
        if let Some(gap) = gap_ms {
            warn!("frametime publish gap={}ms source={source} reason={reason}", gap);
        }
        info!("frametime gen bump source={source} gen={gen_id} reason={reason}");
    }

    fn add_interval_us(&self, interval_us: u64) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let b = ft_bucket_of(interval_us);
        g.hist[b] += 1;
        g.frames += 1;
        g.sum_us += interval_us;
    }

    fn add_interval_us_bulk(&self, interval_us: u64, count: u64) {
        if count == 0 {
            return;
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let b = ft_bucket_of(interval_us);
        g.hist[b] += count;
        g.frames += count;
        g.sum_us += interval_us * count;
    }

    fn publish_source(&self, source: &str) {
        let (line, gap_ms) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let gap_ms = note_publish(&mut g, now);
            let line = ft_format_line(now_ms(), g.gen_id, source, g.frames, g.sum_us, &g.hist);
            (line, gap_ms)
        };
        let _ = crate::state::write_atomic(FT_FILE, &line);
        if let Some(gap) = gap_ms {
            warn!("frametime publish gap={}ms source={source}", gap);
        }
    }
}

/// Extracts `actualPresentTime` (ns) from `--latency` output, skipping headers and `0`/`i64::MAX` sentinels.
fn parse_sf_latency(output: &str) -> Vec<i64> {
    let mut values = Vec::new();
    for line in output.lines() {
        let mut cols: Vec<i64> = Vec::new();
        let mut all_numeric = true;
        for tok in line.split_whitespace() {
            match tok.parse::<i64>() {
                Ok(v) => cols.push(v),
                Err(_) => {
                    all_numeric = false;
                    break;
                }
            }
        }
        if !all_numeric || cols.len() <= SF_LATENCY_ACTUAL_COL {
            continue;
        }
        let actual = cols[SF_LATENCY_ACTUAL_COL];
        if actual == 0 || actual == i64::MAX {
            continue;
        }
        values.push(actual);
    }
    values
}

/// Deduplicates `--latency` polls by timestamp; the first poll only seeds `last_max`.
/// Non-overlapping polls drop the cross-poll boundary interval instead of bridging missed frames.
struct SfLatReducer {
    last_max: Option<i64>,
}

impl SfLatReducer {
    fn new() -> Self {
        SfLatReducer { last_max: None }
    }

    fn ingest(&mut self, values: &[i64], acc: &FrameTime) {
        if values.is_empty() {
            return;
        }
        let Some(last_max) = self.last_max else {
            self.last_max = values.iter().max().copied();
            return;
        };
        let accepted: Vec<i64> = values.iter().copied().filter(|v| *v > last_max).collect();
        if accepted.is_empty() {
            return;
        }
        // No overlap with the prior poll: diff only within this window to avoid a fake gap.
        let fully_new = accepted.len() == values.len();
        let mut prev = if fully_new { accepted[0] } else { last_max };
        let skip = if fully_new { 1 } else { 0 };
        for &v in &accepted[skip..] {
            if v > prev {
                acc.add_interval_us(((v - prev) / 1000).max(0) as u64);
            }
            prev = v;
        }
        self.last_max = accepted.iter().max().copied().or(self.last_max);
    }
}

/// Parses the cumulative 1 ms `presentToPresent` histogram from timestats dumps.
/// Used as a fallback on ROMs where `--latency` only returns the display period.
fn parse_present_hist(dump: &str) -> Vec<(u32, u64)> {
    let mut in_section = false;
    let mut out = Vec::new();
    for line in dump.lines() {
        let t = line.trim();
        if t.starts_with("presentToPresent histogram is as below:") {
            in_section = true;
            continue;
        }
        if in_section {
            // Section ends at the first non-"Nms=M" line (e.g. averageFrameDuration).
            let mut any = false;
            for tok in t.split_whitespace() {
                let Some((ms, count)) = tok.split_once('=') else {
                    continue;
                };
                let Some(ms) = ms.strip_suffix("ms") else { continue };
                let (Ok(ms), Ok(count)) =
                    (ms.trim().parse::<u32>(), count.trim().parse::<u64>())
                else {
                    continue;
                };
                out.push((ms, count));
                any = true;
            }
            if !any && !t.is_empty() {
                in_section = false;
            }
        }
    }
    out
}

/// Diffs cumulative `presentToPresent` snapshots, using the first poll as baseline.
/// Any decreasing bin count indicates a stats reset and silently re-baselines.
struct SfHistDiffer {
    prev: Option<BTreeMap<u32, u64>>,
}

impl SfHistDiffer {
    fn new() -> Self {
        SfHistDiffer { prev: None }
    }

    fn ingest(&mut self, hist: &[(u32, u64)], acc: &FrameTime) {
        if hist.is_empty() {
            return;
        }
        let cur: BTreeMap<u32, u64> = hist.iter().copied().collect();
        let Some(prev) = self.prev.clone() else {
            self.prev = Some(cur);
            return;
        };
        let reset = cur.iter().any(|(ms, &c)| prev.get(ms).is_some_and(|p| c < *p));
        if reset {
            self.prev = Some(cur);
            return;
        }
        for (ms, &cnt) in &cur {
            let delta = cnt.saturating_sub(prev.get(ms).copied().unwrap_or(0));
            if delta == 0 {
                continue;
            }
            // Use bin center to keep average bias within 0.5 ms.
            let us = (*ms as u64) * 1000 + 500;
            acc.add_interval_us_bulk(us, delta);
        }
        self.prev = Some(cur);
    }
}

/// Tracks per-Surface `queueBuffer` streams keyed by BPF `x0` (0 = global fallback).
/// Only the busiest surface from the previous window emits intervals; stream switches drop the first frame.
#[cfg(any(target_pointer_width = "64", test))]
struct StreamTracker {
    counts: HashMap<u64, u64>,
    active: Option<u64>,
    last_ktime: HashMap<u64, u64>,
    window_frames: u32,
    /// Collapses double dispatch of one frame across multiple attached symbols (< 1 ms).
    min_gap_ns: u64,
}

#[cfg(any(target_pointer_width = "64", test))]
impl StreamTracker {
    fn new() -> Self {
        StreamTracker {
            counts: HashMap::new(),
            active: None,
            last_ktime: HashMap::new(),
            window_frames: 0,
            min_gap_ns: 1_000_000,
        }
    }

    fn reset(&mut self) {
        *self = StreamTracker::new();
    }

    /// Maps `ANativeWindow*` (`Surface* + 0x10` on 64-bit, `+ 0x08` on 32-bit) and `Surface*`
    /// to one stream key so both entry points do not compete as separate surfaces.
    fn canonical_key(&self, raw_key: u64) -> u64 {
        if raw_key < 0x1000
            || self.last_ktime.contains_key(&raw_key)
            || self.counts.contains_key(&raw_key)
            || self.active == Some(raw_key)
        {
            return raw_key;
        }
        for candidate in [
            raw_key.wrapping_sub(0x10),
            raw_key.wrapping_add(0x10),
            raw_key.wrapping_sub(0x08),
            raw_key.wrapping_add(0x08),
        ] {
            if self.last_ktime.contains_key(&candidate)
                || self.counts.contains_key(&candidate)
                || self.active == Some(candidate)
            {
                return candidate;
            }
        }
        raw_key
    }

    /// Records one frame event and returns its interval (us) for the active stream.
    fn on_event(&mut self, ktime_ns: u64, raw_key: u64) -> Option<u64> {
        let key = self.canonical_key(raw_key);
        // Collapse same-frame hits across multiple attached symbols on this stream.
        if let Some(prev) = self.last_ktime.get(&key) {
            if ktime_ns.saturating_sub(*prev) < self.min_gap_ns {
                return None;
            }
        }
        let prev = self.last_ktime.insert(key, ktime_ns);
        *self.counts.entry(key).or_insert(0) += 1;
        if self.active != Some(key) {
            return None;
        }
        self.window_frames += 1;
        // First frame of the (re)selected stream yields no interval.
        let prev = prev?;
        if ktime_ns < prev {
            return None;
        }
        Some((ktime_ns - prev) / 1_000)
    }

    /// Closes the window, returns its FPS frame count, and promotes the busiest surface.
    /// Switching the active surface clears its timestamp history so intervals never bridge streams.
    fn close_window(&mut self) -> u32 {
        let active_frames = self.window_frames;
        self.window_frames = 0;
        let best = self
            .counts
            .iter()
            .max_by_key(|(k, c)| (**c, Some(**k) == self.active, **k))
            .map(|(k, c)| (*k, *c));
        let next = best.map(|(k, _)| k);
        // If a busier surface overtook the active one this window, report its count immediately.
        let fps = if self.active.is_some() {
            best.map(|(_, c)| (c as u32).max(active_frames))
                .unwrap_or(active_frames)
        } else {
            active_frames
        };
        if next != self.active {
            if let Some(k) = next {
                self.last_ktime.remove(&k);
            }
        }
        self.active = next;
        // Drop inactive surfaces so destroyed Surface pointers do not leak in last_ktime.
        self.last_ktime.retain(|k, _| Some(*k) == self.active);
        self.counts.clear();
        fps
    }
}

// Supervisor

/// Starts inotify watches and spawns the background FPS supervisor thread.
pub(crate) fn start() {
    // Initial state first, so the supervisor does not start from a blind `false`.
    sync_game();
    sync_always_on();
    inotify::watch(GAMEINFO_FILE, sync_game);
    inotify::watch(ALWAYS_ON_FLAG, sync_always_on);
    thread::spawn(supervise);
}

/// Supervises the active FPS source; `run_*` returns false only when a source never published.
fn supervise() {
    // Remember the last working source so restarts do not flap back to a broken default.
    let mut auto = Method::first_auto();
    // Shared across source restarts so gen stays monotonic.
    let frametime = FrameTime::new();

    loop {
        if !active() {
            mark_idle();
            mark_frametime_idle();
            info!("no game running, fps source idle");
            wait_for_active();
            info!("fps source wanted, starting");
        }

        let forced = explicit_method();
        let method = forced.unwrap_or(auto);

        let healthy = match method {
            Method::WindowManager => run_windmanager(forced, &frametime),
            Method::Uprobe => run_uprobe(forced, &frametime),
            Method::SurfaceFlinger => run_surfaceflinger(forced, &frametime),
        };

        // Gate closed: skip fallback and retry delay; all sources are stopped.
        if !active() {
            mark_idle();
            mark_frametime_idle();
            continue;
        }

        match forced {
            Some(_) => {
                if healthy {
                    info!("fps source stopped method={}, restarting", method.name());
                } else {
                    warn!(
                        "fps source method={} failed, retrying the same one (pinned by {METHOD_FLAG})",
                        method.name()
                    );
                }
            }
            None => {
                if healthy {
                    auto = method;
                    info!("fps source stopped method={}, restarting", method.name());
                } else {
                    auto = method.next_auto();
                    info!(
                        "fps source method={} failed, falling back to method={}",
                        method.name(),
                        auto.name()
                    );
                }
            }
        }

        nap(RETRY_DELAY);
    }
}

/// Source pinned by `<cfg>/debug/explicit_fps_mthd`, or `None` for automatic mode.
fn explicit_method() -> Option<Method> {
    let raw = fs::read_to_string(METHOD_FLAG).ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "" => None,
        "use_sf" => Some(Method::SurfaceFlinger),
        "use_windmanager" => Some(Method::WindowManager),
        "use_uprobe" | "use_ebpf" => {
            if UPROBE_SUPPORTED {
                Some(Method::Uprobe)
            } else {
                warn!("fps method=uprobe is unavailable on 32-bit builds");
                None
            }
        }
        other => {
            crate::log::debug!("ignoring unknown fps method flag value={other}");
            None
        }
    }
}

// Sources

static WM_ACTIVE: AtomicBool = AtomicBool::new(false);
static WM_LAST_FPS_MS: AtomicU64 = AtomicU64::new(0);
static WM_CB_CLASS: OnceLock<usize> = OnceLock::new();

const WM_STALE_MS: u64 = 5000;

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe extern "C" fn on_task_fps_reported(_b: P, code: u32, data: P, _reply: P) -> i32 {
    let expected = crate::codes::codes_opt()
        .map(|c| c.fps_cb_reported)
        .unwrap_or(1);
    if code != expected {
        return UNKNOWN;
    }
    let mut fps: f32 = 0.0;
    if unsafe { (n().AParcel_readFloat)(data, &mut fps) } != 0 {
        return 0;
    }
    if WM_ACTIVE.load(Ordering::Relaxed) && fps.is_finite() && fps >= 0.0 {
        WM_LAST_FPS_MS.store(now_epoch_ms(), Ordering::Relaxed);
        publish(fps.round() as i64);
    }
    0
}

fn wm_cb_class() -> P {
    *WM_CB_CLASS.get_or_init(|| {
        class(c"android.window.ITaskFpsCallback", on_task_fps_reported) as usize
    }) as P
}

fn wm_register_cb(wm: P, reg_code: u32, task_id: i32, cb: P) -> bool {
    let Some(o) = call(wm, reg_code, |i| unsafe {
        let ndk = n();
        (ndk.AParcel_writeInt32)(i, task_id);
        (ndk.AParcel_writeStrongBinder)(i, cb);
    }) else {
        return false;
    };
    unsafe { (n().AParcel_delete)(o) };
    true
}

fn wm_unregister_cb(wm: P, unreg_code: u32, cb: P) {
    if unreg_code == 0 || cb.is_null() {
        return;
    }
    if let Some(o) = call(wm, unreg_code, |i| unsafe {
        (n().AParcel_writeStrongBinder)(i, cb);
    }) {
        unsafe { (n().AParcel_delete)(o) };
    }
}

/// Runs `IWindowManager.registerTaskFpsCallback`; returns false if unavailable or silent.
fn run_windmanager(forced: Option<Method>, frametime: &FrameTime) -> bool {
    let Some(c) = crate::codes::codes_opt() else {
        return false;
    };
    if c.wm_reg_fps == 0 {
        info!("windowmanager fps unavailable (registerTaskFpsCallback code not found)");
        return false;
    }
    let wm = service(c"window", c"android.view.IWindowManager");
    if wm.is_null() {
        warn!("windowmanager fps unavailable (window service missing)");
        return false;
    }
    let cb_cls = wm_cb_class();
    if cb_cls.is_null() {
        error!("windowmanager fps: failed to define ITaskFpsCallback binder class");
        return false;
    }

    let started_ms = now_epoch_ms();
    let started = Instant::now();
    info!("fps client starting method=windowmanager (pure-binder) out={FPS_FILE}");

    // WindowManager pushes rate only, so publish source "none" instead of fabricating intervals.
    frametime.begin_source("none", "windowmanager_start");
    info!("frametime: windowmanager publishes no intervals (source=none)");

    WM_LAST_FPS_MS.store(0, Ordering::Relaxed);
    WM_ACTIVE.store(true, Ordering::Relaxed);

    let mut current_task_id: Option<i32> = None;
    let mut current_cb: P = null_mut();
    let mut logged_no_task = false;
    let mut healthy = false;
    let mut last_flag_check = Instant::now();
    let mut last_ft_publish = Instant::now();

    let result = loop {
        if !active() {
            info!("gate closed, stopping windowmanager fps client");
            break true;
        }

        if last_flag_check.elapsed() >= FLAG_CHECK_INTERVAL {
            last_flag_check = Instant::now();
            if explicit_method() != forced {
                info!("fps method flag changed, restarting windowmanager fps client");
                break true;
            }
        }

        let task_id = crate::focused::focused_task_id();
        if task_id.is_none() && !logged_no_task {
            warn!("windowmanager fps: focused_task_id returned None");
            logged_no_task = true;
        }
        if task_id != current_task_id {
            if !current_cb.is_null() {
                wm_unregister_cb(wm, c.wm_unreg_fps, current_cb);
                current_cb = null_mut();
            }
            current_task_id = task_id;
            if let Some(tid) = task_id {
                logged_no_task = false;
                let cb = unsafe { (n().AIBinder_new)(cb_cls, null_mut()) };
                if !cb.is_null() && wm_register_cb(wm, c.wm_reg_fps, tid, cb) {
                    info!("windowmanager fps registered task={tid}");
                    current_cb = cb;
                } else {
                    warn!("windowmanager fps register failed for task={tid}");
                    current_task_id = None;
                }
            }
        }

        let last_ms = WM_LAST_FPS_MS.load(Ordering::Relaxed);
        if !healthy {
            if last_ms >= started_ms && last_ms != 0 {
                healthy = true;
                info!("windowmanager fps client is publishing to {FPS_FILE}");
            } else if started.elapsed() >= CLIENT_STARTUP_TIMEOUT {
                warn!(
                    "windowmanager fps client published nothing in {}s, giving up",
                    CLIENT_STARTUP_TIMEOUT.as_secs()
                );
                break false;
            }
        } else if last_ms != 0 && now_epoch_ms().saturating_sub(last_ms) > WM_STALE_MS {
            WM_LAST_FPS_MS.store(0, Ordering::Relaxed);
            publish(0);
        }

        // Keep the "none" line fresh for archdaemon's 3 s staleness window.
        if last_ft_publish.elapsed() >= PUBLISH_INTERVAL {
            last_ft_publish = Instant::now();
            if active() {
                frametime.publish_source("none");
            }
        }

        nap(POLL_INTERVAL);
    };

    WM_ACTIVE.store(false, Ordering::Relaxed);
    if !current_cb.is_null() {
        wm_unregister_cb(wm, c.wm_unreg_fps, current_cb);
    }
    result
}

/// Samples SurfaceFlinger timestats; returns false after `SF_MAX_MISSES` consecutive failures.
fn run_surfaceflinger(forced: Option<Method>, frametime: &FrameTime) -> bool {
    let _ = fs::create_dir_all(FPS_DIR);

    info!("fps source starting method=surfaceflinger out={FPS_FILE}");
    sf_timestats("-enable");
    frametime.begin_source("sf", "sf_start");

    let mut prev: Option<(u64, Instant)> = None;
    let mut healthy = false;
    let mut misses = 0u32;
    let mut last_flag_check = Instant::now();
    let mut lat = SfLatReducer::new();
    let mut lat_layer: Option<String> = None;
    let mut lat_pkg: Option<String> = None;
    let mut lat_warned = false;
    let mut latency_raw_logged = false;
    let mut hist = SfHistDiffer::new();
    let mut hist_warned = false;

    loop {
        if !active() {
            info!("gate closed, stopping the fps source");
            return true;
        }

        if last_flag_check.elapsed() >= FLAG_CHECK_INTERVAL {
            last_flag_check = Instant::now();
            if explicit_method() != forced {
                info!("fps method flag changed, restarting the fps source");
                return true;
            }
        }

        match read_sf_timestats() {
            Some(st) => {
                misses = 0;
                let total = st.total;
                let now = Instant::now();
                if let Some((prev_total, prev_time)) = prev {
                    let dt = now.duration_since(prev_time).as_secs_f32();
                    // total < prev_total means the counter was reset; skip this tick.
                    if total >= prev_total && dt > 0.0 {
                        let fps = (total - prev_total) as f32 / dt;
                        // Re-check gate after the blocking dump so we never overwrite NO_ACTIVE_GAME.
                        if active() && publish(fps.round() as i64) && !healthy {
                            healthy = true;
                            info!("surfaceflinger fps source is publishing to {FPS_FILE}");
                        }
                    }
                }
                prev = Some((total, now));

                // Prefer --latency timestamps when available; fall back to presentToPresent without double counting.
                if !st.present.is_empty() {
                    let pkg = read_game_package();
                    if pkg != lat_pkg {
                        lat_pkg = pkg.clone();
                        lat_layer = pkg.as_deref().and_then(resolve_sf_layer);
                        lat = SfLatReducer::new();
                        if let Some(layer) = lat_layer.clone() {
                            info!("frametime: sf latency layer={layer}");
                        } else {
                            debug!("frametime: sf latency using global --latency (layer unresolved)");
                        }
                    }
                    let lat_values: Vec<i64> = read_sf_latency(lat_layer.as_deref())
                        .map(|raw| {
                            if !latency_raw_logged {
                                if let Some(first) = raw.lines().next() {
                                    debug!("frametime: sf latency raw first row: {first}");
                                }
                                latency_raw_logged = true;
                            }
                            parse_sf_latency(&raw)
                        })
                        .unwrap_or_default();
                    if !lat_values.is_empty() {
                        lat.ingest(&lat_values, frametime);
                    } else if !lat_warned {
                        warn!("frametime: sf --latency empty (period-only ROM); using presentToPresent histogram (1ms bins, global)");
                        lat_warned = true;
                    }
                    if lat_values.is_empty() {
                        hist.ingest(&st.present, frametime);
                        if !hist_warned {
                            debug!("frametime: sf present histogram buckets={}", st.present.len());
                            hist_warned = true;
                        }
                    }
                    if active() {
                        frametime.publish_source("sf");
                    }
                } else if active() {
                    // Keep the frametime stamp fresh even before timestats populates the histogram.
                    if !hist_warned {
                        warn!("frametime: sf timestats presentToPresent histogram empty");
                        hist_warned = true;
                    }
                    frametime.publish_source("sf");
                }
            }
            None => {
                misses += 1;
                warn!("surfaceflinger timestats unavailable ({misses}/{SF_MAX_MISSES})");
                if misses >= SF_MAX_MISSES {
                    return healthy;
                }
            }
        }

        nap(PUBLISH_INTERVAL);
    }
}

/// Counts frames from the eBPF uprobe ring; returns false if probing fails or stays silent.
#[cfg(target_pointer_width = "64")]
fn run_uprobe(forced: Option<Method>, frametime: &FrameTime) -> bool {
    let mut probe = match uprobe::FrameProbe::new() {
        Ok(probe) => probe,
        Err(e) => {
            warn!("uprobe fps source unavailable: {e}");
            return false;
        }
    };

    info!("fps source starting method=uprobe out={FPS_FILE}");
    let _ = fs::create_dir_all(FPS_DIR);
    frametime.begin_source("uprobe", "uprobe_start");

    let mut focused: Option<(String, i32, i32)> = None;
    let mut targets: Vec<i32> = Vec::new();
    let mut attached_at: Option<Instant> = None;
    let mut frames_since_attach = false;
    let mut attach_failures = 0u32;
    let mut tracked = StreamTracker::new();
    let mut window = Instant::now();
    let mut healthy = false;
    let mut last_focus = Instant::now();
    let mut last_scan = Instant::now();
    let mut last_flag_check = Instant::now();

    loop {
        let iter_t = Instant::now();
        let mut scan_ms = 0u128;
        let mut reattach_ms = 0u128;
        if !active() {
            info!("gate closed, stopping the fps source");
            return true;
        }

        if last_flag_check.elapsed() >= FLAG_CHECK_INTERVAL {
            last_flag_check = Instant::now();
            if explicit_method() != forced {
                info!("fps method flag changed, restarting the fps source");
                return true;
            }
        }

        if last_focus.elapsed() >= uprobe::FOCUS_INTERVAL {
            last_focus = Instant::now();
            let now_focused = uprobe::focused_app();
            let changed = now_focused != focused;

            // Periodically rescan package pids because games often render in a ":<suffix>" process.
            if changed || last_scan.elapsed() >= uprobe::TARGET_REFRESH {
                last_scan = Instant::now();
                focused = now_focused;
                let scan_t = Instant::now();
                let pids = match &focused {
                    Some((package, uid, pid)) => uprobe::target_pids(package, *uid, *pid),
                    None => Vec::new(),
                };
                scan_ms = scan_t.elapsed().as_millis();

                if changed || pids != targets {
                    let reattach_t = Instant::now();
                    probe.detach();
                    // Records still queued belong to the process that just went away.
                    probe.drain(|_, _| {});

                    targets = pids;
                    attached_at = None;
                    frames_since_attach = false;
                    tracked.reset();
                    window = Instant::now();

                    if targets.is_empty() {
                        attach_failures = 0;
                    } else {
                        match probe.attach(&targets) {
                            Ok(symbols) => {
                                attach_failures = 0;
                                attached_at = Some(Instant::now());
                                info!("uprobe attached pids={targets:?} symbols={symbols}");
                            }
                            Err(e) => {
                                attach_failures += 1;
                                warn!(
                                    "uprobe attach pids={targets:?} failed ({attach_failures}/{}): {e}",
                                    uprobe::MAX_ATTACH_FAILURES
                                );
                                // Retry on the next scan instead of waiting for a focus change.
                                targets.clear();
                                if attach_failures >= uprobe::MAX_ATTACH_FAILURES {
                                    warn!("uprobe source unusable, giving up");
                                    return false;
                                }
                            }
                        }
                    }
                    reattach_ms = reattach_t.elapsed().as_millis();
                }
            }
        }

        let drain_t = Instant::now();
        let mut seen = false;
        probe.drain(|ktime, key| {
            seen = true;
            if let Some(us) = tracked.on_event(ktime, key) {
                frametime.add_interval_us(us);
            }
        });
        let drain_ms = drain_t.elapsed().as_millis();

        if seen {
            frames_since_attach = true;
            if !healthy {
                healthy = true;
                info!("uprobe fps source is publishing to {FPS_FILE}");
            }
        }

        let elapsed = window.elapsed();
        if elapsed >= PUBLISH_INTERVAL {
            let fps_frames = tracked.close_window();
            let pub_t = Instant::now();
            if healthy && active() {
                let fps = (fps_frames as f32 / elapsed.as_secs_f32()).round() as i64;
                let _ = publish(fps);
                frametime.publish_source("uprobe");
            }
            let pub_ms = pub_t.elapsed().as_millis();
            if pub_ms > 200 {
                warn!("uprobe slow publish={pub_ms}ms");
            }
            window = Instant::now();
        }
        let iter_ms = iter_t.elapsed().as_millis();
        if iter_ms > 300 {
            warn!("uprobe slow iter={iter_ms}ms scan={scan_ms}ms reattach={reattach_ms}ms drain={drain_ms}ms");
        }

        if !frames_since_attach
            && attached_at.is_some_and(|started| started.elapsed() >= CLIENT_STARTUP_TIMEOUT)
        {
            warn!(
                "uprobe attached to pids={targets:?} but produced no frames in {}s, giving up",
                CLIENT_STARTUP_TIMEOUT.as_secs()
            );
            return false;
        }

        thread::sleep(uprobe::POLL_INTERVAL);
    }
}

/// The uprobe source needs aya, which has no 32-bit Android support.
#[cfg(not(target_pointer_width = "64"))]
fn run_uprobe(_forced: Option<Method>, _frametime: &FrameTime) -> bool {
    false
}

#[cfg(target_pointer_width = "64")]
mod uprobe {
    use std::collections::HashMap;
    use std::convert::TryInto;
    use std::fs;
    use std::io::Read;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use aya::maps::{MapData, RingBuf};
    use aya::programs::uprobe::UProbeLinkId;
    use aya::programs::UProbe;
    use aya::Ebpf;

    use crate::log::debug;

    /// ELF parser requires aligned bytes, which plain `include_bytes!` does not guarantee.
    const OBJECT: &[u8] = aya::include_bytes_aligned!("../assets/fps_probe.bpf.o");
    const PROGRAM: &str = "fps_probe";
    const MAP: &str = "RING_BUF";
    const LIBGUI_64: &str = "/system/lib64/libgui.so";
    const LIBGUI_32: &str = "/system/lib/libgui.so";
    /// Size of `frame_record` in `fps_probe.bpf.c` (ktime_ns, surface_key, tgid, pad).
    const RECORD_SIZE: usize = 24;

    /// Candidate Surface entry points across Android releases and APIs (EGL, HWUI, NDK).
    /// Duplicate hits for one frame are collapsed by `StreamTracker::min_gap_ns`.
    const SYMBOLS: &[&str] = &[
        // Shared tail of both paths on Android 12+.
        "_ZN7android7Surface20onBufferQueuedLockedEiNS_2spINS_5FenceEEERKNS_22IGraphicBufferProducer17QueueBufferOutputE",
        // EGL / HWUI / Vulkan / BLAST producers (Android 12-17+).
        "_ZN7android7Surface11queueBufferEONS_2spINS_13GraphicBufferEEEiPNS_24SurfaceQueueBufferOutputE",
        "_ZN7android7Surface11queueBufferERKNS_2spINS_13GraphicBufferEEERKNS1_INS_5FenceEEEPNS_24SurfaceQueueBufferOutputE",
        "_ZN7android7Surface12queueBuffersERKNSt3__16vectorINS0_17BatchQueuedBufferENS1_9allocatorIS3_EEEEPNS2_INS_24SurfaceQueueBufferOutputENS4_IS9_EEEE",
        "_ZN7android7Surface11queueBufferEONS_2spINS_13GraphicBufferEEEi",
        // ANativeWindow producers.
        "_ZN7android7Surface16hook_queueBufferEP13ANativeWindowP19ANativeWindowBufferi",
        "_ZN7android7Surface19queueBufferInternalEP13ANativeWindowP19ANativeWindowBufferi",
        "_ZN7android7Surface27hook_queueBuffer_DEPRECATEDEP13ANativeWindowP19ANativeWindowBuffer",
        // Legacy direct entry points.
        "_ZN7android7Surface11queueBufferEP19ANativeWindowBufferi",
        "_ZN7android7Surface11queueBufferEP19ANativeWindowBufferiPNS_24SurfaceQueueBufferOutputE",
    ];

    /// Extract the mapped `libgui.so` path from `/proc/<pid>/maps` text, ignoring deleted entries.
    pub(super) fn parse_libgui_from_maps(maps: &str) -> Option<String> {
        for line in maps.lines() {
            if line.ends_with("(deleted)") {
                continue;
            }
            let Some(path) = line.split_whitespace().nth(5) else {
                continue;
            };
            if path.starts_with('/') && path.ends_with("/libgui.so") {
                return Some(path.to_string());
            }
        }
        None
    }

    /// Resolves a process's mapped `libgui.so` (32-bit games map `/system/lib/libgui.so` on 64-bit).
    fn libgui_for_pid(pid: i32) -> String {
        if let Ok(maps) = fs::read_to_string(format!("/proc/{pid}/maps")) {
            if let Some(path) = parse_libgui_from_maps(&maps) {
                if Path::new(&path).is_file() {
                    return path;
                }
            }
        }
        // Fallback: inspect ELF class of /proc/<pid>/exe (1 = ELFCLASS32, 2 = ELFCLASS64).
        if let Ok(mut f) = fs::File::open(format!("/proc/{pid}/exe")) {
            let mut hdr = [0u8; 5];
            if f.read_exact(&mut hdr).is_ok() && &hdr[..4] == b"\x7fELF" && hdr[4] == 1 {
                if Path::new(LIBGUI_32).is_file() {
                    return LIBGUI_32.to_string();
                }
            }
        }
        LIBGUI_64.to_string()
    }

    /// Scans `lib_path` for `android::Surface` queueBuffer symbols (cached) and merges with `SYMBOLS`
    /// to cover ABI and Android 16/17+ signature differences.
    fn resolved_symbols(lib_path: &str) -> Vec<String> {
        static CACHE: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(cached) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(lib_path) {
            return cached.clone();
        }
        let mut out: Vec<String> = SYMBOLS.iter().map(|s| (*s).to_string()).collect();
        if let Ok(bytes) = fs::read(lib_path) {
            for slice in bytes.split(|&b| b == 0) {
                if !slice.starts_with(b"_ZN7android7Surface") {
                    continue;
                }
                let Ok(sym) = std::str::from_utf8(slice) else {
                    continue;
                };
                let matches = sym.starts_with("_ZN7android7Surface20onBufferQueuedLocked")
                    || sym.starts_with("_ZN7android7Surface11queueBuffer")
                    || sym.starts_with("_ZN7android7Surface12queueBuffers")
                    || sym.starts_with("_ZN7android7Surface16hook_queueBuffer")
                    || sym.starts_with("_ZN7android7Surface19queueBufferInternal")
                    || sym.starts_with("_ZN7android7Surface27hook_queueBuffer_DEPRECATED");
                if matches && !out.iter().any(|existing| existing == sym) {
                    out.push(sym.to_string());
                }
            }
        }
        cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(lib_path.to_string(), out.clone());
        out
    }

    pub(super) const POLL_INTERVAL: Duration = Duration::from_millis(20);
    pub(super) const FOCUS_INTERVAL: Duration = Duration::from_secs(1);
    /// Rescan cadence to pick up render processes spawned after the activity.
    pub(super) const TARGET_REFRESH: Duration = Duration::from_secs(5);
    const MAX_PIDS: usize = 8;
    pub(super) const MAX_ATTACH_FAILURES: u32 = 3;

    pub(super) struct FrameProbe {
        bpf: Ebpf,
        ring: RingBuf<MapData>,
        links: Vec<UProbeLinkId>,
        loaded: bool,
    }

    impl FrameProbe {
        pub(super) fn new() -> Result<Self, String> {
            bump_memlock();
            let mut bpf =
                Ebpf::load(OBJECT).map_err(|e| format!("cannot load the bpf object: {e}"))?;
            let ring = bpf
                .take_map(MAP)
                .ok_or_else(|| format!("bpf object has no {MAP} map"))?
                .try_into()
                .map_err(|e| format!("cannot open {MAP}: {e}"))?;
            Ok(Self { bpf, ring, links: Vec::new(), loaded: false })
        }

        /// Attaches probes to each pid's `libgui.so` symbols; errors if zero links succeed.
        pub(super) fn attach(&mut self, pids: &[i32]) -> Result<usize, String> {
            let program: &mut UProbe = self
                .bpf
                .program_mut(PROGRAM)
                .ok_or_else(|| format!("bpf object has no {PROGRAM} program"))?
                .try_into()
                .map_err(|e| format!("{PROGRAM} is not a uprobe program: {e}"))?;
            if !self.loaded {
                program.load().map_err(|e| format!("cannot load {PROGRAM}: {e}"))?;
                self.loaded = true;
            }

            let mut links = Vec::new();
            for pid in pids {
                let lib_path = libgui_for_pid(*pid);
                let symbols = resolved_symbols(&lib_path);
                debug!("uprobe resolving pid={pid} libgui={lib_path} candidates={}", symbols.len());
                for symbol in &symbols {
                    match program.attach(Some(symbol.as_str()), 0, lib_path.as_str(), Some(*pid)) {
                        Ok(id) => links.push(id),
                        Err(e) => {
                            debug!("uprobe symbol unavailable pid={pid} lib={lib_path} symbol={symbol}: {e}");
                        }
                    }
                }
            }
            if links.is_empty() {
                return Err("no libgui symbol could be attached".to_string());
            }

            let count = links.len();
            self.links = links;
            Ok(count)
        }

        /// Drop the links for the processes that were being watched, keeping the object loaded.
        pub(super) fn detach(&mut self) {
            if self.links.is_empty() {
                return;
            }
            let program: Option<&mut UProbe> = self
                .bpf
                .program_mut(PROGRAM)
                .and_then(|program| program.try_into().ok());
            if let Some(program) = program {
                for id in self.links.drain(..) {
                    if let Err(e) = program.detach(id) {
                        debug!("cannot detach a uprobe link: {e}");
                    }
                }
            }
        }

        /// Drains queued ring records as `(ktime_ns, surface_key)` in kernel timestamp order.
        pub(super) fn drain(&mut self, mut on_frame: impl FnMut(u64, u64)) {
            while let Some(item) = self.ring.next() {
                if item.len() < RECORD_SIZE {
                    continue;
                }
                let mut raw = [0u8; RECORD_SIZE];
                raw.copy_from_slice(&item[..RECORD_SIZE]);
                let ktime = u64::from_ne_bytes(raw[0..8].try_into().unwrap());
                let key = u64::from_ne_bytes(raw[8..16].try_into().unwrap());
                on_frame(ktime, key);
            }
        }
    }

    /// Package, uid and pid of the focused app from our own status file.
    pub(super) fn focused_app() -> Option<(String, i32, i32)> {
        let text = fs::read_to_string(crate::STATUS_FILE).ok()?;
        let line = text.lines().find(|line| line.starts_with("focused_app "))?;
        let mut fields = line.split_whitespace();
        fields.next()?; // "focused_app"
        let package = fields.next()?;
        let pid: i32 = fields.next()?.parse().ok()?;
        let uid: i32 = fields.next()?.parse().ok()?;
        if package == "none" || package == "unknown" || pid <= 0 {
            return None;
        }
        Some((package.to_string(), uid, pid))
    }

    /// Live pids for the focused package, sorted by oom_score_adj to capture `:<suffix>` renderers.
    pub(super) fn target_pids(package: &str, uid: i32, focused: i32) -> Vec<i32> {
        let mut procs: Vec<_> = crate::procs::scan_apps()
            .into_iter()
            .filter(|proc_| proc_.uid == uid && proc_.pkg == package)
            .collect();
        procs.sort_by_key(|proc_| (proc_.adj, proc_.pid));

        let mut pids: Vec<i32> = procs.into_iter().take(MAX_PIDS).map(|proc_| proc_.pid).collect();
        if focused > 0 && !pids.contains(&focused) {
            pids.push(focused);
        }
        pids.sort_unstable();
        pids.dedup();
        pids
    }

    /// Older kernels account BPF maps against RLIMIT_MEMLOCK; raise it before loading.
    fn bump_memlock() {
        let unlimited =
            libc::rlimit { rlim_cur: libc::RLIM_INFINITY, rlim_max: libc::RLIM_INFINITY };
        // SAFETY: `unlimited` is a valid rlimit and setrlimit only reads it.
        unsafe {
            libc::setrlimit(libc::RLIMIT_MEMLOCK, &unlimited);
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn object_is_aligned() {
            // aya requires an aligned ELF header; plain include_bytes! only guarantees alignment 1.
            assert_eq!(super::OBJECT.as_ptr() as usize % 32, 0);
        }
    }
}

fn sf_timestats(flag: &str) {
    if let Ok(cflag) = CString::new(flag) {
        let _ = dump_service(c"SurfaceFlinger", &[c"--timestats", &cflag]);
    }
}

/// Reads the active game package from `GAMEINFO_FILE`, mapping `"NULL"` to `None`.
fn read_game_package() -> Option<String> {
    let raw = fs::read_to_string(GAMEINFO_FILE).ok()?;
    let pkg = raw.lines().next()?.split_whitespace().next()?;
    if pkg.eq_ignore_ascii_case("null") {
        None
    } else {
        Some(pkg.to_string())
    }
}

/// Resolves the first SurfaceFlinger layer matching `package`; `None` falls back to global `--latency`.
fn resolve_sf_layer(package: &str) -> Option<String> {
    let text = dump_service(c"SurfaceFlinger", &[c"--list"])?;
    text.lines()
        .map(str::trim)
        .find(|line| line.contains(package) && !line.is_empty())
        .map(str::to_string)
}

fn read_sf_latency(layer: Option<&str>) -> Option<String> {
    match layer {
        Some(l) => {
            let clayer = CString::new(l).ok()?;
            dump_service(c"SurfaceFlinger", &[c"--latency", &clayer])
        }
        None => dump_service(c"SurfaceFlinger", &[c"--latency"]),
    }
}

struct SfTimestats {
    total: u64,
    present: Vec<(u32, u64)>,
}

fn read_sf_timestats() -> Option<SfTimestats> {
    let text = dump_service(c"SurfaceFlinger", &[c"--timestats", c"-dump"])?;
    if text.is_empty() {
        return None;
    }
    let total = text
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix(SF_TOTAL_FRAMES))
        .filter_map(|v| v.trim().parse::<u64>().ok())
        .next()?;
    Some(SfTimestats { total, present: parse_present_hist(&text) })
}

fn publish(fps: i64) -> bool {
    let line = format!("{fps} {}\n", now_ms());
    let ok = crate::state::write_atomic(FPS_FILE, &line);
    if ok {
        crate::state::mirror_to_app_api("current_fps", &line);
    }
    ok
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_acc() -> FrameTime {
        FrameTime::new()
    }

    fn snap_frames(acc: &FrameTime) -> (u64, u64, u64) {
        let g = acc.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.gen_id, g.frames, g.sum_us)
    }

    fn hist_sum(acc: &FrameTime) -> u64 {
        let g = acc.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.hist.iter().sum()
    }

    fn parse_hist(s: &str) -> std::collections::BTreeMap<u32, u64> {
        let mut map = std::collections::BTreeMap::new();
        if s.trim() == "-" {
            return map;
        }
        for part in s.split(',') {
            let mut kv = part.split(':');
            let idx: u32 = kv.next().unwrap().parse().unwrap();
            let count: u64 = kv.next().unwrap().parse().unwrap();
            map.insert(idx, count);
        }
        map
    }

    #[test]
    fn bucket_boundaries() {
        assert_eq!(ft_bucket_of(0), 0);
        assert_eq!(ft_bucket_of(99), 0);
        assert_eq!(ft_bucket_of(100), 1);
        assert_eq!(ft_bucket_of(199), 1);
        assert_eq!(ft_bucket_of(200), 2);
        assert_eq!(ft_bucket_of(499_999), 4999);
        assert_eq!(ft_bucket_of(500_000), FT_OVERFLOW_IDX);
        assert_eq!(ft_bucket_of(u64::MAX), FT_OVERFLOW_IDX);
        // 120 Hz -> idx 83 (8300 us), 60 Hz -> idx 166 (16600 us).
        assert_eq!(ft_bucket_of(8_333), 83);
        assert_eq!(ft_bucket_of(16_667), 166);
    }

    #[test]
    fn overflow_and_zero() {
        let acc = new_acc();
        acc.add_interval_us(0);
        acc.add_interval_us(500_000);
        acc.add_interval_us(600_000);
        let g = acc.inner.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(g.hist[0], 1);
        assert_eq!(g.hist[FT_OVERFLOW_IDX], 2);
        assert_eq!(g.sum_us, 1_100_000);
        assert_eq!(g.frames, 3);
        assert_eq!(g.hist.iter().sum::<u64>(), g.frames);
    }

    #[test]
    fn sparse_serialization_ascending_and_dash() {
        let mut hist = [0u64; FT_HIST_LEN];
        assert_eq!(ft_serialize_hist(&hist), "-");
        hist[166] = 5;
        hist[83] = 2;
        hist[FT_OVERFLOW_IDX] = 1;
        assert_eq!(ft_serialize_hist(&hist), "83:2,166:5,5000:1");
    }

    #[test]
    fn serialization_round_trip() {
        let mut hist = [0u64; FT_HIST_LEN];
        hist[1] = 7;
        hist[83] = 42;
        hist[FT_OVERFLOW_IDX] = 3;
        let back = parse_hist(&ft_serialize_hist(&hist));
        assert_eq!(back.len(), 3);
        assert_eq!(back[&1], 7);
        assert_eq!(back[&83], 42);
        assert_eq!(back[&5000], 3);
        assert!(parse_hist("-").is_empty());
    }

    #[test]
    fn line_contract_and_invariant() {
        let mut hist = [0u64; FT_HIST_LEN];
        hist[83] = 4;
        let line = ft_format_line(1_700_000_009_000, 77, "uprobe", 4, 4 * 8_333, &hist);
        assert_eq!(line, "1700000009000 77 uprobe 4 33332 83:4\n");
        let acc = new_acc();
        for us in [0u64, 100, 8_333, 16_667, 499_999, 500_000, 999_999] {
            acc.add_interval_us(us);
        }
        let (_, frames, _) = snap_frames(&acc);
        assert_eq!(frames, hist_sum(&acc));
    }

    #[test]
    fn gen_bump_resets_everything_without_writing() {
        // File write in begin_source is best-effort and ignored under host tests.
        let acc = new_acc();
        acc.add_interval_us(8_333);
        let (gen0, frames0, _) = snap_frames(&acc);
        assert_eq!(frames0, 1);
        acc.begin_source("sf", "test");
        let (gen1, frames1, sum1) = snap_frames(&acc);
        assert_eq!(gen1, gen0 + 1, "gen must be monotonic");
        assert_eq!((frames1, sum1), (0, 0));
        assert_eq!(hist_sum(&acc), 0);
        acc.begin_source("uprobe", "test");
        let (gen2, _, _) = snap_frames(&acc);
        assert_eq!(gen2, gen1 + 1);
    }

    #[test]
    fn sf_parser_sentinels_and_header() {
        let good = "100 0 0 0 0 8000 0 0";
        let out = format!(
            "Timestamp ... header line\n{good}\n0 0 0 0 0 0 0 0\n0 0 0 0 0 9223372036854775807 0 0\nnon-numeric header\n12345 0 0\n"
        );
        // Only first row has a usable actualPresentTime (col 5 == 8000).
        assert_eq!(parse_sf_latency(&out), vec![8000]);
    }

    #[test]
    fn sf_parser_empty_output() {
        assert!(parse_sf_latency("").is_empty());
        assert!(parse_sf_latency("Permission Denial: can't dump\n").is_empty());
    }

    #[test]
    fn sf_reducer_dedup_across_polls() {
        let acc = new_acc();
        let mut lat = SfLatReducer::new();
        lat.ingest(&[1_000_000, 2_000_000, 3_000_000], &acc);
        let (_, frames0, _) = snap_frames(&acc);
        assert_eq!(frames0, 0);
        lat.ingest(&[2_000_000, 3_000_000, 4_000_000], &acc);
        let (_, frames1, sum1) = snap_frames(&acc);
        assert_eq!(frames1, 1);
        assert_eq!(sum1, 1_000);
    }

    #[test]
    fn sf_reducer_fully_new_window_drops_bridge() {
        let acc = new_acc();
        let mut lat = SfLatReducer::new();
        lat.ingest(&[1_000_000, 2_000_000], &acc);
        lat.ingest(&[10_000_000, 11_000_000], &acc);
        let (_, frames, sum) = snap_frames(&acc);
        assert_eq!(frames, 1);
        assert_eq!(sum, 1_000, "must not bridge 2M -> 10M");
    }

    #[test]
    fn uprobe_tracker_busy_stream_and_intervals() {
        let mut t = StreamTracker::new();
        for i in 0..5 {
            assert!(t.on_event(1_000_000 + i * 16_700_000, 0xA).is_none());
        }
        for i in 0..2 {
            assert!(t.on_event(1_000_000 + i * 16_700_000, 0xB).is_none());
        }
        // First window has no active stream yet, so close_window returns 0 and selects 0xA.
        let fps_frames = t.close_window();
        assert_eq!(fps_frames, 0);
        let us1 = t.on_event(1_000_000 + 100 * 16_700_000, 0xA);
        assert!(us1.is_none(), "first frame of (re)selected stream = no interval");
        let us2 = t.on_event(1_000_000 + 101 * 16_700_000, 0xA);
        assert_eq!(us2, Some(16_700));
        assert!(t.on_event(1_000_000 + 101 * 16_700_000 + 1_000, 0xB).is_none());
        assert_eq!(t.window_frames, 2);
    }

    #[test]
    fn uprobe_tracker_reset_on_pid_or_stream_change() {
        let mut t = StreamTracker::new();
        t.active = Some(0xA);
        t.on_event(10_000_000, 0xA);
        assert_eq!(t.on_event(20_000_000, 0xA), Some(10_000));
        t.reset();
        assert!(t.on_event(30_000_000, 0xA).is_none());
        assert!(t.on_event(30_000_000 + 16_700_000, 0xB).is_none(), "inactive stream");
        // Collapse < 1 ms duplicates on one stream.
        let mut t2 = StreamTracker::new();
        t2.active = Some(0xA);
        t2.on_event(1_000_000, 0xA);
        t2.on_event(1_000_500, 0xA);
        assert_eq!(t2.window_frames, 1, "collapsed duplicate must not count");
        // ANativeWindow* (Surface* + 0x10) vs Surface* collapse into one stream (64-bit).
        let mut t3 = StreamTracker::new();
        let surf_ptr = 0x7000_1234_5000u64;
        let anw_ptr = surf_ptr + 0x10;
        t3.active = Some(anw_ptr);
        t3.on_event(10_000_000, anw_ptr);
        t3.on_event(10_005_000, surf_ptr);
        assert_eq!(t3.window_frames, 1, "Surface* and ANativeWindow* must unify");
        assert_eq!(t3.on_event(21_111_000, surf_ptr), Some(11_111));
        assert_eq!(t3.window_frames, 2);
        // ANativeWindow* (Surface* + 0x08) vs Surface* collapse into one stream (32-bit).
        let mut t4 = StreamTracker::new();
        let surf32 = 0xd234_5000u64;
        let anw32 = surf32 + 0x08;
        t4.active = Some(anw32);
        t4.on_event(10_000_000, anw32);
        t4.on_event(10_005_000, surf32);
        assert_eq!(t4.window_frames, 1, "32-bit Surface* and ANativeWindow* must unify");
        assert_eq!(t4.on_event(26_667_000, surf32), Some(16_667));
        assert_eq!(t4.window_frames, 2);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn parse_libgui_path_from_proc_maps() {
        let maps_32 = "\
f1000000-f1010000 r--p 00000000 fd:00 123 /system/lib/libgui.so (deleted)\n\
f2000000-f2010000 r-xp 00010000 fd:00 456 /system/lib/libgui.so\n";
        assert_eq!(
            uprobe::parse_libgui_from_maps(maps_32).as_deref(),
            Some("/system/lib/libgui.so")
        );
        let maps_64 = "7a00000000-7a00080000 r-xp 00020000 fd:00 789 /system/lib64/libgui.so\n";
        assert_eq!(
            uprobe::parse_libgui_from_maps(maps_64).as_deref(),
            Some("/system/lib64/libgui.so")
        );
        assert_eq!(uprobe::parse_libgui_from_maps("7a0000-7a1000 rw-p 00000000 00:00 0 [anon]\n"), None);
    }

    #[test]
    fn format_none_line() {
        let hist = [0u64; FT_HIST_LEN];
        let line = ft_format_line(1_700_000_009_000, 9, "none", 0, 0, &hist);
        assert_eq!(line, "1700000009000 9 none 0 0 -\n");
    }

    #[test]
    fn fallback_order_uprobe_sf_windowmanager() {
        let first = Method::first_auto();
        assert_eq!(first, Method::Uprobe, "64-bit builds try uprobe first");
        assert_eq!(Method::Uprobe.next_auto(), Method::SurfaceFlinger);
        assert_eq!(Method::SurfaceFlinger.next_auto(), Method::WindowManager);
        assert_eq!(Method::WindowManager.next_auto(), Method::Uprobe);
    }

    #[test]
    fn present_hist_parsing() {
        let dump = "SurfaceFlinger TimeStats:\nstatsStart = 1794225493\ntotalFrames = 335560\npresentToPresent histogram is as below:\n0ms=0 1ms=0 8ms=284387 16ms=26853 33ms=9640 500ms=934 1000ms=499\naverageFrameDuration = 3.470 ms\n";
        let hist = parse_present_hist(dump);
        assert_eq!(hist.len(), 7);
        assert_eq!(hist[0], (0, 0));
        assert_eq!(hist[2], (8, 284387));
        assert_eq!(hist[4], (33, 9640));
        assert_eq!(hist[6], (1000, 499));
        assert!(parse_present_hist("no histogram here").is_empty());
    }

    #[test]
    fn hist_differ_emits_deltas_only() {
        let acc = new_acc();
        let mut d = SfHistDiffer::new();
        d.ingest(&[(8, 10), (16, 2)], &acc);
        assert_eq!(snap_frames(&acc).1, 0);
        d.ingest(&[(8, 13), (16, 3)], &acc);
        let (_, frames, sum) = snap_frames(&acc);
        assert_eq!(frames, 4);
        // 8ms -> bucket 85 (8500us), 16ms -> 165 (16500us).
        assert_eq!(sum, 3 * 8_500 + 16_500);
        assert_eq!(hist_sum(&acc), 4);
    }

    #[test]
    fn hist_differ_rebases_on_reset() {
        let acc = new_acc();
        let mut d = SfHistDiffer::new();
        d.ingest(&[(8, 10)], &acc);
        d.ingest(&[(8, 12)], &acc);
        assert_eq!(snap_frames(&acc).1, 2);
        d.ingest(&[(8, 3)], &acc);
        assert_eq!(snap_frames(&acc).1, 2);
        d.ingest(&[(8, 5)], &acc);
        assert_eq!(snap_frames(&acc).1, 4);
    }

    #[test]
    fn publish_gap_threshold_and_cooldown() {
        let acc = new_acc();
        let mut g = acc.inner.lock().unwrap_or_else(|e| e.into_inner());
        let t0 = Instant::now();
        g.last_publish = Some(t0);
        assert_eq!(note_publish(&mut g, t0 + Duration::from_millis(800)), None);
        let t1 = t0 + Duration::from_millis(800);
        assert_eq!(
            note_publish(&mut g, t1 + Duration::from_secs(5)),
            Some(5000)
        );
        let t2 = t1 + Duration::from_secs(5);
        assert_eq!(note_publish(&mut g, t2 + Duration::from_secs(5)), None);
        let t3 = t2 + Duration::from_secs(5);
        assert_eq!(
            note_publish(&mut g, t3 + PUBLISH_GAP_WARN_COOLDOWN),
            Some(PUBLISH_GAP_WARN_COOLDOWN.as_millis())
        );
    }
}
