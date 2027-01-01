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

//! Sampler: sysfs reads every ~1s, no shell forks.

use super::{frametime, now_ms, now_epoch_sec, Sample, Session, read_int};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn sample_once(sess: &mut Session, t: i64) {
    let mut row = Sample::new(t);
    row.fps = read_fps().unwrap_or(-1);
    row.refresh_hz = read_refresh_hz().unwrap_or(-1);
    // Frametime delta for this tick (needs this tick's refresh_hz for
    // jank). -1/-1 on missing/stale/unparsable/none/gen-reset ticks;
    // log the exact reason so a bad row is never a mystery.
    let now = now_ms();
    let dt_ms = if sess.last_sample_ms == 0 { 0 } else { now - sess.last_sample_ms };
    sess.last_sample_ms = now;
    let ft = frametime::update_session(sess, row.refresh_hz, now);
    row.ft_avg_tenths = ft.ft_avg_tenths;
    row.ft_max_tenths = ft.ft_max_tenths;
    if ft.ft_avg_tenths < 0 {
        let age_ms = if ft.epoch_ms == 0 { -1 } else { now - ft.epoch_ms as i64 };
        if t == 0 {
            crate::log_info!("recorder",
                "ft invalid t={} reason={} gen={} snap_ms={} age_ms={} dt_ms={}",
                t, ft.reason.as_str(), ft.gen_id, ft.epoch_ms, age_ms, dt_ms);
        } else {
            crate::log_warn!("recorder",
                "ft invalid t={} reason={} gen={} snap_ms={} age_ms={} dt_ms={}",
                t, ft.reason.as_str(), ft.gen_id, ft.epoch_ms, age_ms, dt_ms);
        }
    }

    row.cpu_temp = sess.cpu_temp_path.as_ref().and_then(read_int).filter(|v| *v != 0).map(mc_to_deg_tenths).unwrap_or(-1);
    row.gpu_temp = sess.gpu_temp_path.as_ref().and_then(|p| read_valid_temp_tenths(p)).unwrap_or(-1);
    row.bat_temp = max_temp(&sess.bat_temps).or_else(|| read_bat_temp_supply()).map(mc_to_deg_tenths).unwrap_or(-1);
    row.pmic_temp = sess.pmic_temp_path.as_ref().and_then(|p| read_valid_temp_tenths(p)).unwrap_or(-1);
    row.skin_temp = sess.skin_temp_path.as_ref().and_then(|p| read_valid_temp_tenths(p)).unwrap_or(-1);

    // All three frequency columns are *current* values read every tick:
    // cpufreq `scaling_cur_freq` for the CPU policies and GED
    // `current_freqency` for the GPU (never a max/limit node). A constant
    // value within a session is therefore real: the performance profile pins
    // each CPU cluster through PPM hard_userlimit (min == max), and the GPU
    // tends to stay at its top OPP while a game is running. A failed read or
    // an offline policy (0) is written as -1, never a stale value.
    row.gpu_freq = sess.gpu_freq_src.as_ref().and_then(|s| s.read()).unwrap_or(-1);
    row.gpu_load = sess.gpu_load_src.as_ref().and_then(|s| s.read()).unwrap_or(-1);

    row.cpu_freq_l = sess.cpu_freq_l.as_ref().and_then(read_int).filter(|v| *v > 0).unwrap_or(-1);
    row.cpu_freq_m = sess.cpu_freq_m.as_ref().and_then(read_int).filter(|v| *v > 0).unwrap_or(-1);
    row.cpu_freq_b = sess.cpu_freq_b.as_ref().and_then(read_int).filter(|v| *v > 0).unwrap_or(-1);
    row.cpu_load = cpu_load_delta(&mut sess.prev_stat).unwrap_or(-1);

    row.ma = read_int(Path::new("/sys/class/power_supply/battery/current_now")).map(|v| (v / 1000).abs()).unwrap_or(-1);
    row.mv = read_int(Path::new("/sys/class/power_supply/battery/voltage_now")).map(|v| v / 1000).unwrap_or(-1);
    row.bat_lvl = read_int(Path::new("/sys/class/power_supply/battery/capacity")).unwrap_or(-1);

    let line = row.to_csv();
    if let Err(e) = std::io::Write::write_all(&mut sess.writer, format!("{}\n", line).as_bytes()) {
        crate::log_error!("recorder", "csv write failed path={:?} error={}", sess.csv_path, e);
    }
    sess.sample_accum.push(&row);
    sess.rows_since_flush += 1;
    if sess.rows_since_flush >= super::FLUSH_EVERY {
        if let Err(e) = sess.writer.flush() {
            crate::log_error!("recorder", "csv flush failed path={:?} error={}", sess.csv_path, e);
        }
        if let Err(e) = sess.writer.get_ref().sync_all() {
            crate::log_error!("recorder", "csv sync failed path={:?} error={}", sess.csv_path, e);
        }
        sess.rows_since_flush = 0;
    }
}

