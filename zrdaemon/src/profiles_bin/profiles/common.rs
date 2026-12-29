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

//! Standard execution taxonomy shared by every profile.
//!
//! `performance`, `balanced` and `eco` must follow the exact same step order,
//! so the only difference between profiles is the *values*, not the *order*.
//! Only `initialize` sits outside this taxonomy: it is a separate phase
//! (runs once at boot).
//!
//! The required order:
//!
//! 1. Guard `persist.sys.darkniusx.disabletweak`
//! 2. Resolve CPU governor, I/O scheduler and Mali GPU from each profile's props
//! 3. [`apply_custom_governor_io`]
//! 4. [`apply_cpu_freq`]
//! 5. Log frequency mode
//! 6. [`apply_common_tweaks`] — VM → workqueue → stune → uclamp → cpuset →
//!    battery saver → split lock → sched features → block I/O, then [`apply_touchpanel`]
//! 7. Clear background apps (optional, performance only)
//! 8. Chipset-specific tweaks (EAS lives here, per SoC)
//! 9. [`apply_drop_caches`] — always the last write of the profile
//! 10. Log "… profile applied"
//!
//! `eas/enable` is *not* shared: only MediaTek exposes it in a way that is safe
//! to force, so each chipset module owns that node.

use crate::profiles_bin::utils::*;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

/// Boot-time snapshot of `/dev/cpuctl/*/{cpu.shares,cpu.weight}` captured once
/// before Performance elevates game CFS shares, so Balanced restores stock values.
static INITIAL_CGROUP_SHARES: OnceLock<Vec<(String, String)>> = OnceLock::new();

/// CPU frequency target for the profile.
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

/// Block I/O queue settings (only performance & balanced tune this).
#[derive(Clone, Copy)]
pub struct BlockIoTweaks {
    pub read_ahead_kb: &'static str,
    pub nr_requests: &'static str,
}

/// Shared tweak values across profiles. The fields are documented in the same
/// order they are applied, so adding a profile = filling in this struct.
pub struct CommonTweaks {
    /// `/proc/sys/vm/vfs_cache_pressure`
    pub vfs_cache_pressure: &'static str,
    /// `/proc/sys/vm/drop_caches` — only performance touches this node. Applied
    /// through [`apply_drop_caches`] after the chipset step, never here.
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
    /// `/dev/cpuctl/foreground/cpu.uclamp.max`
    pub uclamp_fg_max: &'static str,
    /// `/dev/cpuctl/{background,system-background}/cpu.uclamp.max`
    pub uclamp_bg_max: &'static str,
    /// Whether `stune` and `cpuctl` (`uclamp`) nodes are locked `0444`.
    /// Must be `false` in Balanced so PowerHAL / SurfaceFlinger can apply
    /// UI interaction boosts cleanly.
    pub lock_sched_groups: bool,
    /// Restrict `/dev/cpuset/{background,system-background}/cpus` to the
    /// LITTLE cluster (`policy0/related_cpus`) when `true` (performance & eco),
    /// or restore them to all present CPUs when `false` (balanced).
    pub restrict_bg_cpuset: bool,
    /// Enable 100% CPU contention guard (Performance): boost `top-app` CFS
    /// shares/weight, throttle `background` shares/weight, and tighten the
    /// background cpuset to a 2-core LITTLE subset when LITTLE has >2 cores.
    pub cpu_contention_guard: bool,
    /// `/sys/module/battery_saver/parameters/enabled`, numeric form (`0`/`1`)
    pub battery_saver: &'static str,
    /// The same value in boolean form (`N`/`Y`) for non-numeric nodes.
    pub battery_saver_bool: &'static str,
    /// `/proc/sys/kernel/split_lock_mitigate`
    pub split_lock_mitigate: &'static str,
    /// `/sys/kernel/debug/sched_features`, written in order.
    pub sched_features: &'static [&'static str],
    /// Block I/O queue (read ahead + nr_requests), `None` when not tuned.
    pub block_io: Option<BlockIoTweaks>,
}

