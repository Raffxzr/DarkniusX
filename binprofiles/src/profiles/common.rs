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

//! Shared profile execution helpers. `performance`, `balanced`, and `eco` follow the same write order so only values differ (`initialize` runs once at boot).
//! `eas/enable` stays per-chipset (only MediaTek safely forces it), and `drop_caches` runs last so cache eviction does not stall earlier writes.

use crate::utils::*;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
pub enum CpuFreqMode {
    /// Every cluster pinned to its maximum frequency (performance).
    MaxAvailable,
    /// Follows the `freqoffset` limiter plus the per-profile min freq rule (balanced/eco).
    Normal,
}

/// Write CPU frequencies through the PPM path (MediaTek) or plain sysfs.
pub fn apply_cpu_freq(mode: CpuFreqMode) {
    let has_ppm = Path::new("/proc/ppm").exists();

    match (mode, has_ppm) {
        (CpuFreqMode::MaxAvailable, true) => setgamefreqppm(),
        (CpuFreqMode::MaxAvailable, false) => setgamefreq(),
        (CpuFreqMode::Normal, true) => setfreqppm(),
        (CpuFreqMode::Normal, false) => setfreq(),
    }
}

#[derive(Clone, Copy)]
pub struct BlockIoTweaks {
    pub read_ahead_kb: &'static str,
    pub nr_requests: &'static str,
}

/// Shared tweak values applied by [`apply_common_tweaks`] in field order.
pub struct CommonTweaks {
    /// `/proc/sys/vm/vfs_cache_pressure`
    pub vfs_cache_pressure: &'static str,
    /// `/proc/sys/vm/drop_caches`, applied via [`apply_drop_caches`] after the chipset step.
    pub drop_caches: Option<&'static str>,
    /// `/sys/module/workqueue/parameters/power_efficient`
    pub power_efficient: &'static str,
    /// `/dev/stune/top-app/schedtune.boost`
    pub stune_boost: &'static str,
    /// `/dev/stune/top-app/schedtune.sched_boost_enabled`
    pub stune_boost_enabled: &'static str,
    /// `/dev/stune/top-app/schedtune.prefer_idle`
    pub stune_prefer_idle: &'static str,
    /// `/dev/cpuctl/top-app/cpu.uclamp.min`
    pub uclamp_top_min: &'static str,
    /// `/dev/cpuctl/top-app/cpu.uclamp.latency_sensitive`
    pub uclamp_top_latency_sensitive: &'static str,
    /// `/dev/cpuctl/foreground/cpu.uclamp.min`
    pub uclamp_fg_min: &'static str,
    /// `/dev/cpuctl/{background,system-background}/cpu.uclamp.max`
    pub uclamp_bg_max: &'static str,
    /// When `true`, restrict background cpusets to the LITTLE cluster (`policy0/related_cpus`);
    /// when `false`, restore all present CPUs.
    pub restrict_bg_cpuset: bool,
    /// `/sys/module/battery_saver/parameters/enabled`, numeric form (`0`/`1`)
    pub battery_saver: &'static str,
    /// The same value in boolean form (`N`/`Y`) for non-numeric nodes.
    pub battery_saver_bool: &'static str,
    /// `/proc/sys/kernel/split_lock_mitigate`
    pub split_lock_mitigate: &'static str,
    /// `/sys/kernel/debug/sched_features`, written in order.
    pub sched_features: &'static [&'static str],
    pub block_io: Option<BlockIoTweaks>,
}