fn read_fps() -> Option<i64> {
    let content = std::fs::read_to_string(super::CURRENT_FPS_PATH).ok()?;
    let mut parts = content.split_whitespace();
    let fps: i64 = parts.next()?.parse().ok()?;
    let stamp: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if stamp != 0 && now_epoch_sec() * 1000 > stamp + 3000 {
        return None;
    }
    Some(fps)
}

/// Active display refresh rate from system_status `refresh_rate <hz>`
/// (the same file the daemon's system-state cache is updated from).
/// Plain file read, no forks.
fn read_refresh_hz() -> Option<i64> {
    let content = std::fs::read_to_string("/data/adb/.config/DarkniusX/API/system_status").ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("refresh_rate ") {
            return rest.trim().parse::<i64>().ok();
        }
    }
    None
}

fn cpu_load_delta(prev: &mut Option<(u64, u64)>) -> Option<i64> {
    let content = std::fs::read_to_string("/proc/stat").ok()?;
    let line = content.lines().next()?;
    if !line.starts_with("cpu ") {
        return None;
    }
    let mut it = line.split_whitespace();
    it.next(); // "cpu"
    let fields: Vec<u64> = it.filter_map(|s| s.parse().ok()).collect();
    if fields.len() < 4 {
        return None;
    }
    // fields: user nice system idle iowait irq softirq steal guest guest_nice
    let idle = fields[3] + fields[4];
    let busy: u64 = fields.iter().enumerate().filter(|(i, _)| *i != 3 && *i != 4).map(|(_, v)| *v).sum();
    let total = busy + idle;
    let result = match prev {
        Some((p_busy, p_total)) => {
            let dt = total.saturating_sub(*p_total);
            if dt == 0 {
                0
            } else {
                ((busy.saturating_sub(*p_busy)) as f64 / dt as f64 * 100.0).round() as i64
            }
        }
        None => -1,
    };
    *prev = Some((busy, total));
    Some(result)
}

fn max_temp(paths: &[PathBuf]) -> Option<i64> {
    paths.iter().filter_map(|p| read_int(p)).filter(|v| *v != 0 && *v > -100_000).max()
}

fn read_bat_temp_supply() -> Option<i64> {
    // /sys/class/power_supply/battery/temp is in tenths of a degree Celsius.
    read_int(Path::new("/sys/class/power_supply/battery/temp")).map(|v| v * 100)
}

/// Unit of a raw GPU frequency node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreqUnit {
    /// Devfreq / kgsl `cur_freq` (kernel ABI: Hz, e.g. 886000000).
    Hz,
    /// MTK GED `current_freqency` (kHz, e.g. 886000).
    KHz,
}

/// Convert a raw GPU frequency to the recorder's kHz unit. Kept explicit per
/// node because inferring the unit from magnitude is ambiguous (e.g. 886 could
/// be kHz or MHz).
pub fn freq_to_khz(raw: i64, unit: FreqUnit) -> i64 {
    match unit {
        FreqUnit::Hz => raw / 1000,
        FreqUnit::KHz => raw,
    }
}