/// Apply the shared tweaks in taxonomy order (step 6).
pub fn apply_common_tweaks(tweaks: &CommonTweaks) {
    // VM
    write_lock(tweaks.vfs_cache_pressure, "/proc/sys/vm/vfs_cache_pressure");

    // Workqueue
    write_lock(tweaks.power_efficient, "/sys/module/workqueue/parameters/power_efficient");

    // schedtune: top-app only. Boosting every group gives background work the
    // same capacity as the game and costs thermal headroom for no latency gain,
    // so only the foreground group is touched (same shape as Encore).
    let lock_sg = tweaks.lock_sched_groups;
    let top_app = "/dev/stune/top-app";
    if Path::new(top_app).is_dir() {
        write_unlock_core(tweaks.stune_boost, &format!("{}/schedtune.boost", top_app), lock_sg);
        write_unlock_core(
            tweaks.stune_boost_enabled,
            &format!("{}/schedtune.sched_boost_enabled", top_app),
            lock_sg,
        );
        write_unlock_core(
            tweaks.stune_prefer_idle,
            &format!("{}/schedtune.prefer_idle", top_app),
            lock_sg,
        );
    }

    // uclamp (modern GKI replacement for schedtune, adopted from Uperf unify_sched
    // and adapted per-profile): top-app gets latency_sensitive and min boost in
    // Performance, while background groups are capped in Eco/Performance.
    let cpuctl_top = "/dev/cpuctl/top-app";
    if Path::new(cpuctl_top).is_dir() {
        write_unlock_core(
            tweaks.uclamp_top_min,
            &format!("{}/cpu.uclamp.min", cpuctl_top),
            lock_sg,
        );
        write_unlock_core("max", &format!("{}/cpu.uclamp.max", cpuctl_top), lock_sg);
        write_unlock_core(
            tweaks.uclamp_top_latency_sensitive,
            &format!("{}/cpu.uclamp.latency_sensitive", cpuctl_top),
            lock_sg,
        );
    }
    let cpuctl_fg = "/dev/cpuctl/foreground";
    if Path::new(cpuctl_fg).is_dir() {
        write_unlock_core(
            tweaks.uclamp_fg_min,
            &format!("{}/cpu.uclamp.min", cpuctl_fg),
            lock_sg,
        );
        write_unlock_core(
            tweaks.uclamp_fg_max,
            &format!("{}/cpu.uclamp.max", cpuctl_fg),
            lock_sg,
        );
        write_unlock_core("0", &format!("{}/cpu.uclamp.latency_sensitive", cpuctl_fg), lock_sg);
    }
    for group in &["background", "system-background"] {
        let dir = format!("/dev/cpuctl/{}", group);
        if Path::new(&dir).is_dir() {
            write_unlock_core("0", &format!("{}/cpu.uclamp.min", dir), lock_sg);
            write_unlock_core(tweaks.uclamp_bg_max, &format!("{}/cpu.uclamp.max", dir), lock_sg);
            write_unlock_core("0", &format!("{}/cpu.uclamp.latency_sensitive", dir), lock_sg);
        }
    }

    // CFS CPU shares / weight contention guard: under 100% CPU saturation,
    // uclamp steers frequency/placement while cpu.shares/cpu.weight decides
    // actual scheduler time-slice allocation between cgroups.
    apply_cgroup_cfs_shares(tweaks.cpu_contention_guard, lock_sg);

    // cpuset cluster masking (adopted from Uperf): isolate background and
    // system-background tasks to a tight 2-core LITTLE subset in Performance
    // (freeing remaining LITTLE + BIG/Prime cores for the game), the full
    // LITTLE cluster in Eco, and restore all present CPUs in Balanced.
    let (all_cpus, little_ids) = resolve_cpuset_masks();
    let bg_cpus = if tweaks.restrict_bg_cpuset {
        compute_bg_cpuset_subset(&little_ids, tweaks.cpu_contention_guard)
            .unwrap_or_else(|| "0-1".to_string())
    } else {
        all_cpus.clone()
    };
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
                write_lock(&bg_cpus, &path);
            } else {
                write_unlock(&bg_cpus, &path);
            }
        }
    }

    // Battery saver module (legacy nodes use Y/N, newer nodes use 1/0)
    let bs_path = "/sys/module/battery_saver/parameters/enabled";
    if Path::new(bs_path).exists() {
        let content = fs::read_to_string(bs_path).unwrap_or_default();
        if content.chars().any(|c: char| c.is_ascii_digit()) {
            write_lock(tweaks.battery_saver, bs_path);
        } else {
            write_lock(tweaks.battery_saver_bool, bs_path);
        }
    }

    // Kernel scheduler flags
    write_lock(tweaks.split_lock_mitigate, "/proc/sys/kernel/split_lock_mitigate");

    let sched_feat = "/sys/kernel/debug/sched_features";
    if Path::new(sched_feat).exists() {
        for feature in tweaks.sched_features {
            write_lock(feature, sched_feat);
        }
    }

    // Queue block I/O
    if let Some(block_io) = tweaks.block_io {
        let read_ahead_kb = block_io.read_ahead_kb;
        let nr_requests = block_io.nr_requests;

        // Scoped on purpose: the profiler process exits as soon as the profile
        // returns, so a detached thread is killed mid-scan and the writes are
        // lost. Scoping still keeps the glob off the main path but guarantees
        // the worker finishes before the process goes away.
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

/// Oppo/Oplus/Realme touch panel latency knobs (step 6.5).
///
/// `gaming = true` lowers the touch latency limits and enables the game switch;
/// `false` restores the stock behaviour when the profile is left.
pub fn apply_touchpanel(gaming: bool) {
    let path = "/proc/touchpanel";
    if !Path::new(path).exists() {
        return;
    }

    let (switch, limit, direction) = if gaming { ("1", "0", "1") } else { ("0", "1", "0") };

    write_unlock_core(switch, &format!("{}/game_switch_enable", path), gaming);
    write_unlock_core(limit, &format!("{}/oplus_tp_limit_enable", path), gaming);
    write_unlock_core(limit, &format!("{}/oppo_tp_limit_enable", path), gaming);
    write_unlock_core(direction, &format!("{}/oplus_tp_direction", path), gaming);
    write_unlock_core(direction, &format!("{}/oppo_tp_direction", path), gaming);
}

/// Step 9: drop the page cache, once nothing else is left to write.
///
/// `drop_caches` stalls every I/O while the kernel walks the LRU, so running it
/// in the middle of a profile makes the GPU/DRAM/thermal writes that follow land
/// on a busy kernel. It is the last write on purpose.
pub fn apply_drop_caches(value: Option<&str>) {
    if let Some(value) = value {
        write_lock(value, "/proc/sys/vm/drop_caches");
    }
}

/// Step 7: force-stop background apps when the user enables `clearbg`.
pub fn clear_background_apps_if_enabled() {
    if get_clearapps() {
        clear_background_apps();
    }
}

/// Resolve `(all_cpus, little_core_ids)` where `all_cpus` is in kernel cpulist
/// format (e.g. `"0-7"`) and `little_core_ids` is the sorted unique list of
/// LITTLE cluster CPU IDs from `policy0/related_cpus`.
fn resolve_cpuset_masks() -> (String, Vec<u32>) {
    let all_cpus = fs::read_to_string("/sys/devices/system/cpu/present")
        .or_else(|_| fs::read_to_string("/sys/devices/system/cpu/possible"))
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0-7".to_string());

    let little_ids = fs::read_to_string("/sys/devices/system/cpu/cpufreq/policy0/related_cpus")
        .ok()
        .map(|raw| parse_cpu_ids(&raw))
        .filter(|ids| !ids.is_empty())
        .unwrap_or_else(|| vec![0, 1, 2, 3]);

    (all_cpus, little_ids)
}

/// Parse space-, comma-, or range-separated CPU IDs (e.g. `"0 1 2 3"` or `"0-5"`).
pub fn parse_cpu_ids(raw: &str) -> Vec<u32> {
    let mut ids = Vec::new();
    for token in raw.split(|c: char| c.is_whitespace() || c == ',') {
        let tok = token.trim();
        if tok.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = tok.split_once('-') {
            if let (Ok(start), Ok(end)) = (start_s.trim().parse::<u32>(), end_s.trim().parse::<u32>()) {
                if start <= end && (end - start) <= 128 {
                    ids.extend(start..=end);
                }
            }
        } else if let Ok(id) = tok.parse::<u32>() {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Format sorted CPU IDs into compact Linux cpulist notation (`"0"`, `"0-3"`, or `"0,2,4"`).
pub fn format_cpu_list(ids: &[u32]) -> Option<String> {
    let (&first, &last) = (ids.first()?, ids.last()?);
    if ids.len() == 1 {
        Some(first.to_string())
    } else if (last - first + 1) as usize == ids.len() {
        Some(format!("{}-{}", first, last))
    } else {
        Some(
            ids.iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(","),
        )
    }
}

/// Compute the background cpuset string from LITTLE cluster core IDs.
/// When `tight` is true (Performance contention guard) and the LITTLE cluster
/// has more than 2 cores (e.g. 6+2 or 4+4), caps background tasks to the first
/// 2 LITTLE cores so the remaining LITTLE + BIG/Prime cores stay uncontested.
pub fn compute_bg_cpuset_subset(little_ids: &[u32], tight: bool) -> Option<String> {
    if little_ids.is_empty() {
        return None;
    }
    if tight && little_ids.len() > 2 {
        format_cpu_list(&little_ids[..2])
    } else {
        format_cpu_list(little_ids)
    }
}

/// Return target `(cpu.shares, cpu.weight)` values for each cgroup during Performance.
pub fn perf_cgroup_share_targets(group: &str) -> Option<(&'static str, &'static str)> {
    match group {
        "top-app" => Some(("20480", "10000")),
        "foreground" => Some(("4096", "800")),
        "background" | "system-background" => Some(("128", "20")),
        _ => None,
    }
}

fn snapshot_cgroup_shares() {
    INITIAL_CGROUP_SHARES.get_or_init(|| {
        let mut entries = Vec::new();
        for group in &["top-app", "foreground", "background", "system-background"] {
            for knob in &["cpu.shares", "cpu.weight"] {
                let path = format!("/dev/cpuctl/{}/{}", group, knob);
                if let Ok(raw) = fs::read_to_string(&path) {
                    let trimmed = raw.trim();
                    if !trimmed.is_empty() {
                        entries.push((path, trimmed.to_string()));
                    }
                }
            }
        }
        entries
    });
}

fn apply_cgroup_cfs_shares(enable_guard: bool, lock: bool) {
    snapshot_cgroup_shares();
    if enable_guard {
        for group in &["top-app", "foreground", "background", "system-background"] {
            let Some((shares, weight)) = perf_cgroup_share_targets(group) else {
                continue;
            };
            let shares_path = format!("/dev/cpuctl/{}/cpu.shares", group);
            if Path::new(&shares_path).exists() {
                write_unlock_core(shares, &shares_path, lock);
            }
            let weight_path = format!("/dev/cpuctl/{}/cpu.weight", group);
            if Path::new(&weight_path).exists() {
                write_unlock_core(weight, &weight_path, lock);
            }
        }
    } else if let Some(entries) = INITIAL_CGROUP_SHARES.get() {
        for (path, val) in entries {
            write_unlock(val, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cpu_ids_handles_spaces_ranges_and_commas() {
        assert_eq!(parse_cpu_ids("0 1 2 3 4 5"), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(parse_cpu_ids("0-3"), vec![0, 1, 2, 3]);
        assert_eq!(parse_cpu_ids("0,2,4,2"), vec![0, 2, 4]);
        assert!(parse_cpu_ids("").is_empty());
    }

    #[test]
    fn compute_bg_cpuset_subset_protects_2_core_minimum_and_tightens_large_little_clusters() {
        // 6+2 SoC (e.g. Helio G99 / MT6789): policy0 = 0-5
        let six_little = vec![0, 1, 2, 3, 4, 5];
        assert_eq!(compute_bg_cpuset_subset(&six_little, true).as_deref(), Some("0-1"));
        assert_eq!(compute_bg_cpuset_subset(&six_little, false).as_deref(), Some("0-5"));

        // 4+4 / 4+3+1 SoC: policy0 = 0-3
        let four_little = vec![0, 1, 2, 3];
        assert_eq!(compute_bg_cpuset_subset(&four_little, true).as_deref(), Some("0-1"));
        assert_eq!(compute_bg_cpuset_subset(&four_little, false).as_deref(), Some("0-3"));

        // 2+6 SoC: policy0 = 0-1 (stays at 2 cores so system services do not stall)
        let two_little = vec![0, 1];
        assert_eq!(compute_bg_cpuset_subset(&two_little, true).as_deref(), Some("0-1"));

        // Single-core edge case and non-contiguous cores
        assert_eq!(compute_bg_cpuset_subset(&[0], true).as_deref(), Some("0"));
        assert_eq!(compute_bg_cpuset_subset(&[0, 2, 4], true).as_deref(), Some("0,2"));
        assert_eq!(compute_bg_cpuset_subset(&[], true), None);
    }

    #[test]
    fn perf_cgroup_share_targets_prioritize_top_app_over_foreground_and_background() {
        let (top_s, top_w) = perf_cgroup_share_targets("top-app").unwrap();
        let (fg_s, fg_w) = perf_cgroup_share_targets("foreground").unwrap();
        let (bg_s, bg_w) = perf_cgroup_share_targets("background").unwrap();
        let (sbg_s, sbg_w) = perf_cgroup_share_targets("system-background").unwrap();

        assert!(top_s.parse::<u32>().unwrap() > fg_s.parse::<u32>().unwrap());
        assert!(fg_s.parse::<u32>().unwrap() > bg_s.parse::<u32>().unwrap());
        assert_eq!(bg_s, sbg_s);

        assert!(top_w.parse::<u32>().unwrap() > fg_w.parse::<u32>().unwrap());
        assert!(fg_w.parse::<u32>().unwrap() > bg_w.parse::<u32>().unwrap());
        assert_eq!(bg_w, sbg_w);
    }
}
