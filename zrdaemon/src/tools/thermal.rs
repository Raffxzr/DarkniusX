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
use crate::tools::{
    ToolResponse, load_json_or_default, notify_config_reload, save_json_atomic, tool_config_path,
};
use zrconfig::experimental::{EXPERIMENTAL_CONFIG_FILE, ExperimentalConfig};
use zrconfig::thermal::{
    CutoffEvent, DEFAULT_POLICY, DEFAULT_SAFETY_TEMP_C, MAX_CUTOFF_HISTORY_ENTRIES,
    MAX_SAFETY_TEMP_C, MAX_SPOOF_TEMP_C, MIN_SAFETY_TEMP_C, MIN_SPOOF_TEMP_C, SAFETY_HYSTERESIS_C,
    THERMAL_ACTIVE_MARKER_PATH, THERMAL_CONFIG_FILE, THERMAL_CUTOFF_HISTORY_FILE,
    THERMAL_LOCK_PATH, THERMAL_SAFETY_TRIPPED_MARKER_PATH, THERMAL_SPOOF_BACKING_PATH,
    THERMAL_STATE_PATH, ThermalKillerConfig, ThermalMode, ThermalZoneAction,
    is_protected_thermal_zone_type, is_valid_policy_name, parse_mode, parse_zone_action,
    validate_and_normalize_config, validate_target_package,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AUTO_EXIT_GRACE_SECS: u64 = 5;
const SAFETY_POLL_SECS: u64 = 3;
const SAFETY_COOLDOWN_POLL_SECS: u64 = 5;
const SAFETY_SENSOR_MAX_FAILURES: u8 = 3;
const IDLE_POLL_SECS: u64 = 30;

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
    pub mode: ThermalMode,
    pub safety_temp_c: i32,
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
    #[serde(default)]
    pub cutoff_history: Vec<CutoffEvent>,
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
    #[cfg_attr(not(test), allow(dead_code))]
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

fn format_node_write_value(value: &str) -> std::borrow::Cow<'_, str> {
    if value.ends_with('\n') {
        std::borrow::Cow::Borrowed(value)
    } else {
        std::borrow::Cow::Owned(format!("{value}\n"))
    }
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
        let formatted = format_node_write_value(value);
        fs::write(p, formatted.as_bytes()).map_err(|err| format!("failed to write {path}: {err}"))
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
        !crate::thermalcore_bin::loop_pids().is_empty()
            || !find_matching_pids(THERMALCORE_PROC_NAME).is_empty()
    }

    fn stop_thermalcore(&mut self) -> Result<(), String> {
        let mut pids = crate::thermalcore_bin::loop_pids();
        pids.extend(find_matching_pids(THERMALCORE_PROC_NAME));
        pids.sort_unstable();
        pids.dedup();
        if pids.is_empty() {
            return Ok(());
        }
        for pid in &pids {
            let _ = unsafe { libc::kill(*pid, libc::SIGTERM) };
        }
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(50));
            if crate::thermalcore_bin::loop_pids().is_empty()
                && find_matching_pids(THERMALCORE_PROC_NAME).is_empty()
            {
                return Ok(());
            }
        }
        let mut remaining = crate::thermalcore_bin::loop_pids();
        remaining.extend(find_matching_pids(THERMALCORE_PROC_NAME));
        remaining.sort_unstable();
        remaining.dedup();
        for pid in remaining {
            let _ = unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        thread::sleep(Duration::from_millis(100));
        if crate::thermalcore_bin::loop_pids().is_empty()
            && find_matching_pids(THERMALCORE_PROC_NAME).is_empty()
        {
            Ok(())
        } else {
            Err("darkniusx-thermalcore still running after SIGKILL".to_string())
        }
    }

    fn restart_thermalcore(&mut self) -> Result<(), String> {
        if zrconfig::load().thermalcore && !self.is_thermalcore_running() {
            match crate::thermalcore_bin::spawn_loop() {
                Some(pid) => crate::log_info!("thermal", "thermalcore restarted pid={pid}"),
                None => return Err("failed to spawn thermalcore".to_string()),
            }
        }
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

/// Convert raw read output from `/proc/mtk_batoc_throttling/battery_oc_protect_stop`
/// into the exact write command (`"stop 0"` or `"stop 1"`) accepted by the kernel procfs handler.
fn normalize_mtk_batoc_restore_value(raw: &str) -> &'static str {
    let lower = raw.trim().to_ascii_lowercase();
    for line in lower.lines() {
        let trimmed = line.trim();
        if trimmed == "1" || trimmed == "stop 1" {
            return "stop 1";
        }
        if trimmed == "0" || trimmed == "stop 0" {
            return "stop 0";
        }
        if let Some((_, rhs)) = trimmed.split_once('=') {
            let token = rhs.trim().split_whitespace().next().unwrap_or("");
            if token == "1" {
                return "stop 1";
            }
            if token == "0" {
                return "stop 0";
            }
        }
    }
    "stop 0"
}

fn cutoff_history_path_for(state_path: &Path) -> PathBuf {
    state_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .join(THERMAL_CUTOFF_HISTORY_FILE)
}