/// Parse MTK GED `current_freqency` (`"<opp idx> <kHz>"`, the typo is the
/// kernel ABI). Returns kHz.
fn parse_ged_freq_khz(content: &str) -> Option<i64> {
    content.split_whitespace().nth(1)?.parse::<i64>().ok()
}

/// Convert a sysfs milli-°C reading to tenths of °C, the recorder's
/// canonical temperature unit (one rounding step).
pub fn mc_to_deg_tenths(mc: i64) -> i64 {
    mc / 100
}

/// Normalize a raw thermal zone reading to tenths of °C and reject sentinel
/// or out-of-range values (e.g. MTK -127000 absent sensors or >150 °C stubs).
pub fn normalize_temp_tenths(raw: i64) -> Option<i64> {
    if raw <= 0 || raw > 200_000 {
        return None;
    }
    let tenths = if raw >= 1000 {
        raw / 100
    } else if raw >= 150 {
        raw
    } else {
        raw * 10
    };
    if (10..=1500).contains(&tenths) {
        Some(tenths)
    } else {
        None
    }
}

fn read_valid_temp_tenths(path: &Path) -> Option<i64> {
    read_int(path).and_then(normalize_temp_tenths)
}

fn read_gpu_load(dir: &Path) -> Option<i64> {
    if let Some(v) = read_int(dir.join("gpu_load")) {
        return Some(v);
    }
    // Some kernels expose `load` as a per-mille value.
    read_int(dir.join("load")).map(|v| v / 10)
}

// MediaTek GED GPU nodes (live under load on this device; devfreq cur_freq
// here is a stuck stub at the minimum OPP, so GED is authoritative).
const GED_FREQ_ENTIRE: &str = "/sys/kernel/ged/hal/current_freqency"; // "<opp idx> <kHz>" (typo is kernel ABI)
const GED_UTIL_PATH: &str = "/sys/kernel/ged/hal/gpu_utilization"; // "<busy%> <busy> <idle%>" (~first field = % busy)

/// Where GPU frequency comes from for this session.
#[derive(Debug, Clone)]
pub enum GpuFreqSrc {
    /// MTK GED: /sys/kernel/ged/hal/current_freqency (kHz direct).
    GedFreq { path: PathBuf },
    /// Mali devfreq cur_freq is in Hz (÷1000 → kHz).
    DevfreqFreq { dir: PathBuf },
    /// Adreno kgsl devfreq cur_freq is in Hz (÷1000 → kHz).
    KgslFreq { dir: PathBuf },
}

impl GpuFreqSrc {
    pub fn read(&self) -> Option<i64> {
        match self {
            GpuFreqSrc::GedFreq { path } => {
                let content = std::fs::read_to_string(path).ok()?;
                parse_ged_freq_khz(&content).map(|v| freq_to_khz(v, FreqUnit::KHz))
            }
            GpuFreqSrc::DevfreqFreq { dir } => read_int(dir.join("cur_freq")).map(|v| freq_to_khz(v, FreqUnit::Hz)),
            GpuFreqSrc::KgslFreq { dir } => read_int(dir.join("cur_freq")).map(|v| freq_to_khz(v, FreqUnit::Hz)),
        }
    }
}

/// Where GPU load comes from for this session.
#[derive(Debug, Clone)]
pub enum GpuLoadSrc {
    /// MTK GED: /sys/kernel/ged/hal/gpu_utilization (busy% first field).
    GedUtil { path: PathBuf },
    Devfreq { dir: PathBuf },
    Kgsl { dir: PathBuf },
}

