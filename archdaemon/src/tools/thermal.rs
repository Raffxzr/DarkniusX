// Copyright (C) 2026 Raffxzr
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

//! Thermal Killer runtime engine: models, file lock, platform abstraction,
//! reversible snapshot/restore logic, and battery safety cutoff enforcement.

use crate::core::NOTIFY_TITLE;
use crate::tools::{load_json_or_default, save_json_atomic};
use archconfig::thermal::{
    DEFAULT_POLICY, THERMAL_SPOOF_BACKING_PATH, ThermalKillerConfig, ThermalZoneAction,
    is_protected_thermal_zone_type, is_valid_policy_name, validate_and_normalize_config,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

const THERMAL_ZONES_GLOB: &str = "/sys/class/thermal/thermal_zone*";
const BATTERY_TEMP_PATH: &str = "/sys/class/power_supply/battery/temp";
const CPU_DIRS_GLOB: &str = "/sys/devices/system/cpu/cpu[0-9]*";
const INIT_RC_DIRS: [&str; 3] = ["/system/etc/init", "/vendor/etc/init", "/odm/etc/init"];
const KNOWN_THERMAL_SERVICES: [&str; 4] = [
    "thermal-engine",
    "mi_thermald",
    "thermald",
    "thermalloadalgod",
];
const THERMALCORE_PROC_NAME: &str = "darkniusx-thermalcore";
const MOUNTINFO_PATH: &str = "/proc/self/mountinfo";
const MOUNTS_PATH: &str = "/proc/mounts";
const SPOOF_BACKING_SUFFIX: &str = "/.darkniusx_thermal_spoof_temp";

const MIN_VALID_BATTERY_TEMP_C: f32 = 1.0;
const MAX_VALID_BATTERY_TEMP_C: f32 = 119.0;

const PPM_THERMAL_POLICIES: [&str; 3] = ["FORCE_LIMIT", "PWR_THRO", "THERMAL"];
const GPU_POWER_LIMITED_KNOBS: [&str; 5] = [
    "ignore_batt_oc",
    "ignore_batt_percent",
    "ignore_low_batt",
    "ignore_thermal_protect",
    "ignore_pbm_limited",
];

pub const QCOM_MSM_CORE_CONTROL_ENABLED: &str = "/sys/module/msm_thermal/core_control/enabled";
pub const QCOM_MSM_PARAMS_ENABLED: &str = "/sys/module/msm_thermal/parameters/enabled";
pub const QCOM_KGSL_THERMAL_PWRLEVEL: &str = "/sys/class/kgsl/kgsl-3d0/thermal_pwrlevel";
pub const QCOM_KGSL_THROTTLING: &str = "/sys/class/kgsl/kgsl-3d0/throttling";

pub const MTK_PPM_POLICY_STATUS: &str = "/proc/ppm/policy_status";
pub const MTK_GPUFREQ_V2_LIMIT_TABLE: &str = "/proc/gpufreqv2/limit_table";
pub const MTK_GPUFREQ_LIMIT_TABLE: &str = "/proc/gpufreq/gpufreq_limit_table";
pub const MTK_GPUFREQ_POWER_LIMITED: &str = "/proc/gpufreq/gpufreq_power_limited";
pub const MTK_FPSGO_THRM_ENABLE: &str = "/sys/kernel/fpsgo/fbt/thrm_enable";
pub const MTK_FPSGO_THRM_TEMP_TH: &str = "/sys/kernel/fpsgo/fbt/thrm_temp_th";
pub const MTK_FPSGO_THRM_LIMIT_CPU: &str = "/sys/kernel/fpsgo/fbt/thrm_limit_cpu";
pub const MTK_FPSGO_THRM_SUB_CPU: &str = "/sys/kernel/fpsgo/fbt/thrm_sub_cpu";
pub const MTK_EARA_ENABLE: &str = "/sys/kernel/eara_thermal/enable";
pub const MTK_WMT_TX_THRO: &str = "/proc/wmt_tm/tx_thro";
pub const MTK_WMT_TX_THRO_LIMIT: &str = "/proc/wmt_tm/tx_thro_limit";
pub const MTK_BATOC_PROTECT_STOP: &str = "/proc/mtk_batoc_throttling/battery_oc_protect_stop";

pub const XIAOMI_CPU_LIMITS_PATH: &str = "/sys/devices/virtual/thermal/thermal_message/cpu_limits";

pub const KERNEL_PANIC_PATHS: [&str; 4] = [
    "/proc/sys/kernel/panic",
    "/proc/sys/kernel/panic_on_warn",
    "/proc/sys/kernel/panic_on_oops",
    "/proc/sys/kernel/softlockup_panic",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThermalZoneInfo {
    pub name: String,
    pub path: String,
    pub zone_type: String,
    pub mode: Option<String>,
    pub policy: Option<String>,
    pub available_policies: Vec<String>,
    pub temp_mc: Option<i64>,
    pub has_temp: bool,
    pub protected: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThermalRuntimeSnapshot {
    pub engaged: bool,
    pub reason: String,
    pub active_package: Option<String>,
    pub zone_action: ThermalZoneAction,
    pub spoof_temp_c: Option<i32>,
    pub safety_tripped: bool,
    pub safety_tripped_temp_c: Option<f32>,
    pub safety_sensor_unavailable: bool,
    pub paused_thermalcore: bool,
    pub thermalservice_overridden: bool,
    pub xiaomi_cpu_limits_unlocked: bool,
    pub xiaomi_cpus: Vec<String>,
    pub zone_modes: BTreeMap<String, String>,
    pub zone_policies: BTreeMap<String, String>,
    pub spoofed_mounts: Vec<String>,
    pub stopped_services: Vec<String>,
    pub sysfs_values: BTreeMap<String, String>,
    pub ppm_policies: BTreeMap<u32, String>,
    pub kernel_panics: BTreeMap<String, String>,
    pub gpufreq_v2_limit_table_touched: bool,
    pub gpufreq_v2_limit_table_orig: BTreeMap<u32, String>,
    pub gpufreq_limit_table_touched: bool,
    pub gpufreq_limit_table_orig: BTreeMap<u32, String>,
    pub gpufreq_power_limited_touched: bool,
    pub gpufreq_power_limited_orig: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThermalRuntimeStatus {
    pub engaged: bool,
    pub reason: String,
    pub active_package: Option<String>,
    pub safety_tripped: bool,
    pub safety_tripped_temp_c: Option<f32>,
    pub safety_sensor_unavailable: bool,
    pub battery_temp_c: Option<f32>,
    pub soc_temp_c: Option<f32>,
    pub paused_thermalcore: bool,
    pub active_zone_count: usize,
    pub spoofed_mount_count: usize,
    pub stopped_service_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThermalCapabilities {
    pub vendor: String,
    pub has_qualcomm: bool,
    pub has_mediatek: bool,
    pub has_xiaomi: bool,
    pub has_battery_sensor: bool,
    pub controllable_zone_count: usize,
    pub protected_zone_count: usize,
    pub available_policies: Vec<String>,
    pub has_thermal_services: bool,
    pub has_kernel_panic_nodes: bool,
    pub spoof_supported: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalStatusResponse {
    pub experimental_enabled: bool,
    pub config: ThermalKillerConfig,
    pub runtime: ThermalRuntimeStatus,
    pub capabilities: ThermalCapabilities,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DisengageReason {
    Manual,
    ModeOff,
    AutoExit,
    ExperimentalDisabled,
    SafetyTrip { temp_c: f32 },
    SensorUnavailable,
    Shutdown,
    Reconcile,
}

impl DisengageReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::ModeOff => "mode_off",
            Self::AutoExit => "auto_exit",
            Self::ExperimentalDisabled => "experimental_disabled",
            Self::SafetyTrip { .. } => "safety_trip",
            Self::SensorUnavailable => "sensor_unavailable",
            Self::Shutdown => "shutdown",
            Self::Reconcile => "reconcile",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DisengageOutcome {
    pub restored: bool,
    pub paused_thermalcore: bool,
}

/// Exclusive `flock(LOCK_EX)` guard synchronizing CLI and daemon thermal operations.
pub struct ThermalFileLock {
    file: File,
}

impl ThermalFileLock {
    pub fn acquire(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        loop {
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
            if rc == 0 {
                return Ok(Self { file });
            }
            let err = io::Error::last_os_error();
            if err.kind() != io::ErrorKind::Interrupted {
                return Err(err);
            }
        }
    }
}

impl Drop for ThermalFileLock {
    fn drop(&mut self) {
        let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// Hardware interaction seam so the core engine runs under mock unit tests on Linux hosts.
pub trait ThermalPlatform {
    fn list_thermal_zones(&self) -> Vec<ThermalZoneInfo>;
    fn path_exists(&self, path: &str) -> bool;
    fn read_node(&self, path: &str) -> Option<String>;
    fn write_node(&mut self, path: &str, value: &str) -> Result<(), String>;
    fn write_spoof_backing_file(&mut self, temp_mc: i64) -> Result<(), String>;
    fn remove_spoof_backing_file(&mut self) -> Result<(), String>;
    fn list_spoof_mounts(&self) -> Vec<String>;
    fn bind_mount_ro(&mut self, src: &str, target: &str) -> Result<String, String>;
    fn unmount(&mut self, target: &str) -> Result<(), String>;
    fn list_running_thermal_services(&self) -> Vec<String>;
    fn stop_service(&mut self, name: &str) -> Result<(), String>;
    fn start_service(&mut self, name: &str) -> Result<(), String>;
    fn thermalservice_override(&mut self, status: i32) -> Result<(), String>;
    fn thermalservice_reset(&mut self) -> Result<(), String>;
    fn cpu_max_freqs(&self) -> Vec<(String, u64)>;
    fn read_battery_temp_c(&self) -> Option<f32>;
    fn read_soc_temp_c(&self) -> Option<f32>;
    fn is_thermalcore_running(&self) -> bool;
    fn stop_thermalcore(&mut self) -> Result<(), String>;
    fn restart_thermalcore(&mut self) -> Result<(), String>;
    fn notify(&mut self, title: &str, message: &str);
}

/// Fail-closed check: missing, empty, or whitespace-only zone types are treated as protected.
pub fn is_zone_protected(zone_type: &str) -> bool {
    let trimmed = zone_type.trim();
    trimmed.is_empty() || is_protected_thermal_zone_type(trimmed)
}

fn sanitize_battery_temp(raw: Option<f32>) -> Option<f32> {
    raw.filter(|t| (MIN_VALID_BATTERY_TEMP_C..=MAX_VALID_BATTERY_TEMP_C).contains(t))
}

fn is_valid_service_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

fn is_candidate_thermal_service(name: &str) -> bool {
    if !is_valid_service_name(name) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if lower.contains("darkniusx") || lower == "thermalservice" {
        return false;
    }
    lower.contains("thermal")
}

fn is_spoof_backing_root(root: &str) -> bool {
    let cleaned = root.strip_suffix("//deleted").unwrap_or(root);
    cleaned == THERMAL_SPOOF_BACKING_PATH || cleaned.ends_with(SPOOF_BACKING_SUFFIX)
}

fn parse_mountinfo_spoof_targets(content: &str) -> Vec<String> {
    let mut targets = BTreeSet::new();
    for line in content.lines() {
        let mut fields = line.split(' ');
        let (Some(_id), Some(_parent), Some(_dev), Some(root), Some(mount_point)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        if is_spoof_backing_root(root) {
            targets.insert(mount_point.replace("\\040", " "));
        }
    }
    targets.into_iter().collect()
}

fn parse_mounts_spoof_targets(content: &str) -> Vec<String> {
    let mut targets = BTreeSet::new();
    for line in content.lines() {
        let mut fields = line.split_whitespace();
        let (Some(source), Some(target)) = (fields.next(), fields.next()) else {
            continue;
        };
        if is_spoof_backing_root(source) {
            targets.insert(target.replace("\\040", " "));
        }
    }
    targets.into_iter().collect()
}

fn find_matching_pids(proc_name: &str) -> Vec<i32> {
    let self_pid = std::process::id();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut pids = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid_u32) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid_u32 == self_pid {
            continue;
        }
        let Ok(pid) = i32::try_from(pid_u32) else {
            continue;
        };

        let proc_path = entry.path();
        let mut matched = false;
        if let Ok(raw_cmd) = fs::read(proc_path.join("cmdline")) {
            let first_arg = raw_cmd.split(|&b| b == 0).next().unwrap_or(&[]);
            if let Ok(cmd_str) = std::str::from_utf8(first_arg) {
                let base = cmd_str.rsplit('/').next().unwrap_or(cmd_str);
                if base == proc_name {
                    matched = true;
                }
            }
        }
        // Linux comm is truncated to 15 bytes, so only match comm for short process names.
        if !matched
            && proc_name.len() <= 15
            && let Ok(comm) = fs::read_to_string(proc_path.join("comm"))
            && comm.trim() == proc_name
        {
            matched = true;
        }
        if matched {
            pids.push(pid);
        }
    }
    pids
}

fn run_command_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|err| format!("failed to execute {program}: {err}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    Err(if detail.is_empty() {
        format!("{program} exited with status {:?}", out.status.code())
    } else {
        format!("{program} failed: {detail}")
    })
}

fn is_battery_fallback_zone_type(zone_type: &str) -> bool {
    let lower = zone_type.trim().to_ascii_lowercase();
    is_protected_thermal_zone_type(&lower) && (lower.contains("batt") || lower.contains("bms"))
}

fn is_soc_zone_hint(zone_type: &str) -> bool {
    let lower = zone_type.trim().to_ascii_lowercase();
    lower.contains("cpu")
        || lower.contains("soc")
        || lower.contains("mtktscpu")
        || lower.contains("tsens")
        || lower.contains("cluster")
        || lower.contains("gpu")
        || lower.contains("ap_")
}

fn chmod_0644(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
    }
}

fn chmod_0444(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o444));
    }
}

fn bracket_prop_key(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    Some(&rest[..end])
}

fn is_running_init_svc_prop_line(line: &str) -> Option<String> {
    let key = bracket_prop_key(line)?;
    let svc_name = key.strip_prefix("init.svc.")?;
    let value_part = line.split("]: [").nth(1)?.strip_suffix(']')?;
    if value_part == "running" && is_candidate_thermal_service(svc_name) {
        Some(svc_name.to_string())
    } else {
        None
    }
}

/// Real Android sysfs/procfs/mount/service implementation of `ThermalPlatform`.
pub struct LiveThermalPlatform;

impl ThermalPlatform for LiveThermalPlatform {
    fn list_thermal_zones(&self) -> Vec<ThermalZoneInfo> {
        let mut zones = Vec::new();
        let Ok(paths) = glob::glob(THERMAL_ZONES_GLOB) else {
            return zones;
        };
        for zone_path in paths.flatten() {
            let Some(name) = zone_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(path_str) = zone_path.to_str() else {
                continue;
            };
            let zone_type = fs::read_to_string(zone_path.join("type"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let protected = is_zone_protected(&zone_type);
            let mode = fs::read_to_string(zone_path.join("mode"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let policy = fs::read_to_string(zone_path.join("policy"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let available_policies = fs::read_to_string(zone_path.join("available_policies"))
                .map(|s| s.split_whitespace().map(str::to_string).collect())
                .unwrap_or_default();
            let temp_path = zone_path.join("temp");
            let has_temp = temp_path.exists();
            let temp_mc = if has_temp {
                fs::read_to_string(&temp_path)
                    .ok()
                    .and_then(|s| s.trim().parse::<i64>().ok())
            } else {
                None
            };
            zones.push(ThermalZoneInfo {
                name: name.to_string(),
                path: path_str.to_string(),
                zone_type,
                mode,
                policy,
                available_policies,
                temp_mc,
                has_temp,
                protected,
            });
        }
        zones.sort_by(|a, b| a.name.cmp(&b.name));
        zones
    }

    fn path_exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn read_node(&self, path: &str) -> Option<String> {
        fs::read_to_string(path)
            .ok()
            .map(|s| s.trim_end_matches(&['\n', '\r'][..]).to_string())
    }

    fn write_node(&mut self, path: &str, value: &str) -> Result<(), String> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(format!("node does not exist: {path}"));
        }
        chmod_0644(p);
        fs::write(p, value).map_err(|err| format!("failed to write {path}: {err}"))
    }

    fn write_spoof_backing_file(&mut self, temp_mc: i64) -> Result<(), String> {
        let p = Path::new(THERMAL_SPOOF_BACKING_PATH);
        if p.exists() {
            chmod_0644(p);
        }
        fs::write(p, format!("{temp_mc}\n"))
            .map_err(|err| format!("failed to write {THERMAL_SPOOF_BACKING_PATH}: {err}"))?;
        chmod_0444(p);
        Ok(())
    }

    fn remove_spoof_backing_file(&mut self) -> Result<(), String> {
        let p = Path::new(THERMAL_SPOOF_BACKING_PATH);
        if !p.exists() {
            return Ok(());
        }
        chmod_0644(p);
        match fs::remove_file(p) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(format!("failed to remove {THERMAL_SPOOF_BACKING_PATH}: {err}")),
        }
    }

    fn list_spoof_mounts(&self) -> Vec<String> {
        let mut mounts = BTreeSet::new();
        if let Ok(content) = fs::read_to_string(MOUNTINFO_PATH) {
            for target in parse_mountinfo_spoof_targets(&content) {
                mounts.insert(target);
            }
        }
        if let Ok(content) = fs::read_to_string(MOUNTS_PATH) {
            for target in parse_mounts_spoof_targets(&content) {
                mounts.insert(target);
            }
        }
        mounts.into_iter().collect()
    }

    fn bind_mount_ro(&mut self, src: &str, target: &str) -> Result<String, String> {
        let resolved = fs::canonicalize(target)
            .ok()
            .and_then(|p| p.to_str().map(str::to_string))
            .unwrap_or_else(|| target.to_string());
        let c_src = CString::new(src).map_err(|err| format!("invalid mount source path: {err}"))?;
        let c_dst =
            CString::new(resolved.as_str()).map_err(|err| format!("invalid mount target path: {err}"))?;

        let rc_bind = unsafe {
            libc::mount(
                c_src.as_ptr(),
                c_dst.as_ptr(),
                std::ptr::null(),
                libc::MS_BIND,
                std::ptr::null(),
            )
        };
        if rc_bind != 0 {
            let syscall_err = io::Error::last_os_error();
            if let Err(cmd_err) = run_command_checked("mount", &["--bind", src, &resolved]) {
                return Err(format!(
                    "bind mount failed on {resolved}: syscall={syscall_err}; fallback={cmd_err}"
                ));
            }
        }

        // Linux ignores MS_RDONLY on the initial MS_BIND call, so remount read-only explicitly.
        let rc_ro = unsafe {
            libc::mount(
                c_src.as_ptr(),
                c_dst.as_ptr(),
                std::ptr::null(),
                libc::MS_BIND | libc::MS_REMOUNT | libc::MS_RDONLY,
                std::ptr::null(),
            )
        };
        if rc_ro != 0 {
            let syscall_err = io::Error::last_os_error();
            if let Err(cmd_err) =
                run_command_checked("mount", &["-o", "remount,bind,ro", &resolved])
            {
                let _ = self.unmount(&resolved);
                return Err(format!(
                    "remount ro failed on {resolved}: syscall={syscall_err}; fallback={cmd_err}"
                ));
            }
        }

        Ok(resolved)
    }

    fn unmount(&mut self, target: &str) -> Result<(), String> {
        let c_dst =
            CString::new(target).map_err(|err| format!("invalid unmount target path: {err}"))?;
        let rc = unsafe { libc::umount2(c_dst.as_ptr(), libc::MNT_DETACH) };
        if rc == 0 {
            return Ok(());
        }
        let syscall_err = io::Error::last_os_error();
        if syscall_err.raw_os_error() == Some(libc::EINVAL) {
            return Ok(());
        }
        match run_command_checked("umount", &["-l", target]) {
            Ok(()) => Ok(()),
            Err(cmd_err) => {
                let lower = cmd_err.to_ascii_lowercase();
                if lower.contains("not mounted") || lower.contains("invalid argument") {
                    Ok(())
                } else {
                    Err(format!(
                        "unmount failed on {target}: syscall={syscall_err}; fallback={cmd_err}"
                    ))
                }
            }
        }
    }

    fn list_running_thermal_services(&self) -> Vec<String> {
        let mut candidates = BTreeSet::new();
        for name in KNOWN_THERMAL_SERVICES {
            candidates.insert(name.to_string());
        }
        for dir in INIT_RC_DIRS {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(content) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                for line in content.lines() {
                    let trimmed = line.trim_start();
                    if let Some(rest) = trimmed.strip_prefix("service ")
                        && let Some(name) = rest.split_whitespace().next()
                        && is_candidate_thermal_service(name)
                    {
                        candidates.insert(name.to_string());
                    }
                }
            }
        }

        let mut running = BTreeSet::new();
        for name in candidates {
            if crate::sysprop::get(&format!("init.svc.{name}")).as_deref() == Some("running") {
                running.insert(name);
            }
        }

        if let Ok(out) = Command::new("getprop").output()
            && out.status.success()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                if let Some(name) = is_running_init_svc_prop_line(line) {
                    running.insert(name);
                }
            }
        }

        running.into_iter().collect()
    }

    fn stop_service(&mut self, name: &str) -> Result<(), String> {
        if !is_candidate_thermal_service(name) {
            return Err(format!("refusing to stop non-thermal or protected service: {name}"));
        }
        run_command_checked("stop", &[name])
    }

    fn start_service(&mut self, name: &str) -> Result<(), String> {
        if !is_candidate_thermal_service(name) {
            return Err(format!("refusing to start non-thermal or protected service: {name}"));
        }
        run_command_checked("start", &[name])
    }

    fn thermalservice_override(&mut self, status: i32) -> Result<(), String> {
        let status_str = status.to_string();
        run_command_checked("cmd", &["thermalservice", "override-status", &status_str])
    }

    fn thermalservice_reset(&mut self) -> Result<(), String> {
        run_command_checked("cmd", &["thermalservice", "reset"])
    }

    fn cpu_max_freqs(&self) -> Vec<(String, u64)> {
        let mut cpus = Vec::new();
        let Ok(paths) = glob::glob(CPU_DIRS_GLOB) else {
            return cpus;
        };
        for path in paths.flatten() {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Ok(raw) = fs::read_to_string(path.join("cpufreq/cpuinfo_max_freq")) else {
                continue;
            };
            if let Ok(freq) = raw.trim().parse::<u64>()
                && freq > 0
            {
                cpus.push((name.to_string(), freq));
            }
        }
        cpus.sort_by(|a, b| a.0.cmp(&b.0));
        cpus
    }

    fn read_battery_temp_c(&self) -> Option<f32> {
        if let Ok(raw) = fs::read_to_string(BATTERY_TEMP_PATH)
            && let Ok(deci_c) = raw.trim().parse::<f32>()
            && let Some(temp) = sanitize_battery_temp(Some(deci_c / 10.0))
        {
            return Some(temp);
        }
        for zone in self.list_thermal_zones() {
            if is_battery_fallback_zone_type(&zone.zone_type)
                && let Some(mc) = zone.temp_mc
                && let Some(temp) = sanitize_battery_temp(Some(mc as f32 / 1000.0))
            {
                return Some(temp);
            }
        }
        None
    }

    fn read_soc_temp_c(&self) -> Option<f32> {
        let mut hinted_max: Option<f32> = None;
        let mut fallback_max: Option<f32> = None;
        for zone in self.list_thermal_zones() {
            if is_zone_protected(&zone.zone_type) || zone.protected {
                continue;
            }
            let Some(mc) = zone.temp_mc else {
                continue;
            };
            let temp_c = mc as f32 / 1000.0;
            if !(1.0..=150.0).contains(&temp_c) {
                continue;
            }
            if is_soc_zone_hint(&zone.zone_type) {
                hinted_max = Some(hinted_max.map_or(temp_c, |cur| cur.max(temp_c)));
            }
            fallback_max = Some(fallback_max.map_or(temp_c, |cur| cur.max(temp_c)));
        }
        hinted_max.or(fallback_max)
    }

    fn is_thermalcore_running(&self) -> bool {
        !find_matching_pids(THERMALCORE_PROC_NAME).is_empty()
    }

    fn stop_thermalcore(&mut self) -> Result<(), String> {
        let pids = find_matching_pids(THERMALCORE_PROC_NAME);
        if pids.is_empty() {
            return Ok(());
        }
        for pid in pids {
            let _ = unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(50));
            if find_matching_pids(THERMALCORE_PROC_NAME).is_empty() {
                return Ok(());
            }
        }
        for pid in find_matching_pids(THERMALCORE_PROC_NAME) {
            let _ = unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        thread::sleep(Duration::from_millis(100));
        if find_matching_pids(THERMALCORE_PROC_NAME).is_empty() {
            Ok(())
        } else {
            Err("darkniusx-thermalcore still running after SIGKILL".to_string())
        }
    }

    fn restart_thermalcore(&mut self) -> Result<(), String> {
        crate::util::runthermalcore();
        Ok(())
    }

    fn notify(&mut self, title: &str, message: &str) {
        crate::util::notify(title, message, false, 0, None);
    }
}

fn format_temp_c(temp_c: f32) -> String {
    if temp_c.fract().abs() < 0.05 {
        format!("{temp_c:.0}")
    } else {
        format!("{temp_c:.1}")
    }
}

fn write_marker(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create marker dir {}: {err}", parent.display()))?;
    }
    fs::write(path, contents)
        .map_err(|err| format!("failed to write marker {}: {err}", path.display()))?;
    chmod_0644(path);
    Ok(())
}

fn remove_marker(path: &Path) {
    if let Err(err) = fs::remove_file(path)
        && err.kind() != io::ErrorKind::NotFound
    {
        crate::log_warn!(
            "tools::thermal",
            "failed to remove marker path={} err={}",
            path.display(),
            err
        );
    }
}

fn load_snapshot_if_present(state_path: &Path) -> Option<ThermalRuntimeSnapshot> {
    state_path.exists().then(|| load_json_or_default(state_path))
}

fn persist_snapshot(state_path: &Path, snapshot: &ThermalRuntimeSnapshot) {
    if let Err(err) = save_json_atomic(state_path, snapshot) {
        crate::log_warn!(
            "tools::thermal",
            "failed to persist state path={} err={}",
            state_path.display(),
            err
        );
    }
}

fn has_recorded_mutations(snapshot: &ThermalRuntimeSnapshot) -> bool {
    snapshot.engaged
        || snapshot.paused_thermalcore
        || snapshot.thermalservice_overridden
        || snapshot.xiaomi_cpu_limits_unlocked
        || !snapshot.zone_modes.is_empty()
        || !snapshot.zone_policies.is_empty()
        || !snapshot.spoofed_mounts.is_empty()
        || !snapshot.stopped_services.is_empty()
        || !snapshot.sysfs_values.is_empty()
        || !snapshot.ppm_policies.is_empty()
        || !snapshot.kernel_panics.is_empty()
        || snapshot.gpufreq_v2_limit_table_touched
        || snapshot.gpufreq_limit_table_touched
        || snapshot.gpufreq_power_limited_touched
}

fn is_zone_temp_mounted(mounts: &[String], target: &str, zone_name: &str) -> bool {
    let suffix = format!("/{zone_name}/temp");
    mounts
        .iter()
        .any(|m| m == target || (m.ends_with(&suffix) && m.contains("/thermal/")))
}

fn snapshot_and_write<P: ThermalPlatform>(
    platform: &mut P,
    bucket: &mut BTreeMap<String, String>,
    path: &str,
    value: &str,
) {
    if !platform.path_exists(path) {
        return;
    }
    let orig = platform.read_node(path);
    match platform.write_node(path, value) {
        Ok(()) => {
            if let Some(prev) = orig {
                bucket.insert(path.to_string(), prev);
            }
        }
        Err(err) => {
            crate::log_warn!("tools::thermal", "node write failed path={} err={}", path, err);
        }
    }
}

fn parse_ppm_policy_index(line: &str) -> Option<u32> {
    if !PPM_THERMAL_POLICIES.iter().any(|policy| line.contains(policy)) {
        return None;
    }
    let idx_str = line.split('[').nth(1)?.split(']').next()?.trim();
    idx_str.parse::<u32>().ok()
}

fn parse_ppm_policy_enabled(line: &str) -> Option<bool> {
    if line.contains("disabled") {
        Some(false)
    } else if line.contains("enabled") {
        Some(true)
    } else {
        None
    }
}

fn parse_limit_table_rows(content: &str, max_index: u32) -> BTreeMap<u32, String> {
    let mut rows = BTreeMap::new();
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let (Some(idx_s), Some(v1), Some(v2), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(idx) = idx_s.parse::<u32>() else {
            continue;
        };
        if idx > max_index {
            continue;
        }
        if matches!(v1, "0" | "1" | "-1") && matches!(v2, "0" | "1" | "-1") {
            rows.insert(idx, format!("{v1} {v2}"));
        }
    }
    rows
}

fn parse_gpufreq_power_limited_states(content: &str) -> BTreeMap<String, String> {
    let mut states = BTreeMap::new();
    for line in content.lines() {
        for knob in GPU_POWER_LIMITED_KNOBS {
            let Some(idx) = line.find(knob) else {
                continue;
            };
            let rest = line[idx + knob.len()..].trim_start_matches(|c: char| {
                c == ':' || c == '=' || c.is_whitespace()
            });
            let val = rest.split_whitespace().next().unwrap_or("");
            if val == "0" || val == "1" {
                states.insert(knob.to_string(), val.to_string());
            }
        }
    }
    states
}

fn enforce_safety_reenable<P: ThermalPlatform>(platform: &mut P) {
    for zone in platform.list_thermal_zones() {
        if is_zone_protected(&zone.zone_type) || zone.protected || zone.mode.is_none() {
            continue;
        }
        let mode_path = format!("{}/mode", zone.path);
        if let Err(err) = platform.write_node(&mode_path, "enabled") {
            crate::log_warn!(
                "tools::thermal",
                "safety re-enable zone failed path={} err={}",
                mode_path,
                err
            );
        }
    }

    for (path, safe_val) in [
        (MTK_EARA_ENABLE, "1"),
        (MTK_FPSGO_THRM_ENABLE, "1"),
        (MTK_FPSGO_THRM_TEMP_TH, "65"),
        (MTK_BATOC_PROTECT_STOP, "stop 0"),
        (QCOM_MSM_CORE_CONTROL_ENABLED, "1"),
        (QCOM_MSM_PARAMS_ENABLED, "Y"),
        (QCOM_KGSL_THROTTLING, "1"),
    ] {
        if platform.path_exists(path)
            && let Err(err) = platform.write_node(path, safe_val)
        {
            crate::log_warn!(
                "tools::thermal",
                "safety re-enable node failed path={} err={}",
                path,
                err
            );
        }
    }

    if platform.path_exists(MTK_GPUFREQ_POWER_LIMITED) {
        for knob in GPU_POWER_LIMITED_KNOBS {
            if let Err(err) = platform.write_node(MTK_GPUFREQ_POWER_LIMITED, &format!("{knob} 0")) {
                crate::log_warn!(
                    "tools::thermal",
                    "safety re-enable gpufreq_power_limited failed knob={} err={}",
                    knob,
                    err
                );
            }
        }
    }

    if let Some(ppm_content) = platform.read_node(MTK_PPM_POLICY_STATUS) {
        for line in ppm_content.lines() {
            if let Some(idx) = parse_ppm_policy_index(line)
                && let Err(err) = platform.write_node(MTK_PPM_POLICY_STATUS, &format!("{idx} 1"))
            {
                crate::log_warn!(
                    "tools::thermal",
                    "safety re-enable ppm failed idx={} err={}",
                    idx,
                    err
                );
            }
        }
    }

    if platform.path_exists(XIAOMI_CPU_LIMITS_PATH) {
        for (cpu, _) in platform.cpu_max_freqs() {
            if let Err(err) = platform.write_node(XIAOMI_CPU_LIMITS_PATH, &format!("{cpu} 0")) {
                crate::log_warn!(
                    "tools::thermal",
                    "safety re-enable xiaomi cpu_limits failed cpu={} err={}",
                    cpu,
                    err
                );
            }
        }
    }
}

/// Snapshot current hardware state and engage Thermal Killer according to `cfg`.
/// Returns `Ok(true)` when engaged, or `Ok(false)` when refused by the fail-closed
/// battery safety gate.
#[allow(clippy::too_many_arguments)]
pub fn engage_with_platform<P: ThermalPlatform>(
    platform: &mut P,
    cfg: &ThermalKillerConfig,
    reason: &str,
    active_package: Option<&str>,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    thermalcore_enabled: bool,
) -> Result<bool, String> {
    let mut normalized = cfg.clone();
    validate_and_normalize_config(&mut normalized);

    let stale_snapshot = load_snapshot_if_present(state_path);
    let has_stale = stale_snapshot.as_ref().is_some_and(has_recorded_mutations)
        || !platform.list_spoof_mounts().is_empty()
        || active_marker.exists();
    let mut inherited_paused_thermalcore = false;
    if has_stale {
        let outcome = disengage_with_platform(
            platform,
            DisengageReason::Reconcile,
            state_path,
            active_marker,
            safety_marker,
            false,
        )?;
        inherited_paused_thermalcore = outcome.paused_thermalcore;
    }

    if normalized.safety_enabled {
        match sanitize_battery_temp(platform.read_battery_temp_c()) {
            None => {
                if inherited_paused_thermalcore && thermalcore_enabled {
                    let _ = platform.restart_thermalcore();
                }
                let blocked = ThermalRuntimeSnapshot {
                    engaged: false,
                    reason: DisengageReason::SensorUnavailable.as_str().to_string(),
                    safety_tripped: false,
                    safety_tripped_temp_c: None,
                    safety_sensor_unavailable: true,
                    ..Default::default()
                };
                persist_snapshot(state_path, &blocked);
                crate::log_warn!(
                    "tools::thermal",
                    "engage refused: battery temperature sensor unavailable"
                );
                return Ok(false);
            }
            Some(temp_c) if temp_c >= normalized.safety_temp_c as f32 => {
                if has_stale {
                    let _ = disengage_with_platform(
                        platform,
                        DisengageReason::SafetyTrip { temp_c },
                        state_path,
                        active_marker,
                        safety_marker,
                        false,
                    )?;
                    if inherited_paused_thermalcore && thermalcore_enabled {
                        let _ = platform.restart_thermalcore();
                    }
                } else {
                    let temp_label = format_temp_c(temp_c);
                    let _ = write_marker(safety_marker, &format!("{temp_label}\n"));
                    let tripped = ThermalRuntimeSnapshot {
                        engaged: false,
                        reason: DisengageReason::SafetyTrip { temp_c }.as_str().to_string(),
                        safety_tripped: true,
                        safety_tripped_temp_c: Some(temp_c),
                        safety_sensor_unavailable: false,
                        ..Default::default()
                    };
                    persist_snapshot(state_path, &tripped);
                    platform.notify(
                        NOTIFY_TITLE,
                        &format!("Thermal Killer paused: battery reached {temp_label}°C"),
                    );
                }
                crate::log_warn!(
                    "tools::thermal",
                    "engage refused: battery safety cutoff temp_c={} limit_c={}",
                    temp_c,
                    normalized.safety_temp_c
                );
                return Ok(false);
            }
            Some(_) => {}
        }
    }

    let mut snapshot = ThermalRuntimeSnapshot {
        engaged: true,
        reason: reason.to_string(),
        active_package: active_package.map(str::to_string),
        zone_action: normalized.zone_action,
        spoof_temp_c: (normalized.zone_action == ThermalZoneAction::Spoof)
            .then_some(normalized.spoof_temp_c),
        safety_tripped: false,
        safety_tripped_temp_c: None,
        safety_sensor_unavailable: false,
        paused_thermalcore: inherited_paused_thermalcore,
        ..Default::default()
    };

    if !snapshot.paused_thermalcore && platform.is_thermalcore_running() {
        match platform.stop_thermalcore() {
            Ok(()) => snapshot.paused_thermalcore = true,
            Err(err) => {
                crate::log_warn!("tools::thermal", "failed to pause thermalcore err={}", err);
                if !platform.is_thermalcore_running() {
                    snapshot.paused_thermalcore = true;
                }
            }
        }
    }

    if let Err(err) = write_marker(active_marker, "1\n") {
        crate::log_warn!("tools::thermal", "failed to create active marker err={}", err);
    }
    remove_marker(safety_marker);

    let zones = platform.list_thermal_zones();
    match normalized.zone_action {
        ThermalZoneAction::Off => {}
        ThermalZoneAction::Disable => {
            for zone in &zones {
                if is_zone_protected(&zone.zone_type) || zone.protected {
                    continue;
                }
                if let Some(orig_mode) = &zone.mode {
                    let mode_path = format!("{}/mode", zone.path);
                    match platform.write_node(&mode_path, "disabled") {
                        Ok(()) => {
                            snapshot.zone_modes.insert(zone.path.clone(), orig_mode.clone());
                        }
                        Err(err) => {
                            crate::log_warn!(
                                "tools::thermal",
                                "zone disable failed path={} err={}",
                                mode_path,
                                err
                            );
                        }
                    }
                }
            }
        }
        ThermalZoneAction::Spoof => {
            let temp_mc = i64::from(normalized.spoof_temp_c) * 1000;
            if let Err(err) = platform.write_spoof_backing_file(temp_mc) {
                crate::log_warn!(
                    "tools::thermal",
                    "failed to write spoof backing file err={}",
                    err
                );
            } else {
                let existing_mounts = platform.list_spoof_mounts();
                for zone in &zones {
                    if is_zone_protected(&zone.zone_type) || zone.protected || !zone.has_temp {
                        continue;
                    }
                    let target = format!("{}/temp", zone.path);
                    if is_zone_temp_mounted(&existing_mounts, &target, &zone.name) {
                        if let Some(found) = existing_mounts.iter().find(|m| {
                            let suffix = format!("/{}/temp", zone.name);
                            m.as_str() == target
                                || (m.ends_with(&suffix) && m.contains("/thermal/"))
                        }) && !snapshot.spoofed_mounts.contains(found)
                        {
                            snapshot.spoofed_mounts.push(found.clone());
                        }
                        continue;
                    }
                    match platform.bind_mount_ro(THERMAL_SPOOF_BACKING_PATH, &target) {
                        Ok(mounted_path) => {
                            if !snapshot.spoofed_mounts.contains(&mounted_path) {
                                snapshot.spoofed_mounts.push(mounted_path);
                            }
                        }
                        Err(err) => {
                            crate::log_warn!(
                                "tools::thermal",
                                "bind mount spoof failed target={} err={}",
                                target,
                                err
                            );
                        }
                    }
                }
            }
        }
    }

    if normalized.policy != DEFAULT_POLICY {
        for zone in &zones {
            if is_zone_protected(&zone.zone_type) || zone.protected {
                continue;
            }
            if !zone.available_policies.iter().any(|p| p == &normalized.policy) {
                continue;
            }
            if let Some(orig_policy) = &zone.policy {
                let policy_path = format!("{}/policy", zone.path);
                match platform.write_node(&policy_path, &normalized.policy) {
                    Ok(()) => {
                        snapshot
                            .zone_policies
                            .insert(zone.path.clone(), orig_policy.clone());
                    }
                    Err(err) => {
                        crate::log_warn!(
                            "tools::thermal",
                            "zone policy write failed path={} err={}",
                            policy_path,
                            err
                        );
                    }
                }
            }
        }
    }

    if normalized.stop_services {
        for svc in platform.list_running_thermal_services() {
            if svc.to_ascii_lowercase().contains("darkniusx") {
                continue;
            }
            match platform.stop_service(&svc) {
                Ok(()) => snapshot.stopped_services.push(svc),
                Err(err) => {
                    crate::log_warn!("tools::thermal", "stop service failed svc={} err={}", svc, err);
                }
            }
        }
        match platform.thermalservice_override(0) {
            Ok(()) => snapshot.thermalservice_overridden = true,
            Err(err) => {
                crate::log_warn!(
                    "tools::thermal",
                    "thermalservice override failed err={}",
                    err
                );
            }
        }
    }

    if normalized.soc_unlock {
        // Qualcomm
        for (path, val) in [
            (QCOM_MSM_CORE_CONTROL_ENABLED, "0"),
            (QCOM_MSM_PARAMS_ENABLED, "N"),
            (QCOM_KGSL_THERMAL_PWRLEVEL, "0"),
            (QCOM_KGSL_THROTTLING, "0"),
        ] {
            snapshot_and_write(platform, &mut snapshot.sysfs_values, path, val);
        }

        // MediaTek PPM thermal policies
        if let Some(ppm_content) = platform.read_node(MTK_PPM_POLICY_STATUS) {
            for line in ppm_content.lines() {
                if let Some(idx) = parse_ppm_policy_index(line)
                    && parse_ppm_policy_enabled(line) == Some(true)
                {
                    match platform.write_node(MTK_PPM_POLICY_STATUS, &format!("{idx} 0")) {
                        Ok(()) => {
                            snapshot.ppm_policies.insert(idx, "1".to_string());
                        }
                        Err(err) => {
                            crate::log_warn!(
                                "tools::thermal",
                                "ppm disable failed idx={} err={}",
                                idx,
                                err
                            );
                        }
                    }
                }
            }
        }

        // MediaTek GPU limit tables
        if platform.path_exists(MTK_GPUFREQ_V2_LIMIT_TABLE) {
            if let Some(content) = platform.read_node(MTK_GPUFREQ_V2_LIMIT_TABLE) {
                snapshot.gpufreq_v2_limit_table_orig = parse_limit_table_rows(&content, 10);
            }
            for i in 0..=10 {
                let _ = platform.write_node(MTK_GPUFREQ_V2_LIMIT_TABLE, &format!("{i} 0 0"));
            }
            let _ = platform.write_node(MTK_GPUFREQ_V2_LIMIT_TABLE, "1 1 1");
            let _ = platform.write_node(MTK_GPUFREQ_V2_LIMIT_TABLE, "3 1 1");
            snapshot.gpufreq_v2_limit_table_touched = true;
        }

        if platform.path_exists(MTK_GPUFREQ_LIMIT_TABLE) {
            if let Some(content) = platform.read_node(MTK_GPUFREQ_LIMIT_TABLE) {
                snapshot.gpufreq_limit_table_orig = parse_limit_table_rows(&content, 8);
            }
            for i in 0..=8 {
                let _ = platform.write_node(MTK_GPUFREQ_LIMIT_TABLE, &format!("{i} 0 0"));
            }
            let _ = platform.write_node(MTK_GPUFREQ_LIMIT_TABLE, "1 1 1");
            snapshot.gpufreq_limit_table_touched = true;
        }

        if platform.path_exists(MTK_GPUFREQ_POWER_LIMITED) {
            if let Some(content) = platform.read_node(MTK_GPUFREQ_POWER_LIMITED) {
                snapshot.gpufreq_power_limited_orig = parse_gpufreq_power_limited_states(&content);
            }
            for knob in GPU_POWER_LIMITED_KNOBS {
                let _ = platform.write_node(MTK_GPUFREQ_POWER_LIMITED, &format!("{knob} 1"));
            }
            snapshot.gpufreq_power_limited_touched = true;
        }

        // MediaTek FPSGO, EARA, WMT TX, and batoc throttling
        for (path, val) in [
            (MTK_FPSGO_THRM_ENABLE, "0"),
            (MTK_FPSGO_THRM_TEMP_TH, "300000"),
            (MTK_FPSGO_THRM_LIMIT_CPU, "-1"),
            (MTK_FPSGO_THRM_SUB_CPU, "-1"),
            (MTK_EARA_ENABLE, "0"),
            (MTK_WMT_TX_THRO, "0"),
            (MTK_WMT_TX_THRO_LIMIT, "-1"),
            (MTK_BATOC_PROTECT_STOP, "stop 1"),
        ] {
            snapshot_and_write(platform, &mut snapshot.sysfs_values, path, val);
        }

        // Xiaomi mi_thermald CPU limit unlock
        if platform.path_exists(XIAOMI_CPU_LIMITS_PATH) {
            for (cpu_name, max_freq) in platform.cpu_max_freqs() {
                if max_freq == 0 {
                    continue;
                }
                match platform.write_node(XIAOMI_CPU_LIMITS_PATH, &format!("{cpu_name} {max_freq}")) {
                    Ok(()) => {
                        snapshot.xiaomi_cpu_limits_unlocked = true;
                        snapshot.xiaomi_cpus.push(cpu_name);
                    }
                    Err(err) => {
                        crate::log_warn!(
                            "tools::thermal",
                            "xiaomi cpu_limits unlock failed cpu={} err={}",
                            cpu_name,
                            err
                        );
                    }
                }
            }
        }
    }

    if normalized.disable_kernel_panic {
        for path in KERNEL_PANIC_PATHS {
            snapshot_and_write(platform, &mut snapshot.kernel_panics, path, "0");
        }
    }

    save_json_atomic(state_path, &snapshot)
        .map_err(|err| format!("failed to persist thermal snapshot {}: {err}", state_path.display()))?;
    crate::log_info!(
        "tools::thermal",
        "engaged reason={} zones={} mounts={} services={} paused_thermalcore={}",
        snapshot.reason,
        snapshot.zone_modes.len(),
        snapshot.spoofed_mounts.len(),
        snapshot.stopped_services.len(),
        snapshot.paused_thermalcore
    );
    Ok(true)
}

/// Restore snapshotted hardware state, unmount spoofed files, clear markers,
/// and optionally enforce explicit safe re-enable values on Battery Safety Cutoff.
pub fn disengage_with_platform<P: ThermalPlatform>(
    platform: &mut P,
    reason: DisengageReason,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    thermalcore_enabled: bool,
) -> Result<DisengageOutcome, String> {
    let had_state_file = state_path.exists();
    let snapshot = load_snapshot_if_present(state_path).unwrap_or_default();
    let existing_mounts = platform.list_spoof_mounts();
    let needs_restore =
        has_recorded_mutations(&snapshot) || !existing_mounts.is_empty() || active_marker.exists();
    let is_safety_trip = matches!(reason, DisengageReason::SafetyTrip { .. });
    let is_sensor_unavail = matches!(reason, DisengageReason::SensorUnavailable);
    let clears_safety = matches!(reason, DisengageReason::Manual | DisengageReason::ModeOff);

    // Restore kernel panic sysctls first so crash behavior returns promptly.
    for (path, orig_val) in &snapshot.kernel_panics {
        if let Err(err) = platform.write_node(path, orig_val) {
            crate::log_warn!(
                "tools::thermal",
                "kernel panic restore failed path={} err={}",
                path,
                err
            );
        }
    }

    // Restore Xiaomi CPU limits.
    if snapshot.xiaomi_cpu_limits_unlocked {
        let cpus: Vec<String> = if !snapshot.xiaomi_cpus.is_empty() {
            snapshot.xiaomi_cpus.clone()
        } else {
            platform
                .cpu_max_freqs()
                .into_iter()
                .map(|(cpu, _)| cpu)
                .collect()
        };
        for cpu in cpus {
            if let Err(err) = platform.write_node(XIAOMI_CPU_LIMITS_PATH, &format!("{cpu} 0")) {
                crate::log_warn!(
                    "tools::thermal",
                    "xiaomi cpu_limits restore failed cpu={} err={}",
                    cpu,
                    err
                );
            }
        }
    }

    // Restore MediaTek PPM, GPU tables, and snapshotted SoC sysfs/procfs nodes.
    for (idx, orig_val) in &snapshot.ppm_policies {
        if let Err(err) = platform.write_node(MTK_PPM_POLICY_STATUS, &format!("{idx} {orig_val}")) {
            crate::log_warn!(
                "tools::thermal",
                "ppm restore failed idx={} err={}",
                idx,
                err
            );
        }
    }

    if snapshot.gpufreq_v2_limit_table_touched {
        for (idx, orig_pair) in &snapshot.gpufreq_v2_limit_table_orig {
            let _ = platform.write_node(MTK_GPUFREQ_V2_LIMIT_TABLE, &format!("{idx} {orig_pair}"));
        }
    }
    if snapshot.gpufreq_limit_table_touched {
        for (idx, orig_pair) in &snapshot.gpufreq_limit_table_orig {
            let _ = platform.write_node(MTK_GPUFREQ_LIMIT_TABLE, &format!("{idx} {orig_pair}"));
        }
    }
    if snapshot.gpufreq_power_limited_touched {
        for knob in GPU_POWER_LIMITED_KNOBS {
            let orig_val = snapshot
                .gpufreq_power_limited_orig
                .get(knob)
                .map(String::as_str)
                .unwrap_or("0");
            let _ = platform.write_node(MTK_GPUFREQ_POWER_LIMITED, &format!("{knob} {orig_val}"));
        }
    }

    for (path, orig_val) in &snapshot.sysfs_values {
        if let Err(err) = platform.write_node(path, orig_val) {
            crate::log_warn!(
                "tools::thermal",
                "sysfs restore failed path={} err={}",
                path,
                err
            );
        }
    }

    if snapshot.thermalservice_overridden
        && let Err(err) = platform.thermalservice_reset()
    {
        crate::log_warn!("tools::thermal", "thermalservice reset failed err={}", err);
    }

    for svc in &snapshot.stopped_services {
        if let Err(err) = platform.start_service(svc) {
            crate::log_warn!("tools::thermal", "start service failed svc={} err={}", svc, err);
        }
    }

    for (zone_path, orig_policy) in &snapshot.zone_policies {
        let policy_path = format!("{zone_path}/policy");
        if let Err(err) = platform.write_node(&policy_path, orig_policy) {
            crate::log_warn!(
                "tools::thermal",
                "zone policy restore failed path={} err={}",
                policy_path,
                err
            );
        }
    }

    for (zone_path, orig_mode) in &snapshot.zone_modes {
        let mode_path = format!("{zone_path}/mode");
        if let Err(err) = platform.write_node(&mode_path, orig_mode) {
            crate::log_warn!(
                "tools::thermal",
                "zone mode restore failed path={} err={}",
                mode_path,
                err
            );
        }
    }

    let mut all_mounts = BTreeSet::new();
    for m in &snapshot.spoofed_mounts {
        all_mounts.insert(m.clone());
    }
    for m in existing_mounts {
        all_mounts.insert(m);
    }
    for mount_target in &all_mounts {
        if let Err(err) = platform.unmount(mount_target) {
            crate::log_warn!(
                "tools::thermal",
                "unmount failed target={} err={}",
                mount_target,
                err
            );
        }
    }
    if (snapshot.zone_action == ThermalZoneAction::Spoof
        || !all_mounts.is_empty()
        || platform.path_exists(THERMAL_SPOOF_BACKING_PATH))
        && let Err(err) = platform.remove_spoof_backing_file()
    {
        crate::log_warn!(
            "tools::thermal",
            "failed to remove spoof backing file err={}",
            err
        );
    }

    if let DisengageReason::SafetyTrip { temp_c } = reason {
        enforce_safety_reenable(platform);
        let temp_label = format_temp_c(temp_c);
        if let Err(err) = write_marker(safety_marker, &format!("{temp_label}\n")) {
            crate::log_warn!("tools::thermal", "failed to write safety marker err={}", err);
        }
        platform.notify(
            NOTIFY_TITLE,
            &format!("Thermal Killer paused: battery reached {temp_label}°C"),
        );
    } else if is_sensor_unavail {
        platform.notify(
            NOTIFY_TITLE,
            "Thermal Killer paused: battery temperature sensor unavailable",
        );
    }

    remove_marker(active_marker);
    if clears_safety {
        remove_marker(safety_marker);
    }

    if snapshot.paused_thermalcore && thermalcore_enabled
        && let Err(err) = platform.restart_thermalcore()
    {
        crate::log_warn!("tools::thermal", "thermalcore restart failed err={}", err);
    }

    if had_state_file || needs_restore || is_safety_trip || is_sensor_unavail {
        let (safety_tripped, safety_tripped_temp_c) = match reason {
            DisengageReason::SafetyTrip { temp_c } => (true, Some(temp_c)),
            DisengageReason::Manual | DisengageReason::ModeOff | DisengageReason::SensorUnavailable => {
                (false, None)
            }
            DisengageReason::AutoExit
            | DisengageReason::ExperimentalDisabled
            | DisengageReason::Shutdown
            | DisengageReason::Reconcile => (
                snapshot.safety_tripped || safety_marker.exists(),
                snapshot.safety_tripped_temp_c,
            ),
        };
        let cleared = ThermalRuntimeSnapshot {
            engaged: false,
            reason: reason.as_str().to_string(),
            safety_tripped,
            safety_tripped_temp_c,
            safety_sensor_unavailable: is_sensor_unavail,
            ..Default::default()
        };
        persist_snapshot(state_path, &cleared);
    }

    crate::log_info!(
        "tools::thermal",
        "disengaged reason={} restored={} paused_thermalcore={}",
        reason.as_str(),
        needs_restore || is_safety_trip,
        snapshot.paused_thermalcore
    );
    Ok(DisengageOutcome {
        restored: needs_restore || is_safety_trip,
        paused_thermalcore: snapshot.paused_thermalcore,
    })
}

/// Cleanly restore the current engagement and re-engage with an updated config,
/// preventing leaked bind mounts or stale snapshots while keeping Thermalcore paused
/// across the transition.
#[allow(clippy::too_many_arguments)]
pub fn reconcile_engaged_config<P: ThermalPlatform>(
    platform: &mut P,
    cfg: &ThermalKillerConfig,
    reason: &str,
    active_package: Option<&str>,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    thermalcore_enabled: bool,
) -> Result<bool, String> {
    let prev_paused = load_snapshot_if_present(state_path).is_some_and(|s| s.paused_thermalcore);
    let outcome = disengage_with_platform(
        platform,
        DisengageReason::Reconcile,
        state_path,
        active_marker,
        safety_marker,
        false,
    )?;
    let paused = prev_paused || outcome.paused_thermalcore;

    match engage_with_platform(
        platform,
        cfg,
        reason,
        active_package,
        state_path,
        active_marker,
        safety_marker,
        thermalcore_enabled,
    ) {
        Ok(true) => {
            if paused
                && let Some(mut snap) = load_snapshot_if_present(state_path)
                && !snap.paused_thermalcore
            {
                snap.paused_thermalcore = true;
                persist_snapshot(state_path, &snap);
            }
            Ok(true)
        }
        Ok(false) => {
            if load_snapshot_if_present(state_path).is_some_and(|s| s.safety_tripped) {
                enforce_safety_reenable(platform);
            }
            if paused && thermalcore_enabled {
                let _ = platform.restart_thermalcore();
            }
            Ok(false)
        }
        Err(err) => {
            if paused && thermalcore_enabled {
                let _ = platform.restart_thermalcore();
            }
            Err(err)
        }
    }
}

pub fn probe_capabilities<P: ThermalPlatform>(platform: &P) -> ThermalCapabilities {
    let zones = platform.list_thermal_zones();
    let mut controllable_zone_count = 0usize;
    let mut protected_zone_count = 0usize;
    let mut available_policies = BTreeSet::new();
    let mut spoof_supported = false;

    for zone in &zones {
        if is_zone_protected(&zone.zone_type) || zone.protected {
            protected_zone_count += 1;
            continue;
        }
        controllable_zone_count += 1;
        if zone.has_temp {
            spoof_supported = true;
        }
        for policy in &zone.available_policies {
            if is_valid_policy_name(policy) {
                available_policies.insert(policy.clone());
            }
        }
    }

    let has_qualcomm = [
        QCOM_MSM_CORE_CONTROL_ENABLED,
        QCOM_MSM_PARAMS_ENABLED,
        QCOM_KGSL_THERMAL_PWRLEVEL,
        QCOM_KGSL_THROTTLING,
    ]
    .iter()
    .any(|p| platform.path_exists(p));

    let has_mediatek = [
        MTK_PPM_POLICY_STATUS,
        MTK_GPUFREQ_V2_LIMIT_TABLE,
        MTK_GPUFREQ_LIMIT_TABLE,
        MTK_GPUFREQ_POWER_LIMITED,
        MTK_FPSGO_THRM_ENABLE,
        MTK_EARA_ENABLE,
        MTK_WMT_TX_THRO,
        MTK_BATOC_PROTECT_STOP,
    ]
    .iter()
    .any(|p| platform.path_exists(p));

    let has_xiaomi = platform.path_exists(XIAOMI_CPU_LIMITS_PATH);
    let vendor = if has_mediatek {
        "mediatek"
    } else if has_qualcomm {
        "qualcomm"
    } else if has_xiaomi {
        "xiaomi"
    } else {
        "generic"
    };

    ThermalCapabilities {
        vendor: vendor.to_string(),
        has_qualcomm,
        has_mediatek,
        has_xiaomi,
        has_battery_sensor: sanitize_battery_temp(platform.read_battery_temp_c()).is_some(),
        controllable_zone_count,
        protected_zone_count,
        available_policies: available_policies.into_iter().collect(),
        has_thermal_services: !platform.list_running_thermal_services().is_empty(),
        has_kernel_panic_nodes: KERNEL_PANIC_PATHS.iter().any(|p| platform.path_exists(p)),
        spoof_supported,
    }
}

pub fn build_status_with_platform<P: ThermalPlatform>(
    platform: &P,
    experimental_enabled: bool,
    cfg: &ThermalKillerConfig,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
) -> ThermalStatusResponse {
    let mut normalized_cfg = cfg.clone();
    validate_and_normalize_config(&mut normalized_cfg);
    let snapshot = load_snapshot_if_present(state_path).unwrap_or_default();
    let capabilities = probe_capabilities(platform);

    let engaged = snapshot.engaged || active_marker.exists();
    let safety_tripped = snapshot.safety_tripped || safety_marker.exists();
    let is_spoofing = engaged
        && (snapshot.zone_action == ThermalZoneAction::Spoof || !snapshot.spoofed_mounts.is_empty());

    let mut active_zones = BTreeSet::new();
    for path in snapshot.zone_modes.keys() {
        active_zones.insert(path.clone());
    }
    for path in snapshot.zone_policies.keys() {
        active_zones.insert(path.clone());
    }
    for mount in &snapshot.spoofed_mounts {
        let dir = mount.strip_suffix("/temp").unwrap_or(mount);
        active_zones.insert(dir.to_string());
    }

    let reason = if snapshot.reason.is_empty() && engaged {
        "active".to_string()
    } else {
        snapshot.reason
    };

    ThermalStatusResponse {
        experimental_enabled,
        config: normalized_cfg,
        runtime: ThermalRuntimeStatus {
            engaged,
            reason,
            active_package: snapshot.active_package,
            safety_tripped,
            safety_tripped_temp_c: snapshot.safety_tripped_temp_c,
            safety_sensor_unavailable: snapshot.safety_sensor_unavailable,
            battery_temp_c: sanitize_battery_temp(platform.read_battery_temp_c()),
            soc_temp_c: if is_spoofing {
                None
            } else {
                platform.read_soc_temp_c()
            },
            paused_thermalcore: snapshot.paused_thermalcore,
            active_zone_count: active_zones.len(),
            spoofed_mount_count: snapshot.spoofed_mounts.len(),
            stopped_service_count: snapshot.stopped_services.len(),
        },
        capabilities,
    }
}