pub fn apply_common_tweaks(tweaks: &CommonTweaks) {
    write_lock(tweaks.vfs_cache_pressure, "/proc/sys/vm/vfs_cache_pressure");

    write_lock(tweaks.power_efficient, "/sys/module/workqueue/parameters/power_efficient");

    // Boost top-app only; boosting background groups wastes thermal headroom
    // for no foreground latency gain.
    let top_app = "/dev/stune/top-app";
    if Path::new(top_app).is_dir() {
        write_lock(tweaks.stune_boost, &format!("{}/schedtune.boost", top_app));
        write_lock(tweaks.stune_boost_enabled, &format!("{}/schedtune.sched_boost_enabled", top_app));
        write_lock(tweaks.stune_prefer_idle, &format!("{}/schedtune.prefer_idle", top_app));
    }

    // uclamp (GKI replacement for schedtune).
    let cpuctl_top = "/dev/cpuctl/top-app";
    if Path::new(cpuctl_top).is_dir() {
        write_lock(tweaks.uclamp_top_min, &format!("{}/cpu.uclamp.min", cpuctl_top));
        write_lock("max", &format!("{}/cpu.uclamp.max", cpuctl_top));
        write_lock(
            tweaks.uclamp_top_latency_sensitive,
            &format!("{}/cpu.uclamp.latency_sensitive", cpuctl_top),
        );
    }
    let cpuctl_fg = "/dev/cpuctl/foreground";
    if Path::new(cpuctl_fg).is_dir() {
        write_lock(tweaks.uclamp_fg_min, &format!("{}/cpu.uclamp.min", cpuctl_fg));
        write_lock("max", &format!("{}/cpu.uclamp.max", cpuctl_fg));
        write_lock("0", &format!("{}/cpu.uclamp.latency_sensitive", cpuctl_fg));
    }
    for group in &["background", "system-background"] {
        let dir = format!("/dev/cpuctl/{}", group);
        if Path::new(&dir).is_dir() {
            write_lock("0", &format!("{}/cpu.uclamp.min", dir));
            write_lock(tweaks.uclamp_bg_max, &format!("{}/cpu.uclamp.max", dir));
            write_lock("0", &format!("{}/cpu.uclamp.latency_sensitive", dir));
        }
    }

    // Isolate background tasks to the LITTLE cluster when restricted so they do
    // not steal big/prime core cycles or wake high-power clusters.
    let (all_cpus, little_cpus) = resolve_cpuset_masks();
    let bg_cpus = if tweaks.restrict_bg_cpuset { &little_cpus } else { &all_cpus };
    for group in &["top-app", "foreground"] {
        let path = format!("/dev/cpuset/{}/cpus", group);
        if Path::new(&path).exists() {
            if tweaks.restrict_bg_cpuset {
                write_lock(&all_cpus, &path);
            } else {
                write_unlock(&all_cpus, &path);
            }
        }
    }
    for group in &["background", "system-background"] {
        let path = format!("/dev/cpuset/{}/cpus", group);
        if Path::new(&path).exists() {
            if tweaks.restrict_bg_cpuset {
                write_lock(bg_cpus, &path);
            } else {
                write_unlock(bg_cpus, &path);
            }
        }
    }

    // Legacy battery_saver nodes expect Y/N; newer ones expect 1/0.
    let bs_path = "/sys/module/battery_saver/parameters/enabled";
    if Path::new(bs_path).exists() {
        let content = fs::read_to_string(bs_path).unwrap_or_default();
        if content.chars().any(|c: char| c.is_ascii_digit()) {
            write_lock(tweaks.battery_saver, bs_path);
        } else {
            write_lock(tweaks.battery_saver_bool, bs_path);
        }
    }

    write_lock(tweaks.split_lock_mitigate, "/proc/sys/kernel/split_lock_mitigate");

    let sched_feat = "/sys/kernel/debug/sched_features";
    if Path::new(sched_feat).exists() {
        for feature in tweaks.sched_features {
            write_lock(feature, sched_feat);
        }
    }

    if let Some(block_io) = tweaks.block_io {
        let read_ahead_kb = block_io.read_ahead_kb;
        let nr_requests = block_io.nr_requests;

        // Scoped rather than detached: the process exits when the profile
        // returns, so a detached worker would be killed before its writes land.
        std::thread::scope(|scope| {
            scope.spawn(move || {
                if let Ok(paths) = glob::glob("/sys/block/*") {
                    for path in paths.flatten() {
                        if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                            if file_name == "mmcblk0" || file_name == "mmcblk1" || file_name.starts_with("sd") {
                                if let Some(p_str) = path.to_str() {
                                    write_lock(read_ahead_kb, &format!("{}/queue/read_ahead_kb", p_str));
                                    write_lock(nr_requests, &format!("{}/queue/nr_requests", p_str));
                                }
                            }
                        }
                    }
                }
            });
        });
    }
}

/// Tune Oppo/Oplus/Realme touch panel latency knobs.
/// `gaming = true` enables game mode and drops limits; `false` restores stock limits.
pub fn apply_touchpanel(gaming: bool) {
    let path = "/proc/touchpanel";
    if !Path::new(path).exists() {
        return;
    }

    let (switch, limit, direction) = if gaming { ("1", "0", "1") } else { ("0", "1", "0") };

    write_lock(switch, &format!("{}/game_switch_enable", path));
    write_lock(limit, &format!("{}/oplus_tp_limit_enable", path));
    write_lock(limit, &format!("{}/oppo_tp_limit_enable", path));
    write_lock(direction, &format!("{}/oplus_tp_direction", path));
    write_lock(direction, &format!("{}/oppo_tp_direction", path));
}

/// Drop the page cache as the final profile write.
/// Running it earlier stalls subsequent GPU/DRAM/thermal writes while the kernel walks the LRU.
pub fn apply_drop_caches(value: Option<&str>) {
    if let Some(value) = value {
        write_lock(value, "/proc/sys/vm/drop_caches");
    }
}

pub fn clear_background_apps_if_enabled() {
    if get_clearapps() {
        clear_background_apps();
    }
}

/// Return `(all_cpus, little_cpus)` in kernel cpulist format (e.g. `("0-7", "0-3")`).
/// Falls back to `"0-7"` and `"0-3"` when sysfs nodes are unreadable.
fn resolve_cpuset_masks() -> (String, String) {
    let all_cpus = fs::read_to_string("/sys/devices/system/cpu/present")
        .or_else(|_| fs::read_to_string("/sys/devices/system/cpu/possible"))
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0-7".to_string());

    let little_cpus = fs::read_to_string("/sys/devices/system/cpu/cpufreq/policy0/related_cpus")
        .ok()
        .and_then(|raw| {
            let mut ids: Vec<u32> = raw
                .split_whitespace()
                .filter_map(|tok| tok.parse::<u32>().ok())
                .collect();
            ids.sort_unstable();
            ids.dedup();
            match (ids.first(), ids.last()) {
                (Some(&first), Some(_)) if ids.len() == 1 => Some(first.to_string()),
                (Some(&first), Some(&last)) if (last - first + 1) as usize == ids.len() => {
                    Some(format!("{}-{}", first, last))
                }
                (Some(_), Some(_)) => Some(
                    ids.iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                ),
                _ => None,
            }
        })
        .unwrap_or_else(|| "0-3".to_string());

    (all_cpus, little_cpus)
}