impl GpuLoadSrc {
    pub fn read(&self) -> Option<i64> {
        match self {
            GpuLoadSrc::GedUtil { path } => {
                let content = std::fs::read_to_string(path).ok()?;
                let v: i64 = content.split_whitespace().next()?.parse().ok()?;
                Some(v.clamp(0, 100))
            }
            GpuLoadSrc::Devfreq { dir } => read_gpu_load(dir),
            GpuLoadSrc::Kgsl { dir } => read_gpu_load(dir),
        }
    }
}

impl std::fmt::Display for GpuFreqSrc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuFreqSrc::GedFreq { path } => write!(f, "ged:{}", path.display()),
            GpuFreqSrc::DevfreqFreq { dir } => write!(f, "devfreq:{}", dir.display()),
            GpuFreqSrc::KgslFreq { dir } => write!(f, "kgsl:{}", dir.display()),
        }
    }
}

impl std::fmt::Display for GpuLoadSrc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuLoadSrc::GedUtil { path } => write!(f, "ged:{}", path.display()),
            GpuLoadSrc::Devfreq { dir } => write!(f, "devfreq:{}", dir.display()),
            GpuLoadSrc::Kgsl { dir } => write!(f, "kgsl:{}", dir.display()),
        }
    }
}

// ---------------------------------------------------------------------------
// Node detection (performed once per session start; values read each row).
// ---------------------------------------------------------------------------

pub struct Nodes {
    pub cpu_zone: Option<CpuZone>,
    pub gpu_zone: Option<CpuZone>,
    pub pmic_zone: Option<CpuZone>,
    pub skin_zone: Option<CpuZone>,
    pub bat_temps: Vec<PathBuf>,
    pub gpu_freq_src: Option<GpuFreqSrc>,
    pub gpu_load_src: Option<GpuLoadSrc>,
    pub cpu_freq_l: Option<PathBuf>,
    pub cpu_freq_m: Option<PathBuf>,
    pub cpu_freq_b: Option<PathBuf>,
}

pub fn detect_nodes() -> Nodes {
    let all_zones = enumerate_thermal_zones();
    let cpu_zones: Vec<(PathBuf, String)> = all_zones
        .iter()
        .filter(|(_, t)| t.to_lowercase().contains("cpu"))
        .cloned()
        .collect();
    let bat_temps: Vec<PathBuf> = all_zones
        .iter()
        .filter(|(_, t)| {
            let l = t.to_lowercase();
            !l.contains("cpu") && l.contains("battery")
        })
        .map(|(p, _)| p.clone())
        .collect();

    let cpu_zone = choose_cpu_zone(&cpu_zones);
    let mut used: Vec<PathBuf> = cpu_zone.iter().map(|z| z.path.clone()).collect();
    let gpu_zone = choose_gpu_zone(&all_zones, &used);
    if let Some(ref z) = gpu_zone {
        used.push(z.path.clone());
    }
    let pmic_zone = choose_pmic_zone(&all_zones, &used);
    if let Some(ref z) = pmic_zone {
        used.push(z.path.clone());
    }
    let skin_zone = choose_skin_zone(&all_zones, &used);

    let (gpu_freq_src, gpu_load_src) = detect_gpu_nodes();
    let (cpu_freq_l, cpu_freq_m, cpu_freq_b) = pick_freq_paths(detect_cpu_policies());
    Nodes {
        cpu_zone,
        gpu_zone,
        pmic_zone,
        skin_zone,
        bat_temps,
        gpu_freq_src,
        gpu_load_src,
        cpu_freq_l,
        cpu_freq_m,
        cpu_freq_b,
    }
}

/// Map the sorted policy list to CSV columns: lowest → `l`, highest → `b`,
/// second policy → `m` only when the SoC exposes at least three clusters.
/// SoCs with more than three policies still record only one middle cluster.
fn pick_freq_paths(policies: Vec<PathBuf>) -> (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    let l = policies.first().cloned();
    let b = policies.last().filter(|_| policies.len() > 1).cloned();
    let m = if policies.len() > 2 { policies.get(1).cloned() } else { None };
    (l, m, b)
}

