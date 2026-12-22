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

use archconfig::thermal::{
    THERMAL_SPOOF_BACKING_PATH, ThermalKillerConfig, ThermalZoneAction,
    is_protected_thermal_zone_type,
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