fn load_cutoff_history(state_path: &Path) -> Vec<CutoffEvent> {
    let path = cutoff_history_path_for(state_path);
    load_json_or_default(&path)
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

fn append_cutoff_history(state_path: &Path, event: CutoffEvent) {
    let path = cutoff_history_path_for(state_path);
    let mut history: Vec<CutoffEvent> = load_json_or_default(&path);
    history.insert(0, event);
    history.truncate(MAX_CUTOFF_HISTORY_ENTRIES);
    if let Err(err) = save_json_atomic(&path, &history) {
        crate::log_warn!(
            "tools::thermal",
            "failed to persist cutoff history path={} err={}",
            path.display(),
            err
        );
    }
}

fn clear_cutoff_history(state_path: &Path) -> io::Result<()> {
    let path = cutoff_history_path_for(state_path);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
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
                let normalized_prev = if path == MTK_BATOC_PROTECT_STOP {
                    normalize_mtk_batoc_restore_value(&prev).to_string()
                } else {
                    prev
                };
                bucket.insert(path.to_string(), normalized_prev);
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
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("---") || trimmed.starts_with("===") {
            continue;
        }
        let cleaned = trimmed.replace(['[', ']'], " ");
        let parts: Vec<&str> = cleaned.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let Ok(idx) = parts[0].parse::<u32>() else {
            continue;
        };
        if idx > max_index {
            continue;
        }
        let v1 = parts[parts.len() - 2];
        let v2 = parts[parts.len() - 1];
        if !matches!(v1, "0" | "1" | "-1") || !matches!(v2, "0" | "1" | "-1") {
            continue;
        }
        // Accept bare `<idx> <v1> <v2>` lines or formatted MTK table rows with a
        // bracketed index prefix or non-numeric limiter label in column 1.
        let is_bare = parts.len() == 3;
        let is_formatted = parts.len() >= 4
            && (trimmed.starts_with('[') || parts[1].bytes().any(|b| b.is_ascii_alphabetic()));
        if is_bare || is_formatted {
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

fn enforce_safety_reenable<P: ThermalPlatform>(
    platform: &mut P,
    snapshot: Option<&ThermalRuntimeSnapshot>,
) {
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

    for (table_path, max_index, snap_orig) in [
        (
            MTK_GPUFREQ_V2_LIMIT_TABLE,
            10u32,
            snapshot.map(|s| &s.gpufreq_v2_limit_table_orig),
        ),
        (
            MTK_GPUFREQ_LIMIT_TABLE,
            8u32,
            snapshot.map(|s| &s.gpufreq_limit_table_orig),
        ),
    ] {
        if !platform.path_exists(table_path) {
            continue;
        }
        let mut indices: BTreeSet<u32> = platform
            .read_node(table_path)
            .map(|content| parse_limit_table_rows(&content, max_index).into_keys().collect())
            .unwrap_or_default();
        if let Some(orig) = snap_orig {
            indices.extend(orig.keys().copied());
        }
        if indices.is_empty() {
            crate::log_warn!(
                "tools::thermal",
                "safety re-enable skipped unparseable limit_table path={}",
                table_path
            );
            continue;
        }
        for idx in indices {
            if let Err(err) = platform.write_node(table_path, &format!("{idx} 1 1")) {
                crate::log_warn!(
                    "tools::thermal",
                    "safety re-enable limit_table failed path={} idx={} err={}",
                    table_path,
                    idx,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct RestoreOutcome {
    had_mutations: bool,
    had_errors: bool,
}

fn restore_snapshot_hardware<P: ThermalPlatform>(
    platform: &mut P,
    snapshot: &ThermalRuntimeSnapshot,
    active_marker: &Path,
    safety_trip: bool,
) -> RestoreOutcome {
    let existing_mounts = platform.list_spoof_mounts();
    let had_mutations =
        has_recorded_mutations(snapshot) || !existing_mounts.is_empty() || active_marker.exists();
    let mut had_errors = false;

    // Restore kernel panic sysctls first so crash behavior returns promptly.
    for (path, orig_val) in &snapshot.kernel_panics {
        if let Err(err) = platform.write_node(path, orig_val) {
            had_errors = true;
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
                had_errors = true;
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
            had_errors = true;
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
            if let Err(err) =
                platform.write_node(MTK_GPUFREQ_V2_LIMIT_TABLE, &format!("{idx} {orig_pair}"))
            {
                had_errors = true;
                crate::log_warn!(
                    "tools::thermal",
                    "gpufreqv2 limit_table restore failed idx={} err={}",
                    idx,
                    err
                );
            }
        }
    }
    if snapshot.gpufreq_limit_table_touched {
        for (idx, orig_pair) in &snapshot.gpufreq_limit_table_orig {
            if let Err(err) =
                platform.write_node(MTK_GPUFREQ_LIMIT_TABLE, &format!("{idx} {orig_pair}"))
            {
                had_errors = true;
                crate::log_warn!(
                    "tools::thermal",
                    "gpufreq limit_table restore failed idx={} err={}",
                    idx,
                    err
                );
            }
        }
    }
    if snapshot.gpufreq_power_limited_touched {
        for knob in GPU_POWER_LIMITED_KNOBS {
            let orig_val = snapshot
                .gpufreq_power_limited_orig
                .get(knob)
                .map(String::as_str)
                .unwrap_or("0");
            if let Err(err) =
                platform.write_node(MTK_GPUFREQ_POWER_LIMITED, &format!("{knob} {orig_val}"))
            {
                had_errors = true;
                crate::log_warn!(
                    "tools::thermal",
                    "gpufreq_power_limited restore failed knob={} err={}",
                    knob,
                    err
                );
            }
        }
    }

    for (path, orig_val) in &snapshot.sysfs_values {
        let write_val = if path == MTK_BATOC_PROTECT_STOP {
            normalize_mtk_batoc_restore_value(orig_val)
        } else {
            orig_val.as_str()
        };
        if let Err(err) = platform.write_node(path, write_val) {
            had_errors = true;
            crate::log_warn!(
                "tools::thermal",
                "sysfs restore failed path={} err={}",
                path,
                err
            );
        }
    }

    // Restore zone policies/modes, detach spoof bind mounts, remove backing file,
    // and enforce safe re-enable values strictly before restarting thermal services
    // so vendor daemons never reopen a still-spoofed /temp fd or see disabled zones.
    for (zone_path, orig_policy) in &snapshot.zone_policies {
        let policy_path = format!("{zone_path}/policy");
        if let Err(err) = platform.write_node(&policy_path, orig_policy) {
            had_errors = true;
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
            had_errors = true;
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
            had_errors = true;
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
        had_errors = true;
        crate::log_warn!(
            "tools::thermal",
            "failed to remove spoof backing file err={}",
            err
        );
    }

    if safety_trip {
        enforce_safety_reenable(platform, Some(snapshot));
    }

    if snapshot.thermalservice_overridden
        && let Err(err) = platform.thermalservice_reset()
    {
        had_errors = true;
        crate::log_warn!("tools::thermal", "thermalservice reset failed err={}", err);
    }

    for svc in &snapshot.stopped_services {
        if let Err(err) = platform.start_service(svc) {
            had_errors = true;
            crate::log_warn!("tools::thermal", "start service failed svc={} err={}", svc, err);
        }
    }

    RestoreOutcome {
        had_mutations,
        had_errors,
    }
}

fn checkpoint_or_rollback<P, F>(
    platform: &mut P,
    snapshot: &ThermalRuntimeSnapshot,
    state_path: &Path,
    active_marker: &Path,
    inherited_paused_thermalcore: bool,
    thermalcore_enabled: bool,
    persist: &mut F,
) -> Result<(), String>
where
    P: ThermalPlatform,
    F: FnMut(&Path, &ThermalRuntimeSnapshot) -> io::Result<()>,
{
    match persist(state_path, snapshot) {
        Ok(()) => Ok(()),
        Err(err) => {
            let outcome = restore_snapshot_hardware(platform, snapshot, active_marker, false);
            remove_marker(active_marker);
            if outcome.had_errors {
                crate::log_warn!(
                    "tools::thermal",
                    "rollback had restore errors; preserving {} for retry/manual recovery",
                    state_path.display()
                );
            } else {
                remove_marker(state_path);
            }
            if (snapshot.paused_thermalcore || inherited_paused_thermalcore)
                && thermalcore_enabled
                && let Err(restart_err) = platform.restart_thermalcore()
            {
                crate::log_warn!(
                    "tools::thermal",
                    "thermalcore restart during rollback failed err={}",
                    restart_err
                );
            }
            Err(format!(
                "failed to persist thermal snapshot {}: {err}",
                state_path.display()
            ))
        }
    }
}

/// Snapshot current hardware state and engage Thermal Killer according to `cfg`.
/// Persists the snapshot incrementally across phases and rolls back mutated state
/// if persistence fails mid-engage. Returns `Ok(true)` when engaged, or `Ok(false)`
/// when refused by the fail-closed battery safety gate.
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
    engage_with_persister(
        platform,
        cfg,
        reason,
        active_package,
        state_path,
        active_marker,
        safety_marker,
        thermalcore_enabled,
        |path, snap| save_json_atomic(path, snap),
    )
}

#[allow(clippy::too_many_arguments)]
fn engage_with_persister<P, F>(
    platform: &mut P,
    cfg: &ThermalKillerConfig,
    reason: &str,
    active_package: Option<&str>,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    thermalcore_enabled: bool,
    mut persist: F,
) -> Result<bool, String>
where
    P: ThermalPlatform,
    F: FnMut(&Path, &ThermalRuntimeSnapshot) -> io::Result<()>,
{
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
                        mode: normalized.mode,
                        safety_temp_c: normalized.safety_temp_c,
                        reason: DisengageReason::SafetyTrip { temp_c }.as_str().to_string(),
                        active_package: active_package.map(str::to_string),
                        safety_tripped: true,
                        safety_tripped_temp_c: Some(temp_c),
                        safety_sensor_unavailable: false,
                        ..Default::default()
                    };
                    persist_snapshot(state_path, &tripped);
                    append_cutoff_history(
                        state_path,
                        CutoffEvent {
                            timestamp_ms: current_epoch_ms(),
                            battery_temp_c: temp_c,
                            threshold_c: normalized.safety_temp_c,
                            previous_mode: normalized.mode,
                            active_package: active_package.map(str::to_string),
                        },
                    );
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
        mode: normalized.mode,
        safety_temp_c: normalized.safety_temp_c,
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

    // Checkpoint #0 before any hardware or marker mutation so read-only/full state
    // storage aborts cleanly without leaving orphaned changes.
    if let Err(err) = persist(state_path, &snapshot) {
        if inherited_paused_thermalcore
            && thermalcore_enabled
            && let Err(restart_err) = platform.restart_thermalcore()
        {
            crate::log_warn!(
                "tools::thermal",
                "thermalcore restart after initial persist failure err={}",
                restart_err
            );
        }
        return Err(format!(
            "failed to persist thermal snapshot {}: {err}",
            state_path.display()
        ));
    }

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
    checkpoint_or_rollback(
        platform,
        &snapshot,
        state_path,
        active_marker,
        inherited_paused_thermalcore,
        thermalcore_enabled,
        &mut persist,
    )?;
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
    if !snapshot.zone_modes.is_empty() || !snapshot.spoofed_mounts.is_empty() {
        checkpoint_or_rollback(
            platform,
            &snapshot,
            state_path,
            active_marker,
            inherited_paused_thermalcore,
            thermalcore_enabled,
            &mut persist,
        )?;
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
    if !snapshot.zone_policies.is_empty() {
        checkpoint_or_rollback(
            platform,
            &snapshot,
            state_path,
            active_marker,
            inherited_paused_thermalcore,
            thermalcore_enabled,
            &mut persist,
        )?;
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
    if !snapshot.stopped_services.is_empty() || snapshot.thermalservice_overridden {
        checkpoint_or_rollback(
            platform,
            &snapshot,
            state_path,
            active_marker,
            inherited_paused_thermalcore,
            thermalcore_enabled,
            &mut persist,
        )?;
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

        // MediaTek GPU limit tables: only mutate rows successfully parsed and snapshotted
        // so every write remains strictly reversible.
        if platform.path_exists(MTK_GPUFREQ_V2_LIMIT_TABLE) {
            let parsed = platform
                .read_node(MTK_GPUFREQ_V2_LIMIT_TABLE)
                .map(|content| parse_limit_table_rows(&content, 10))
                .unwrap_or_default();
            for (idx, orig_pair) in parsed {
                let target_pair = if idx == 1 || idx == 3 { "1 1" } else { "0 0" };
                match platform.write_node(
                    MTK_GPUFREQ_V2_LIMIT_TABLE,
                    &format!("{idx} {target_pair}"),
                ) {
                    Ok(()) => {
                        snapshot.gpufreq_v2_limit_table_orig.insert(idx, orig_pair);
                    }
                    Err(err) => {
                        crate::log_warn!(
                            "tools::thermal",
                            "gpufreqv2 limit_table write failed idx={} err={}",
                            idx,
                            err
                        );
                    }
                }
            }
            snapshot.gpufreq_v2_limit_table_touched =
                !snapshot.gpufreq_v2_limit_table_orig.is_empty();
        }

        if platform.path_exists(MTK_GPUFREQ_LIMIT_TABLE) {
            let parsed = platform
                .read_node(MTK_GPUFREQ_LIMIT_TABLE)
                .map(|content| parse_limit_table_rows(&content, 8))
                .unwrap_or_default();
            for (idx, orig_pair) in parsed {
                let target_pair = if idx == 1 { "1 1" } else { "0 0" };
                match platform.write_node(
                    MTK_GPUFREQ_LIMIT_TABLE,
                    &format!("{idx} {target_pair}"),
                ) {
                    Ok(()) => {
                        snapshot.gpufreq_limit_table_orig.insert(idx, orig_pair);
                    }
                    Err(err) => {
                        crate::log_warn!(
                            "tools::thermal",
                            "gpufreq limit_table write failed idx={} err={}",
                            idx,
                            err
                        );
                    }
                }
            }
            snapshot.gpufreq_limit_table_touched = !snapshot.gpufreq_limit_table_orig.is_empty();
        }

        if platform.path_exists(MTK_GPUFREQ_POWER_LIMITED) {
            let orig_states = platform
                .read_node(MTK_GPUFREQ_POWER_LIMITED)
                .map(|content| parse_gpufreq_power_limited_states(&content))
                .unwrap_or_default();
            let mut wrote_any = false;
            for knob in GPU_POWER_LIMITED_KNOBS {
                match platform.write_node(MTK_GPUFREQ_POWER_LIMITED, &format!("{knob} 1")) {
                    Ok(()) => wrote_any = true,
                    Err(err) => {
                        crate::log_warn!(
                            "tools::thermal",
                            "gpufreq_power_limited write failed knob={} err={}",
                            knob,
                            err
                        );
                    }
                }
            }
            if wrote_any {
                snapshot.gpufreq_power_limited_orig = orig_states;
                snapshot.gpufreq_power_limited_touched = true;
            }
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
    if !snapshot.sysfs_values.is_empty()
        || !snapshot.ppm_policies.is_empty()
        || snapshot.gpufreq_v2_limit_table_touched
        || snapshot.gpufreq_limit_table_touched
        || snapshot.gpufreq_power_limited_touched
        || snapshot.xiaomi_cpu_limits_unlocked
    {
        checkpoint_or_rollback(
            platform,
            &snapshot,
            state_path,
            active_marker,
            inherited_paused_thermalcore,
            thermalcore_enabled,
            &mut persist,
        )?;
    }

    if normalized.disable_kernel_panic {
        for path in KERNEL_PANIC_PATHS {
            snapshot_and_write(platform, &mut snapshot.kernel_panics, path, "0");
        }
    }
    if !snapshot.kernel_panics.is_empty() {
        checkpoint_or_rollback(
            platform,
            &snapshot,
            state_path,
            active_marker,
            inherited_paused_thermalcore,
            thermalcore_enabled,
            &mut persist,
        )?;
    }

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
    let is_safety_trip = matches!(reason, DisengageReason::SafetyTrip { .. });
    let is_sensor_unavail = matches!(reason, DisengageReason::SensorUnavailable);
    let clears_safety = matches!(
        reason,
        DisengageReason::Manual | DisengageReason::ModeOff | DisengageReason::ExperimentalDisabled
    );

    let restore_outcome =
        restore_snapshot_hardware(platform, &snapshot, active_marker, is_safety_trip);
    let needs_restore = restore_outcome.had_mutations;

    if let DisengageReason::SafetyTrip { temp_c } = &reason {
        let temp_label = format_temp_c(*temp_c);
        if let Err(err) = write_marker(safety_marker, &format!("{temp_label}\n")) {
            crate::log_warn!("tools::thermal", "failed to write safety marker err={}", err);
        }
        let threshold_c = if snapshot.safety_temp_c > 0 {
            snapshot.safety_temp_c
        } else {
            DEFAULT_SAFETY_TEMP_C
        };
        append_cutoff_history(
            state_path,
            CutoffEvent {
                timestamp_ms: current_epoch_ms(),
                battery_temp_c: *temp_c,
                threshold_c,
                previous_mode: snapshot.mode,
                active_package: snapshot.active_package.clone(),
            },
        );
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
        let (safety_tripped, safety_tripped_temp_c) = match &reason {
            DisengageReason::SafetyTrip { temp_c } => (true, Some(*temp_c)),
            DisengageReason::Manual
            | DisengageReason::ModeOff
            | DisengageReason::ExperimentalDisabled => (false, None),
            DisengageReason::SensorUnavailable => {
                let keep_tripped = snapshot.safety_tripped || safety_marker.exists();
                (
                    keep_tripped,
                    if keep_tripped {
                        snapshot.safety_tripped_temp_c
                    } else {
                        None
                    },
                )
            }
            DisengageReason::AutoExit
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
            if let Some(snap) = load_snapshot_if_present(state_path)
                && snap.safety_tripped
            {
                enforce_safety_reenable(platform, Some(&snap));
            }
            if paused && thermalcore_enabled && !platform.is_thermalcore_running() {
                let _ = platform.restart_thermalcore();
            }
            Ok(false)
        }
        Err(err) => {
            if active_marker.exists()
                || !platform.list_spoof_mounts().is_empty()
                || load_snapshot_if_present(state_path).is_some_and(|s| has_recorded_mutations(&s))
            {
                let _ = disengage_with_platform(
                    platform,
                    DisengageReason::Reconcile,
                    state_path,
                    active_marker,
                    safety_marker,
                    false,
                );
            }
            if paused && thermalcore_enabled && !platform.is_thermalcore_running() {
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
    let is_spoofing = engaged && !snapshot.spoofed_mounts.is_empty();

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
        cutoff_history: load_cutoff_history(state_path),
    }
}

#[derive(Debug, Clone, Default)]
struct ForegroundState {
    focused_pkg: Option<String>,
    screen_awake: bool,
    generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngagedConfigSignature {
    pub mode: ThermalMode,
    pub zone_action: ThermalZoneAction,
    pub spoof_temp_c: i32,
    pub stop_services: bool,
    pub soc_unlock: bool,
    pub policy: String,
    pub disable_kernel_panic: bool,
}

impl EngagedConfigSignature {
    pub fn from_config(cfg: &ThermalKillerConfig) -> Self {
        Self {
            mode: cfg.mode,
            zone_action: cfg.zone_action,
            spoof_temp_c: cfg.spoof_temp_c,
            stop_services: cfg.stop_services,
            soc_unlock: cfg.soc_unlock,
            policy: cfg.policy.clone(),
            disable_kernel_panic: cfg.disable_kernel_panic,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThermalWorkerState {
    pub engaged: bool,
    pub active_mode: Option<ThermalMode>,
    pub active_package: Option<String>,
    pub active_config_sig: Option<EngagedConfigSignature>,
    pub grace_deadline: Option<Instant>,
    pub safety_tripped: bool,
    pub safety_tripped_temp_c: Option<f32>,
    pub safety_sensor_unavailable: bool,
    pub consecutive_sensor_failures: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkerAction {
    None,
    Engage {
        reason: String,
        active_package: Option<String>,
    },
    Reconcile {
        reason: String,
        active_package: Option<String>,
    },
    Disengage(DisengageReason),
    ClearSafetyTrip,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkerStep {
    pub action: WorkerAction,
    pub next_wait: Duration,
}

struct ThermalPaths<'a> {
    #[allow(dead_code)]
    exp_config_path: &'a Path,
    config_path: &'a Path,
    state_path: &'a Path,
    active_marker: &'a Path,
    safety_marker: &'a Path,
    lock_path: &'a Path,
}

static FOREGROUND_STATE: OnceLock<(Mutex<ForegroundState>, Condvar)> = OnceLock::new();
static WORKER_STATE: OnceLock<Mutex<ThermalWorkerState>> = OnceLock::new();
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

fn is_shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::Acquire)
}

fn foreground_pair() -> &'static (Mutex<ForegroundState>, Condvar) {
    FOREGROUND_STATE.get_or_init(|| (Mutex::new(ForegroundState::default()), Condvar::new()))
}

fn worker_state_mutex() -> &'static Mutex<ThermalWorkerState> {
    WORKER_STATE.get_or_init(|| Mutex::new(ThermalWorkerState::default()))
}

fn safety_poll_wait(cfg: &ThermalKillerConfig) -> Duration {
    Duration::from_secs(if cfg.safety_enabled {
        SAFETY_POLL_SECS
    } else {
        IDLE_POLL_SECS
    })
}

fn load_normalized_config(path: &Path) -> ThermalKillerConfig {
    let mut cfg: ThermalKillerConfig = if path.exists() {
        load_json_or_default(path)
    } else {
        ThermalKillerConfig::default()
    };
    validate_and_normalize_config(&mut cfg);
    cfg
}

fn load_experimental_config(path: &Path) -> ExperimentalConfig {
    if path.exists() {
        load_json_or_default(path)
    } else {
        ExperimentalConfig::default()
    }
}

fn parse_bool_arg(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" => Some(true),
        "false" | "0" | "off" | "no" => Some(false),
        _ => None,
    }
}

fn should_invoke_disengage<P: ThermalPlatform>(
    platform: &P,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    include_safety_marker: bool,
) -> bool {
    active_marker.exists()
        || (include_safety_marker && safety_marker.exists())
        || !platform.list_spoof_mounts().is_empty()
        || load_snapshot_if_present(state_path).is_some_and(|s| {
            has_recorded_mutations(&s)
                || (include_safety_marker && (s.safety_tripped || s.safety_sensor_unavailable))
        })
}

/// Wake the Thermal Killer worker thread immediately after a config reload.
pub fn wake_worker() {
    if let Some((lock, cvar)) = FOREGROUND_STATE.get() {
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.generation = guard.generation.wrapping_add(1);
        cvar.notify_all();
    }
}

/// Push foreground package and screen state changes from `daemon.rs` to the worker.
pub fn update_foreground_state(focused_pkg: Option<&str>, screen_awake: bool) {
    let normalized = focused_pkg
        .map(str::trim)
        .filter(|pkg| !pkg.is_empty());
    let (lock, cvar) = foreground_pair();
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let pkg_changed = guard.focused_pkg.as_deref() != normalized;
    let screen_changed = guard.screen_awake != screen_awake;
    if pkg_changed || screen_changed {
        guard.focused_pkg = normalized.map(str::to_string);
        guard.screen_awake = screen_awake;
        guard.generation = guard.generation.wrapping_add(1);
        cvar.notify_all();
    }
}

fn snapshot_foreground() -> (Option<String>, bool, u64) {
    let (lock, _) = foreground_pair();
    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    (guard.focused_pkg.clone(), guard.screen_awake, guard.generation)
}

fn wait_worker_event(
    reload_flag: &AtomicBool,
    shutting_down: &AtomicBool,
    last_gen: &mut u64,
    timeout: Duration,
) {
    if shutting_down.load(Ordering::Acquire) || reload_flag.swap(false, Ordering::AcqRel) {
        return;
    }
    if timeout.is_zero() {
        return;
    }
    let (lock, cvar) = foreground_pair();
    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let (guard, _) = cvar
        .wait_timeout_while(guard, timeout, |fg| {
            fg.generation == *last_gen
                && !reload_flag.load(Ordering::Acquire)
                && !shutting_down.load(Ordering::Acquire)
        })
        .unwrap_or_else(|e| e.into_inner());
    *last_gen = guard.generation;
    let _ = reload_flag.swap(false, Ordering::AcqRel);
}

fn sync_worker_state_from_snapshot(
    state: &mut ThermalWorkerState,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
) {
    let disk_snap = load_snapshot_if_present(state_path);
    let disk_engaged = disk_snap.as_ref().is_some_and(|s| s.engaged) || active_marker.exists();
    let disk_tripped = disk_snap.as_ref().is_some_and(|s| s.safety_tripped) || safety_marker.exists();

    if disk_engaged != state.engaged {
        if !disk_engaged {
            state.engaged = false;
            state.active_mode = None;
            state.active_package = None;
            state.active_config_sig = None;
            state.grace_deadline = None;
            state.consecutive_sensor_failures = 0;
        } else {
            state.engaged = true;
            if let Some(snap) = disk_snap.as_ref() {
                state.active_package = snap.active_package.clone();
                state.active_mode = if snap.reason == "static" {
                    Some(ThermalMode::Static)
                } else if snap.reason.starts_with("auto:") {
                    Some(ThermalMode::Auto)
                } else {
                    None
                };
            }
        }
    }

    if disk_tripped != state.safety_tripped {
        state.safety_tripped = disk_tripped;
        state.safety_tripped_temp_c = disk_snap
            .as_ref()
            .and_then(|s| s.safety_tripped_temp_c);
    }

    if let Some(snap) = disk_snap {
        state.safety_sensor_unavailable = snap.safety_sensor_unavailable;
    } else {
        state.safety_sensor_unavailable = false;
    }
}

fn record_engage_result(
    state: &mut ThermalWorkerState,
    cfg: &ThermalKillerConfig,
    active_package: Option<&str>,
    engaged_ok: bool,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
) {
    if engaged_ok {
        state.engaged = true;
        state.active_mode = Some(cfg.mode);
        state.active_package = active_package.map(str::to_string);
        state.active_config_sig = Some(EngagedConfigSignature::from_config(cfg));
        state.grace_deadline = None;
        state.safety_tripped = false;
        state.safety_tripped_temp_c = None;
        state.safety_sensor_unavailable = false;
        state.consecutive_sensor_failures = 0;
    } else {
        state.engaged = false;
        state.active_mode = None;
        state.active_package = None;
        state.active_config_sig = None;
        state.grace_deadline = None;
        state.consecutive_sensor_failures = 0;
        sync_worker_state_from_snapshot(state, state_path, active_marker, safety_marker);
    }
}

fn record_disengage_result(
    state: &mut ThermalWorkerState,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
) {
    state.engaged = false;
    state.active_mode = None;
    state.active_package = None;
    state.active_config_sig = None;
    state.grace_deadline = None;
    state.consecutive_sensor_failures = 0;
    sync_worker_state_from_snapshot(state, state_path, active_marker, safety_marker);
}

/// Pure state-machine transition evaluator used by both the daemon worker thread
/// and host unit tests.
pub fn evaluate_worker_step(
    state: &mut ThermalWorkerState,
    experimental_enabled: bool,
    cfg: &ThermalKillerConfig,
    focused_pkg: Option<&str>,
    screen_awake: bool,
    battery_temp_c: Option<f32>,
    now: Instant,
) -> WorkerStep {
    if !experimental_enabled {
        state.grace_deadline = None;
        state.consecutive_sensor_failures = 0;
        let action = if state.engaged {
            WorkerAction::Disengage(DisengageReason::ExperimentalDisabled)
        } else if state.safety_tripped || state.safety_sensor_unavailable {
            WorkerAction::ClearSafetyTrip
        } else {
            WorkerAction::None
        };
        return WorkerStep {
            action,
            next_wait: Duration::from_secs(IDLE_POLL_SECS),
        };
    }

    if cfg.mode == ThermalMode::Off {
        state.grace_deadline = None;
        state.consecutive_sensor_failures = 0;
        let action = if state.engaged {
            WorkerAction::Disengage(DisengageReason::ModeOff)
        } else if state.safety_tripped || state.safety_sensor_unavailable {
            WorkerAction::ClearSafetyTrip
        } else {
            WorkerAction::None
        };
        return WorkerStep {
            action,
            next_wait: Duration::from_secs(IDLE_POLL_SECS),
        };
    }

    if state.safety_tripped {
        state.grace_deadline = None;
        state.consecutive_sensor_failures = 0;
        if state.engaged {
            let temp_c = state
                .safety_tripped_temp_c
                .unwrap_or(cfg.safety_temp_c as f32);
            return WorkerStep {
                action: WorkerAction::Disengage(DisengageReason::SafetyTrip { temp_c }),
                next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
            };
        }

        if cfg.mode == ThermalMode::Auto {
            if !cfg.safety_enabled {
                return WorkerStep {
                    action: WorkerAction::ClearSafetyTrip,
                    next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                };
            }
            let cooldown_c = (cfg.safety_temp_c - SAFETY_HYSTERESIS_C) as f32;
            if let Some(temp_c) = sanitize_battery_temp(battery_temp_c)
                && temp_c <= cooldown_c
            {
                return WorkerStep {
                    action: WorkerAction::ClearSafetyTrip,
                    next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                };
            }
        }

        return WorkerStep {
            action: WorkerAction::None,
            next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
        };
    }

    if state.engaged {
        if cfg.safety_enabled {
            match sanitize_battery_temp(battery_temp_c) {
                Some(temp_c) => {
                    state.consecutive_sensor_failures = 0;
                    if temp_c >= cfg.safety_temp_c as f32 {
                        state.grace_deadline = None;
                        return WorkerStep {
                            action: WorkerAction::Disengage(DisengageReason::SafetyTrip { temp_c }),
                            next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                        };
                    }
                }
                None => {
                    state.consecutive_sensor_failures =
                        state.consecutive_sensor_failures.saturating_add(1);
                    if state.consecutive_sensor_failures >= SAFETY_SENSOR_MAX_FAILURES {
                        state.grace_deadline = None;
                        state.consecutive_sensor_failures = 0;
                        return WorkerStep {
                            action: WorkerAction::Disengage(DisengageReason::SensorUnavailable),
                            next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                        };
                    }
                }
            }
        } else {
            state.consecutive_sensor_failures = 0;
        }
    }

    match cfg.mode {
        ThermalMode::Off => unreachable!("handled above"),
        ThermalMode::Static => {
            state.grace_deadline = None;
            let sig = EngagedConfigSignature::from_config(cfg);
            if !state.engaged {
                if state.safety_sensor_unavailable
                    && cfg.safety_enabled
                    && sanitize_battery_temp(battery_temp_c).is_none()
                {
                    return WorkerStep {
                        action: WorkerAction::None,
                        next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                    };
                }
                WorkerStep {
                    action: WorkerAction::Engage {
                        reason: "static".to_string(),
                        active_package: None,
                    },
                    next_wait: safety_poll_wait(cfg),
                }
            } else if state.active_config_sig.as_ref() != Some(&sig) {
                WorkerStep {
                    action: WorkerAction::Reconcile {
                        reason: "static".to_string(),
                        active_package: None,
                    },
                    next_wait: safety_poll_wait(cfg),
                }
            } else {
                WorkerStep {
                    action: WorkerAction::None,
                    next_wait: safety_poll_wait(cfg),
                }
            }
        }
        ThermalMode::Auto => {
            let target_pkg = if screen_awake {
                focused_pkg
                    .map(str::trim)
                    .filter(|pkg| !pkg.is_empty() && cfg.packages.iter().any(|p| p == pkg))
            } else {
                None
            };

            if let Some(pkg) = target_pkg {
                state.grace_deadline = None;
                let reason = format!("auto:{pkg}");
                let sig = EngagedConfigSignature::from_config(cfg);
                if !state.engaged {
                    if state.safety_sensor_unavailable
                        && cfg.safety_enabled
                        && sanitize_battery_temp(battery_temp_c).is_none()
                    {
                        return WorkerStep {
                            action: WorkerAction::None,
                            next_wait: Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS),
                        };
                    }
                    WorkerStep {
                        action: WorkerAction::Engage {
                            reason,
                            active_package: Some(pkg.to_string()),
                        },
                        next_wait: safety_poll_wait(cfg),
                    }
                } else if state.active_config_sig.as_ref() != Some(&sig) {
                    WorkerStep {
                        action: WorkerAction::Reconcile {
                            reason,
                            active_package: Some(pkg.to_string()),
                        },
                        next_wait: safety_poll_wait(cfg),
                    }
                } else {
                    if state.active_package.as_deref() != Some(pkg) {
                        state.active_package = Some(pkg.to_string());
                    }
                    WorkerStep {
                        action: WorkerAction::None,
                        next_wait: safety_poll_wait(cfg),
                    }
                }
            } else if state.engaged {
                if state.active_mode == Some(ThermalMode::Static) {
                    state.grace_deadline = None;
                    return WorkerStep {
                        action: WorkerAction::Disengage(DisengageReason::AutoExit),
                        next_wait: Duration::from_secs(IDLE_POLL_SECS),
                    };
                }

                let deadline = *state
                    .grace_deadline
                    .get_or_insert_with(|| now + Duration::from_secs(AUTO_EXIT_GRACE_SECS));
                if now >= deadline {
                    state.grace_deadline = None;
                    WorkerStep {
                        action: WorkerAction::Disengage(DisengageReason::AutoExit),
                        next_wait: Duration::from_secs(IDLE_POLL_SECS),
                    }
                } else {
                    let remaining = deadline.saturating_duration_since(now);
                    let wait = if cfg.safety_enabled {
                        remaining.min(Duration::from_secs(SAFETY_POLL_SECS))
                    } else {
                        remaining
                    };
                    WorkerStep {
                        action: WorkerAction::None,
                        next_wait: wait,
                    }
                }
            } else {
                state.grace_deadline = None;
                state.consecutive_sensor_failures = 0;
                WorkerStep {
                    action: WorkerAction::None,
                    next_wait: Duration::from_secs(IDLE_POLL_SECS),
                }
            }
        }
    }
}

fn run_worker_iteration_with<P: ThermalPlatform>(
    platform: &mut P,
    paths: &ThermalPaths<'_>,
    state: &mut ThermalWorkerState,
    focused_pkg: Option<&str>,
    screen_awake: bool,
    thermalcore_enabled: bool,
    shutting_down: &AtomicBool,
) -> Duration {
    let mut follow_up_done = false;
    loop {
        if shutting_down.load(Ordering::Acquire) {
            return Duration::from_secs(IDLE_POLL_SECS);
        }
        sync_worker_state_from_snapshot(
            state,
            paths.state_path,
            paths.active_marker,
            paths.safety_marker,
        );
        let cfg = load_normalized_config(paths.config_path);

        let needs_battery_read = cfg.mode != ThermalMode::Off
            && ((state.engaged && cfg.safety_enabled)
                || state.safety_tripped
                || state.safety_sensor_unavailable);
        let battery_temp_c = if needs_battery_read {
            platform.read_battery_temp_c()
        } else {
            None
        };

        let step = evaluate_worker_step(
            state,
            true,
            &cfg,
            focused_pkg,
            screen_awake,
            battery_temp_c,
            Instant::now(),
        );

        match step.action {
            WorkerAction::None => return step.next_wait,
            WorkerAction::Engage {
                reason,
                active_package,
            } => {
                if shutting_down.load(Ordering::Acquire) {
                    return Duration::from_secs(IDLE_POLL_SECS);
                }
                match engage_with_platform(
                    platform,
                    &cfg,
                    &reason,
                    active_package.as_deref(),
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                    thermalcore_enabled,
                ) {
                    Ok(engaged_ok) => {
                        record_engage_result(
                            state,
                            &cfg,
                            active_package.as_deref(),
                            engaged_ok,
                            paths.state_path,
                            paths.active_marker,
                            paths.safety_marker,
                        );
                        return if engaged_ok {
                            step.next_wait
                        } else {
                            Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS)
                        };
                    }
                    Err(err) => {
                        crate::log_warn!("tools::thermal", "worker engage failed err={}", err);
                        record_disengage_result(
                            state,
                            paths.state_path,
                            paths.active_marker,
                            paths.safety_marker,
                        );
                        return Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS);
                    }
                }
            }
            WorkerAction::Reconcile {
                reason,
                active_package,
            } => {
                if shutting_down.load(Ordering::Acquire) {
                    return Duration::from_secs(IDLE_POLL_SECS);
                }
                match reconcile_engaged_config(
                    platform,
                    &cfg,
                    &reason,
                    active_package.as_deref(),
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                    thermalcore_enabled,
                ) {
                    Ok(engaged_ok) => {
                        record_engage_result(
                            state,
                            &cfg,
                            active_package.as_deref(),
                            engaged_ok,
                            paths.state_path,
                            paths.active_marker,
                            paths.safety_marker,
                        );
                        return if engaged_ok {
                            step.next_wait
                        } else {
                            Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS)
                        };
                    }
                    Err(err) => {
                        crate::log_warn!("tools::thermal", "worker reconcile failed err={}", err);
                        record_disengage_result(
                            state,
                            paths.state_path,
                            paths.active_marker,
                            paths.safety_marker,
                        );
                        return Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS);
                    }
                }
            }
            WorkerAction::Disengage(reason) => {
                if let Err(err) = disengage_with_platform(
                    platform,
                    reason,
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                    thermalcore_enabled,
                ) {
                    crate::log_warn!("tools::thermal", "worker disengage failed err={}", err);
                }
                record_disengage_result(
                    state,
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                );
                return step.next_wait;
            }
            WorkerAction::ClearSafetyTrip => {
                remove_marker(paths.safety_marker);
                if paths.state_path.exists() {
                    let cleared = ThermalRuntimeSnapshot {
                        engaged: false,
                        reason: if cfg.mode == ThermalMode::Off {
                            DisengageReason::ModeOff.as_str().to_string()
                        } else {
                            "cooldown_cleared".to_string()
                        },
                        safety_tripped: false,
                        safety_tripped_temp_c: None,
                        safety_sensor_unavailable: false,
                        ..Default::default()
                    };
                    persist_snapshot(paths.state_path, &cleared);
                }
                state.safety_tripped = false;
                state.safety_tripped_temp_c = None;
                state.safety_sensor_unavailable = false;
                state.consecutive_sensor_failures = 0;
                crate::log_info!(
                    "tools::thermal",
                    "safety trip cleared mode={:?}",
                    cfg.mode
                );
                if !follow_up_done && cfg.mode == ThermalMode::Auto {
                    follow_up_done = true;
                    continue;
                }
                return step.next_wait;
            }
        }
    }
}

/// Spawn the background Thermal Killer worker thread (Auto grace timer, Static boot
/// engage, live config reconcile, and 3 s battery overheat safety loop).
pub fn spawn_thermal_worker_thread(reload_flag: Arc<AtomicBool>) {
    let builder = thread::Builder::new().name("darkniusx-thermal".to_string());
    let res = builder.spawn(move || {
        let exp_config_path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
        let config_path = tool_config_path(THERMAL_CONFIG_FILE);
        let paths = ThermalPaths {
            exp_config_path: &exp_config_path,
            config_path: &config_path,
            state_path: Path::new(THERMAL_STATE_PATH),
            active_marker: Path::new(THERMAL_ACTIVE_MARKER_PATH),
            safety_marker: Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH),
            lock_path: Path::new(THERMAL_LOCK_PATH),
        };
        let mut platform = LiveThermalPlatform;
        let mut last_gen;

        crate::log_info!("tools::thermal", "thermal worker thread started");
        loop {
            if is_shutting_down() {
                crate::log_info!("tools::thermal", "thermal worker thread exiting for shutdown");
                break;
            }
            let (focused_pkg, screen_awake, fg_gen) = snapshot_foreground();
            last_gen = fg_gen;
            let wait_dur = match ThermalFileLock::acquire(paths.lock_path) {
                Ok(_file_lock) => {
                    if is_shutting_down() {
                        crate::log_info!(
                            "tools::thermal",
                            "thermal worker thread exiting for shutdown"
                        );
                        break;
                    }
                    let mut state = worker_state_mutex()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    run_worker_iteration_with(
                        &mut platform,
                        &paths,
                        &mut state,
                        focused_pkg.as_deref(),
                        screen_awake,
                        zrconfig::load().thermalcore,
                        &SHUTTING_DOWN,
                    )
                }
                Err(err) => {
                    crate::log_warn!(
                        "tools::thermal",
                        "worker failed to acquire file lock err={}",
                        err
                    );
                    Duration::from_secs(SAFETY_COOLDOWN_POLL_SECS)
                }
            };

            if is_shutting_down() {
                crate::log_info!("tools::thermal", "thermal worker thread exiting for shutdown");
                break;
            }
            wait_worker_event(&reload_flag, &SHUTTING_DOWN, &mut last_gen, wait_dur);
        }
    });

    if let Err(err) = res {
        crate::log_warn!(
            "tools::thermal",
            "failed to spawn thermal worker thread err={}",
            err
        );
    }
}

fn ensure_engaged_for_package_sync_with<P: ThermalPlatform>(
    platform: &mut P,
    paths: &ThermalPaths<'_>,
    state: &mut ThermalWorkerState,
    pkg: &str,
    shutting_down: &AtomicBool,
    thermalcore_enabled: bool,
) -> bool {
    if shutting_down.load(Ordering::Acquire) {
        return false;
    }

    // Re-check under the file lock in case mode or package assignment changed concurrently.
    let cfg = load_normalized_config(paths.config_path);
    if cfg.mode != ThermalMode::Auto || !cfg.packages.iter().any(|p| p == pkg) {
        return false;
    }

    sync_worker_state_from_snapshot(state, paths.state_path, paths.active_marker, paths.safety_marker);
    if state.engaged || state.safety_tripped || shutting_down.load(Ordering::Acquire) {
        return false;
    }

    let reason = format!("auto:{pkg}");
    match engage_with_platform(
        platform,
        &cfg,
        &reason,
        Some(pkg),
        paths.state_path,
        paths.active_marker,
        paths.safety_marker,
        thermalcore_enabled,
    ) {
        Ok(engaged_ok) => {
            record_engage_result(
                state,
                &cfg,
                Some(pkg),
                engaged_ok,
                paths.state_path,
                paths.active_marker,
                paths.safety_marker,
            );
            engaged_ok
        }
        Err(err) => {
            crate::log_warn!(
                "tools::thermal",
                "prelaunch sync engage failed pkg={} err={}",
                pkg,
                err
            );
            false
        }
    }
}

/// Synchronously engage Thermal Killer in Auto mode before `run_profiler(1)` runs
/// (including Game Space `--prelaunch`) so MediaTek Performance profile never poisons
/// the restore snapshot.
pub fn ensure_engaged_for_package_sync(pkg: &str) {
    if is_shutting_down() {
        return;
    }
    let pkg = pkg.trim();
    if pkg.is_empty() {
        return;
    }

    let exp_config_path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
    let config_path = tool_config_path(THERMAL_CONFIG_FILE);
    let cfg = load_normalized_config(&config_path);
    if cfg.mode != ThermalMode::Auto || !cfg.packages.iter().any(|p| p == pkg) {
        return;
    }

    let lock_path = Path::new(THERMAL_LOCK_PATH);
    let _file_lock = match ThermalFileLock::acquire(lock_path) {
        Ok(guard) => guard,
        Err(err) => {
            crate::log_warn!(
                "tools::thermal",
                "prelaunch sync failed to acquire file lock pkg={} err={}",
                pkg,
                err
            );
            return;
        }
    };

    if is_shutting_down() {
        return;
    }

    let mut state = worker_state_mutex()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let paths = ThermalPaths {
        exp_config_path: &exp_config_path,
        config_path: &config_path,
        state_path: Path::new(THERMAL_STATE_PATH),
        active_marker: Path::new(THERMAL_ACTIVE_MARKER_PATH),
        safety_marker: Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH),
        lock_path,
    };
    let mut platform = LiveThermalPlatform;
    let engaged_ok = ensure_engaged_for_package_sync_with(
        &mut platform,
        &paths,
        &mut state,
        pkg,
        &SHUTTING_DOWN,
        zrconfig::load().thermalcore,
    );
    drop(state);
    if engaged_ok && !is_shutting_down() {
        wake_worker();
    }
}

#[allow(clippy::too_many_arguments)]
fn restore_if_needed_with<P: ThermalPlatform>(
    platform: &mut P,
    reason: DisengageReason,
    state_path: &Path,
    active_marker: &Path,
    safety_marker: &Path,
    include_safety_marker: bool,
    thermalcore_enabled: bool,
) {
    if should_invoke_disengage(
        platform,
        state_path,
        active_marker,
        safety_marker,
        include_safety_marker,
    ) && let Err(err) = disengage_with_platform(
        platform,
        reason,
        state_path,
        active_marker,
        safety_marker,
        thermalcore_enabled,
    ) {
        crate::log_warn!("tools::thermal", "restore disengage failed err={}", err);
    }
}

fn restore_if_needed(reason: DisengageReason, include_safety_marker: bool, restart_tc: bool) {
    let lock_path = Path::new(THERMAL_LOCK_PATH);
    let _file_lock = match ThermalFileLock::acquire(lock_path) {
        Ok(guard) => guard,
        Err(err) => {
            crate::log_warn!(
                "tools::thermal",
                "restore failed to acquire file lock reason={} err={}",
                reason.as_str(),
                err
            );
            return;
        }
    };

    let state_path = Path::new(THERMAL_STATE_PATH);
    let active_marker = Path::new(THERMAL_ACTIVE_MARKER_PATH);
    let safety_marker = Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH);
    let mut platform = LiveThermalPlatform;
    let thermalcore_enabled = restart_tc && zrconfig::load().thermalcore;
    restore_if_needed_with(
        &mut platform,
        reason,
        state_path,
        active_marker,
        safety_marker,
        include_safety_marker,
        thermalcore_enabled,
    );

    if let Some(worker_lock) = WORKER_STATE.get() {
        let mut state = worker_lock.lock().unwrap_or_else(|e| e.into_inner());
        record_disengage_result(&mut state, state_path, active_marker, safety_marker);
    }
}

/// One-time fail-closed migration for upgrades from pre-graduation v1.2 builds:
/// if an existing `experimental.json` explicitly recorded `"thermal_killer": false`
/// while `thermal.json` still had an active mode (`auto` or `static`), reset
/// `thermal.json` `mode` to `off` once (preserving packages and safety settings)
/// and mark `thermal_graduated = true` so subsequent boots are a no-op.
pub fn migrate_legacy_experimental_off(exp_path: &Path, thermal_path: &Path) -> bool {
    if !exp_path.exists() {
        return false;
    }
    let mut exp_cfg = load_experimental_config(exp_path);
    if exp_cfg.thermal_graduated {
        return false;
    }

    let mut reset_mode = false;
    if !exp_cfg.thermal_killer && thermal_path.exists() {
        let mut cfg = load_normalized_config(thermal_path);
        if cfg.mode != ThermalMode::Off {
            cfg.mode = ThermalMode::Off;
            if let Err(err) = save_json_atomic(thermal_path, &cfg) {
                crate::log_warn!(
                    "tools::thermal",
                    "failed to reset legacy thermal.json mode to off err={}",
                    err
                );
                return false;
            }
            reset_mode = true;
            crate::log_info!(
                "tools::thermal",
                "migrated legacy experimental_off thermal config to mode=off"
            );
        }
    }

    exp_cfg.thermal_graduated = true;
    exp_cfg.thermal_killer = true;
    exp_cfg.game_spoofer = true;
    if let Err(err) = save_json_atomic(exp_path, &exp_cfg) {
        crate::log_warn!(
            "tools::thermal",
            "failed to mark thermal_graduated in experimental.json err={}",
            err
        );
    }
    reset_mode
}

pub fn migrate_legacy_experimental_off_live() {
    let exp_path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
    let thermal_path = tool_config_path(THERMAL_CONFIG_FILE);
    let _ = migrate_legacy_experimental_off(&exp_path, &thermal_path);
}

/// Clean any stale spoof mount, snapshot, or active marker on daemon boot without
/// restarting `Thermalcore` prematurely (`daemon.rs` starts `Thermalcore` right after).
pub fn restore_on_boot() {
    migrate_legacy_experimental_off_live();
    restore_if_needed(DisengageReason::Shutdown, false, false);
}

/// Immediately restore active thermal suppression and clear any safety-tripped marker
/// when Experimental Labs disables `thermal_killer` from the CLI.
pub fn restore_from_cli_if_active() {
    restore_if_needed(DisengageReason::ExperimentalDisabled, true, true);
}

/// Restore active thermal suppression cleanly during daemon shutdown.
pub fn shutdown_restore() {
    SHUTTING_DOWN.store(true, Ordering::Release);
    wake_worker();
    restore_if_needed(DisengageReason::Shutdown, false, true);
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let exp_config_path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
    let config_path = tool_config_path(THERMAL_CONFIG_FILE);
    let paths = ThermalPaths {
        exp_config_path: &exp_config_path,
        config_path: &config_path,
        state_path: Path::new(THERMAL_STATE_PATH),
        active_marker: Path::new(THERMAL_ACTIVE_MARKER_PATH),
        safety_marker: Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH),
        lock_path: Path::new(THERMAL_LOCK_PATH),
    };
    let mut platform = LiveThermalPlatform;
    let thermalcore_enabled = zrconfig::load().thermalcore;
    handle_cli_with(args, &paths, &mut platform, thermalcore_enabled)
}

fn cli_status<P: ThermalPlatform>(
    platform: &P,
    paths: &ThermalPaths<'_>,
    cfg: &ThermalKillerConfig,
) -> ToolResponse {
    let resp = build_status_with_platform(
        platform,
        true,
        cfg,
        paths.state_path,
        paths.active_marker,
        paths.safety_marker,
    );
    ToolResponse::ok_serialize(&resp)
}

fn handle_cli_with<P: ThermalPlatform>(
    args: &[String],
    paths: &ThermalPaths<'_>,
    platform: &mut P,
    thermalcore_enabled: bool,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing thermal subcommand; expected: status, set-mode, set-zone-action, set-stop-services, set-soc-unlock, set-policy, set-kernel-panic, set-safety, toggle-pkg, set-pkg, restore, clear-history",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "set-mode <off|auto|static>",
                "set-zone-action <off|disable|spoof> [spoof_temp_c]",
                "set-stop-services <true|false>",
                "set-soc-unlock <true|false>",
                "set-policy <policy|default>",
                "set-kernel-panic <true|false>",
                "set-safety <true|false> [temp_c]",
                "toggle-pkg <pkg>",
                "set-pkg <pkg> <true|false>",
                "restore",
                "clear-history"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let cfg = load_normalized_config(paths.config_path);
            cli_status(platform, paths, &cfg)
        }
        "set-mode" => {
            let [_, raw_mode] = args else {
                return ToolResponse::err("usage: set-mode <off|auto|static>");
            };
            let Some(mode) = parse_mode(raw_mode) else {
                return ToolResponse::err(format!(
                    "invalid thermal mode '{raw_mode}'; expected: off, auto, static"
                ));
            };
            let mut cfg = load_normalized_config(paths.config_path);
            cfg.mode = mode;
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }

            if mode == ThermalMode::Off {
                let _lock = match ThermalFileLock::acquire(paths.lock_path) {
                    Ok(guard) => guard,
                    Err(err) => {
                        return ToolResponse::err(format!("failed to acquire thermal lock: {err}"));
                    }
                };
                if should_invoke_disengage(
                    platform,
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                    true,
                ) && let Err(err) = disengage_with_platform(
                    platform,
                    DisengageReason::ModeOff,
                    paths.state_path,
                    paths.active_marker,
                    paths.safety_marker,
                    thermalcore_enabled,
                ) {
                    return ToolResponse::err(format!("failed to restore thermals: {err}"));
                }
            } else if mode == ThermalMode::Static
                && let Ok(_lock) = ThermalFileLock::acquire(paths.lock_path)
            {
                // Explicitly selecting Static mode clears any prior Static overheat trip.
                remove_marker(paths.safety_marker);
                if let Some(mut snap) = load_snapshot_if_present(paths.state_path)
                    && !snap.engaged
                    && (snap.safety_tripped || snap.safety_sensor_unavailable)
                {
                    snap.safety_tripped = false;
                    snap.safety_tripped_temp_c = None;
                    snap.safety_sensor_unavailable = false;
                    persist_snapshot(paths.state_path, &snap);
                }
            }

            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-zone-action" => {
            if args.len() != 2 && args.len() != 3 {
                return ToolResponse::err("usage: set-zone-action <off|disable|spoof> [spoof_temp_c]");
            }
            let Some(action) = parse_zone_action(&args[1]) else {
                return ToolResponse::err(format!(
                    "invalid zone action '{}'; expected: off, disable, spoof",
                    args[1]
                ));
            };
            let spoof_temp_c = if let Some(raw_temp) = args.get(2) {
                let Ok(temp) = raw_temp.trim().parse::<i32>() else {
                    return ToolResponse::err(format!(
                        "invalid spoof temperature '{raw_temp}'; expected integer {MIN_SPOOF_TEMP_C}..={MAX_SPOOF_TEMP_C}"
                    ));
                };
                if !(MIN_SPOOF_TEMP_C..=MAX_SPOOF_TEMP_C).contains(&temp) {
                    return ToolResponse::err(format!(
                        "spoof temperature {temp} out of range ({MIN_SPOOF_TEMP_C}..={MAX_SPOOF_TEMP_C})"
                    ));
                }
                Some(temp)
            } else {
                None
            };

            let mut cfg = load_normalized_config(paths.config_path);
            cfg.zone_action = action;
            if let Some(temp) = spoof_temp_c {
                cfg.spoof_temp_c = temp;
            }
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-stop-services" => {
            let [_, raw_val] = args else {
                return ToolResponse::err("usage: set-stop-services <true|false>");
            };
            let Some(val) = parse_bool_arg(raw_val) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{raw_val}'; expected true or false"
                ));
            };
            let mut cfg = load_normalized_config(paths.config_path);
            cfg.stop_services = val;
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-soc-unlock" => {
            let [_, raw_val] = args else {
                return ToolResponse::err("usage: set-soc-unlock <true|false>");
            };
            let Some(val) = parse_bool_arg(raw_val) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{raw_val}'; expected true or false"
                ));
            };
            let mut cfg = load_normalized_config(paths.config_path);
            cfg.soc_unlock = val;
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-policy" => {
            let [_, raw_policy] = args else {
                return ToolResponse::err("usage: set-policy <policy|default>");
            };
            let policy = raw_policy.trim();
            if !is_valid_policy_name(policy) {
                return ToolResponse::err(format!(
                    "invalid thermal policy '{raw_policy}'; expected [a-z0-9_-] (max 32 chars) or 'default'"
                ));
            }
            let mut cfg = load_normalized_config(paths.config_path);
            cfg.policy = policy.to_string();
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-kernel-panic" => {
            let [_, raw_val] = args else {
                return ToolResponse::err("usage: set-kernel-panic <true|false>");
            };
            let Some(val) = parse_bool_arg(raw_val) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{raw_val}'; expected true or false"
                ));
            };
            let mut cfg = load_normalized_config(paths.config_path);
            cfg.disable_kernel_panic = val;
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-safety" => {
            if args.len() != 2 && args.len() != 3 {
                return ToolResponse::err("usage: set-safety <true|false> [temp_c]");
            }
            let Some(enabled) = parse_bool_arg(&args[1]) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{}'; expected true or false",
                    args[1]
                ));
            };
            let temp_c = if let Some(raw_temp) = args.get(2) {
                let Ok(temp) = raw_temp.trim().parse::<i32>() else {
                    return ToolResponse::err(format!(
                        "invalid safety temperature '{raw_temp}'; expected integer {MIN_SAFETY_TEMP_C}..={MAX_SAFETY_TEMP_C}"
                    ));
                };
                if !(MIN_SAFETY_TEMP_C..=MAX_SAFETY_TEMP_C).contains(&temp) {
                    return ToolResponse::err(format!(
                        "safety temperature {temp} out of range ({MIN_SAFETY_TEMP_C}..={MAX_SAFETY_TEMP_C})"
                    ));
                }
                Some(temp)
            } else {
                None
            };

            let mut cfg = load_normalized_config(paths.config_path);
            cfg.safety_enabled = enabled;
            if let Some(temp) = temp_c {
                cfg.safety_temp_c = temp;
            }
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "toggle-pkg" => {
            let [_, raw_pkg] = args else {
                return ToolResponse::err("usage: toggle-pkg <pkg>");
            };
            let pkg = match validate_target_package(raw_pkg) {
                Ok(p) => p,
                Err(err) => return ToolResponse::err(err),
            };
            let mut cfg = load_normalized_config(paths.config_path);
            if let Some(pos) = cfg.packages.iter().position(|p| p == &pkg) {
                cfg.packages.remove(pos);
            } else {
                cfg.packages.push(pkg);
                cfg.packages.sort();
                cfg.packages.dedup();
            }
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "set-pkg" => {
            let [_, raw_pkg, raw_enabled] = args else {
                return ToolResponse::err("usage: set-pkg <pkg> <true|false>");
            };
            let pkg = match validate_target_package(raw_pkg) {
                Ok(p) => p,
                Err(err) => return ToolResponse::err(err),
            };
            let Some(enabled) = parse_bool_arg(raw_enabled) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{raw_enabled}'; expected true or false"
                ));
            };
            let mut cfg = load_normalized_config(paths.config_path);
            if enabled {
                if !cfg.packages.iter().any(|p| p == &pkg) {
                    cfg.packages.push(pkg);
                    cfg.packages.sort();
                    cfg.packages.dedup();
                }
            } else {
                cfg.packages.retain(|p| p != &pkg);
            }
            if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save thermal config: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "restore" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: restore");
            }
            let _lock = match ThermalFileLock::acquire(paths.lock_path) {
                Ok(guard) => guard,
                Err(err) => {
                    return ToolResponse::err(format!("failed to acquire thermal lock: {err}"));
                }
            };
            let mut cfg = load_normalized_config(paths.config_path);
            if cfg.mode == ThermalMode::Static {
                cfg.mode = ThermalMode::Off;
                if let Err(err) = save_json_atomic(paths.config_path, &cfg) {
                    return ToolResponse::err(format!("failed to save thermal config: {err}"));
                }
            }
            if should_invoke_disengage(
                platform,
                paths.state_path,
                paths.active_marker,
                paths.safety_marker,
                true,
            ) && let Err(err) = disengage_with_platform(
                platform,
                DisengageReason::Manual,
                paths.state_path,
                paths.active_marker,
                paths.safety_marker,
                thermalcore_enabled,
            ) {
                return ToolResponse::err(format!("failed to restore thermals: {err}"));
            }
            notify_config_reload();
            cli_status(platform, paths, &cfg)
        }
        "clear-history" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: clear-history");
            }
            if let Err(err) = clear_cutoff_history(paths.state_path) {
                return ToolResponse::err(format!("failed to clear cutoff history: {err}"));
            }
            let cfg = load_normalized_config(paths.config_path);
            cli_status(platform, paths, &cfg)
        }
        other => ToolResponse::err(format!("unknown thermal subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[derive(Default)]
    struct MockThermalPlatform {
        zones: Vec<ThermalZoneInfo>,
        nodes: BTreeMap<String, String>,
        writes: Vec<(String, String)>,
        spoof_backing_content: Option<String>,
        mounts: Vec<String>,
        unmounts: Vec<String>,
        running_services: Vec<String>,
        stopped_services: Vec<String>,
        started_services: Vec<String>,
        thermalservice_calls: Vec<String>,
        cpu_freqs: Vec<(String, u64)>,
        battery_temp_c: Option<f32>,
        soc_temp_c: Option<f32>,
        thermalcore_running: bool,
        thermalcore_stop_count: usize,
        thermalcore_restart_count: usize,
        notifications: Vec<(String, String)>,
        fail_writes: Vec<String>,
        fail_unmounts: Vec<String>,
        events: Vec<String>,
    }

    impl MockThermalPlatform {
        fn set_zone_field(&mut self, zone_dir: &str, field: &str, value: &str) {
            let key = format!("{zone_dir}/{field}");
            self.nodes.insert(key, value.to_string());
            if let Some(zone) = self.zones.iter_mut().find(|z| z.path == zone_dir) {
                match field {
                    "mode" => zone.mode = Some(value.to_string()),
                    "policy" => zone.policy = Some(value.to_string()),
                    _ => {}
                }
            }
        }
    }

    impl ThermalPlatform for MockThermalPlatform {
        fn list_thermal_zones(&self) -> Vec<ThermalZoneInfo> {
            self.zones.clone()
        }

        fn path_exists(&self, path: &str) -> bool {
            if path == THERMAL_SPOOF_BACKING_PATH {
                return self.spoof_backing_content.is_some();
            }
            self.nodes.contains_key(path)
        }

        fn read_node(&self, path: &str) -> Option<String> {
            self.nodes.get(path).cloned()
        }

        fn write_node(&mut self, path: &str, value: &str) -> Result<(), String> {
            self.writes.push((path.to_string(), value.to_string()));
            self.events.push(format!("write:{path}={value}"));
            if self.fail_writes.iter().any(|p| p == path) {
                return Err(format!("mock write error on {path}"));
            }
            if let Some(zone_dir) = path.strip_suffix("/mode") {
                self.set_zone_field(zone_dir, "mode", value);
            } else if let Some(zone_dir) = path.strip_suffix("/policy") {
                self.set_zone_field(zone_dir, "policy", value);
            } else if path != MTK_PPM_POLICY_STATUS
                && path != MTK_GPUFREQ_V2_LIMIT_TABLE
                && path != MTK_GPUFREQ_LIMIT_TABLE
                && path != MTK_GPUFREQ_POWER_LIMITED
                && path != XIAOMI_CPU_LIMITS_PATH
            {
                self.nodes.insert(path.to_string(), value.to_string());
            }
            Ok(())
        }

        fn write_spoof_backing_file(&mut self, temp_mc: i64) -> Result<(), String> {
            self.spoof_backing_content = Some(format!("{temp_mc}\n"));
            Ok(())
        }

        fn remove_spoof_backing_file(&mut self) -> Result<(), String> {
            self.events.push("remove_spoof_backing".to_string());
            self.spoof_backing_content = None;
            Ok(())
        }

        fn list_spoof_mounts(&self) -> Vec<String> {
            self.mounts.clone()
        }

        fn bind_mount_ro(&mut self, _src: &str, target: &str) -> Result<String, String> {
            if !self.mounts.contains(&target.to_string()) {
                self.mounts.push(target.to_string());
            }
            Ok(target.to_string())
        }

        fn unmount(&mut self, target: &str) -> Result<(), String> {
            self.events.push(format!("unmount:{target}"));
            self.unmounts.push(target.to_string());
            if self.fail_unmounts.iter().any(|p| p == target) {
                return Err(format!("mock unmount error on {target}"));
            }
            self.mounts.retain(|m| m != target);
            Ok(())
        }

        fn list_running_thermal_services(&self) -> Vec<String> {
            self.running_services.clone()
        }

        fn stop_service(&mut self, name: &str) -> Result<(), String> {
            self.stopped_services.push(name.to_string());
            Ok(())
        }

        fn start_service(&mut self, name: &str) -> Result<(), String> {
            self.events.push(format!("start_service:{name}"));
            self.started_services.push(name.to_string());
            Ok(())
        }

        fn thermalservice_override(&mut self, status: i32) -> Result<(), String> {
            self.thermalservice_calls
                .push(format!("override-status {status}"));
            Ok(())
        }

        fn thermalservice_reset(&mut self) -> Result<(), String> {
            self.events.push("thermalservice_reset".to_string());
            self.thermalservice_calls.push("reset".to_string());
            Ok(())
        }

        fn cpu_max_freqs(&self) -> Vec<(String, u64)> {
            self.cpu_freqs.clone()
        }

        fn read_battery_temp_c(&self) -> Option<f32> {
            self.battery_temp_c
        }

        fn read_soc_temp_c(&self) -> Option<f32> {
            self.soc_temp_c
        }

        fn is_thermalcore_running(&self) -> bool {
            self.thermalcore_running
        }

        fn stop_thermalcore(&mut self) -> Result<(), String> {
            self.thermalcore_running = false;
            self.thermalcore_stop_count += 1;
            Ok(())
        }

        fn restart_thermalcore(&mut self) -> Result<(), String> {
            self.thermalcore_running = true;
            self.thermalcore_restart_count += 1;
            Ok(())
        }

        fn notify(&mut self, title: &str, message: &str) {
            self.notifications
                .push((title.to_string(), message.to_string()));
        }
    }

    fn temp_dir_for(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dx_thermal_engine_{}_{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn base_zones() -> Vec<ThermalZoneInfo> {
        vec![
            ThermalZoneInfo {
                name: "thermal_zone0".to_string(),
                path: "/sys/class/thermal/thermal_zone0".to_string(),
                zone_type: "cpu0-usr".to_string(),
                mode: Some("enabled".to_string()),
                policy: Some("step_wise".to_string()),
                available_policies: vec![
                    "step_wise".to_string(),
                    "user_space".to_string(),
                    "power_allocator".to_string(),
                ],
                temp_mc: Some(55000),
                has_temp: true,
                protected: false,
            },
            ThermalZoneInfo {
                name: "thermal_zone1".to_string(),
                path: "/sys/class/thermal/thermal_zone1".to_string(),
                zone_type: "battery".to_string(),
                mode: Some("enabled".to_string()),
                policy: Some("step_wise".to_string()),
                available_policies: vec!["step_wise".to_string(), "user_space".to_string()],
                temp_mc: Some(35000),
                has_temp: true,
                protected: false, // Engine must still guard via is_zone_protected().
            },
            ThermalZoneInfo {
                name: "thermal_zone2".to_string(),
                path: "/sys/class/thermal/thermal_zone2".to_string(),
                zone_type: "   ".to_string(),
                mode: Some("enabled".to_string()),
                policy: Some("step_wise".to_string()),
                available_policies: vec!["step_wise".to_string(), "user_space".to_string()],
                temp_mc: Some(40000),
                has_temp: true,
                protected: false, // Empty/whitespace type must fail closed as protected.
            },
        ]
    }

    #[test]
    fn engage_disable_and_disengage_restores_all_snapshots_and_skips_battery_zones() {
        let dir = temp_dir_for("disable_restore");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let mut plat = MockThermalPlatform {
            zones: base_zones(),
            running_services: vec![
                "vendor.thermal-hal-2-0".to_string(),
                "mi_thermald".to_string(),
                "darkniusx-thermalcore".to_string(),
            ],
            cpu_freqs: vec![("cpu0".to_string(), 2000000), ("cpu4".to_string(), 2800000)],
            battery_temp_c: Some(35.0),
            soc_temp_c: Some(55.0),
            thermalcore_running: true,
            ..Default::default()
        };
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone0/mode".to_string(),
            "enabled".to_string(),
        );
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone0/policy".to_string(),
            "step_wise".to_string(),
        );
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone1/mode".to_string(),
            "enabled".to_string(),
        );
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone1/policy".to_string(),
            "step_wise".to_string(),
        );
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone2/mode".to_string(),
            "enabled".to_string(),
        );
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone2/policy".to_string(),
            "step_wise".to_string(),
        );
        plat.nodes
            .insert(QCOM_MSM_CORE_CONTROL_ENABLED.to_string(), "1".to_string());
        plat.nodes
            .insert(QCOM_MSM_PARAMS_ENABLED.to_string(), "Y".to_string());
        plat.nodes
            .insert(QCOM_KGSL_THERMAL_PWRLEVEL.to_string(), "2".to_string());
        plat.nodes
            .insert(QCOM_KGSL_THROTTLING.to_string(), "1".to_string());
        plat.nodes.insert(
            MTK_PPM_POLICY_STATUS.to_string(),
            "[0] PPM_POLICY_PTPOD: enabled\n[1] PPM_POLICY_FORCE_LIMIT: enabled\n[2] PPM_POLICY_THERMAL: enabled\n[3] PPM_POLICY_PWR_THRO: disabled\n".to_string(),
        );
        plat.nodes.insert(
            MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(),
            "0 1 1\n1 1 0\n3 0 1\n".to_string(),
        );
        plat.nodes.insert(
            MTK_GPUFREQ_POWER_LIMITED.to_string(),
            "ignore_batt_oc: 0\nignore_batt_percent: 0\nignore_low_batt: 0\nignore_thermal_protect: 0\nignore_pbm_limited: 0\n".to_string(),
        );
        plat.nodes
            .insert(MTK_FPSGO_THRM_ENABLE.to_string(), "1".to_string());
        plat.nodes
            .insert(MTK_FPSGO_THRM_TEMP_TH.to_string(), "65".to_string());
        plat.nodes
            .insert(MTK_FPSGO_THRM_LIMIT_CPU.to_string(), "0".to_string());
        plat.nodes
            .insert(MTK_FPSGO_THRM_SUB_CPU.to_string(), "0".to_string());
        plat.nodes
            .insert(MTK_EARA_ENABLE.to_string(), "1".to_string());
        plat.nodes
            .insert(MTK_WMT_TX_THRO.to_string(), "1".to_string());
        plat.nodes
            .insert(MTK_WMT_TX_THRO_LIMIT.to_string(), "500".to_string());
        plat.nodes
            .insert(MTK_BATOC_PROTECT_STOP.to_string(), "stop 0".to_string());
        plat.nodes
            .insert(XIAOMI_CPU_LIMITS_PATH.to_string(), String::new());
        plat.nodes
            .insert("/proc/sys/kernel/panic".to_string(), "5".to_string());
        plat.nodes
            .insert("/proc/sys/kernel/panic_on_oops".to_string(), "1".to_string());

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            policy: "user_space".to_string(),
            stop_services: true,
            soc_unlock: true,
            disable_kernel_panic: true,
            safety_enabled: true,
            safety_temp_c: 46,
            ..Default::default()
        };

        let engaged = engage_with_platform(
            &mut plat,
            &cfg,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(engaged);
        assert!(active_marker.exists());
        assert!(state_path.exists());
        assert!(!plat.thermalcore_running);
        assert_eq!(plat.thermalcore_stop_count, 1);

        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/mode").map(String::as_str),
            Some("disabled")
        );
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/policy").map(String::as_str),
            Some("user_space")
        );
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone1/mode").map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone1/policy").map(String::as_str),
            Some("step_wise")
        );
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone2/mode").map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            plat.stopped_services,
            vec![
                "vendor.thermal-hal-2-0".to_string(),
                "mi_thermald".to_string()
            ]
        );
        assert_eq!(plat.thermalservice_calls, vec!["override-status 0".to_string()]);
        assert_eq!(
            plat.nodes.get(QCOM_MSM_CORE_CONTROL_ENABLED).map(String::as_str),
            Some("0")
        );
        assert_eq!(
            plat.nodes.get(QCOM_MSM_PARAMS_ENABLED).map(String::as_str),
            Some("N")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THERMAL_PWRLEVEL).map(String::as_str),
            Some("0")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THROTTLING).map(String::as_str),
            Some("0")
        );
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "1 0".to_string())));
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "2 0".to_string())));
        assert!(!plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "3 0".to_string())));
        assert!(plat.writes.contains(&(XIAOMI_CPU_LIMITS_PATH.to_string(), "cpu0 2000000".to_string())));
        assert!(plat.writes.contains(&(XIAOMI_CPU_LIMITS_PATH.to_string(), "cpu4 2800000".to_string())));
        assert_eq!(
            plat.nodes.get("/proc/sys/kernel/panic").map(String::as_str),
            Some("0")
        );
        assert_eq!(
            plat.nodes.get("/proc/sys/kernel/panic_on_oops").map(String::as_str),
            Some("0")
        );

        let status = build_status_with_platform(
            &plat,
            true,
            &cfg,
            &state_path,
            &active_marker,
            &safety_marker,
        );
        assert!(status.runtime.engaged);
        assert!(status.runtime.paused_thermalcore);
        assert_eq!(status.runtime.active_zone_count, 1);
        assert_eq!(status.runtime.stopped_service_count, 2);
        assert_eq!(status.runtime.battery_temp_c, Some(35.0));
        assert_eq!(status.runtime.soc_temp_c, Some(55.0));
        assert_eq!(status.capabilities.vendor, "mediatek");
        assert!(status.capabilities.has_qualcomm);
        assert!(status.capabilities.has_xiaomi);
        assert_eq!(status.capabilities.controllable_zone_count, 1);
        assert_eq!(status.capabilities.protected_zone_count, 2);

        plat.writes.clear();
        let outcome = disengage_with_platform(
            &mut plat,
            DisengageReason::Manual,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(outcome.restored);
        assert!(outcome.paused_thermalcore);
        assert!(!active_marker.exists());
        assert!(plat.thermalcore_running);
        assert_eq!(plat.thermalcore_restart_count, 1);

        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/mode").map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/policy").map(String::as_str),
            Some("step_wise")
        );
        assert_eq!(
            plat.nodes.get("/proc/sys/kernel/panic").map(String::as_str),
            Some("5")
        );
        assert_eq!(
            plat.nodes.get("/proc/sys/kernel/panic_on_oops").map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THERMAL_PWRLEVEL).map(String::as_str),
            Some("2")
        );
        assert_eq!(
            plat.nodes.get(MTK_EARA_ENABLE).map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(MTK_FPSGO_THRM_TEMP_TH).map(String::as_str),
            Some("65")
        );
        assert_eq!(
            plat.nodes.get(MTK_WMT_TX_THRO_LIMIT).map(String::as_str),
            Some("500")
        );
        assert_eq!(
            plat.nodes.get(MTK_BATOC_PROTECT_STOP).map(String::as_str),
            Some("stop 0")
        );
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "1 1".to_string())));
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "2 1".to_string())));
        assert!(plat.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "0 1 1".to_string())));
        assert!(plat.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "1 1 0".to_string())));
        assert!(plat.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "3 0 1".to_string())));
        assert!(plat.writes.contains(&(XIAOMI_CPU_LIMITS_PATH.to_string(), "cpu0 0".to_string())));
        assert!(plat.writes.contains(&(XIAOMI_CPU_LIMITS_PATH.to_string(), "cpu4 0".to_string())));
        assert_eq!(
            plat.started_services,
            vec![
                "vendor.thermal-hal-2-0".to_string(),
                "mi_thermald".to_string()
            ]
        );
        assert_eq!(
            plat.thermalservice_calls,
            vec!["override-status 0".to_string(), "reset".to_string()]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engage_spoof_mounts_non_battery_only_and_reconcile_unmounts_cleanly() {
        let dir = temp_dir_for("spoof_reconcile");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let mut plat = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: Some(36.0),
            soc_temp_c: Some(58.0),
            thermalcore_running: true,
            ..Default::default()
        };

        let mut cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: 32,
            stop_services: false,
            soc_unlock: false,
            ..Default::default()
        };

        let engaged = engage_with_platform(
            &mut plat,
            &cfg,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(engaged);
        assert_eq!(plat.spoof_backing_content.as_deref(), Some("32000\n"));
        assert_eq!(
            plat.mounts,
            vec!["/sys/class/thermal/thermal_zone0/temp".to_string()]
        );

        let status = build_status_with_platform(
            &plat,
            true,
            &cfg,
            &state_path,
            &active_marker,
            &safety_marker,
        );
        assert_eq!(status.runtime.soc_temp_c, None);
        assert_eq!(status.runtime.spoofed_mount_count, 1);

        cfg.spoof_temp_c = 28;
        let reconciled = reconcile_engaged_config(
            &mut plat,
            &cfg,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(reconciled);
        assert_eq!(
            plat.unmounts,
            vec!["/sys/class/thermal/thermal_zone0/temp".to_string()]
        );
        assert_eq!(plat.spoof_backing_content.as_deref(), Some("28000\n"));
        assert_eq!(
            plat.mounts,
            vec!["/sys/class/thermal/thermal_zone0/temp".to_string()]
        );
        assert_eq!(plat.thermalcore_restart_count, 0);

        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::Manual,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(plat.mounts.is_empty());
        assert_eq!(plat.spoof_backing_content, None);
        assert_eq!(plat.thermalcore_restart_count, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn safety_cutoff_enforces_explicit_safe_reenable_and_sets_marker() {
        let dir = temp_dir_for("safety_cutoff");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let mut zones = base_zones();
        zones[0].mode = Some("disabled".to_string()); // Poisoned pre-engage snapshot.

        let mut plat = MockThermalPlatform {
            zones,
            battery_temp_c: Some(38.0),
            ..Default::default()
        };
        plat.nodes.insert(
            "/sys/class/thermal/thermal_zone0/mode".to_string(),
            "disabled".to_string(),
        );
        plat.nodes
            .insert(MTK_EARA_ENABLE.to_string(), "0".to_string());
        plat.nodes
            .insert(MTK_FPSGO_THRM_ENABLE.to_string(), "0".to_string());
        plat.nodes
            .insert(MTK_FPSGO_THRM_TEMP_TH.to_string(), "300000".to_string());
        plat.nodes
            .insert(MTK_BATOC_PROTECT_STOP.to_string(), "stop 1".to_string());
        plat.nodes
            .insert(MTK_GPUFREQ_POWER_LIMITED.to_string(), String::new());
        plat.nodes.insert(
            MTK_PPM_POLICY_STATUS.to_string(),
            "[1] PPM_POLICY_FORCE_LIMIT: disabled\n[2] PPM_POLICY_THERMAL: disabled\n".to_string(),
        );
        plat.nodes
            .insert(QCOM_MSM_CORE_CONTROL_ENABLED.to_string(), "0".to_string());
        plat.nodes
            .insert(QCOM_MSM_PARAMS_ENABLED.to_string(), "N".to_string());
        plat.nodes
            .insert(QCOM_KGSL_THROTTLING.to_string(), "0".to_string());

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            stop_services: false,
            soc_unlock: true,
            ..Default::default()
        };
        assert!(
            engage_with_platform(
                &mut plat,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );

        plat.writes.clear();
        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SafetyTrip { temp_c: 47.0 },
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();

        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/mode").map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            plat.nodes.get(MTK_EARA_ENABLE).map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(MTK_FPSGO_THRM_ENABLE).map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(MTK_FPSGO_THRM_TEMP_TH).map(String::as_str),
            Some("65")
        );
        assert_eq!(
            plat.nodes.get(MTK_BATOC_PROTECT_STOP).map(String::as_str),
            Some("stop 0")
        );
        for knob in GPU_POWER_LIMITED_KNOBS {
            assert!(
                plat.writes
                    .contains(&(MTK_GPUFREQ_POWER_LIMITED.to_string(), format!("{knob} 0"))),
                "expected safe reset for {knob}"
            );
        }
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "1 1".to_string())));
        assert!(plat.writes.contains(&(MTK_PPM_POLICY_STATUS.to_string(), "2 1".to_string())));
        assert_eq!(
            plat.nodes.get(QCOM_MSM_CORE_CONTROL_ENABLED).map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(QCOM_MSM_PARAMS_ENABLED).map(String::as_str),
            Some("Y")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THROTTLING).map(String::as_str),
            Some("1")
        );
        assert!(safety_marker.exists());
        assert!(!active_marker.exists());
        assert_eq!(plat.notifications.len(), 1);
        assert!(plat.notifications[0].1.contains("47°C"));

        let status = build_status_with_platform(
            &plat,
            true,
            &cfg,
            &state_path,
            &active_marker,
            &safety_marker,
        );
        assert!(!status.runtime.engaged);
        assert!(status.runtime.safety_tripped);
        assert_eq!(status.runtime.safety_tripped_temp_c, Some(47.0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fail_closed_blocks_engage_when_battery_sensor_missing_or_sentinel() {
        let dir = temp_dir_for("fail_closed");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            safety_enabled: true,
            stop_services: true,
            soc_unlock: false,
            ..Default::default()
        };

        for bad_temp in [None, Some(0.0), Some(-5.0), Some(120.0), Some(125.0), Some(f32::NAN)] {
            let mut plat = MockThermalPlatform {
                zones: base_zones(),
                running_services: vec!["mi_thermald".to_string()],
                battery_temp_c: bad_temp,
                ..Default::default()
            };
            let engaged = engage_with_platform(
                &mut plat,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap();
            assert!(!engaged, "expected fail-closed refusal for {bad_temp:?}");
            assert!(plat.writes.is_empty());
            assert!(plat.stopped_services.is_empty());
            assert!(plat.mounts.is_empty());
            assert!(!active_marker.exists());
            assert!(!safety_marker.exists());

            let status = build_status_with_platform(
                &plat,
                true,
                &cfg,
                &state_path,
                &active_marker,
                &safety_marker,
            );
            assert!(status.runtime.safety_sensor_unavailable);
            assert!(!status.runtime.safety_tripped);
            assert!(!status.runtime.engaged);
        }

        let mut plat = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: None,
            ..Default::default()
        };
        let mut unsafe_cfg = cfg;
        unsafe_cfg.safety_enabled = false;
        unsafe_cfg.stop_services = false;
        let engaged = engage_with_platform(
            &mut plat,
            &unsafe_cfg,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(engaged);
        assert!(active_marker.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_snapshot_recovered_before_fresh_engage() {
        let dir = temp_dir_for("stale_recovery");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let stale = ThermalRuntimeSnapshot {
            engaged: true,
            reason: "static".to_string(),
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: Some(32),
            paused_thermalcore: true,
            spoofed_mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            ..Default::default()
        };
        save_json_atomic(&state_path, &stale).unwrap();
        write_marker(&active_marker, "1\n").unwrap();

        let mut plat = MockThermalPlatform {
            zones: base_zones(),
            spoof_backing_content: Some("32000\n".to_string()),
            mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            battery_temp_c: Some(34.0),
            thermalcore_running: false,
            ..Default::default()
        };

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            stop_services: false,
            soc_unlock: false,
            ..Default::default()
        };
        assert!(
            engage_with_platform(
                &mut plat,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        assert_eq!(
            plat.unmounts,
            vec!["/sys/class/thermal/thermal_zone0/temp".to_string()]
        );
        assert!(plat.mounts.is_empty());
        assert_eq!(plat.spoof_backing_content, None);
        assert_eq!(
            plat.nodes.get("/sys/class/thermal/thermal_zone0/mode").map(String::as_str),
            Some("disabled")
        );

        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::Manual,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(plat.thermalcore_running);
        assert_eq!(plat.thermalcore_restart_count, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn helpers_filter_services_parse_mountinfo_and_acquire_lock() {
        assert!(is_zone_protected(""));
        assert!(is_zone_protected("   \t\n"));
        assert!(is_zone_protected("BATT_THERM"));
        assert!(!is_zone_protected("cpu0-usr"));

        assert!(is_candidate_thermal_service("vendor.thermal-hal-2-0.mtk"));
        assert!(is_candidate_thermal_service("mi_thermald"));
        assert!(!is_candidate_thermal_service("darkniusx-thermalcore"));
        assert!(!is_candidate_thermal_service("thermalservice"));
        assert!(!is_candidate_thermal_service("bad;svc"));

        let mountinfo = "\
101 20 0:22 /.darkniusx_thermal_spoof_temp /sys/devices/virtual/thermal/thermal_zone0/temp ro,relatime - tmpfs tmpfs rw\n\
102 20 0:22 /.darkniusx_thermal_spoof_temp//deleted /sys/devices/virtual/thermal/thermal_zone3/temp ro,relatime - tmpfs tmpfs rw\n\
103 20 0:22 /other /data ro,relatime - tmpfs tmpfs rw\n";
        assert_eq!(
            parse_mountinfo_spoof_targets(mountinfo),
            vec![
                "/sys/devices/virtual/thermal/thermal_zone0/temp".to_string(),
                "/sys/devices/virtual/thermal/thermal_zone3/temp".to_string(),
            ]
        );

        let mounts = "/dev/.darkniusx_thermal_spoof_temp /sys/class/thermal/thermal_zone0/temp tmpfs ro 0 0\n";
        assert_eq!(
            parse_mounts_spoof_targets(mounts),
            vec!["/sys/class/thermal/thermal_zone0/temp".to_string()]
        );

        let dir = temp_dir_for("file_lock");
        let lock_path = dir.join("nested").join(".thermal.lock");
        let lock = ThermalFileLock::acquire(&lock_path).unwrap();
        assert!(lock_path.exists());
        drop(lock);
        let _lock2 = ThermalFileLock::acquire(&lock_path).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limit_table_skips_unparseable_rows_handles_formatted_mtk_and_guards_touched_flags() {
        let dir = temp_dir_for("limit_table_guards");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Off,
            stop_services: false,
            soc_unlock: true,
            ..Default::default()
        };

        // Case A: Unparseable table output must not be clobbered on engage or safety cutoff.
        let mut unparseable = MockThermalPlatform {
            battery_temp_c: Some(34.0),
            ..Default::default()
        };
        unparseable.nodes.insert(
            MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(),
            "=== GPU Limit Table ===\n[id] [name] [priority] [ceiling] [floor]\n[0] BATT_OC: c_en=1 f_en=0\n0 1 2 3 4\n".to_string(),
        );
        unparseable.nodes.insert(
            MTK_GPUFREQ_LIMIT_TABLE.to_string(),
            "header only\nfoo bar baz\n".to_string(),
        );
        assert!(
            engage_with_platform(
                &mut unparseable,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        assert!(unparseable.writes.is_empty());
        let snap_unparseable: ThermalRuntimeSnapshot = load_json_or_default(&state_path);
        assert!(!snap_unparseable.gpufreq_v2_limit_table_touched);
        assert!(!snap_unparseable.gpufreq_limit_table_touched);
        assert!(snap_unparseable.gpufreq_v2_limit_table_orig.is_empty());
        assert!(snap_unparseable.gpufreq_limit_table_orig.is_empty());

        let _ = disengage_with_platform(
            &mut unparseable,
            DisengageReason::SafetyTrip { temp_c: 47.0 },
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(
            !unparseable
                .writes
                .iter()
                .any(|(p, _)| p == MTK_GPUFREQ_V2_LIMIT_TABLE || p == MTK_GPUFREQ_LIMIT_TABLE),
            "safety re-enable must not blindly write indices on unparseable limit tables: {:?}",
            unparseable.writes
        );

        // Case A2: Unparseable live read still re-enables snapshotted orig indices only.
        let mut snap_only_v2 = BTreeMap::new();
        snap_only_v2.insert(0u32, "1 1".to_string());
        snap_only_v2.insert(3u32, "0 1".to_string());
        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                gpufreq_v2_limit_table_touched: true,
                gpufreq_v2_limit_table_orig: snap_only_v2,
                ..Default::default()
            },
        )
        .unwrap();
        unparseable.writes.clear();
        let _ = disengage_with_platform(
            &mut unparseable,
            DisengageReason::SafetyTrip { temp_c: 47.0 },
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        let v2_safety_writes: Vec<String> = unparseable
            .writes
            .iter()
            .filter(|(p, _)| p == MTK_GPUFREQ_V2_LIMIT_TABLE)
            .map(|(_, v)| v.clone())
            .collect();
        assert!(v2_safety_writes.contains(&"0 1 1".to_string()));
        assert!(v2_safety_writes.contains(&"3 1 1".to_string()));
        assert!(!v2_safety_writes.contains(&"1 1 1".to_string()));
        assert!(!v2_safety_writes.contains(&"2 1 1".to_string()));
        assert!(
            !unparseable
                .writes
                .iter()
                .any(|(p, _)| p == MTK_GPUFREQ_LIMIT_TABLE)
        );

        // Case B: Formatted MediaTek rows are parsed, snapshotted, updated, and restored.
        let mut formatted = MockThermalPlatform {
            battery_temp_c: Some(34.0),
            ..Default::default()
        };
        formatted.nodes.insert(
            MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(),
            "[id] [name]      [priority] [ceiling] [floor] [enable] [enforce]\n\
             [ 0] STRESS_TEST [       0] [     -1] [   -1] [      1] [      1]\n\
             [ 1] THERMAL_AP  [       2] [     -1] [   -1] [      1] [      0]\n\
             [ 3] BATT_OC     [       3] [     -1] [   -1] [      0] [      1]\n".to_string(),
        );
        formatted.nodes.insert(
            MTK_GPUFREQ_LIMIT_TABLE.to_string(),
            "--- legacy limit table ---\n\
             [0] THERMAL [0] [-1] [-1] [1] [1]\n\
             [1] POWER   [1] [-1] [-1] [0] [1]\n".to_string(),
        );
        assert!(
            engage_with_platform(
                &mut formatted,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "0 0 0".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "1 1 1".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "3 1 1".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_LIMIT_TABLE.to_string(), "0 0 0".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_LIMIT_TABLE.to_string(), "1 1 1".to_string())));
        assert!(!formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "2 0 0".to_string())));

        let snap_formatted: ThermalRuntimeSnapshot = load_json_or_default(&state_path);
        assert!(snap_formatted.gpufreq_v2_limit_table_touched);
        assert!(snap_formatted.gpufreq_limit_table_touched);

        formatted.writes.clear();
        let _ = disengage_with_platform(
            &mut formatted,
            DisengageReason::Manual,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "0 1 1".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "1 1 0".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(), "3 0 1".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_LIMIT_TABLE.to_string(), "0 1 1".to_string())));
        assert!(formatted.writes.contains(&(MTK_GPUFREQ_LIMIT_TABLE.to_string(), "1 0 1".to_string())));

        // Case C: Failed write_node calls must never set *_touched flags or claim mutations.
        let mut failing = MockThermalPlatform {
            battery_temp_c: Some(34.0),
            fail_writes: vec![
                MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(),
                MTK_GPUFREQ_LIMIT_TABLE.to_string(),
                MTK_GPUFREQ_POWER_LIMITED.to_string(),
            ],
            ..Default::default()
        };
        failing.nodes.insert(
            MTK_GPUFREQ_V2_LIMIT_TABLE.to_string(),
            "0 1 1\n1 1 0\n".to_string(),
        );
        failing.nodes.insert(
            MTK_GPUFREQ_LIMIT_TABLE.to_string(),
            "0 1 1\n".to_string(),
        );
        failing.nodes.insert(
            MTK_GPUFREQ_POWER_LIMITED.to_string(),
            "ignore_thermal_protect: 0\n".to_string(),
        );
        assert!(
            engage_with_platform(
                &mut failing,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        let snap_failing: ThermalRuntimeSnapshot = load_json_or_default(&state_path);
        assert!(!snap_failing.gpufreq_v2_limit_table_touched);
        assert!(!snap_failing.gpufreq_limit_table_touched);
        assert!(!snap_failing.gpufreq_power_limited_touched);
        assert!(snap_failing.gpufreq_v2_limit_table_orig.is_empty());
        assert!(snap_failing.gpufreq_limit_table_orig.is_empty());
        assert!(snap_failing.gpufreq_power_limited_orig.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engage_persists_incrementally_and_rolls_back_on_persist_failure() {
        let dir = temp_dir_for("persist_rollback");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        // Sub-case A: Initial checkpoint fails before any mutation when state_path is unwritable.
        let blocker_file = dir.join("not_a_dir");
        fs::write(&blocker_file, "x").unwrap();
        let bad_state_path = blocker_file.join("thermal_killer_state.json");
        let mut clean = MockThermalPlatform {
            zones: base_zones(),
            running_services: vec!["mi_thermald".to_string()],
            battery_temp_c: Some(34.0),
            thermalcore_running: true,
            ..Default::default()
        };
        let cfg_disable = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            policy: "user_space".to_string(),
            stop_services: true,
            soc_unlock: false,
            ..Default::default()
        };
        assert!(
            engage_with_platform(
                &mut clean,
                &cfg_disable,
                "static",
                None,
                &bad_state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .is_err()
        );
        assert!(clean.writes.is_empty());
        assert!(clean.stopped_services.is_empty());
        assert!(clean.thermalcore_running);
        assert!(!active_marker.exists());

        // Sub-case B: Mid-engage failure after Phase 1-3 checkpoints rolls back all mutations.
        let state_path = dir.join("thermal_killer_state.json");
        let mut mid_fail = MockThermalPlatform {
            zones: base_zones(),
            running_services: vec!["mi_thermald".to_string()],
            battery_temp_c: Some(34.0),
            thermalcore_running: true,
            ..Default::default()
        };
        let mut checkpoints: Vec<ThermalRuntimeSnapshot> = Vec::new();
        let mut calls = 0usize;
        let res = engage_with_persister(
            &mut mid_fail,
            &cfg_disable,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
            |path, snap| {
                calls += 1;
                if calls == 4 {
                    return Err(io::Error::new(io::ErrorKind::Other, "simulated ENOSPC"));
                }
                checkpoints.push(snap.clone());
                save_json_atomic(path, snap)
            },
        );
        assert!(res.unwrap_err().contains("simulated ENOSPC"));
        assert_eq!(checkpoints.len(), 3);
        assert!(checkpoints[0].engaged && !checkpoints[0].paused_thermalcore);
        assert!(checkpoints[1].paused_thermalcore && checkpoints[1].zone_modes.is_empty());
        assert_eq!(
            checkpoints[2]
                .zone_modes
                .get("/sys/class/thermal/thermal_zone0")
                .map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            mid_fail
                .nodes
                .get("/sys/class/thermal/thermal_zone0/mode")
                .map(String::as_str),
            Some("enabled")
        );
        assert_eq!(
            mid_fail
                .nodes
                .get("/sys/class/thermal/thermal_zone0/policy")
                .map(String::as_str),
            Some("step_wise")
        );
        assert!(mid_fail.thermalcore_running);
        assert_eq!(mid_fail.thermalcore_restart_count, 1);
        assert!(!active_marker.exists());
        assert!(!state_path.exists());

        // Sub-case C: Mid-engage failure after spoof mount + service stop unmounts & restarts.
        let mut spoof_fail = MockThermalPlatform {
            zones: base_zones(),
            running_services: vec!["mi_thermald".to_string()],
            battery_temp_c: Some(34.0),
            thermalcore_running: true,
            ..Default::default()
        };
        let cfg_spoof = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: 32,
            stop_services: true,
            soc_unlock: false,
            ..Default::default()
        };
        let mut spoof_calls = 0usize;
        let spoof_res = engage_with_persister(
            &mut spoof_fail,
            &cfg_spoof,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
            |path, snap| {
                spoof_calls += 1;
                if spoof_calls == 4 {
                    return Err(io::Error::new(io::ErrorKind::Other, "simulated ENOSPC"));
                }
                save_json_atomic(path, snap)
            },
        );
        assert!(spoof_res.is_err());
        assert!(spoof_fail.mounts.is_empty());
        assert_eq!(spoof_fail.spoof_backing_content, None);
        assert_eq!(spoof_fail.started_services, vec!["mi_thermald".to_string()]);
        assert!(spoof_fail.thermalservice_calls.contains(&"reset".to_string()));
        assert!(spoof_fail.thermalcore_running);
        assert!(!active_marker.exists());
        assert!(!state_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn thermal_cli_mutates_and_validates_all_subcommands() {
        let dir = temp_dir_for("cli_subcommands");
        let exp_config_path = dir.join("experimental.json");
        let config_path = dir.join("thermal.json");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let lock_path = dir.join(".thermal.lock");
        let paths = ThermalPaths {
            exp_config_path: &exp_config_path,
            config_path: &config_path,
            state_path: &state_path,
            active_marker: &active_marker,
            safety_marker: &safety_marker,
            lock_path: &lock_path,
        };
        save_json_atomic(
            &exp_config_path,
            &ExperimentalConfig {
                game_spoofer: false,
                thermal_killer: true,
                ..Default::default()
            },
        )
        .unwrap();

        let mut platform = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: Some(33.0),
            soc_temp_c: Some(41.0),
            thermalcore_running: true,
            ..Default::default()
        };

        assert!(!handle_cli_with(&s(&[]), &paths, &mut platform, true).ok);
        assert!(handle_cli_with(&s(&["help"]), &paths, &mut platform, true).ok);
        assert!(!handle_cli_with(&s(&["bogus"]), &paths, &mut platform, true).ok);

        let status = handle_cli_with(&s(&["status"]), &paths, &mut platform, true);
        assert!(status.ok);
        assert_eq!(status.data["experimental_enabled"], true);
        assert_eq!(status.data["config"]["mode"], "off");
        assert_eq!(status.data["runtime"]["engaged"], false);
        assert_eq!(status.data["capabilities"]["controllable_zone_count"], 1);

        let r = handle_cli_with(&s(&["set-mode", "auto"]), &paths, &mut platform, true);
        assert!(r.ok);
        assert_eq!(r.data["config"]["mode"], "auto");

        let r = handle_cli_with(
            &s(&["set-zone-action", "spoof", "30"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["zone_action"], "spoof");
        assert_eq!(r.data["config"]["spoof_temp_c"], 30);

        let r = handle_cli_with(
            &s(&["set-zone-action", "disable"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["zone_action"], "disable");
        assert_eq!(r.data["config"]["spoof_temp_c"], 30);

        let r = handle_cli_with(
            &s(&["set-stop-services", "false"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["stop_services"], false);

        let r = handle_cli_with(
            &s(&["set-soc-unlock", "false"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["soc_unlock"], false);

        let r = handle_cli_with(
            &s(&["set-policy", "step_wise"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["policy"], "step_wise");

        let r = handle_cli_with(
            &s(&["set-kernel-panic", "true"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["disable_kernel_panic"], true);

        let r = handle_cli_with(
            &s(&["set-safety", "true", "48"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["safety_enabled"], true);
        assert_eq!(r.data["config"]["safety_temp_c"], 48);

        let r = handle_cli_with(
            &s(&["toggle-pkg", "com.example.game"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["packages"], serde_json::json!(["com.example.game"]));

        let r = handle_cli_with(
            &s(&["toggle-pkg", "com.example.game"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["packages"], serde_json::json!([]));

        let r = handle_cli_with(
            &s(&["set-pkg", "com.example.game", "true"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["packages"], serde_json::json!(["com.example.game"]));

        let r = handle_cli_with(
            &s(&["set-pkg", "com.other.game", "true"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(
            r.data["config"]["packages"],
            serde_json::json!(["com.example.game", "com.other.game"])
        );

        let r = handle_cli_with(
            &s(&["set-pkg", "com.other.game", "false"]),
            &paths,
            &mut platform,
            true,
        );
        assert!(r.ok);
        assert_eq!(r.data["config"]["packages"], serde_json::json!(["com.example.game"]));

        // Engage Static, simulate safety trip, and verify restore switches Static -> Off,
        // clears safety_tripped, restores hardware, and preserves packages.
        let r = handle_cli_with(&s(&["set-mode", "static"]), &paths, &mut platform, true);
        assert!(r.ok);
        assert_eq!(r.data["config"]["mode"], "static");

        let cfg_static = load_normalized_config(&config_path);
        assert!(
            engage_with_platform(
                &mut platform,
                &cfg_static,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        assert!(active_marker.exists());
        assert_eq!(
            platform.nodes["/sys/class/thermal/thermal_zone0/mode"],
            "disabled"
        );
        write_marker(&safety_marker, "48\n").unwrap();
        let mut tripped_snap = load_snapshot_if_present(&state_path).unwrap();
        tripped_snap.safety_tripped = true;
        persist_snapshot(&state_path, &tripped_snap);

        let restored = handle_cli_with(&s(&["restore"]), &paths, &mut platform, true);
        assert!(restored.ok);
        assert_eq!(restored.data["config"]["mode"], "off");
        assert_eq!(restored.data["config"]["packages"], serde_json::json!(["com.example.game"]));
        assert_eq!(restored.data["runtime"]["engaged"], false);
        assert_eq!(restored.data["runtime"]["safety_tripped"], false);
        assert!(!active_marker.exists());
        assert!(!safety_marker.exists());
        assert_eq!(
            platform.nodes["/sys/class/thermal/thermal_zone0/mode"],
            "enabled"
        );
        assert!(platform.thermalcore_running);

        // Explicitly re-selecting Static clears a prior Static safety trip.
        write_marker(&safety_marker, "48\n").unwrap();
        let stale_trip = ThermalRuntimeSnapshot {
            engaged: false,
            safety_tripped: true,
            safety_tripped_temp_c: Some(48.0),
            ..Default::default()
        };
        persist_snapshot(&state_path, &stale_trip);
        let re_static = handle_cli_with(&s(&["set-mode", "static"]), &paths, &mut platform, true);
        assert!(re_static.ok);
        assert_eq!(re_static.data["runtime"]["safety_tripped"], false);
        assert!(!safety_marker.exists());

        // Restore in Auto mode clears safety_tripped while preserving Auto mode and packages.
        let r = handle_cli_with(&s(&["set-mode", "auto"]), &paths, &mut platform, true);
        assert!(r.ok);
        write_marker(&safety_marker, "48\n").unwrap();
        let restored_auto = handle_cli_with(&s(&["restore"]), &paths, &mut platform, true);
        assert!(restored_auto.ok);
        assert_eq!(restored_auto.data["config"]["mode"], "auto");
        assert_eq!(restored_auto.data["runtime"]["safety_tripped"], false);
        assert_eq!(
            restored_auto.data["config"]["packages"],
            serde_json::json!(["com.example.game"])
        );

        // Validation rejections
        for bad in [
            s(&["set-mode", "turbo"]),
            s(&["set-mode"]),
            s(&["set-zone-action", "freeze"]),
            s(&["set-zone-action", "spoof", "19"]),
            s(&["set-zone-action", "spoof", "41"]),
            s(&["set-zone-action", "spoof", "abc"]),
            s(&["set-stop-services", "maybe"]),
            s(&["set-soc-unlock", "2"]),
            s(&["set-kernel-panic", "nope"]),
            s(&["set-safety", "true", "39"]),
            s(&["set-safety", "true", "56"]),
            s(&["set-safety", "true", "hot"]),
            s(&["set-pkg", "com.google.android.gms", "true"]),
            s(&["set-pkg", "zr.darkniusx", "true"]),
            s(&["toggle-pkg", "com.google.android.gms"]),
            s(&["toggle-pkg", "zr.darkniusx"]),
            s(&["toggle-pkg", "invalidpkg"]),
            s(&["set-policy", "../bad"]),
            s(&["set-policy", "STEP_WISE"]),
            s(&["set-policy", ""]),
            s(&["set-policy", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"]),
        ] {
            assert!(
                !handle_cli_with(&bad, &paths, &mut platform, true).ok,
                "expected rejection for args={bad:?}"
            );
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_state_machine_grace_window_and_safety_hysteresis() {
        let mut cfg = ThermalKillerConfig {
            mode: ThermalMode::Auto,
            safety_enabled: true,
            safety_temp_c: 46,
            packages: vec!["com.example.game".to_string()],
            ..Default::default()
        };
        let mut state = ThermalWorkerState::default();
        let t0 = Instant::now();

        // Screen off with target focused does not engage.
        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.example.game"),
            false,
            Some(36.0),
            t0,
        );
        assert_eq!(step.action, WorkerAction::None);

        // Target focused with screen awake engages immediately.
        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.example.game"),
            true,
            Some(36.0),
            t0,
        );
        assert_eq!(
            step.action,
            WorkerAction::Engage {
                reason: "auto:com.example.game".to_string(),
                active_package: Some("com.example.game".to_string()),
            }
        );
        state.engaged = true;
        state.active_mode = Some(ThermalMode::Auto);
        state.active_package = Some("com.example.game".to_string());
        state.active_config_sig = Some(EngagedConfigSignature::from_config(&cfg));

        // Leaving target stays engaged during < 5 s grace.
        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.android.launcher"),
            true,
            Some(36.0),
            t0,
        );
        assert_eq!(step.action, WorkerAction::None);
        assert!(state.grace_deadline.is_some());

        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.android.launcher"),
            true,
            Some(36.0),
            t0 + Duration::from_secs(4),
        );
        assert_eq!(step.action, WorkerAction::None);

        // Returning to target cancels grace timer.
        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.example.game"),
            true,
            Some(36.0),
            t0 + Duration::from_secs(4),
        );
        assert_eq!(step.action, WorkerAction::None);
        assert!(state.grace_deadline.is_none());

        // Leaving again and waiting >= 5 s disengages with AutoExit.
        let leave_at = t0 + Duration::from_secs(10);
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.android.launcher"),
                true,
                Some(36.0),
                leave_at,
            )
            .action,
            WorkerAction::None
        );
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.android.launcher"),
                true,
                Some(36.0),
                leave_at + Duration::from_secs(5),
            )
            .action,
            WorkerAction::Disengage(DisengageReason::AutoExit)
        );

        // Live config change while engaged triggers Reconcile.
        cfg.spoof_temp_c = 29;
        let step = evaluate_worker_step(
            &mut state,
            true,
            &cfg,
            Some("com.example.game"),
            true,
            Some(36.0),
            leave_at + Duration::from_secs(6),
        );
        assert_eq!(
            step.action,
            WorkerAction::Reconcile {
                reason: "auto:com.example.game".to_string(),
                active_package: Some("com.example.game".to_string()),
            }
        );
        state.active_config_sig = Some(EngagedConfigSignature::from_config(&cfg));

        // Mid-session battery temp None x 2 stays engaged; valid read resets; 3rd None disengages.
        let ts = leave_at + Duration::from_secs(10);
        assert_eq!(
            evaluate_worker_step(&mut state, true, &cfg, Some("com.example.game"), true, None, ts)
                .action,
            WorkerAction::None
        );
        assert_eq!(state.consecutive_sensor_failures, 1);
        assert_eq!(
            evaluate_worker_step(&mut state, true, &cfg, Some("com.example.game"), true, None, ts)
                .action,
            WorkerAction::None
        );
        assert_eq!(state.consecutive_sensor_failures, 2);
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.example.game"),
                true,
                Some(38.0),
                ts
            )
            .action,
            WorkerAction::None
        );
        assert_eq!(state.consecutive_sensor_failures, 0);

        for expected_failures in [1u8, 2u8] {
            assert_eq!(
                evaluate_worker_step(
                    &mut state,
                    true,
                    &cfg,
                    Some("com.example.game"),
                    true,
                    None,
                    ts
                )
                .action,
                WorkerAction::None
            );
            assert_eq!(state.consecutive_sensor_failures, expected_failures);
        }
        assert_eq!(
            evaluate_worker_step(&mut state, true, &cfg, Some("com.example.game"), true, None, ts)
                .action,
            WorkerAction::Disengage(DisengageReason::SensorUnavailable)
        );
        assert_eq!(state.consecutive_sensor_failures, 0);

        // Mid-session battery temp >= 46 C triggers SafetyTrip.
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.example.game"),
                true,
                Some(46.0),
                ts
            )
            .action,
            WorkerAction::Disengage(DisengageReason::SafetyTrip { temp_c: 46.0 })
        );
        state.engaged = false;
        state.safety_tripped = true;
        state.safety_tripped_temp_c = Some(46.0);

        // Remains blocked at 44 C (> 46 - 3).
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.example.game"),
                true,
                Some(44.0),
                ts
            )
            .action,
            WorkerAction::None
        );

        // Auto mode clears safety_tripped at <= 43 C and re-engages immediately after clearing.
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.example.game"),
                true,
                Some(43.0),
                ts
            )
            .action,
            WorkerAction::ClearSafetyTrip
        );
        state.safety_tripped = false;
        state.safety_tripped_temp_c = None;
        assert_eq!(
            evaluate_worker_step(
                &mut state,
                true,
                &cfg,
                Some("com.example.game"),
                true,
                Some(43.0),
                ts
            )
            .action,
            WorkerAction::Engage {
                reason: "auto:com.example.game".to_string(),
                active_package: Some("com.example.game".to_string()),
            }
        );

        // Static mode stays tripped at <= 43 C until explicit restore / mode reset.
        cfg.mode = ThermalMode::Static;
        state.engaged = false;
        state.safety_tripped = true;
        state.safety_tripped_temp_c = Some(46.0);
        assert_eq!(
            evaluate_worker_step(&mut state, true, &cfg, None, true, Some(43.0), ts).action,
            WorkerAction::None
        );

        // Disabling Experimental flag or switching mode Off disengages when active.
        state.safety_tripped = false;
        state.engaged = true;
        assert_eq!(
            evaluate_worker_step(&mut state, false, &cfg, None, true, Some(35.0), ts).action,
            WorkerAction::Disengage(DisengageReason::ExperimentalDisabled)
        );
        cfg.mode = ThermalMode::Off;
        assert_eq!(
            evaluate_worker_step(&mut state, true, &cfg, None, true, Some(35.0), ts).action,
            WorkerAction::Disengage(DisengageReason::ModeOff)
        );
    }

    #[test]
    fn shutdown_flag_prevents_worker_and_prelaunch_reengage() {
        let dir = temp_dir_for("shutdown_guard");
        let exp_config_path = dir.join("experimental.json");
        let config_path = dir.join("thermal.json");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let lock_path = dir.join(".thermal.lock");
        let paths = ThermalPaths {
            exp_config_path: &exp_config_path,
            config_path: &config_path,
            state_path: &state_path,
            active_marker: &active_marker,
            safety_marker: &safety_marker,
            lock_path: &lock_path,
        };
        save_json_atomic(
            &exp_config_path,
            &ExperimentalConfig {
                game_spoofer: false,
                thermal_killer: true,
                ..Default::default()
            },
        )
        .unwrap();

        let shutting_down = AtomicBool::new(true);

        // Static mode: worker will not re-engage once shutting down.
        let static_cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Disable,
            ..Default::default()
        };
        save_json_atomic(&config_path, &static_cfg).unwrap();
        let mut platform = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: Some(33.0),
            thermalcore_running: true,
            ..Default::default()
        };
        let mut state = ThermalWorkerState::default();
        let _ = run_worker_iteration_with(
            &mut platform,
            &paths,
            &mut state,
            None,
            true,
            true,
            &shutting_down,
        );
        assert!(!state.engaged);
        assert!(!active_marker.exists());
        assert!(platform.writes.is_empty());
        assert!(platform.thermalcore_running);

        // Auto mode: worker will not engage or reconcile, and prelaunch sync refuses.
        let auto_cfg = ThermalKillerConfig {
            mode: ThermalMode::Auto,
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: 30,
            packages: vec!["com.example.game".to_string()],
            ..Default::default()
        };
        save_json_atomic(&config_path, &auto_cfg).unwrap();
        let _ = run_worker_iteration_with(
            &mut platform,
            &paths,
            &mut state,
            Some("com.example.game"),
            true,
            true,
            &shutting_down,
        );
        assert!(!state.engaged);
        assert!(platform.writes.is_empty());

        let mut reconcile_state = ThermalWorkerState {
            engaged: true,
            active_mode: Some(ThermalMode::Auto),
            active_package: Some("com.example.game".to_string()),
            active_config_sig: Some(EngagedConfigSignature {
                spoof_temp_c: 32,
                ..EngagedConfigSignature::from_config(&auto_cfg)
            }),
            ..Default::default()
        };
        let _ = run_worker_iteration_with(
            &mut platform,
            &paths,
            &mut reconcile_state,
            Some("com.example.game"),
            true,
            true,
            &shutting_down,
        );
        assert!(platform.writes.is_empty());
        assert!(platform.mounts.is_empty());

        assert!(!ensure_engaged_for_package_sync_with(
            &mut platform,
            &paths,
            &mut state,
            "com.example.game",
            &shutting_down,
            true,
        ));
        assert!(!state.engaged);
        assert!(!active_marker.exists());
        assert!(platform.writes.is_empty());

        // Sanity check: when not shutting down, prelaunch sync engages normally.
        shutting_down.store(false, Ordering::Release);
        assert!(ensure_engaged_for_package_sync_with(
            &mut platform,
            &paths,
            &mut state,
            "com.example.game",
            &shutting_down,
            true,
        ));
        assert!(state.engaged);
        assert!(active_marker.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn experimental_disabled_clears_active_and_safety_markers_and_preserves_packages() {
        let dir = temp_dir_for("exp_disable_clears_safety");
        let exp_config_path = dir.join("experimental.json");
        let config_path = dir.join("thermal.json");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let lock_path = dir.join(".thermal.lock");
        let paths = ThermalPaths {
            exp_config_path: &exp_config_path,
            config_path: &config_path,
            state_path: &state_path,
            active_marker: &active_marker,
            safety_marker: &safety_marker,
            lock_path: &lock_path,
        };

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Auto,
            zone_action: ThermalZoneAction::Disable,
            packages: vec!["com.example.game".to_string()],
            ..Default::default()
        };
        save_json_atomic(&config_path, &cfg).unwrap();
        save_json_atomic(
            &exp_config_path,
            &ExperimentalConfig {
                game_spoofer: false,
                thermal_killer: false,
                ..Default::default()
            },
        )
        .unwrap();

        let mut platform = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: Some(33.0),
            thermalcore_running: true,
            ..Default::default()
        };

        // Sub-case A: active engagement + safety marker both cleared by ExperimentalDisabled.
        assert!(
            engage_with_platform(
                &mut platform,
                &cfg,
                "auto:com.example.game",
                Some("com.example.game"),
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap()
        );
        write_marker(&safety_marker, "46\n").unwrap();
        let mut snap = load_snapshot_if_present(&state_path).unwrap();
        snap.safety_tripped = true;
        snap.safety_tripped_temp_c = Some(46.0);
        persist_snapshot(&state_path, &snap);

        restore_if_needed_with(
            &mut platform,
            DisengageReason::ExperimentalDisabled,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
            true,
        );
        assert!(!active_marker.exists());
        assert!(!safety_marker.exists());
        assert_eq!(
            platform.nodes["/sys/class/thermal/thermal_zone0/mode"],
            "enabled"
        );
        assert!(platform.thermalcore_running);
        let cleared = load_snapshot_if_present(&state_path).unwrap();
        assert!(!cleared.engaged);
        assert!(!cleared.safety_tripped);
        assert_eq!(cleared.safety_tripped_temp_c, None);
        assert_eq!(cleared.reason, "experimental_disabled");
        let saved_cfg = load_normalized_config(&config_path);
        assert_eq!(saved_cfg.mode, ThermalMode::Auto);
        assert_eq!(saved_cfg.packages, vec!["com.example.game".to_string()]);

        // Sub-case B: already disengaged with only safety_marker + safety_tripped on disk.
        write_marker(&safety_marker, "47\n").unwrap();
        persist_snapshot(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: false,
                reason: "safety_trip".to_string(),
                safety_tripped: true,
                safety_tripped_temp_c: Some(47.0),
                ..Default::default()
            },
        );
        restore_if_needed_with(
            &mut platform,
            DisengageReason::ExperimentalDisabled,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
            true,
        );
        assert!(!safety_marker.exists());
        let cleared_b = load_snapshot_if_present(&state_path).unwrap();
        assert!(!cleared_b.safety_tripped);
        assert_eq!(cleared_b.safety_tripped_temp_c, None);
        assert_eq!(cleared_b.reason, "experimental_disabled");

        // Sub-case C: graduated worker ignores legacy experimental.json=false and engages Auto mode for selected game.
        let mut state = ThermalWorkerState::default();
        let _ = fs::remove_file(&state_path);
        let _ = fs::remove_file(&safety_marker);
        let not_shutting_down = AtomicBool::new(false);
        let _ = run_worker_iteration_with(
            &mut platform,
            &paths,
            &mut state,
            Some("com.example.game"),
            true,
            true,
            &not_shutting_down,
        );
        assert!(state.engaged);
        assert!(active_marker.exists());

        // Graduated status always reports experimental_enabled == true even with legacy false file.
        let status = handle_cli_with(&s(&["status"]), &paths, &mut platform, true);
        assert!(status.ok);
        assert_eq!(status.data["experimental_enabled"], true);

        // Prelaunch sync also ignores legacy experimental.json=false when mode is Auto.
        restore_if_needed_with(
            &mut platform,
            DisengageReason::ModeOff,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
            true,
        );
        state.engaged = false;
        assert!(ensure_engaged_for_package_sync_with(
            &mut platform,
            &paths,
            &mut state,
            "com.example.game",
            &not_shutting_down,
            true,
        ));
        assert!(state.engaged);

        assert_eq!(
            load_normalized_config(&config_path).packages,
            vec!["com.example.game".to_string()]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn disengage_and_safety_trip_restore_and_unmount_before_restarting_services() {
        let dir = temp_dir_for("restore_order");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: 32,
            policy: "user_space".to_string(),
            stop_services: true,
            soc_unlock: true,
            ..Default::default()
        };

        for is_safety in [false, true] {
            let mut plat = MockThermalPlatform {
                zones: base_zones(),
                running_services: vec!["mi_thermald".to_string()],
                battery_temp_c: Some(34.0),
                thermalcore_running: true,
                ..Default::default()
            };
            plat.nodes.insert(MTK_EARA_ENABLE.to_string(), "1".to_string());
            assert!(
                engage_with_platform(
                    &mut plat,
                    &cfg,
                    "static",
                    None,
                    &state_path,
                    &active_marker,
                    &safety_marker,
                    true,
                )
                .unwrap()
            );
            plat.events.clear();

            let reason = if is_safety {
                DisengageReason::SafetyTrip { temp_c: 47.0 }
            } else {
                DisengageReason::Manual
            };
            let outcome = disengage_with_platform(
                &mut plat,
                reason,
                &state_path,
                &active_marker,
                &safety_marker,
                true,
            )
            .unwrap();
            assert!(outcome.restored);

            let reset_idx = plat
                .events
                .iter()
                .position(|e| e == "thermalservice_reset")
                .expect("expected thermalservice_reset");
            let svc_idx = plat
                .events
                .iter()
                .position(|e| e == "start_service:mi_thermald")
                .expect("expected start_service:mi_thermald");
            let first_restart = reset_idx.min(svc_idx);

            let policy_idx = plat
                .events
                .iter()
                .position(|e| e == "write:/sys/class/thermal/thermal_zone0/policy=step_wise")
                .expect("expected zone policy restore");
            let unmount_idx = plat
                .events
                .iter()
                .position(|e| e == "unmount:/sys/class/thermal/thermal_zone0/temp")
                .expect("expected spoof unmount");
            let backing_idx = plat
                .events
                .iter()
                .position(|e| e == "remove_spoof_backing")
                .expect("expected spoof backing removal");
            assert!(policy_idx < first_restart, "events={:?}", plat.events);
            assert!(unmount_idx < first_restart, "events={:?}", plat.events);
            assert!(backing_idx < first_restart, "events={:?}", plat.events);

            if is_safety {
                let eara_safety_idx = plat
                    .events
                    .iter()
                    .rposition(|e| e == &format!("write:{MTK_EARA_ENABLE}=1"))
                    .expect("expected safety re-enable write");
                assert!(eara_safety_idx < first_restart, "events={:?}", plat.events);
                let mode_safety_idx = plat
                    .events
                    .iter()
                    .rposition(|e| e == "write:/sys/class/thermal/thermal_zone0/mode=enabled")
                    .expect("expected safety zone mode write");
                assert!(mode_safety_idx < first_restart, "events={:?}", plat.events);
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_node_write_value_appends_single_trailing_newline() {
        assert_eq!(format_node_write_value("0").as_ref(), "0\n");
        assert_eq!(format_node_write_value("1 1").as_ref(), "1 1\n");
        assert_eq!(format_node_write_value("0\n").as_ref(), "0\n");
        assert_eq!(format_node_write_value("").as_ref(), "\n");
    }

    #[test]
    fn status_hides_soc_temp_only_when_spoof_mounts_exist() {
        let dir = temp_dir_for("soc_spoof_status");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Spoof,
            spoof_temp_c: 32,
            ..Default::default()
        };
        let plat = MockThermalPlatform {
            zones: base_zones(),
            battery_temp_c: Some(34.0),
            soc_temp_c: Some(55.0),
            ..Default::default()
        };

        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                zone_action: ThermalZoneAction::Spoof,
                spoof_temp_c: Some(32),
                spoofed_mounts: Vec::new(),
                ..Default::default()
            },
        )
        .unwrap();
        let no_mounts = build_status_with_platform(
            &plat,
            true,
            &cfg,
            &state_path,
            &active_marker,
            &safety_marker,
        );
        assert_eq!(no_mounts.runtime.soc_temp_c, Some(55.0));

        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                zone_action: ThermalZoneAction::Spoof,
                spoof_temp_c: Some(32),
                spoofed_mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
                ..Default::default()
            },
        )
        .unwrap();
        let with_mount = build_status_with_platform(
            &plat,
            true,
            &cfg,
            &state_path,
            &active_marker,
            &safety_marker,
        );
        assert_eq!(with_mount.runtime.soc_temp_c, None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkpoint_or_rollback_preserves_state_path_on_restore_error() {
        let dir = temp_dir_for("rollback_partial_error");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");

        let mut zone_modes = BTreeMap::new();
        zone_modes.insert(
            "/sys/class/thermal/thermal_zone0".to_string(),
            "enabled".to_string(),
        );
        let snap = ThermalRuntimeSnapshot {
            engaged: true,
            zone_action: ThermalZoneAction::Spoof,
            zone_modes,
            spoofed_mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            ..Default::default()
        };

        // Case 1: write failure during rollback preserves state_path.
        save_json_atomic(&state_path, &snap).unwrap();
        write_marker(&active_marker, "1\n").unwrap();
        let mut write_fail_plat = MockThermalPlatform {
            zones: base_zones(),
            mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            fail_writes: vec!["/sys/class/thermal/thermal_zone0/mode".to_string()],
            ..Default::default()
        };
        let mut fail_persist = |_p: &Path, _s: &ThermalRuntimeSnapshot| {
            Err(io::Error::new(io::ErrorKind::Other, "disk full"))
        };
        assert!(
            checkpoint_or_rollback(
                &mut write_fail_plat,
                &snap,
                &state_path,
                &active_marker,
                false,
                true,
                &mut fail_persist,
            )
            .is_err()
        );
        assert!(state_path.exists());
        assert!(!active_marker.exists());

        // Case 2: unmount failure during rollback preserves state_path.
        write_marker(&active_marker, "1\n").unwrap();
        let mut unmount_fail_plat = MockThermalPlatform {
            zones: base_zones(),
            mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            fail_unmounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            ..Default::default()
        };
        assert!(
            checkpoint_or_rollback(
                &mut unmount_fail_plat,
                &snap,
                &state_path,
                &active_marker,
                false,
                true,
                &mut fail_persist,
            )
            .is_err()
        );
        assert!(state_path.exists());
        assert!(!active_marker.exists());

        // Case 3: clean rollback removes state_path and active_marker.
        write_marker(&active_marker, "1\n").unwrap();
        let mut clean_plat = MockThermalPlatform {
            zones: base_zones(),
            mounts: vec!["/sys/class/thermal/thermal_zone0/temp".to_string()],
            ..Default::default()
        };
        assert!(
            checkpoint_or_rollback(
                &mut clean_plat,
                &snap,
                &state_path,
                &active_marker,
                false,
                true,
                &mut fail_persist,
            )
            .is_err()
        );
        assert!(!state_path.exists());
        assert!(!active_marker.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sensor_unavailable_preserves_safety_marker_and_sync_clears_stale_flag() {
        let dir = temp_dir_for("sensor_unavail_safety");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let mut plat = MockThermalPlatform {
            zones: base_zones(),
            ..Default::default()
        };

        // Sub-case A: safety_marker exists with snapshot trip temp -> preserved.
        write_marker(&safety_marker, "46\n").unwrap();
        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                safety_tripped: true,
                safety_tripped_temp_c: Some(46.0),
                ..Default::default()
            },
        )
        .unwrap();
        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SensorUnavailable,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        let snap_a = load_snapshot_if_present(&state_path).unwrap();
        assert!(snap_a.safety_tripped);
        assert_eq!(snap_a.safety_tripped_temp_c, Some(46.0));
        assert!(snap_a.safety_sensor_unavailable);

        // Sub-case B: safety_marker exists even when snapshot flag was false -> preserved with snapshot temp.
        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                safety_tripped: false,
                safety_tripped_temp_c: Some(44.0),
                ..Default::default()
            },
        )
        .unwrap();
        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SensorUnavailable,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        let snap_b = load_snapshot_if_present(&state_path).unwrap();
        assert!(snap_b.safety_tripped);
        assert_eq!(snap_b.safety_tripped_temp_c, Some(44.0));
        assert!(snap_b.safety_sensor_unavailable);

        // Sub-case C: no safety_marker and snapshot false -> cleared.
        remove_marker(&safety_marker);
        save_json_atomic(
            &state_path,
            &ThermalRuntimeSnapshot {
                engaged: true,
                safety_tripped: false,
                ..Default::default()
            },
        )
        .unwrap();
        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SensorUnavailable,
            &state_path,
            &active_marker,
            &safety_marker,
            true,
        )
        .unwrap();
        let snap_c = load_snapshot_if_present(&state_path).unwrap();
        assert!(!snap_c.safety_tripped);
        assert_eq!(snap_c.safety_tripped_temp_c, None);
        assert!(snap_c.safety_sensor_unavailable);

        // Sub-case D: sync clears stale safety_sensor_unavailable when state_path is removed.
        let mut state = ThermalWorkerState {
            safety_sensor_unavailable: true,
            ..Default::default()
        };
        remove_marker(&state_path);
        sync_worker_state_from_snapshot(&mut state, &state_path, &active_marker, &safety_marker);
        assert!(!state.safety_sensor_unavailable);
        assert!(!state.safety_tripped);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mtk_batoc_protect_stop_normalizes_status_text_on_snapshot_and_restore() {
        assert_eq!(
            normalize_mtk_batoc_restore_value("battery_oc_protect_stop = 0\n"),
            "stop 0"
        );
        assert_eq!(normalize_mtk_batoc_restore_value("stop = 0"), "stop 0");
        assert_eq!(
            normalize_mtk_batoc_restore_value("battery_oc_protect_stop = 1"),
            "stop 1"
        );
        assert_eq!(
            normalize_mtk_batoc_restore_value("oc_status: active\n"),
            "stop 0"
        );

        let dir = std::env::temp_dir().join(format!("dx_thermal_batoc_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let mut plat = MockThermalPlatform::default();
        plat.battery_temp_c = Some(35.0);
        // Simulate real MediaTek MT6789 kernel procfs status output
        plat.nodes.insert(
            MTK_BATOC_PROTECT_STOP.to_string(),
            "battery_oc_protect_stop = 0".to_string(),
        );

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Off,
            stop_services: false,
            soc_unlock: true,
            ..Default::default()
        };

        let engaged = engage_with_platform(
            &mut plat,
            &cfg,
            "static",
            None,
            &state_path,
            &active_marker,
            &safety_marker,
            false,
        )
        .unwrap();
        assert!(engaged);
        assert_eq!(
            plat.nodes.get(MTK_BATOC_PROTECT_STOP).map(String::as_str),
            Some("stop 1")
        );

        let snap = load_snapshot_if_present(&state_path).unwrap();
        assert_eq!(
            snap.sysfs_values
                .get(MTK_BATOC_PROTECT_STOP)
                .map(String::as_str),
            Some("stop 0")
        );

        // Also test defensive restore of a legacy pre-1.2 snapshot storing raw status text
        let mut legacy_snap = snap.clone();
        legacy_snap.sysfs_values.insert(
            MTK_BATOC_PROTECT_STOP.to_string(),
            "battery_oc_protect_stop = 0".to_string(),
        );
        save_json_atomic(&state_path, &legacy_snap).unwrap();

        let outcome = disengage_with_platform(
            &mut plat,
            DisengageReason::Manual,
            &state_path,
            &active_marker,
            &safety_marker,
            false,
        )
        .unwrap();
        assert!(outcome.restored);
        assert_eq!(
            plat.nodes.get(MTK_BATOC_PROTECT_STOP).map(String::as_str),
            Some("stop 0")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cutoff_history_records_caps_at_limit_and_clears_via_cli() {
        let dir =
            std::env::temp_dir().join(format!("dx_thermal_history_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exp_path = dir.join("experimental.json");
        let cfg_path = dir.join("thermal.json");
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");
        let lock_path = dir.join(".thermal.lock");
        let paths = ThermalPaths {
            exp_config_path: &exp_path,
            config_path: &cfg_path,
            state_path: &state_path,
            active_marker: &active_marker,
            safety_marker: &safety_marker,
            lock_path: &lock_path,
        };

        let mut plat = MockThermalPlatform::default();
        plat.battery_temp_c = Some(38.0);
        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Auto,
            zone_action: ThermalZoneAction::Off,
            stop_services: false,
            soc_unlock: false,
            safety_enabled: true,
            safety_temp_c: 45,
            packages: vec!["com.tencent.ig".to_string()],
            ..Default::default()
        };
        save_json_atomic(&cfg_path, &cfg).unwrap();

        assert!(
            engage_with_platform(
                &mut plat,
                &cfg,
                "auto",
                Some("com.tencent.ig"),
                &state_path,
                &active_marker,
                &safety_marker,
                false,
            )
            .unwrap()
        );
        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SafetyTrip { temp_c: 46.5 },
            &state_path,
            &active_marker,
            &safety_marker,
            false,
        )
        .unwrap();

        let status = handle_cli_with(&["status".to_string()], &paths, &mut plat, false);
        assert!(status.ok);
        let history = status.data["cutoff_history"].as_array().unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["battery_temp_c"], 46.5);
        assert_eq!(history[0]["threshold_c"], 45);
        assert_eq!(history[0]["previous_mode"], "auto");
        assert_eq!(history[0]["active_package"], "com.tencent.ig");

        // Cap at MAX_CUTOFF_HISTORY_ENTRIES with newest first
        for i in 0..30 {
            append_cutoff_history(
                &state_path,
                CutoffEvent {
                    timestamp_ms: 1000 + i as u64,
                    battery_temp_c: 45.0 + (i as f32 * 0.1),
                    threshold_c: 45,
                    previous_mode: ThermalMode::Static,
                    active_package: None,
                },
            );
        }
        let capped = load_cutoff_history(&state_path);
        assert_eq!(capped.len(), MAX_CUTOFF_HISTORY_ENTRIES);
        assert_eq!(capped[0].timestamp_ms, 1029);

        // Clear history via CLI
        let cleared = handle_cli_with(&["clear-history".to_string()], &paths, &mut plat, false);
        assert!(cleared.ok);
        assert!(cleared.data["cutoff_history"].as_array().unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn qualcomm_and_xiaomi_soc_unlock_engage_restore_and_safety_reenable() {
        let dir =
            std::env::temp_dir().join(format!("dx_thermal_qcom_mi_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let state_path = dir.join("thermal_killer_state.json");
        let active_marker = dir.join("thermal_killer_active");
        let safety_marker = dir.join("thermal_killer_safety_tripped");

        let mut plat = MockThermalPlatform::default();
        plat.battery_temp_c = Some(36.0);
        plat.nodes
            .insert(QCOM_MSM_CORE_CONTROL_ENABLED.to_string(), "1".to_string());
        plat.nodes
            .insert(QCOM_MSM_PARAMS_ENABLED.to_string(), "Y".to_string());
        plat.nodes
            .insert(QCOM_KGSL_THROTTLING.to_string(), "1".to_string());
        plat.nodes
            .insert(XIAOMI_CPU_LIMITS_PATH.to_string(), "cpu0 0".to_string());
        plat.cpu_freqs = vec![
            ("cpu0".to_string(), 2016000),
            ("cpu4".to_string(), 2803200),
            ("cpu7".to_string(), 3302400),
        ];

        let cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            zone_action: ThermalZoneAction::Off,
            stop_services: false,
            soc_unlock: true,
            ..Default::default()
        };

        assert!(
            engage_with_platform(
                &mut plat,
                &cfg,
                "static",
                None,
                &state_path,
                &active_marker,
                &safety_marker,
                false,
            )
            .unwrap()
        );
        assert_eq!(
            plat.nodes.get(QCOM_MSM_CORE_CONTROL_ENABLED).map(String::as_str),
            Some("0")
        );
        assert_eq!(
            plat.nodes.get(QCOM_MSM_PARAMS_ENABLED).map(String::as_str),
            Some("N")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THROTTLING).map(String::as_str),
            Some("0")
        );
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu0 2016000".to_string()
        )));
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu4 2803200".to_string()
        )));
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu7 3302400".to_string()
        )));

        let _ = disengage_with_platform(
            &mut plat,
            DisengageReason::SafetyTrip { temp_c: 47.0 },
            &state_path,
            &active_marker,
            &safety_marker,
            false,
        )
        .unwrap();
        assert_eq!(
            plat.nodes.get(QCOM_MSM_CORE_CONTROL_ENABLED).map(String::as_str),
            Some("1")
        );
        assert_eq!(
            plat.nodes.get(QCOM_MSM_PARAMS_ENABLED).map(String::as_str),
            Some("Y")
        );
        assert_eq!(
            plat.nodes.get(QCOM_KGSL_THROTTLING).map(String::as_str),
            Some("1")
        );
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu0 0".to_string()
        )));
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu4 0".to_string()
        )));
        assert!(plat.writes.contains(&(
            XIAOMI_CPU_LIMITS_PATH.to_string(),
            "cpu7 0".to_string()
        )));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_legacy_experimental_off_resets_mode_once_and_preserves_settings() {
        let dir = temp_dir_for("thermal_grad_migration");
        let exp_path = dir.join("experimental.json");
        let thermal_path = dir.join("thermal.json");

        // Case 1: Missing experimental.json -> no-op.
        let initial_cfg = ThermalKillerConfig {
            mode: ThermalMode::Static,
            safety_temp_c: 44,
            packages: vec!["com.example.game".to_string()],
            ..Default::default()
        };
        save_json_atomic(&thermal_path, &initial_cfg).unwrap();
        assert!(!migrate_legacy_experimental_off(&exp_path, &thermal_path));
        assert_eq!(load_normalized_config(&thermal_path).mode, ThermalMode::Static);

        // Case 2: Legacy experimental.json with explicit thermal_killer:false resets mode to Off once
        // while preserving safety_temp_c and packages.
        fs::write(&exp_path, r#"{"game_spoofer":false,"thermal_killer":false}"#).unwrap();
        assert!(migrate_legacy_experimental_off(&exp_path, &thermal_path));
        let migrated_cfg = load_normalized_config(&thermal_path);
        assert_eq!(migrated_cfg.mode, ThermalMode::Off);
        assert_eq!(migrated_cfg.safety_temp_c, 44);
        assert_eq!(migrated_cfg.packages, vec!["com.example.game".to_string()]);
        let migrated_exp = load_experimental_config(&exp_path);
        assert!(migrated_exp.thermal_graduated);
        assert!(migrated_exp.thermal_killer);

        // Case 3: User later enables Static mode again -> subsequent boot migration is a no-op.
        save_json_atomic(&thermal_path, &initial_cfg).unwrap();
        assert!(!migrate_legacy_experimental_off(&exp_path, &thermal_path));
        assert_eq!(load_normalized_config(&thermal_path).mode, ThermalMode::Static);

        let _ = fs::remove_dir_all(&dir);
    }
}