/// Pick GPU freq/load sources in priority order: MTK GED first (its devfreq
/// cur_freq is a stale stub on some kernels), then Mali devfreq, then KGSL.
fn detect_gpu_nodes() -> (Option<GpuFreqSrc>, Option<GpuLoadSrc>) {
    if Path::new(GED_FREQ_ENTIRE).exists() {
        let freq = Some(GpuFreqSrc::GedFreq { path: PathBuf::from(GED_FREQ_ENTIRE) });
        let load = if Path::new(GED_UTIL_PATH).exists() {
            Some(GpuLoadSrc::GedUtil { path: PathBuf::from(GED_UTIL_PATH) })
        } else {
            None
        };
        return (freq, load);
    }
    // Mali devfreq (MediaTek) — cur_freq in Hz.
    let base = Path::new("/sys/class/devfreq");
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if name.contains("mali") {
                let freq = Some(GpuFreqSrc::DevfreqFreq { dir: path.clone() });
                let load = Some(GpuLoadSrc::Devfreq { dir: path });
                return (freq, load);
            }
        }
    }
    // Adreno KGSL (Qualcomm).
    let kgsl = Path::new("/sys/class/kgsl/kgsl-3d0/devfreq");
    if kgsl.exists() {
        let freq = Some(GpuFreqSrc::KgslFreq { dir: kgsl.to_path_buf() });
        let load = Some(GpuLoadSrc::Kgsl { dir: kgsl.to_path_buf() });
        return (freq, load);
    }
    (None, None)
}

/// Enumerate all thermal zones as (temp path, type string) pairs so callers
/// can pick specific CPU, GPU, PMIC, Skin, and Battery sensors by name.
fn enumerate_thermal_zones() -> Vec<(PathBuf, String)> {
    let base = Path::new("/sys/class/thermal");
    let mut zones = Vec::new();
    let Ok(entries) = std::fs::read_dir(base) else {
        return zones;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.file_name().map(|n| n.to_string_lossy().starts_with("thermal_zone")).unwrap_or(false) {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(path.join("type")) else { continue };
        let t = t.trim().to_string();
        if !t.is_empty() {
            zones.push((path.join("temp"), t));
        }
    }
    zones.sort_by(|a, b| a.0.cmp(&b.0));
    zones
}

/// Choose ONE CPU thermal zone by type name (not by index, and never a max
/// over arbitrary matched zones — readings like 100+°C came from such a pool).
/// Prefers known CPU sensor names, then falls back to any cpu/soc zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuZone {
    pub path: PathBuf,
    pub type_name: String,
}

fn choose_zone_by_priority(
    zones: &[(PathBuf, String)],
    excluded: &[PathBuf],
    preferred: &[&str],
    fallback_predicate: impl Fn(&str) -> bool,
) -> Option<CpuZone> {
    let candidates: Vec<(PathBuf, String)> = zones
        .iter()
        .filter(|(p, _)| !excluded.iter().any(|e| e == p))
        .map(|(p, t)| (p.clone(), t.to_lowercase()))
        .collect();
    for name in preferred {
        if let Some((p, t)) = candidates.iter().find(|(_, tz)| tz == name) {
            return Some(CpuZone { path: p.clone(), type_name: t.clone() });
        }
    }
    let mut sorted = candidates;
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    sorted
        .iter()
        .find(|(_, tz)| fallback_predicate(tz))
        .map(|(p, t)| CpuZone { path: p.clone(), type_name: t.clone() })
}

pub fn choose_cpu_zone(zones: &[(PathBuf, String)]) -> Option<CpuZone> {
    const PREFERRED: &[&str] = &["cpu0", "cpu", "mtktscpu", "tscpu", "tzcpu", "tjmax", "soc"];
    choose_zone_by_priority(zones, &[], PREFERRED, |tz| tz.contains("cpu"))
}

