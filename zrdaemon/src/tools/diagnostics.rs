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

//! System Diagnostics / Self-Check CLI handler (`dx tool diagnostics`).

use crate::tools::spoof::{ZygiskStatus, detect_zygisk_live};
use crate::tools::{ToolResponse, load_json_or_default, tool_config_path};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;
use zrconfig::CONFIG_PATH;
use zrconfig::experimental::{EXPERIMENTAL_CONFIG_FILE, ExperimentalConfig};
use zrconfig::spoof::{SPOOF_CONFIG_FILE, SpoofConfig};
use zrconfig::thermal::{
    CutoffEvent, THERMAL_ACTIVE_MARKER_PATH, THERMAL_CONFIG_FILE, THERMAL_CUTOFF_HISTORY_PATH,
    THERMAL_SAFETY_TRIPPED_MARKER_PATH, ThermalKillerConfig, is_protected_thermal_zone_type,
    validate_and_normalize_config,
};

const MODULE_DARKNIUSX_DIR: &str = "/data/adb/modules/DarkniusX";
const MODULE_AZENITH_DIR: &str = "/data/adb/modules/AZenith";
const MODULE_OPTIMIZER_DIR: &str = "/data/adb/modules/DarkniusXOptimizer";
const APPLIST_JSON_PATH: &str = "/data/adb/.config/DarkniusX/gamelist/darkniusxApplist.json";
const THERMAL_SYS_DIR: &str = "/sys/class/thermal";
const BATTERY_TEMP_PATH: &str = "/sys/class/power_supply/battery/temp";

