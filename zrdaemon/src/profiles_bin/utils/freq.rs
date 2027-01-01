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

//! CPU frequency reads/writes (plain sysfs and the MediaTek PPM path).

use crate::profiles_bin::utils::logging::log_debug;
use crate::profiles_bin::utils::props::{get_curprofile, get_gpu_limiter, get_limiter, get_litemode};
use crate::profiles_bin::utils::sysfs::{chmod, write_lock, write_unlock};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub fn read_freqs(path: &str) -> Vec<u64> {
    let mut freqs: Vec<u64> = fs::read_to_string(path)
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|s: &str| s.parse().ok())
        .collect();
    freqs.sort_unstable();
    freqs
}

pub fn which_maxfreq(path: &str) -> Option<u64> {
    read_freqs(path).into_iter().max()
}

pub fn which_minfreq(path: &str) -> Option<u64> {
    read_freqs(path).into_iter().min()
}

pub fn which_midfreq(path: &str) -> Option<u64> {
    let freqs = read_freqs(path);
    if freqs.is_empty() {
        return None;
    }
    // Equivalent to the awk middle-value logic
    Some(freqs[freqs.len() / 2])
}

/// Find the frequency in `file` that is closest to `target`.
pub fn setfreqs(file: &str, target: u64) -> u64 {
    let freqs = read_freqs(file);
    if freqs.is_empty() {
        return target;
    }
    *freqs
        .iter()
        .min_by_key(|&&f| (f as i64 - target as i64).abs())
        .unwrap_or(&target)
}

/// Maximum GPU frequency parsed from the MediaTek OPP dump.
pub fn get_mtk_gpu_max_freq() -> Option<u64> {
    let content = fs::read_to_string("/proc/gpufreq/gpufreq_opp_dump").unwrap_or_default();
    parse_mtk_gpufreq_v1_opps(&content).into_iter().max()
}

/// Normalize a raw sysfs/procfs GPU frequency value (Hz, kHz, or MHz) to kHz.
pub fn normalize_raw_freq_to_khz(raw: u64) -> u64 {
    if raw >= 10_000_000 {
        raw / 1_000
    } else if raw > 0 && raw < 10_000 {
        raw * 1_000
    } else {
        raw
    }
}

/// Pick the frequency from a sorted ascending list closest to `max * percent / 100`.
/// On exact ties, prefers the lower step so percentage limits never round upward.
pub fn snap_freq_percent(sorted_freqs: &[u64], percent: u64) -> Option<u64> {
    let &max_freq = sorted_freqs.last()?;
    if percent >= 100 {
        return Some(max_freq);
    }
    let target = max_freq.saturating_mul(percent) / 100;
    sorted_freqs
        .iter()
        .copied()
        .min_by_key(|&f| {
            let diff = (f as i128 - target as i128).abs();
            // Prefer f <= target on equal distance.
            (diff, if f > target { 1u8 } else { 0u8 })
        })
}

/// Parse legacy MediaTek `/proc/gpufreq/gpufreq_opp_dump` lines into ascending kHz values.
pub fn parse_mtk_gpufreq_v1_opps(content: &str) -> Vec<u64> {
    let mut freqs: Vec<u64> = content
        .lines()
        .filter(|line| line.contains("freq = "))
        .filter_map(|line| {
            line.split("freq = ")
                .nth(1)?
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<u64>()
                .ok()
        })
        .map(normalize_raw_freq_to_khz)
        .filter(|&f| f > 0)
        .collect();
    freqs.sort_unstable();
    freqs.dedup();
    freqs
}

/// Parse MediaTek `/proc/gpufreqv2/gpu_working_opp_table` lines into `(opp_idx, freq_khz)` pairs.
pub fn parse_mtk_gpufreq_v2_opps(content: &str) -> Vec<(u32, u64)> {
    let mut out = Vec::new();
    for line in content.lines() {
        let Some(idx_str) = line.split('[').nth(1).and_then(|s| s.split(']').next()) else {
            continue;
        };
        let Ok(idx) = idx_str.trim().parse::<u32>() else {
            continue;
        };
        let freq_part = line
            .split("freq:")
            .nth(1)
            .or_else(|| line.split("freq =").nth(1));
        let Some(raw_str) = freq_part else {
            continue;
        };
        let digits: String = raw_str
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(raw) = digits.parse::<u64>() {
            let khz = normalize_raw_freq_to_khz(raw);
            if khz > 0 {
                out.push((idx, khz));
            }
        }
    }
    out
}