pub fn choose_gpu_zone(zones: &[(PathBuf, String)], excluded: &[PathBuf]) -> Option<CpuZone> {
    const PREFERRED: &[&str] = &[
        "gpu",
        "gpu0",
        "gpuss-0",
        "gpuss-1",
        "gpuss-0-usr",
        "gpuss-1-usr",
        "gpuss-max-step",
        "mtktsgpu",
        "tsgpu",
        "gpu-thermal",
        "gpu_therm",
        "mali",
        "kgsl-3d0",
        "adreno",
    ];
    choose_zone_by_priority(zones, excluded, PREFERRED, |tz| {
        !tz.contains("cpu")
            && !tz.contains("battery")
            && (tz.contains("gpu") || tz.contains("mali") || tz.contains("kgsl") || tz.contains("adreno"))
    })
}

pub fn choose_pmic_zone(zones: &[(PathBuf, String)], excluded: &[PathBuf]) -> Option<CpuZone> {
    const PREFERRED: &[&str] = &[
        "pmic",
        "mtktspmic",
        "pmic-thermal",
        "pmic_therm",
        "pmic-die",
        "pm8550_tz",
        "pm8450_tz",
        "pm8350_tz",
        "pm8250_tz",
        "pm8150_tz",
        "pmi8998_tz",
    ];
    choose_zone_by_priority(zones, excluded, PREFERRED, |tz| {
        !tz.contains("battery")
            && (tz.contains("pmic")
                || tz.starts_with("pm8")
                || tz.starts_with("pm7")
                || tz.starts_with("pm6")
                || tz.starts_with("pmi"))
    })
}

pub fn choose_skin_zone(zones: &[(PathBuf, String)], excluded: &[PathBuf]) -> Option<CpuZone> {
    const PREFERRED: &[&str] = &[
        "skin",
        "skin-thermal",
        "skin_therm",
        "quiet-therm",
        "quiet_therm",
        "quiet-therm-adc",
        "xo-therm",
        "xo_therm",
        "shell_back",
        "shell_front",
        "shell_frame",
        "mtktsap",
        "ap_ntc",
        "board-therm",
        "board_therm",
    ];
    choose_zone_by_priority(zones, excluded, PREFERRED, |tz| {
        tz.contains("skin")
            || tz.contains("quiet_therm")
            || tz.contains("quiet-therm")
            || tz.contains("shell_back")
            || tz.contains("xo-therm")
            || tz.contains("xo_therm")
    })
}

fn detect_cpu_policies() -> Vec<PathBuf> {
    let base = Path::new("/sys/devices/system/cpu/cpufreq");
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().map(|n| n.to_string_lossy().starts_with("policy")).unwrap_or(false) {
                // Current frequency per policy. Prefer scaling_cur_freq and
                // fall back to cpuinfo_cur_freq when the former is absent.
                let cur = path.join("scaling_cur_freq");
                let hw = path.join("cpuinfo_cur_freq");
                if cur.exists() {
                    out.push(cur);
                } else if hw.exists() {
                    out.push(hw);
                }
            }
        }
    }
    out.sort_by(|a, b| {
        policy_id(a).cmp(&policy_id(b))
    });
    out
}