const MANAGED_TOOL_FILES: [&str; 10] = [
    "lod.json",
    "flush_whitelist.json",
    "focus.json",
    "cleaner.json",
    "doze.json",
    "doze_overlays.json",
    "debloat.json",
    "experimental.json",
    "spoof.json",
    "thermal.json",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DaemonEntry {
    pub name: String,
    pub running: bool,
    pub pids: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BinderIpcStatus {
    pub daemon_registered: bool,
    pub sysdaemon_registered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DaemonsReport {
    pub service: DaemonEntry,
    pub appmonitoring: DaemonEntry,
    pub thermalcore: DaemonEntry,
    pub binder_ipc: BinderIpcStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModuleConflictReport {
    pub module_installed: bool,
    pub azenith_installed: bool,
    pub azenith_active: bool,
    pub optimizer_installed: bool,
    pub optimizer_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpoofDiagnostics {
    pub experimental_enabled: bool,
    pub spoofed_app_count: usize,
    pub zygisk: ZygiskStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProtectedZoneInfo {
    pub name: String,
    pub zone_type: String,
    pub temp_c: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThermalSafetyReport {
    pub experimental_enabled: bool,
    pub mode: String,
    pub engaged: bool,
    pub safety_enabled: bool,
    pub safety_temp_c: i32,
    pub safety_tripped: bool,
    pub battery_temp_c: Option<f32>,
    pub cutoff_event_count: usize,
    pub controllable_zone_count: usize,
    pub protected_zones: Vec<ProtectedZoneInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigFileHealth {
    pub name: String,
    pub exists: bool,
    pub valid_json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigHealthReport {
    pub total_checked: usize,
    pub present_count: usize,
    pub corrupt_count: usize,
    pub files: Vec<ConfigFileHealth>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosticsReport {
    pub overall_status: String,
    pub warnings: Vec<String>,
    pub daemons: DaemonsReport,
    pub conflicts: ModuleConflictReport,
    pub spoof: SpoofDiagnostics,
    pub thermal_safety: ThermalSafetyReport,
    pub configs: ConfigHealthReport,
}

trait DiagnosticsPlatform {
    fn find_daemon_pids(&self, proc_name: &str, exclude_tool_cli: bool) -> Vec<u32>;
    fn thermalcore_pids(&self) -> Vec<u32>;
    fn thermalcore_enabled(&self) -> bool;
    fn check_binder_service(&self, service_name: &str) -> bool;
    fn path_exists(&self, path: &str) -> bool;
    fn read_to_string(&self, path: &str) -> Option<String>;
    fn detect_zygisk(&self) -> ZygiskStatus;
    fn read_thermal_zones(&self) -> Vec<(String, String, Option<f32>)>;
    fn read_battery_temp_c(&self) -> Option<f32>;
    fn load_experimental(&self) -> ExperimentalConfig;
    fn load_spoof(&self) -> SpoofConfig;
    fn load_thermal(&self) -> ThermalKillerConfig;
    fn load_cutoff_count(&self) -> usize;
    fn config_files(&self) -> Vec<(String, String)>;
}

struct LiveDiagnosticsPlatform;

fn parse_raw_temp_mc(raw: &str) -> Option<f32> {
    let val = raw.trim().parse::<i64>().ok()?;
    if val <= -100_000 || val > 200_000 {
        return None;
    }
    let c = if val.abs() >= 1000 {
        val as f32 / 1000.0
    } else if val.abs() >= 100 {
        val as f32 / 10.0
    } else {
        val as f32
    };
    if (-20.0..=150.0).contains(&c) {
        Some((c * 10.0).round() / 10.0)
    } else {
        None
    }
}

impl DiagnosticsPlatform for LiveDiagnosticsPlatform {
    fn find_daemon_pids(&self, proc_name: &str, exclude_tool_cli: bool) -> Vec<u32> {
        let self_pid = std::process::id();
        let Ok(entries) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        let mut pids = Vec::new();
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let Some(pid_str) = fname.to_str() else {
                continue;
            };
            let Ok(pid) = pid_str.parse::<u32>() else {
                continue;
            };
            if pid == self_pid {
                continue;
            }
            let pdir = entry.path();
            let raw_cmd = fs::read(pdir.join("cmdline")).unwrap_or_default();
            let args: Vec<&str> = raw_cmd
                .split(|&b| b == 0)
                .filter(|s| !s.is_empty())
                .filter_map(|s| std::str::from_utf8(s).ok())
                .collect();

            let matched = if let Some(first) = args.first() {
                let base = first.rsplit('/').next().unwrap_or(first);
                base == proc_name
            } else if let Ok(comm) = fs::read_to_string(pdir.join("comm")) {
                comm.trim() == proc_name
            } else {
                false
            };

            if !matched {
                continue;
            }
            if exclude_tool_cli && args.iter().skip(1).any(|a| *a == "tool") {
                continue;
            }
            pids.push(pid);
        }
        pids.sort_unstable();
        pids
    }

    fn thermalcore_pids(&self) -> Vec<u32> {
        crate::thermalcore_bin::loop_pids()
            .into_iter()
            .filter_map(|p| u32::try_from(p).ok())
            .collect()
    }

    fn thermalcore_enabled(&self) -> bool {
        zrconfig::load().thermalcore
    }

    fn check_binder_service(&self, service_name: &str) -> bool {
        let Ok(out) = Command::new("service")
            .args(["check", service_name])
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        stdout.contains("found") && !stdout.contains("not found")
    }

    fn path_exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn read_to_string(&self, path: &str) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    fn detect_zygisk(&self) -> ZygiskStatus {
        detect_zygisk_live()
    }

    fn read_thermal_zones(&self) -> Vec<(String, String, Option<f32>)> {
        let Ok(entries) = fs::read_dir(THERMAL_SYS_DIR) else {
            return Vec::new();
        };
        let mut zones = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let dir = entry.path();
            let Ok(zone_type) = fs::read_to_string(dir.join("type")) else {
                continue;
            };
            let zone_type = zone_type.trim().to_string();
            let temp_c = fs::read_to_string(dir.join("temp"))
                .ok()
                .and_then(|raw| parse_raw_temp_mc(&raw));
            zones.push((name, zone_type, temp_c));
        }
        zones.sort_by(|a, b| a.0.cmp(&b.0));
        zones
    }

    fn read_battery_temp_c(&self) -> Option<f32> {
        let raw = fs::read_to_string(BATTERY_TEMP_PATH).ok()?;
        let val = raw.trim().parse::<i64>().ok()?;
        let c = if val.abs() >= 1000 {
            val as f32 / 1000.0
        } else {
            val as f32 / 10.0
        };
        if (-20.0..=100.0).contains(&c) {
            Some((c * 10.0).round() / 10.0)
        } else {
            None
        }
    }

    fn load_experimental(&self) -> ExperimentalConfig {
        load_json_or_default(&tool_config_path(EXPERIMENTAL_CONFIG_FILE))
    }

    fn load_spoof(&self) -> SpoofConfig {
        load_json_or_default(&tool_config_path(SPOOF_CONFIG_FILE))
    }

    fn load_thermal(&self) -> ThermalKillerConfig {
        let mut cfg: ThermalKillerConfig =
            load_json_or_default(&tool_config_path(THERMAL_CONFIG_FILE));
        validate_and_normalize_config(&mut cfg);
        cfg
    }

    fn load_cutoff_count(&self) -> usize {
        let history: Vec<CutoffEvent> = load_json_or_default(Path::new(THERMAL_CUTOFF_HISTORY_PATH));
        history.len()
    }

    fn config_files(&self) -> Vec<(String, String)> {
        let mut out = vec![
            ("config.json".to_string(), CONFIG_PATH.to_string()),
            (
                "darkniusxApplist.json".to_string(),
                APPLIST_JSON_PATH.to_string(),
            ),
        ];
        for file in MANAGED_TOOL_FILES {
            out.push((
                format!("tools/{file}"),
                tool_config_path(file).to_string_lossy().to_string(),
            ));
        }
        out
    }
}

fn is_active_module<P: DiagnosticsPlatform>(platform: &P, dir: &str) -> (bool, bool) {
    let installed = platform.path_exists(dir);
    let active = installed
        && !platform.path_exists(&format!("{dir}/disable"))
        && !platform.path_exists(&format!("{dir}/remove"));
    (installed, active)
}

fn build_report<P: DiagnosticsPlatform>(platform: &P) -> DiagnosticsReport {
    let service_pids = platform.find_daemon_pids("darkniusx-service", true);
    let appmon_pids = platform.find_daemon_pids("darkniusx-appmonitoring", false);
    let tc_enabled = platform.thermalcore_enabled();
    let tc_pids = platform.thermalcore_pids();
    let daemon_binder = platform.check_binder_service("darkniusx.daemon");
    let sysdaemon_binder = platform.check_binder_service("darkniusx.sysdaemon");

    let daemons = DaemonsReport {
        service: DaemonEntry {
            name: "darkniusx-service".to_string(),
            running: !service_pids.is_empty(),
            pids: service_pids,
            enabled: None,
        },
        appmonitoring: DaemonEntry {
            name: "darkniusx-appmonitoring".to_string(),
            running: !appmon_pids.is_empty(),
            pids: appmon_pids,
            enabled: None,
        },
        thermalcore: DaemonEntry {
            name: "thermalcore".to_string(),
            running: !tc_pids.is_empty(),
            pids: tc_pids,
            enabled: Some(tc_enabled),
        },
        binder_ipc: BinderIpcStatus {
            daemon_registered: daemon_binder,
            sysdaemon_registered: sysdaemon_binder,
        },
    };

    let (_, module_installed) = is_active_module(platform, MODULE_DARKNIUSX_DIR);
    let (azenith_installed, azenith_active) = is_active_module(platform, MODULE_AZENITH_DIR);
    let (optimizer_installed, optimizer_active) =
        is_active_module(platform, MODULE_OPTIMIZER_DIR);
    let conflicts = ModuleConflictReport {
        module_installed,
        azenith_installed,
        azenith_active,
        optimizer_installed,
        optimizer_active,
    };

    let _exp = platform.load_experimental();
    let spoof_cfg = platform.load_spoof();
    let zygisk = platform.detect_zygisk();
    let spoof = SpoofDiagnostics {
        experimental_enabled: true,
        spoofed_app_count: spoof_cfg.packages.len(),
        zygisk,
    };

    let thermal_cfg = platform.load_thermal();
    let engaged = platform.path_exists(THERMAL_ACTIVE_MARKER_PATH);
    let safety_tripped = platform.path_exists(THERMAL_SAFETY_TRIPPED_MARKER_PATH);
    let mut protected_zones = Vec::new();
    let mut controllable_zone_count = 0usize;
    for (name, zone_type, temp_c) in platform.read_thermal_zones() {
        if is_protected_thermal_zone_type(&zone_type) {
            protected_zones.push(ProtectedZoneInfo {
                name,
                zone_type,
                temp_c,
            });
        } else {
            controllable_zone_count += 1;
        }
    }
    let thermal_safety = ThermalSafetyReport {
        experimental_enabled: true,
        mode: match thermal_cfg.mode {
            zrconfig::thermal::ThermalMode::Off => "off".to_string(),
            zrconfig::thermal::ThermalMode::Auto => "auto".to_string(),
            zrconfig::thermal::ThermalMode::Static => "static".to_string(),
        },
        engaged,
        safety_enabled: thermal_cfg.safety_enabled,
        safety_temp_c: thermal_cfg.safety_temp_c,
        safety_tripped,
        battery_temp_c: platform.read_battery_temp_c(),
        cutoff_event_count: platform.load_cutoff_count(),
        controllable_zone_count,
        protected_zones,
    };

    let mut files = Vec::new();
    let mut present_count = 0usize;
    let mut corrupt_count = 0usize;
    for (label, path) in platform.config_files() {
        let exists = platform.path_exists(&path);
        let valid_json = if exists {
            present_count += 1;
            let ok = platform
                .read_to_string(&path)
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .is_some();
            if !ok {
                corrupt_count += 1;
            }
            ok
        } else {
            true
        };
        files.push(ConfigFileHealth {
            name: label,
            exists,
            valid_json,
        });
    }
    let configs = ConfigHealthReport {
        total_checked: files.len(),
        present_count,
        corrupt_count,
        files,
    };

    let mut warnings = Vec::new();
    let mut degraded = false;

    if !daemons.service.running {
        degraded = true;
        warnings.push("darkniusx-service daemon is not running".to_string());
    }
    if !daemons.appmonitoring.running {
        degraded = true;
        warnings.push("darkniusx-appmonitoring daemon is not running".to_string());
    }
    if conflicts.azenith_active {
        degraded = true;
        warnings.push("AZenith module is active alongside DarkniusX (conflict risk)".to_string());
    }
    if tc_enabled && !daemons.thermalcore.running && !thermal_safety.engaged {
        warnings.push("ThermalCore is enabled in config but currently inactive".to_string());
    }
    if !daemons.binder_ipc.daemon_registered || !daemons.binder_ipc.sysdaemon_registered {
        warnings.push("Binder IPC service registration is incomplete".to_string());
    }
    if spoof.spoofed_app_count > 0 {
        if !spoof.zygisk.detected {
            warnings.push("Game Spoofer has configured apps but no Zygisk provider was detected".to_string());
        } else if spoof.zygisk.reboot_required {
            warnings.push("Reboot required for Zygisk to load Game Spoofer library".to_string());
        }
    }
    if thermal_safety.safety_tripped {
        warnings.push("Battery Overheat Cutoff is currently tripped".to_string());
    }
    if configs.corrupt_count > 0 {
        warnings.push(format!(
            "{} configuration file(s) failed JSON validation",
            configs.corrupt_count
        ));
    }

    let overall_status = if degraded {
        "degraded"
    } else if !warnings.is_empty() {
        "warning"
    } else {
        "healthy"
    }
    .to_string();

    DiagnosticsReport {
        overall_status,
        warnings,
        daemons,
        conflicts,
        spoof,
        thermal_safety,
        configs,
    }
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let platform = LiveDiagnosticsPlatform;
    handle_cli_with(args, &platform)
}

fn handle_cli_with<P: DiagnosticsPlatform>(args: &[String], platform: &P) -> ToolResponse {
    match args.first().map(String::as_str) {
        None | Some("status") | Some("run") => {
            if args.len() > 1 {
                return ToolResponse::err("usage: diagnostics [status]");
            }
            ToolResponse::ok_serialize(&build_report(platform))
        }
        Some("help" | "--help" | "-h") => ToolResponse::ok(serde_json::json!({
            "subcommands": ["status", "run"]
        })),
        Some(other) => ToolResponse::err(format!("unknown diagnostics subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    struct MockDiagnosticsPlatform {
        service_pids: Vec<u32>,
        appmon_pids: Vec<u32>,
        tc_pids: Vec<u32>,
        tc_enabled: bool,
        daemon_binder: bool,
        sysdaemon_binder: bool,
        paths: HashSet<String>,
        files: BTreeMap<String, String>,
        zygisk: ZygiskStatus,
        zones: Vec<(String, String, Option<f32>)>,
        battery_temp_c: Option<f32>,
        exp: ExperimentalConfig,
        spoof: SpoofConfig,
        thermal: ThermalKillerConfig,
        cutoff_count: usize,
    }

    impl Default for MockDiagnosticsPlatform {
        fn default() -> Self {
            let mut paths = HashSet::new();
            paths.insert(MODULE_DARKNIUSX_DIR.to_string());
            paths.insert(CONFIG_PATH.to_string());
            let mut files = BTreeMap::new();
            files.insert(CONFIG_PATH.to_string(), r#"{"thermalcore":true}"#.to_string());
            Self {
                service_pids: vec![1200],
                appmon_pids: vec![1250],
                tc_pids: vec![1300],
                tc_enabled: true,
                daemon_binder: true,
                sysdaemon_binder: true,
                paths,
                files,
                zygisk: ZygiskStatus {
                    detected: true,
                    provider: "zygisknext".to_string(),
                    module_installed: true,
                    module_loaded: true,
                    reboot_required: false,
                },
                zones: vec![
                    ("thermal_zone0".to_string(), "cpu0-usr".to_string(), Some(42.0)),
                    ("thermal_zone1".to_string(), "battery".to_string(), Some(34.5)),
                    ("thermal_zone2".to_string(), "pmic_chg".to_string(), Some(35.0)),
                ],
                battery_temp_c: Some(34.5),
                exp: ExperimentalConfig::default(),
                spoof: SpoofConfig::default(),
                thermal: ThermalKillerConfig::default(),
                cutoff_count: 0,
            }
        }
    }

    impl DiagnosticsPlatform for MockDiagnosticsPlatform {
        fn find_daemon_pids(&self, proc_name: &str, _exclude_tool_cli: bool) -> Vec<u32> {
            match proc_name {
                "darkniusx-service" => self.service_pids.clone(),
                "darkniusx-appmonitoring" => self.appmon_pids.clone(),
                _ => Vec::new(),
            }
        }

        fn thermalcore_pids(&self) -> Vec<u32> {
            self.tc_pids.clone()
        }

        fn thermalcore_enabled(&self) -> bool {
            self.tc_enabled
        }

        fn check_binder_service(&self, service_name: &str) -> bool {
            match service_name {
                "darkniusx.daemon" => self.daemon_binder,
                "darkniusx.sysdaemon" => self.sysdaemon_binder,
                _ => false,
            }
        }

        fn path_exists(&self, path: &str) -> bool {
            self.paths.contains(path) || self.files.contains_key(path)
        }

        fn read_to_string(&self, path: &str) -> Option<String> {
            self.files.get(path).cloned()
        }

        fn detect_zygisk(&self) -> ZygiskStatus {
            self.zygisk.clone()
        }

        fn read_thermal_zones(&self) -> Vec<(String, String, Option<f32>)> {
            self.zones.clone()
        }

        fn read_battery_temp_c(&self) -> Option<f32> {
            self.battery_temp_c
        }

        fn load_experimental(&self) -> ExperimentalConfig {
            self.exp.clone()
        }

        fn load_spoof(&self) -> SpoofConfig {
            self.spoof.clone()
        }

        fn load_thermal(&self) -> ThermalKillerConfig {
            self.thermal.clone()
        }

        fn load_cutoff_count(&self) -> usize {
            self.cutoff_count
        }

        fn config_files(&self) -> Vec<(String, String)> {
            vec![
                ("config.json".to_string(), CONFIG_PATH.to_string()),
                ("tools/spoof.json".to_string(), "/mock/spoof.json".to_string()),
            ]
        }
    }

    #[test]
    fn diagnostics_reports_healthy_when_all_daemons_ipc_and_zones_pass() {
        let mut plat = MockDiagnosticsPlatform::default();
        // Zero spoofed apps + no Zygisk must stay healthy (no false warning after graduation).
        plat.zygisk.detected = false;
        plat.zygisk.module_loaded = false;
        plat.zygisk.reboot_required = false;
        let resp = handle_cli_with(&["status".to_string()], &plat);
        assert!(resp.ok);
        assert_eq!(resp.data["overall_status"], "healthy");
        assert!(resp.data["warnings"].as_array().unwrap().is_empty());
        assert_eq!(resp.data["spoof"]["experimental_enabled"], true);
        assert_eq!(resp.data["thermal_safety"]["experimental_enabled"], true);
        assert_eq!(resp.data["daemons"]["service"]["running"], true);
        assert_eq!(resp.data["daemons"]["appmonitoring"]["running"], true);
        assert_eq!(resp.data["daemons"]["thermalcore"]["running"], true);
        assert_eq!(resp.data["thermal_safety"]["controllable_zone_count"], 1);
        assert_eq!(
            resp.data["thermal_safety"]["protected_zones"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn diagnostics_flags_azenith_conflict_and_stopped_daemon_as_degraded() {
        let mut plat = MockDiagnosticsPlatform::default();
        plat.paths.insert(MODULE_AZENITH_DIR.to_string());
        plat.appmon_pids.clear();

        let resp = handle_cli_with(&[], &plat);
        assert!(resp.ok);
        assert_eq!(resp.data["overall_status"], "degraded");
        assert_eq!(resp.data["conflicts"]["azenith_active"], true);
        assert_eq!(resp.data["daemons"]["appmonitoring"]["running"], false);

        // Disabling AZenith removes the active conflict
        plat.paths.insert(format!("{MODULE_AZENITH_DIR}/disable"));
        plat.appmon_pids = vec![1250];
        let after = handle_cli_with(&["status".to_string()], &plat);
        assert_eq!(after.data["conflicts"]["azenith_installed"], true);
        assert_eq!(after.data["conflicts"]["azenith_active"], false);
        assert_eq!(after.data["overall_status"], "healthy");
    }

    #[test]
    fn diagnostics_warns_on_zygisk_reboot_corrupt_config_and_safety_trip() {
        let mut plat = MockDiagnosticsPlatform::default();
        plat.spoof.packages.insert(
            "com.tencent.ig".to_string(),
            zrconfig::spoof::PackageSpoofEntry {
                preset: "rog_phone_9_pro".to_string(),
                custom: None,
            },
        );
        plat.zygisk.module_loaded = false;
        plat.zygisk.reboot_required = true;
        plat.paths
            .insert(THERMAL_SAFETY_TRIPPED_MARKER_PATH.to_string());
        plat.files
            .insert("/mock/spoof.json".to_string(), "{bad json".to_string());
        plat.cutoff_count = 3;

        let resp = handle_cli_with(&["run".to_string()], &plat);
        assert!(resp.ok);
        assert_eq!(resp.data["overall_status"], "warning");
        assert_eq!(resp.data["configs"]["corrupt_count"], 1);
        assert_eq!(resp.data["thermal_safety"]["safety_tripped"], true);
        assert_eq!(resp.data["thermal_safety"]["cutoff_event_count"], 3);
        let warnings = resp.data["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 3);

        assert!(!handle_cli_with(&["bogus".to_string()], &plat).ok);
    }
}