/// Pick the MediaTek OPP index closest to `max_khz * percent / 100`.
/// In MTK OPP tables, index 0 is the highest frequency and larger indices are lower.
pub fn select_mtk_opp_index(opps: &[(u32, u64)], percent: u64) -> Option<(u32, u64)> {
    let max_entry = opps.iter().copied().max_by_key(|&(_, f)| f)?;
    if percent >= 100 {
        return Some(max_entry);
    }
    let target = max_entry.1.saturating_mul(percent) / 100;
    opps.iter()
        .copied()
        .min_by_key(|&(_, f)| {
            let diff = (f as i128 - target as i128).abs();
            (diff, if f > target { 1u8 } else { 0u8 })
        })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CpuClusterInfo {
    pub policy: String,
    pub label: String,
    pub cores: u32,
    pub min_khz: u64,
    pub max_khz: u64,
    pub freqs_khz: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GpuFreqInfo {
    pub backend: String,
    pub min_khz: u64,
    pub max_khz: u64,
    pub freqs_khz: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FreqInfo {
    pub cpu: Vec<CpuClusterInfo>,
    pub gpu: Option<GpuFreqInfo>,
}

pub fn label_cpu_clusters(clusters: &mut [CpuClusterInfo]) {
    clusters.sort_by_key(|c| (c.max_khz, c.policy.clone()));
    let n = clusters.len();
    for (idx, c) in clusters.iter_mut().enumerate() {
        c.label = match n {
            1 => "CPU".to_string(),
            2 => if idx == 0 { "LITTLE" } else { "BIG" }.to_string(),
            3 => match idx {
                0 => "LITTLE",
                1 => "Mid",
                _ => "Prime",
            }
            .to_string(),
            _ => {
                if idx == 0 {
                    "LITTLE".to_string()
                } else if idx + 1 == n {
                    "Prime".to_string()
                } else {
                    format!("Mid {}", idx)
                }
            }
        };
    }
}

fn find_first_devfreq_gpu() -> Option<(String, &'static str)> {
    if Path::new("/sys/class/kgsl/kgsl-3d0/devfreq/available_frequencies").exists() {
        return Some(("/sys/class/kgsl/kgsl-3d0/devfreq".to_string(), "kgsl"));
    }
    if let Ok(paths) = glob::glob("/sys/class/devfreq/*.mali") {
        for path in paths.flatten() {
            if path.join("available_frequencies").exists() {
                if let Some(p) = path.to_str() {
                    return Some((p.to_string(), "mali-devfreq"));
                }
            }
        }
    }
    if let Ok(paths) = glob::glob("/sys/class/devfreq/*.gpu") {
        for path in paths.flatten() {
            if path.join("available_frequencies").exists() {
                if let Some(p) = path.to_str() {
                    return Some((p.to_string(), "devfreq-gpu"));
                }
            }
        }
    }
    if let Ok(paths) = glob::glob("/sys/class/devfreq/*gpufreq*") {
        for path in paths.flatten() {
            if path.join("available_frequencies").exists() {
                if let Some(p) = path.to_str() {
                    return Some((p.to_string(), "devfreq-gpu"));
                }
            }
        }
    }
    None
}

fn find_tensor_mali_gpu_in(base: &Path) -> Option<String> {
    for path in crate::profiles_bin::utils::sysfs::find_sysfs_nodes_by_suffix(base, ".mali", 2) {
        if path.join("available_frequencies").exists()
            && path.join("scaling_max_freq").exists()
        {
            if let Some(p) = path.to_str() {
                return Some(p.to_string());
            }
        }
    }
    None
}

fn find_tensor_mali_gpu() -> Option<String> {
    find_tensor_mali_gpu_in(Path::new("/sys/devices/platform"))
}

/// Discover CPU cluster frequency tables and GPU frequency table for UI preview.
pub fn collect_freq_info() -> FreqInfo {
    let mut cpu = Vec::new();
    if let Ok(paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*") {
        for path in paths.flatten() {
            let Some(p_str) = path.to_str() else { continue };
            let policy = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let mut freqs = read_freqs(&format!("{}/scaling_available_frequencies", p_str));
            freqs.dedup();
            let max_khz = fs::read_to_string(format!("{}/cpuinfo_max_freq", p_str))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .or_else(|| freqs.last().copied())
                .unwrap_or(0);
            let min_khz = fs::read_to_string(format!("{}/cpuinfo_min_freq", p_str))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .or_else(|| freqs.first().copied())
                .unwrap_or(0);
            if max_khz == 0 {
                continue;
            }
            if freqs.is_empty() {
                freqs.push(min_khz);
                if max_khz != min_khz {
                    freqs.push(max_khz);
                }
            }
            let cores = fs::read_to_string(format!("{}/related_cpus", p_str))
                .map(|s| s.split_whitespace().count() as u32)
                .unwrap_or(1)
                .max(1);
            cpu.push(CpuClusterInfo {
                policy,
                label: String::new(),
                cores,
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }
    label_cpu_clusters(&mut cpu);

    let gpu = collect_gpu_freq_info();
    FreqInfo { cpu, gpu }
}

fn collect_gpu_freq_info() -> Option<GpuFreqInfo> {
    if let Some((dir, backend)) = find_first_devfreq_gpu() {
        let mut freqs: Vec<u64> = read_freqs(&format!("{}/available_frequencies", dir))
            .into_iter()
            .map(normalize_raw_freq_to_khz)
            .filter(|&f| f > 0)
            .collect();
        freqs.sort_unstable();
        freqs.dedup();
        if let (Some(&min_khz), Some(&max_khz)) = (freqs.first(), freqs.last()) {
            return Some(GpuFreqInfo {
                backend: backend.to_string(),
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }

    if Path::new("/proc/gpufreqv2/gpu_working_opp_table").exists() {
        let content = fs::read_to_string("/proc/gpufreqv2/gpu_working_opp_table").unwrap_or_default();
        let mut freqs: Vec<u64> = parse_mtk_gpufreq_v2_opps(&content)
            .into_iter()
            .map(|(_, f)| f)
            .collect();
        freqs.sort_unstable();
        freqs.dedup();
        if let (Some(&min_khz), Some(&max_khz)) = (freqs.first(), freqs.last()) {
            return Some(GpuFreqInfo {
                backend: "mtk-gpufreqv2".to_string(),
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }

    if Path::new("/proc/gpufreq/gpufreq_opp_dump").exists() {
        let content = fs::read_to_string("/proc/gpufreq/gpufreq_opp_dump").unwrap_or_default();
        let freqs = parse_mtk_gpufreq_v1_opps(&content);
        if let (Some(&min_khz), Some(&max_khz)) = (freqs.first(), freqs.last()) {
            return Some(GpuFreqInfo {
                backend: "mtk-gpufreq".to_string(),
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }

    if Path::new("/sys/kernel/gpu/gpu_available_frequencies").exists() {
        let mut freqs: Vec<u64> = read_freqs("/sys/kernel/gpu/gpu_available_frequencies")
            .into_iter()
            .map(normalize_raw_freq_to_khz)
            .filter(|&f| f > 0)
            .collect();
        freqs.sort_unstable();
        freqs.dedup();
        if let (Some(&min_khz), Some(&max_khz)) = (freqs.first(), freqs.last()) {
            return Some(GpuFreqInfo {
                backend: "exynos".to_string(),
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }

    if let Some(dir) = find_tensor_mali_gpu() {
        let mut freqs: Vec<u64> = read_freqs(&format!("{}/available_frequencies", dir))
            .into_iter()
            .map(normalize_raw_freq_to_khz)
            .filter(|&f| f > 0)
            .collect();
        freqs.sort_unstable();
        freqs.dedup();
        if let (Some(&min_khz), Some(&max_khz)) = (freqs.first(), freqs.last()) {
            return Some(GpuFreqInfo {
                backend: "tensor-mali".to_string(),
                min_khz,
                max_khz,
                freqs_khz: freqs,
            });
        }
    }

    None
}

/// Ordered `(node_role, value, lock)` write plan for GPU min/max range sysfs nodes.
/// Always lowers/unlocks the min floor before writing the max ceiling so Performance
/// profile floor locks (`min_freq == max_freq`) never cause `-EINVAL` when capping.
pub fn plan_gpu_range_writes(
    min_freq: u64,
    target_max: u64,
    lock_max: bool,
) -> [(&'static str, u64, bool); 2] {
    [
        ("min", min_freq.min(target_max), false),
        ("max", target_max, lock_max),
    ]
}

/// Returns the fixed-OPP node and unlock value to clear before applying MediaTek GED
/// upper-bound limits so Performance profile OPP pinning does not override GED.
pub fn mtk_fixed_opp_clear_spec(
    has_v2_fix_node: bool,
    has_v1_opp_node: bool,
) -> Option<(&'static str, &'static str)> {
    if has_v2_fix_node {
        Some(("/proc/gpufreqv2/fix_target_opp_index", "-1"))
    } else if has_v1_opp_node {
        Some(("/proc/gpufreq/gpufreq_opp_freq", "0"))
    } else {
        None
    }
}

/// Apply the configured GPU frequency percentage cap across supported GPU interfaces.
/// When `gpu_freq_offset` is `Disabled` (100%), restores the unlocked full upper bound.
pub fn apply_gpu_freq_limit() {
    let limiter = get_gpu_limiter();
    let lock_max = limiter < 100;

    if let Some((dir, backend)) = find_first_devfreq_gpu() {
        let freqs = read_freqs(&format!("{}/available_frequencies", dir));
        if let (Some(&min_freq), Some(target_max)) = (freqs.first(), snap_freq_percent(&freqs, limiter)) {
            let max_path = format!("{}/max_freq", dir);
            let min_path = format!("{}/min_freq", dir);
            for (role, val, lock) in plan_gpu_range_writes(min_freq, target_max, lock_max) {
                let path = if role == "min" { &min_path } else { &max_path };
                if lock {
                    write_lock(&val.to_string(), path);
                } else {
                    write_unlock(&val.to_string(), path);
                }
            }
            if backend == "kgsl" {
                let kgsl_max = "/sys/class/kgsl/kgsl-3d0/max_gpuclk";
                if Path::new(kgsl_max).exists() {
                    if lock_max {
                        write_lock(&target_max.to_string(), kgsl_max);
                    } else {
                        write_unlock(&target_max.to_string(), kgsl_max);
                    }
                }
            }
            log_debug(
                "gpu",
                &format!(
                    "set limit backend={} pct={} max_raw={} min_raw={}",
                    backend, limiter, target_max, min_freq
                ),
            );
        }
    }

    // MediaTek GED upper bound + gpufreqv2 / gpufreq v1 ceiling support.
    let ged_upbound = "/sys/kernel/ged/hal/custom_upbound_gpu_freq";
    if Path::new("/proc/gpufreqv2/gpu_working_opp_table").exists() {
        let content = fs::read_to_string("/proc/gpufreqv2/gpu_working_opp_table").unwrap_or_default();
        let opps = parse_mtk_gpufreq_v2_opps(&content);
        if let Some((opp_idx, khz)) = select_mtk_opp_index(&opps, limiter) {
            let fix_v2 = "/proc/gpufreqv2/fix_target_opp_index";
            if Path::new(ged_upbound).exists() {
                if let Some((node, val)) = mtk_fixed_opp_clear_spec(Path::new(fix_v2).exists(), false) {
                    write_unlock(val, node);
                }
                if lock_max {
                    write_lock(&opp_idx.to_string(), ged_upbound);
                } else {
                    write_unlock("0", ged_upbound);
                }
            } else if Path::new(fix_v2).exists() {
                if lock_max {
                    write_lock(&opp_idx.to_string(), fix_v2);
                } else {
                    write_unlock("-1", fix_v2);
                }
            }
            log_debug(
                "gpu",
                &format!("set limit backend=mtk-gpufreqv2 pct={} opp={} khz={}", limiter, opp_idx, khz),
            );
        }
    } else if Path::new("/proc/gpufreq/gpufreq_opp_dump").exists() {
        let content = fs::read_to_string("/proc/gpufreq/gpufreq_opp_dump").unwrap_or_default();
        let mut opps_desc: Vec<(u32, u64)> = content
            .lines()
            .filter_map(|line| {
                let idx = line.split('[').nth(1)?.split(']').next()?.trim().parse::<u32>().ok()?;
                let raw = line
                    .split("freq = ")
                    .nth(1)?
                    .split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse::<u64>()
                    .ok()?;
                Some((idx, normalize_raw_freq_to_khz(raw)))
            })
            .collect();
        if opps_desc.is_empty() {
            let freqs = parse_mtk_gpufreq_v1_opps(&content);
            opps_desc = freqs
                .into_iter()
                .rev()
                .enumerate()
                .map(|(i, f)| (i as u32, f))
                .collect();
        }
        if let Some((opp_idx, khz)) = select_mtk_opp_index(&opps_desc, limiter) {
            let fix_v1 = "/proc/gpufreq/gpufreq_opp_freq";
            if Path::new(ged_upbound).exists() {
                if let Some((node, val)) = mtk_fixed_opp_clear_spec(false, Path::new(fix_v1).exists()) {
                    write_unlock(val, node);
                }
                if lock_max {
                    write_lock(&opp_idx.to_string(), ged_upbound);
                } else {
                    write_unlock("0", ged_upbound);
                }
            } else if Path::new(fix_v1).exists() {
                if lock_max {
                    write_lock(&khz.to_string(), fix_v1);
                } else {
                    write_unlock("0", fix_v1);
                }
            }
            log_debug(
                "gpu",
                &format!("set limit backend=mtk-gpufreq pct={} opp={} khz={}", limiter, opp_idx, khz),
            );
        }
    }

    if Path::new("/sys/kernel/gpu/gpu_available_frequencies").exists() {
        let freqs = read_freqs("/sys/kernel/gpu/gpu_available_frequencies");
        if let (Some(&min_freq), Some(target_max)) = (freqs.first(), snap_freq_percent(&freqs, limiter)) {
            let min_path = "/sys/kernel/gpu/gpu_min_clock";
            let max_path = "/sys/kernel/gpu/gpu_max_clock";
            for (role, val, lock) in plan_gpu_range_writes(min_freq, target_max, lock_max) {
                let path = if role == "min" { min_path } else { max_path };
                if !Path::new(path).exists() && role == "min" {
                    continue;
                }
                if lock {
                    write_lock(&val.to_string(), path);
                } else {
                    write_unlock(&val.to_string(), path);
                }
            }
            log_debug("gpu", &format!("set limit backend=exynos pct={} max={}", limiter, target_max));
        }
    }

    if let Some(dir) = find_tensor_mali_gpu() {
        let freqs = read_freqs(&format!("{}/available_frequencies", dir));
        if let (Some(&min_freq), Some(target_max)) = (freqs.first(), snap_freq_percent(&freqs, limiter)) {
            let min_path = format!("{}/scaling_min_freq", dir);
            let max_path = format!("{}/scaling_max_freq", dir);
            for (role, val, lock) in plan_gpu_range_writes(min_freq, target_max, lock_max) {
                let path = if role == "min" { &min_path } else { &max_path };
                if !Path::new(path).exists() && role == "min" {
                    continue;
                }
                if lock {
                    write_lock(&val.to_string(), path);
                } else {
                    write_unlock(&val.to_string(), path);
                }
            }
            log_debug("gpu", &format!("set limit backend=tensor-mali pct={} max={}", limiter, target_max));
        }
    }
}

/// Release any user GPU frequency ceiling when entering Performance mode so games
/// can reach full GPU clocks regardless of Balanced/Eco limiter settings.
pub fn unlock_gpu_freq_limit() {
    if let Some((dir, backend)) = find_first_devfreq_gpu() {
        let freqs = read_freqs(&format!("{}/available_frequencies", dir));
        if let (Some(&min_freq), Some(&max_freq)) = (freqs.first(), freqs.last()) {
            write_unlock(&max_freq.to_string(), &format!("{}/max_freq", dir));
            write_unlock(&min_freq.to_string(), &format!("{}/min_freq", dir));
            if backend == "kgsl" {
                let kgsl_max = "/sys/class/kgsl/kgsl-3d0/max_gpuclk";
                if Path::new(kgsl_max).exists() {
                    write_unlock(&max_freq.to_string(), kgsl_max);
                }
            }
        }
    }
    let ged_upbound = "/sys/kernel/ged/hal/custom_upbound_gpu_freq";
    if Path::new(ged_upbound).exists() {
        write_unlock("0", ged_upbound);
    }
    if Path::new("/proc/gpufreqv2/fix_target_opp_index").exists() {
        write_unlock("-1", "/proc/gpufreqv2/fix_target_opp_index");
    }
    if Path::new("/proc/gpufreq/gpufreq_opp_freq").exists() {
        write_unlock("0", "/proc/gpufreq/gpufreq_opp_freq");
    }
    if Path::new("/sys/kernel/gpu/gpu_available_frequencies").exists() {
        if let Some(max_freq) = which_maxfreq("/sys/kernel/gpu/gpu_available_frequencies") {
            write_unlock(&max_freq.to_string(), "/sys/kernel/gpu/gpu_max_clock");
        }
    }
    if let Some(dir) = find_tensor_mali_gpu() {
        if let Some(max_freq) = which_maxfreq(&format!("{}/available_frequencies", dir)) {
            write_unlock(&max_freq.to_string(), &format!("{}/scaling_max_freq", dir));
        }
    }
}

/// Re-apply the balanced CPU and GPU frequency limits at runtime.
pub fn applyfreqbalance() {
    if Path::new("/proc/ppm").exists() {
        setfreqppm();
    } else {
        setfreq();
    }
    apply_gpu_freq_limit();
}

/// Compute `(target_min_khz, target_max_khz)` for Performance profile while
/// honoring the user's `freq_offset` percentage ceiling (`limiter_pct`, 100 = Disabled).
/// Guarantees `target_min_khz <= target_max_khz`.
pub fn compute_game_freq_bounds(
    freqs: &[u64],
    cpu_min_khz: u64,
    cpu_max_khz: u64,
    limiter_pct: u64,
    litemode: bool,
) -> (u64, u64) {
    let lower_bound = cpu_min_khz.min(cpu_max_khz);
    let mid = if freqs.is_empty() {
        lower_bound
    } else {
        freqs[freqs.len() / 2].clamp(lower_bound, cpu_max_khz)
    };

    if limiter_pct >= 100 {
        let target_min = if litemode { mid } else { cpu_max_khz };
        return (target_min.min(cpu_max_khz), cpu_max_khz);
    }

    let target_max = snap_freq_percent(freqs, limiter_pct)
        .unwrap_or_else(|| cpu_max_khz.saturating_mul(limiter_pct) / 100)
        .clamp(lower_bound, cpu_max_khz);
    let target_min = mid.min(target_max).max(lower_bound.min(target_max));
    (target_min, target_max)
}

/// Re-apply the performance CPU and GPU frequency limits at runtime.
pub fn applyfreqgame() {
    if Path::new("/proc/ppm").exists() {
        setgamefreqppm();
    } else {
        setgamefreq();
    }
    if get_gpu_limiter() < 100 {
        apply_gpu_freq_limit();
    } else {
        unlock_gpu_freq_limit();
    }
}

pub fn setfreqppm() {
    if !Path::new("/proc/ppm").exists() {
        return;
    }

    let limiter = get_limiter();
    let curprofile = get_curprofile();
    let lock_max = limiter < 100 || curprofile == "3";
    let mut cluster = 0;

    if let Ok(paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*") {
        for path in paths.flatten() {
            let p_str = path.to_str().unwrap();
            let policy_name = path.file_name().unwrap_or_default().to_string_lossy();

            let cpu_maxfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_max_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let cpu_minfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_min_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);

            let new_max_target = cpu_maxfreq * limiter / 100;
            let avail_file = format!("{}/scaling_available_frequencies", p_str);
            let mut new_maxfreq = setfreqs(&avail_file, new_max_target);

            if curprofile == "3" {
                if let Some(mid) = which_midfreq(&avail_file) {
                    new_maxfreq = new_maxfreq.min(mid);
                }
            }

            let max_cmd = format!("{} {}", cluster, new_maxfreq);
            let min_cmd = format!("{} {}", cluster, cpu_minfreq);
            if lock_max {
                write_lock(&max_cmd, "/proc/ppm/policy/hard_userlimit_max_cpu_freq");
                write_lock(&max_cmd, "/proc/ppm/policy/userlimit_max_cpu_freq");
                write_lock(&new_maxfreq.to_string(), &format!("{}/scaling_max_freq", p_str));
            } else {
                write_unlock(&max_cmd, "/proc/ppm/policy/hard_userlimit_max_cpu_freq");
                write_unlock(&max_cmd, "/proc/ppm/policy/userlimit_max_cpu_freq");
                write_unlock(&new_maxfreq.to_string(), &format!("{}/scaling_max_freq", p_str));
            }
            write_unlock(&min_cmd, "/proc/ppm/policy/hard_userlimit_min_cpu_freq");
            write_unlock(&min_cmd, "/proc/ppm/policy/userlimit_min_cpu_freq");
            write_unlock(&cpu_minfreq.to_string(), &format!("{}/scaling_min_freq", p_str));

            log_debug("cpu", &format!("set policy={} maxfreq={} minfreq={}", policy_name, new_maxfreq, cpu_minfreq));
            cluster += 1;
        }
    }
}

pub fn setfreq() {
    let limiter = get_limiter();
    let curprofile = get_curprofile();
    let lock_max = limiter < 100 || curprofile == "3";

    if let Ok(paths) = glob::glob("/sys/devices/system/cpu/*/cpufreq") {
        for path in paths.flatten() {
            let p_str = path.to_str().unwrap();

            let policy_name = path.parent()
                .and_then(|p: &Path| p.file_name())
                .unwrap_or_default()
                .to_string_lossy();

            let cpu_maxfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_max_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let cpu_minfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_min_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);

            let new_max_target = cpu_maxfreq * limiter / 100;
            let avail_file = format!("{}/scaling_available_frequencies", p_str);
            let mut new_maxfreq = setfreqs(&avail_file, new_max_target);

            if curprofile == "3" {
                if let Some(mid) = which_midfreq(&avail_file) {
                    new_maxfreq = new_maxfreq.min(mid);
                }
            }

            if lock_max {
                write_lock(&new_maxfreq.to_string(), &format!("{}/scaling_max_freq", p_str));
            } else {
                write_unlock(&new_maxfreq.to_string(), &format!("{}/scaling_max_freq", p_str));
            }
            write_unlock(&cpu_minfreq.to_string(), &format!("{}/scaling_min_freq", p_str));

            log_debug("cpu", &format!("set policy={} maxfreq={} minfreq={}", policy_name, new_maxfreq, cpu_minfreq));
        }
    }

    if let Ok(sc_paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*/scaling_min_freq") {
        for sp in sc_paths.flatten() {
            chmod(sp.to_str().unwrap(), 0o644);
        }
    }
    if let Ok(sc_paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*/scaling_max_freq") {
        let mode = if lock_max { 0o444 } else { 0o644 };
        for sp in sc_paths.flatten() {
            chmod(sp.to_str().unwrap(), mode);
        }
    }
}

pub fn setgamefreqppm() {
    if !Path::new("/proc/ppm").exists() {
        return;
    }

    let litemode = get_litemode();
    let limiter = get_limiter();
    let mut cluster = 0;

    if let Ok(paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*") {
        for path in paths.flatten() {
            let p_str = path.to_str().unwrap();
            let policy_name = path.file_name().unwrap_or_default().to_string_lossy();

            let cpu_maxfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_max_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let cpu_minfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_min_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let avail_file = format!("{}/scaling_available_frequencies", p_str);
            let freqs = read_freqs(&avail_file);

            let (target_min, target_max) =
                compute_game_freq_bounds(&freqs, cpu_minfreq, cpu_maxfreq, limiter, litemode);

            let max_cmd = format!("{} {}", cluster, target_max);
            let min_cmd = format!("{} {}", cluster, target_min);

            // Lower min first (when capping), apply max, then enforce final min (when unlocking)
            // so sysfs never rejects a temporary min > max state.
            write_unlock(&min_cmd, "/proc/ppm/policy/hard_userlimit_min_cpu_freq");
            write_unlock(&min_cmd, "/proc/ppm/policy/userlimit_min_cpu_freq");
            write_unlock(&target_min.to_string(), &format!("{}/scaling_min_freq", p_str));

            write_lock(&max_cmd, "/proc/ppm/policy/hard_userlimit_max_cpu_freq");
            write_lock(&max_cmd, "/proc/ppm/policy/userlimit_max_cpu_freq");
            write_lock(&target_max.to_string(), &format!("{}/scaling_max_freq", p_str));

            write_lock(&min_cmd, "/proc/ppm/policy/hard_userlimit_min_cpu_freq");
            write_lock(&min_cmd, "/proc/ppm/policy/userlimit_min_cpu_freq");
            write_lock(&target_min.to_string(), &format!("{}/scaling_min_freq", p_str));

            log_debug(
                "cpu",
                &format!(
                    "set policy={} maxfreq={} minfreq={} limiter={}",
                    policy_name, target_max, target_min, limiter
                ),
            );
            cluster += 1;
        }
    }
}

pub fn setgamefreq() {
    let litemode = get_litemode();
    let limiter = get_limiter();

    if let Ok(paths) = glob::glob("/sys/devices/system/cpu/*/cpufreq") {
        for path in paths.flatten() {
            let p_str = path.to_str().unwrap();
            let policy_name = path.parent()
                .and_then(|p: &Path| p.file_name())
                .unwrap_or_default()
                .to_string_lossy();

            let cpu_maxfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_max_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let cpu_minfreq: u64 = fs::read_to_string(format!("{}/cpuinfo_min_freq", p_str))
                .unwrap_or_default().trim().parse().unwrap_or(0);
            let avail_file = format!("{}/scaling_available_frequencies", p_str);
            let freqs = read_freqs(&avail_file);

            let (target_min, target_max) =
                compute_game_freq_bounds(&freqs, cpu_minfreq, cpu_maxfreq, limiter, litemode);

            write_unlock(&target_min.to_string(), &format!("{}/scaling_min_freq", p_str));
            write_lock(&target_max.to_string(), &format!("{}/scaling_max_freq", p_str));
            write_lock(&target_min.to_string(), &format!("{}/scaling_min_freq", p_str));

            log_debug(
                "cpu",
                &format!(
                    "set policy={} maxfreq={} minfreq={} limiter={}",
                    policy_name, target_max, target_min, limiter
                ),
            );
        }
    }

    if let Ok(sc_paths) = glob::glob("/sys/devices/system/cpu/cpufreq/policy*/scaling_*_freq") {
        for sp in sc_paths.flatten() {
            chmod(sp.to_str().unwrap(), 0o444);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_raw_freq_handles_hz_khz_and_mhz() {
        // KGSL / devfreq Hz values
        assert_eq!(normalize_raw_freq_to_khz(850_000_000), 850_000);
        assert_eq!(normalize_raw_freq_to_khz(180_000_000), 180_000);
        // MediaTek / Exynos kHz values
        assert_eq!(normalize_raw_freq_to_khz(950_000), 950_000);
        assert_eq!(normalize_raw_freq_to_khz(1_100_000), 1_100_000);
        // MHz values
        assert_eq!(normalize_raw_freq_to_khz(850), 850_000);
        assert_eq!(normalize_raw_freq_to_khz(0), 0);
    }

    #[test]
    fn snap_freq_percent_snaps_to_nearest_step_and_breaks_ties_downward() {
        let freqs = vec![300_000, 500_000, 700_000, 900_000, 1_000_000];
        assert_eq!(snap_freq_percent(&freqs, 100), Some(1_000_000));
        assert_eq!(snap_freq_percent(&freqs, 90), Some(900_000));
        // 80% of 1_000_000 is 800_000, equidistant between 700_000 and 900_000 -> picks 700_000
        assert_eq!(snap_freq_percent(&freqs, 80), Some(700_000));
        assert_eq!(snap_freq_percent(&freqs, 50), Some(500_000));
        assert_eq!(snap_freq_percent(&[], 90), None);
    }

    #[test]
    fn parse_mtk_v1_and_v2_opp_tables_and_select_index() {
        let v1 = "[0] freq = 950000, volt = 80000, vsram = 85000\n[1] freq = 850000, volt = 75000\n[2] freq = 600000, volt = 65000\n";
        assert_eq!(parse_mtk_gpufreq_v1_opps(v1), vec![600_000, 850_000, 950_000]);

        let v2 = "[00] freq: 1100000, volt: 85000, vsram: 90000\n[01] freq: 980000, volt: 80000\n[02] freq: 760000, volt: 70000\n[03] freq: 450000, volt: 60000\n";
        let opps = parse_mtk_gpufreq_v2_opps(v2);
        assert_eq!(opps, vec![(0, 1_100_000), (1, 980_000), (2, 760_000), (3, 450_000)]);
        assert_eq!(select_mtk_opp_index(&opps, 100), Some((0, 1_100_000)));
        assert_eq!(select_mtk_opp_index(&opps, 90), Some((1, 980_000)));
        assert_eq!(select_mtk_opp_index(&opps, 70), Some((2, 760_000)));
        assert_eq!(select_mtk_opp_index(&opps, 40), Some((3, 450_000)));
    }

    #[test]
    fn label_cpu_clusters_names_2_and_3_cluster_topologies() {
        let mut two = vec![
            CpuClusterInfo {
                policy: "policy6".into(),
                label: String::new(),
                cores: 2,
                min_khz: 500_000,
                max_khz: 2_200_000,
                freqs_khz: vec![500_000, 2_200_000],
            },
            CpuClusterInfo {
                policy: "policy0".into(),
                label: String::new(),
                cores: 6,
                min_khz: 500_000,
                max_khz: 2_000_000,
                freqs_khz: vec![500_000, 2_000_000],
            },
        ];
        label_cpu_clusters(&mut two);
        assert_eq!(two[0].label, "LITTLE");
        assert_eq!(two[1].label, "BIG");

        let mut three = vec![
            CpuClusterInfo { policy: "policy0".into(), label: String::new(), cores: 4, min_khz: 400_000, max_khz: 1_800_000, freqs_khz: vec![1_800_000] },
            CpuClusterInfo { policy: "policy4".into(), label: String::new(), cores: 3, min_khz: 600_000, max_khz: 2_600_000, freqs_khz: vec![2_600_000] },
            CpuClusterInfo { policy: "policy7".into(), label: String::new(), cores: 1, min_khz: 800_000, max_khz: 3_200_000, freqs_khz: vec![3_200_000] },
        ];
        label_cpu_clusters(&mut three);
        assert_eq!(three[0].label, "LITTLE");
        assert_eq!(three[1].label, "Mid");
        assert_eq!(three[2].label, "Prime");
    }

    #[test]
    fn find_tensor_mali_gpu_terminates_on_mtk_like_sysfs_with_symlink_cycles() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("dx_freq_mali_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let platform = root.join("platform");
        let mtk_mali = platform.join("13000000.mali");
        let bus = root.join("bus");
        fs::create_dir_all(&mtk_mali).unwrap();
        fs::create_dir_all(&bus).unwrap();
        // MediaTek Mali has no scaling_max_freq directly under platform/<addr>.mali,
        // plus circular sysfs symlinks that previously trapped glob("**").
        symlink(&bus, mtk_mali.join("subsystem")).unwrap();
        symlink(&platform, bus.join("devices")).unwrap();
        assert_eq!(find_tensor_mali_gpu_in(&platform), None);

        // Tensor-style Mali node exposing both available_frequencies and scaling_max_freq.
        let tensor_mali = platform.join("1c500000.mali");
        fs::create_dir_all(&tensor_mali).unwrap();
        fs::write(tensor_mali.join("available_frequencies"), "300000 848000\n").unwrap();
        fs::write(tensor_mali.join("scaling_max_freq"), "848000\n").unwrap();
        assert_eq!(
            find_tensor_mali_gpu_in(&platform),
            Some(tensor_mali.to_string_lossy().into_owned())
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn compute_game_freq_bounds_unlocks_full_clock_when_disabled() {
        let freqs = vec![500_000, 1_000_000, 1_500_000, 2_000_000, 2_500_000];
        assert_eq!(
            compute_game_freq_bounds(&freqs, 500_000, 2_500_000, 100, false),
            (2_500_000, 2_500_000)
        );
        assert_eq!(
            compute_game_freq_bounds(&freqs, 500_000, 2_500_000, 100, true),
            (1_500_000, 2_500_000)
        );
    }

    #[test]
    fn compute_game_freq_bounds_caps_max_and_never_exceeds_max_for_min() {
        let freqs = vec![500_000, 1_000_000, 1_500_000, 2_000_000, 2_500_000];
        // 80% of 2_500_000 = 2_000_000; mid is 1_500_000 <= 2_000_000.
        assert_eq!(
            compute_game_freq_bounds(&freqs, 500_000, 2_500_000, 80, false),
            (1_500_000, 2_000_000)
        );
        // 40% of 2_500_000 = 1_000_000; mid (1_500_000) would exceed capped max so min clamps to max.
        assert_eq!(
            compute_game_freq_bounds(&freqs, 500_000, 2_500_000, 40, false),
            (1_000_000, 1_000_000)
        );
        assert_eq!(
            compute_game_freq_bounds(&freqs, 500_000, 2_500_000, 40, true),
            (1_000_000, 1_000_000)
        );
        // Empty frequency table fallback still guarantees min <= max and respects cpu_min_khz.
        let (min_f, max_f) = compute_game_freq_bounds(&[], 600_000, 2_000_000, 40, false);
        assert_eq!(max_f, 800_000);
        assert!(min_f <= max_f && min_f >= 600_000);
        // Single-step table where min == max.
        assert_eq!(
            compute_game_freq_bounds(&[1_800_000], 1_800_000, 1_800_000, 50, false),
            (1_800_000, 1_800_000)
        );
    }

    #[test]
    fn gpu_cap_write_plan_lowers_min_before_max_and_clears_mtk_fixed_opp() {
        let devfreq_ops = plan_gpu_range_writes(300_000_000, 600_000_000, true);
        assert_eq!(devfreq_ops.len(), 2);
        // Min MUST be unlocked/lowered before max is capped so Performance's pinned min_freq never causes -EINVAL.
        assert_eq!(devfreq_ops[0], ("min", 300_000_000, false));
        assert_eq!(devfreq_ops[1], ("max", 600_000_000, true));

        let unlock_ops = plan_gpu_range_writes(300_000_000, 900_000_000, false);
        assert_eq!(unlock_ops[0], ("min", 300_000_000, false));
        assert_eq!(unlock_ops[1], ("max", 900_000_000, false));

        // When MediaTek GED upper bound is applied, fixed OPP nodes from Performance must be cleared first.
        assert_eq!(
            mtk_fixed_opp_clear_spec(true, false),
            Some(("/proc/gpufreqv2/fix_target_opp_index", "-1"))
        );
        assert_eq!(
            mtk_fixed_opp_clear_spec(false, true),
            Some(("/proc/gpufreq/gpufreq_opp_freq", "0"))
        );
        assert_eq!(mtk_fixed_opp_clear_spec(false, false), None);
    }
}