fn policy_id(p: &Path) -> u64 {
    p.parent()
        .and_then(|parent| parent.file_name())
        .map(|name| {
            let s = name.to_string_lossy();
            s.strip_prefix("policy").and_then(|n| n.parse().ok()).unwrap_or(0)
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        choose_cpu_zone, choose_gpu_zone, choose_pmic_zone, choose_skin_zone, freq_to_khz,
        normalize_temp_tenths, parse_ged_freq_khz, pick_freq_paths, read_int, FreqUnit,
    };
    use std::path::PathBuf;

    #[test]
    fn thermal_zone_selectors_pick_distinct_sensors() {
        let z = |id: &str, name: &str| {
            (
                PathBuf::from(format!("/sys/class/thermal/thermal_zone{id}/temp")),
                name.to_string(),
            )
        };
        let zones = vec![
            z("0", "mtktscpu"),
            z("1", "mtktsgpu"),
            z("2", "mtktspmic"),
            z("3", "quiet-therm-adc"),
            z("4", "battery"),
        ];
        let cpu = choose_cpu_zone(&zones).unwrap();
        assert_eq!(cpu.type_name, "mtktscpu");
        let gpu = choose_gpu_zone(&zones, &[cpu.path.clone()]).unwrap();
        assert_eq!(gpu.type_name, "mtktsgpu");
        let pmic = choose_pmic_zone(&zones, &[cpu.path.clone(), gpu.path.clone()]).unwrap();
        assert_eq!(pmic.type_name, "mtktspmic");
        let skin = choose_skin_zone(&zones, &[cpu.path, gpu.path, pmic.path]).unwrap();
        assert_eq!(skin.type_name, "quiet-therm-adc");
    }

    #[test]
    fn normalize_temp_tenths_rejects_sentinels_and_scales_units() {
        assert_eq!(normalize_temp_tenths(-127_000), None);
        assert_eq!(normalize_temp_tenths(0), None);
        assert_eq!(normalize_temp_tenths(250_000), None);
        assert_eq!(normalize_temp_tenths(54_320), Some(543));
        assert_eq!(normalize_temp_tenths(425), Some(425));
        assert_eq!(normalize_temp_tenths(42), Some(420));
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("darkniusx_sampler_{}_{}", std::process::id(), name))
    }

    #[test]
    fn freq_khz_passthrough() {
        assert_eq!(freq_to_khz(886_000, FreqUnit::KHz), 886_000);
    }

    #[test]
    fn freq_hz_to_khz() {
        assert_eq!(freq_to_khz(886_000_000, FreqUnit::Hz), 886_000);
    }

    #[test]
    fn ged_freq_parses_khz() {
        assert_eq!(parse_ged_freq_khz("4 861000\n"), Some(861_000));
    }

    #[test]
    fn ged_freq_rejects_garbage_empty_and_missing_field() {
        assert_eq!(parse_ged_freq_khz(""), None);
        assert_eq!(parse_ged_freq_khz("garbage"), None);
        assert_eq!(parse_ged_freq_khz("4 not-a-freq"), None);
        assert_eq!(parse_ged_freq_khz("4"), None);
    }

    #[test]
    fn pick_freq_paths_dual_tri_and_single_cluster() {
        let p = |n: &str| PathBuf::from(format!("/sys/devices/system/cpu/cpufreq/policy{}/scaling_cur_freq", n));

        let (l, m, b) = pick_freq_paths(vec![p("0"), p("4")]);
        assert_eq!(l, Some(p("0")));
        assert_eq!(m, None);
        assert_eq!(b, Some(p("4")));

        let (l, m, b) = pick_freq_paths(vec![p("0"), p("4"), p("7")]);
        assert_eq!(l, Some(p("0")));
        assert_eq!(m, Some(p("4")));
        assert_eq!(b, Some(p("7")));

        let (l, m, b) = pick_freq_paths(vec![p("0")]);
        assert_eq!(l, Some(p("0")));
        assert_eq!(m, None);
        assert_eq!(b, None);
    }

    #[test]
    fn read_int_missing_empty_garbage_and_valid() {
        assert_eq!(read_int(temp_path("does_not_exist")), None);

        let empty = temp_path("empty");
        std::fs::write(&empty, "").unwrap();
        assert_eq!(read_int(&empty), None);
        let _ = std::fs::remove_file(&empty);

        let garbage = temp_path("garbage");
        std::fs::write(&garbage, "not a number\n").unwrap();
        assert_eq!(read_int(&garbage), None);
        let _ = std::fs::remove_file(&garbage);

        let valid = temp_path("valid");
        std::fs::write(&valid, "886000000\n").unwrap();
        assert_eq!(read_int(&valid), Some(886_000_000));
        let _ = std::fs::remove_file(&valid);
    }
}
