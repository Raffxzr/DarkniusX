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

//! Game Spoofer (per-app device identity via Zygisk API v4) CLI handler.

use crate::tools::{ToolResponse, load_json_or_default, save_json_atomic, tool_config_path};
use zrconfig::experimental::EXPERIMENTAL_CONFIG_FILE;
use zrconfig::spoof::{
    DeviceProfile, PackageSpoofEntry, SPOOF_ALIVE_MARKER_PATH, SPOOF_CONFIG_FILE, SpoofConfig,
    SpoofPreset, builtin_presets, find_preset, is_protected_package, is_valid_package_name,
    trim_device_profile, validate_device_profile,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

const ZYGISKNEXT_DIR: &str = "/data/adb/modules/zygisksu";
const REZYGISK_DIR: &str = "/data/adb/modules/rezygisk";
const MAGISK_DIR: &str = "/data/adb/magisk";
const MODULE_ZYGISK_ARM64: &str = "/data/adb/modules/DarkniusX/zygisk/arm64-v8a.so";
const MODULE_ZYGISK_ARM32: &str = "/data/adb/modules/DarkniusX/zygisk/armeabi-v7a.so";
const STAGED_ZYGISK_ARM64: &str = "/data/adb/modules_update/DarkniusX/zygisk/arm64-v8a.so";
const STAGED_ZYGISK_ARM32: &str = "/data/adb/modules_update/DarkniusX/zygisk/armeabi-v7a.so";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ZygiskStatus {
    pub detected: bool,
    pub provider: String,
    pub module_installed: bool,
    pub module_loaded: bool,
    pub reboot_required: bool,
}

#[derive(Debug, Clone, Serialize)]
struct SpoofStatusResponse {
    experimental_enabled: bool,
    zygisk: ZygiskStatus,
    active_count: usize,
    packages: BTreeMap<String, PackageSpoofEntry>,
    presets: &'static [SpoofPreset],
}

const SPOOF_PORTABLE_SCHEMA: &str = "darkniusx.spoof.v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpoofSingleExport {
    schema: String,
    package: String,
    entry: PackageSpoofEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpoofBundleExport {
    schema: String,
    packages: BTreeMap<String, PackageSpoofEntry>,
}

#[derive(Debug, Clone, Serialize)]
struct SpoofImportResponse {
    imported_count: usize,
    imported_packages: Vec<String>,
    status: SpoofStatusResponse,
}

fn validate_and_normalize_entry(entry: &PackageSpoofEntry) -> Result<PackageSpoofEntry, String> {
    let preset_id = entry.preset.trim();
    if preset_id == "custom" {
        let Some(custom) = entry.custom.as_ref() else {
            return Err("custom spoof entry is missing 'custom' device profile".to_string());
        };
        let cleaned = trim_device_profile(custom);
        validate_device_profile(&cleaned)?;
        Ok(PackageSpoofEntry {
            preset: "custom".to_string(),
            custom: Some(cleaned),
        })
    } else if find_preset(preset_id).is_some() {
        Ok(PackageSpoofEntry {
            preset: preset_id.to_string(),
            custom: None,
        })
    } else {
        Err(format!("unknown spoof preset: '{preset_id}'"))
    }
}

fn parse_import_payload(raw_json: &str) -> Result<BTreeMap<String, PackageSpoofEntry>, String> {
    let val: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|err| format!("invalid spoof import JSON: {err}"))?;
    let Some(obj) = val.as_object() else {
        return Err("spoof import payload must be a JSON object".to_string());
    };

    let mut parsed_entries: BTreeMap<String, PackageSpoofEntry> = BTreeMap::new();
    if let Some(pkg_val) = obj.get("package") {
        let pkg_str = pkg_val
            .as_str()
            .ok_or_else(|| "field 'package' must be a string".to_string())?;
        let pkg = validate_target_package(pkg_str)?;
        let entry_val = obj
            .get("entry")
            .ok_or_else(|| "single-package import requires 'entry' object".to_string())?;
        let entry: PackageSpoofEntry = serde_json::from_value(entry_val.clone())
            .map_err(|err| format!("invalid spoof entry for '{pkg}': {err}"))?;
        parsed_entries.insert(pkg, validate_and_normalize_entry(&entry)?);
    } else if let Some(pkgs_val) = obj.get("packages") {
        let raw_map: BTreeMap<String, PackageSpoofEntry> = serde_json::from_value(pkgs_val.clone())
            .map_err(|err| format!("invalid 'packages' map: {err}"))?;
        if raw_map.is_empty() {
            return Err("import payload contains no packages".to_string());
        }
        for (raw_pkg, entry) in raw_map {
            let pkg = validate_target_package(&raw_pkg)?;
            parsed_entries.insert(pkg, validate_and_normalize_entry(&entry)?);
        }
    } else {
        return Err(
            "import JSON must contain either 'package' + 'entry' or a 'packages' map".to_string(),
        );
    }

    Ok(parsed_entries)
}

trait SpoofPlatform {
    fn path_exists(&self, path: &str) -> bool;
    fn has_process(&self, proc_name: &str) -> bool;
    fn magisk_zygisk_enabled(&self) -> bool;
    fn force_stop_package(&mut self, pkg: &str) -> Result<(), String>;
}

struct LiveSpoofPlatform;

impl SpoofPlatform for LiveSpoofPlatform {
    fn path_exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn has_process(&self, proc_name: &str) -> bool {
        let Ok(entries) = fs::read_dir("/proc") else {
            return false;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let proc_path = entry.path();
            if let Ok(comm) = fs::read_to_string(proc_path.join("comm"))
                && comm.trim() == proc_name
            {
                return true;
            }
            if let Ok(raw_cmd) = fs::read(proc_path.join("cmdline")) {
                let first_arg = raw_cmd.split(|&b| b == 0).next().unwrap_or(&[]);
                if let Ok(cmd_str) = std::str::from_utf8(first_arg) {
                    let base = cmd_str.rsplit('/').next().unwrap_or(cmd_str);
                    if base == proc_name {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn magisk_zygisk_enabled(&self) -> bool {
        if !Path::new("/data/adb/magisk.db").exists() {
            return false;
        }
        let Ok(out) = Command::new("magisk")
            .args(["--sqlite", "SELECT value FROM settings WHERE key='zygisk'"])
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        stdout.lines().any(|line| {
            let trimmed = line.trim();
            trimmed == "value=1" || trimmed == "1"
        })
    }

    fn force_stop_package(&mut self, pkg: &str) -> Result<(), String> {
        let out = Command::new("am")
            .args(["force-stop", pkg])
            .output()
            .map_err(|err| format!("failed to execute am force-stop: {err}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("am force-stop failed with exit code {:?}", out.status.code())
            } else {
                stderr
            })
        }
    }
}

fn is_active_module_dir<P: SpoofPlatform>(platform: &P, dir: &str) -> bool {
    platform.path_exists(dir)
        && !platform.path_exists(&format!("{dir}/disable"))
        && !platform.path_exists(&format!("{dir}/remove"))
}

fn detect_zygisk<P: SpoofPlatform>(platform: &P) -> ZygiskStatus {
    let provider = if is_active_module_dir(platform, ZYGISKNEXT_DIR) {
        "zygisknext"
    } else if is_active_module_dir(platform, REZYGISK_DIR) {
        "rezygisk"
    } else if platform.magisk_zygisk_enabled() {
        "magisk"
    } else if platform.has_process("rezygiskd") {
        "rezygisk"
    } else if platform.has_process("zygiskd") {
        if platform.path_exists(MAGISK_DIR) {
            "magisk"
        } else {
            "zygisknext"
        }
    } else {
        "none"
    };

    let detected = provider != "none";
    let module_installed = platform.path_exists(MODULE_ZYGISK_ARM64)
        || platform.path_exists(MODULE_ZYGISK_ARM32)
        || platform.path_exists(STAGED_ZYGISK_ARM64)
        || platform.path_exists(STAGED_ZYGISK_ARM32);
    let module_loaded = platform.path_exists(SPOOF_ALIVE_MARKER_PATH);
    let reboot_required = detected && module_installed && !module_loaded;

    ZygiskStatus {
        detected,
        provider: provider.to_string(),
        module_installed,
        module_loaded,
        reboot_required,
    }
}

fn build_status_response<P: SpoofPlatform>(
    _exp_path: &Path,
    spoof_path: &Path,
    platform: &P,
) -> SpoofStatusResponse {
    let spoof_cfg: SpoofConfig = load_json_or_default(spoof_path);
    let zygisk = detect_zygisk(platform);
    let active_count = spoof_cfg.packages.len();

    SpoofStatusResponse {
        experimental_enabled: true,
        zygisk,
        active_count,
        packages: spoof_cfg.packages,
        presets: builtin_presets(),
    }
}

fn validate_target_package(pkg: &str) -> Result<String, String> {
    let clean = pkg.trim();
    if !is_valid_package_name(clean) {
        return Err(format!("invalid package name: '{pkg}'"));
    }
    if is_protected_package(clean) {
        return Err(format!(
            "package '{clean}' is protected and cannot be modified by Game Spoofer"
        ));
    }
    Ok(clean.to_string())
}

pub fn detect_zygisk_live() -> ZygiskStatus {
    let platform = LiveSpoofPlatform;
    detect_zygisk(&platform)
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let exp_path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
    let spoof_path = tool_config_path(SPOOF_CONFIG_FILE);
    let mut platform = LiveSpoofPlatform;
    handle_cli_with(args, &exp_path, &spoof_path, &mut platform)
}

fn handle_cli_with<P: SpoofPlatform>(
    args: &[String],
    exp_path: &Path,
    spoof_path: &Path,
    platform: &mut P,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing spoof subcommand; expected: status, presets, set-pkg, set-custom, clear-pkg, force-stop, export, import",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "presets",
                "set-pkg <pkg> <preset_id>",
                "set-custom <pkg> <json>",
                "clear-pkg <pkg>",
                "force-stop <pkg>",
                "export [pkg]",
                "import <json>"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let resp = build_status_response(exp_path, spoof_path, platform);
            ToolResponse::ok_serialize(&resp)
        }
        "presets" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: presets");
            }
            ToolResponse::ok(serde_json::json!({
                "presets": builtin_presets()
            }))
        }
        "set-pkg" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: set-pkg <pkg> <preset_id>");
            }
            let pkg = match validate_target_package(&args[1]) {
                Ok(p) => p,
                Err(err) => return ToolResponse::err(err),
            };
            let preset_id = args[2].trim();
            if find_preset(preset_id).is_none() {
                return ToolResponse::err(format!("unknown spoof preset: '{preset_id}'"));
            }

            let mut cfg: SpoofConfig = load_json_or_default(spoof_path);
            cfg.version = 1;
            cfg.packages.insert(
                pkg.clone(),
                PackageSpoofEntry {
                    preset: preset_id.to_string(),
                    custom: None,
                },
            );
            if let Err(err) = save_json_atomic(spoof_path, &cfg) {
                return ToolResponse::err(format!("failed to save spoof config: {err}"));
            }
            crate::log_info!("tools", "spoof preset saved pkg={} preset={}", pkg, preset_id);
            let resp = build_status_response(exp_path, spoof_path, platform);
            ToolResponse::ok_serialize(&resp)
        }
        "set-custom" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: set-custom <pkg> <json>");
            }
            let pkg = match validate_target_package(&args[1]) {
                Ok(p) => p,
                Err(err) => return ToolResponse::err(err),
            };
            let parsed: DeviceProfile = match serde_json::from_str(&args[2]) {
                Ok(profile) => profile,
                Err(err) => return ToolResponse::err(format!("invalid custom profile JSON: {err}")),
            };
            let cleaned = trim_device_profile(&parsed);
            if let Err(err) = validate_device_profile(&cleaned) {
                return ToolResponse::err(err);
            }

            let mut cfg: SpoofConfig = load_json_or_default(spoof_path);
            cfg.version = 1;
            cfg.packages.insert(
                pkg.clone(),
                PackageSpoofEntry {
                    preset: "custom".to_string(),
                    custom: Some(cleaned),
                },
            );
            if let Err(err) = save_json_atomic(spoof_path, &cfg) {
                return ToolResponse::err(format!("failed to save spoof config: {err}"));
            }
            crate::log_info!("tools", "spoof custom profile saved pkg={}", pkg);
            let resp = build_status_response(exp_path, spoof_path, platform);
            ToolResponse::ok_serialize(&resp)
        }
        "clear-pkg" => {
            if args.len() != 2 {
                return ToolResponse::err("usage: clear-pkg <pkg>");
            }
            let pkg = args[1].trim();
            if !is_valid_package_name(pkg) {
                return ToolResponse::err(format!("invalid package name: '{pkg}'"));
            }
            let mut cfg: SpoofConfig = load_json_or_default(spoof_path);
            cfg.packages.remove(pkg);
            if let Err(err) = save_json_atomic(spoof_path, &cfg) {
                return ToolResponse::err(format!("failed to save spoof config: {err}"));
            }
            crate::log_info!("tools", "spoof entry cleared pkg={}", pkg);
            let resp = build_status_response(exp_path, spoof_path, platform);
            ToolResponse::ok_serialize(&resp)
        }
        "force-stop" => {
            if args.len() != 2 {
                return ToolResponse::err("usage: force-stop <pkg>");
            }
            let pkg = match validate_target_package(&args[1]) {
                Ok(p) => p,
                Err(err) => return ToolResponse::err(err),
            };
            if let Err(err) = platform.force_stop_package(&pkg) {
                return ToolResponse::err(err);
            }
            crate::log_info!("tools", "spoof force-stopped pkg={}", pkg);
            ToolResponse::ok(serde_json::json!({
                "package": pkg,
                "stopped": true
            }))
        }
        "export" => {
            if args.len() > 2 {
                return ToolResponse::err("usage: export [pkg]");
            }
            let cfg: SpoofConfig = load_json_or_default(spoof_path);
            if let Some(raw_pkg) = args.get(1) {
                let pkg = match validate_target_package(raw_pkg) {
                    Ok(p) => p,
                    Err(err) => return ToolResponse::err(err),
                };
                let Some(entry) = cfg.packages.get(&pkg).cloned() else {
                    return ToolResponse::err(format!(
                        "no spoof configuration found for package '{pkg}'"
                    ));
                };
                let payload = SpoofSingleExport {
                    schema: SPOOF_PORTABLE_SCHEMA.to_string(),
                    package: pkg,
                    entry,
                };
                ToolResponse::ok_serialize(&payload)
            } else {
                let payload = SpoofBundleExport {
                    schema: SPOOF_PORTABLE_SCHEMA.to_string(),
                    packages: cfg.packages,
                };
                ToolResponse::ok_serialize(&payload)
            }
        }
        "import" => {
            if args.len() != 2 {
                return ToolResponse::err("usage: import <json>");
            }
            let incoming = match parse_import_payload(&args[1]) {
                Ok(entries) => entries,
                Err(err) => return ToolResponse::err(err),
            };
            let mut cfg: SpoofConfig = load_json_or_default(spoof_path);
            cfg.version = 1;
            let imported_packages: Vec<String> = incoming.keys().cloned().collect();
            let imported_count = imported_packages.len();
            for (pkg, entry) in incoming {
                cfg.packages.insert(pkg, entry);
            }
            if let Err(err) = save_json_atomic(spoof_path, &cfg) {
                return ToolResponse::err(format!("failed to save spoof config: {err}"));
            }
            crate::log_info!("tools", "spoof profiles imported count={}", imported_count);
            let status = build_status_response(exp_path, spoof_path, platform);
            ToolResponse::ok_serialize(&SpoofImportResponse {
                imported_count,
                imported_packages,
                status,
            })
        }
        other => ToolResponse::err(format!("unknown spoof subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zrconfig::experimental::ExperimentalConfig;
    use std::collections::HashSet;
    use std::fs;

    #[derive(Default)]
    struct MockSpoofPlatform {
        paths: HashSet<String>,
        procs: HashSet<String>,
        magisk_zygisk: bool,
        stopped: Vec<String>,
    }

    impl SpoofPlatform for MockSpoofPlatform {
        fn path_exists(&self, path: &str) -> bool {
            self.paths.contains(path)
        }

        fn has_process(&self, proc_name: &str) -> bool {
            self.procs.contains(proc_name)
        }

        fn magisk_zygisk_enabled(&self) -> bool {
            self.magisk_zygisk
        }

        fn force_stop_package(&mut self, pkg: &str) -> Result<(), String> {
            self.stopped.push(pkg.to_string());
            Ok(())
        }
    }

    #[test]
    fn spoof_cli_sets_presets_custom_clears_and_enforces_denylist() {
        let dir = std::env::temp_dir().join(format!("dx_spoof_cli_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        save_json_atomic(
            &exp_path,
            &ExperimentalConfig {
                game_spoofer: true,
                thermal_killer: false,
                ..Default::default()
            },
        )
        .unwrap();

        let mut plat = MockSpoofPlatform::default();
        plat.paths.insert(ZYGISKNEXT_DIR.to_string());
        plat.paths.insert(MODULE_ZYGISK_ARM64.to_string());
        plat.paths.insert(SPOOF_ALIVE_MARKER_PATH.to_string());

        // Set built-in preset
        let set_resp = handle_cli_with(
            &[
                "set-pkg".to_string(),
                "com.tencent.ig".to_string(),
                "redmagic_10_pro".to_string(),
            ],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(set_resp.ok);
        assert_eq!(set_resp.data["active_count"], 1);
        assert_eq!(set_resp.data["packages"]["com.tencent.ig"]["preset"], "redmagic_10_pro");
        assert_eq!(set_resp.data["zygisk"]["provider"], "zygisknext");
        assert_eq!(set_resp.data["zygisk"]["reboot_required"], false);

        // Set custom profile
        let custom_json = serde_json::json!({
            "name": "My Phone",
            "manufacturer": "asus",
            "brand": "asus",
            "model": "ASUS_AI2501",
            "device": "AI2501",
            "product": "WW_AI2501"
        })
        .to_string();
        let custom_resp = handle_cli_with(
            &[
                "set-custom".to_string(),
                "com.mobile.legends".to_string(),
                custom_json,
            ],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(custom_resp.ok);
        assert_eq!(custom_resp.data["active_count"], 2);
        assert_eq!(custom_resp.data["packages"]["com.mobile.legends"]["preset"], "custom");
        assert_eq!(
            custom_resp.data["packages"]["com.mobile.legends"]["custom"]["model"],
            "ASUS_AI2501"
        );

        // Denylist blocks GMS, DarkniusX, and Play Store
        for blocked in ["zr.darkniusx", "com.google.android.gms", "com.android.vending"] {
            let r1 = handle_cli_with(
                &[
                    "set-pkg".to_string(),
                    blocked.to_string(),
                    "rog_phone_9_pro".to_string(),
                ],
                &exp_path,
                &spoof_path,
                &mut plat,
            );
            assert!(!r1.ok, "expected denylist error for {blocked}");

            let r2 = handle_cli_with(
                &["force-stop".to_string(), blocked.to_string()],
                &exp_path,
                &spoof_path,
                &mut plat,
            );
            assert!(!r2.ok, "expected force-stop denylist error for {blocked}");
        }

        // Force-stop allowed package
        let stop_resp = handle_cli_with(
            &["force-stop".to_string(), "com.tencent.ig".to_string()],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(stop_resp.ok);
        assert_eq!(plat.stopped, vec!["com.tencent.ig".to_string()]);

        // Graduated: legacy experimental.json with game_spoofer:false still reports enabled and preserves spoof.json packages
        save_json_atomic(
            &exp_path,
            &ExperimentalConfig {
                game_spoofer: false,
                thermal_killer: false,
                ..Default::default()
            },
        )
        .unwrap();
        let status_off = handle_cli_with(&["status".to_string()], &exp_path, &spoof_path, &mut plat);
        assert!(status_off.ok);
        assert_eq!(status_off.data["experimental_enabled"], true);
        assert_eq!(status_off.data["active_count"], 2);

        // Clear package
        let clear_resp = handle_cli_with(
            &["clear-pkg".to_string(), "com.tencent.ig".to_string()],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(clear_resp.ok);
        assert_eq!(clear_resp.data["active_count"], 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_zygisk_covers_providers_and_reboot_required() {
        let mut p = MockSpoofPlatform::default();
        let none = detect_zygisk(&p);
        assert!(!none.detected);
        assert_eq!(none.provider, "none");
        assert!(!none.reboot_required);

        // ReZygisk installed + module installed but alive marker missing => reboot required
        p.paths.insert(REZYGISK_DIR.to_string());
        p.paths.insert(MODULE_ZYGISK_ARM64.to_string());
        let rz = detect_zygisk(&p);
        assert!(rz.detected);
        assert_eq!(rz.provider, "rezygisk");
        assert!(rz.module_installed);
        assert!(!rz.module_loaded);
        assert!(rz.reboot_required);

        // Alive marker present => no reboot needed
        p.paths.insert(SPOOF_ALIVE_MARKER_PATH.to_string());
        let rz_live = detect_zygisk(&p);
        assert!(!rz_live.reboot_required);

        // Disabled ReZygisk falls back to Magisk Zygisk
        p.paths.insert(format!("{REZYGISK_DIR}/disable"));
        p.magisk_zygisk = true;
        let magisk = detect_zygisk(&p);
        assert!(magisk.detected);
        assert_eq!(magisk.provider, "magisk");

        // Fresh upgrade staged in modules_update before reboot reports module_installed + reboot_required
        let mut staged = MockSpoofPlatform::default();
        staged.paths.insert(ZYGISKNEXT_DIR.to_string());
        staged.paths.insert(STAGED_ZYGISK_ARM64.to_string());
        let st = detect_zygisk(&staged);
        assert!(st.detected);
        assert!(st.module_installed);
        assert!(!st.module_loaded);
        assert!(st.reboot_required);
    }

    #[test]
    fn spoof_export_and_import_roundtrip_single_and_bundle() {
        let dir = std::env::temp_dir().join(format!("dx_spoof_io_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let mut plat = MockSpoofPlatform::default();

        // Populate one preset and one custom profile
        let r1 = handle_cli_with(
            &[
                "set-pkg".to_string(),
                "com.tencent.ig".to_string(),
                "galaxy_z_fold_5".to_string(),
            ],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(r1.ok);

        let custom_json = serde_json::json!({
            "name": "Infinix Custom",
            "manufacturer": "Infinix",
            "brand": "Infinix",
            "model": "Infinix X6891",
            "device": "Infinix-X6891",
            "product": "X6891-OP",
            "soc_model": "MT6899",
            "soc_manufacturer": "MediaTek"
        })
        .to_string();
        let r2 = handle_cli_with(
            &[
                "set-custom".to_string(),
                "com.mobile.legends".to_string(),
                custom_json,
            ],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(r2.ok);

        // Export single package and bundle
        let single_export = handle_cli_with(
            &["export".to_string(), "com.mobile.legends".to_string()],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(single_export.ok);
        assert_eq!(single_export.data["schema"], SPOOF_PORTABLE_SCHEMA);
        assert_eq!(single_export.data["package"], "com.mobile.legends");
        assert_eq!(single_export.data["entry"]["custom"]["model"], "Infinix X6891");

        let bundle_export = handle_cli_with(
            &["export".to_string()],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(bundle_export.ok);
        assert_eq!(bundle_export.data["packages"].as_object().unwrap().len(), 2);

        // Export missing package fails cleanly
        let missing_export = handle_cli_with(
            &["export".to_string(), "com.not.configured".to_string()],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(!missing_export.ok);

        // Import single package into fresh config
        let spoof_path_2 = dir.join("spoof_restored.json");
        let imp_single = handle_cli_with(
            &["import".to_string(), single_export.data.to_string()],
            &exp_path,
            &spoof_path_2,
            &mut plat,
        );
        assert!(imp_single.ok);
        assert_eq!(imp_single.data["imported_count"], 1);
        assert_eq!(imp_single.data["status"]["active_count"], 1);
        assert_eq!(
            imp_single.data["status"]["packages"]["com.mobile.legends"]["custom"]["model"],
            "Infinix X6891"
        );

        // Import bundle merges with existing config
        let imp_bundle = handle_cli_with(
            &["import".to_string(), bundle_export.data.to_string()],
            &exp_path,
            &spoof_path_2,
            &mut plat,
        );
        assert!(imp_bundle.ok);
        assert_eq!(imp_bundle.data["imported_count"], 2);
        assert_eq!(imp_bundle.data["status"]["active_count"], 2);
        assert_eq!(
            imp_bundle.data["status"]["packages"]["com.tencent.ig"]["preset"],
            "galaxy_z_fold_5"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn spoof_import_rejects_protected_unknown_and_malformed_without_partial_writes() {
        let dir = std::env::temp_dir().join(format!("dx_spoof_reject_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let mut plat = MockSpoofPlatform::default();

        // Reject protected package inside multi-package bundle (no partial write of valid sibling)
        let bad_bundle = serde_json::json!({
            "schema": SPOOF_PORTABLE_SCHEMA,
            "packages": {
                "com.tencent.ig": { "preset": "infinix_gt_50_pro" },
                "com.google.android.gms": { "preset": "galaxy_z_fold_5" }
            }
        })
        .to_string();
        let res_protected = handle_cli_with(
            &["import".to_string(), bad_bundle],
            &exp_path,
            &spoof_path,
            &mut plat,
        );
        assert!(!res_protected.ok);
        assert!(!spoof_path.exists());

        // Reject unknown preset
        let bad_preset = serde_json::json!({
            "package": "com.tencent.ig",
            "entry": { "preset": "nonexistent_phone" }
        })
        .to_string();
        assert!(
            !handle_cli_with(&["import".to_string(), bad_preset], &exp_path, &spoof_path, &mut plat)
                .ok
        );

        // Reject custom entry without profile or invalid profile
        let bad_custom = serde_json::json!({
            "package": "com.tencent.ig",
            "entry": { "preset": "custom" }
        })
        .to_string();
        assert!(
            !handle_cli_with(&["import".to_string(), bad_custom], &exp_path, &spoof_path, &mut plat)
                .ok
        );

        // Reject empty packages map and invalid JSON
        assert!(
            !handle_cli_with(
                &["import".to_string(), r#"{"packages":{}}"#.to_string()],
                &exp_path,
                &spoof_path,
                &mut plat
            )
            .ok
        );
        assert!(
            !handle_cli_with(
                &["import".to_string(), "{bad".to_string()],
                &exp_path,
                &spoof_path,
                &mut plat
            )
            .ok
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn spoof_presets_and_process_detection_cover_all_20_presets() {
        let dir = std::env::temp_dir().join(format!("dx_spoof_presets_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let mut plat = MockSpoofPlatform::default();

        let resp = handle_cli_with(&["presets".to_string()], &exp_path, &spoof_path, &mut plat);
        assert!(resp.ok);
        let presets = resp.data["presets"].as_array().unwrap();
        assert_eq!(presets.len(), 20);
        assert!(presets.iter().any(|p| p["id"] == "galaxy_z_fold_5"));
        assert!(presets.iter().any(|p| p["id"] == "infinix_gt_50_pro"));

        // Process-based Zygisk detection fallbacks
        let mut p_re = MockSpoofPlatform::default();
        p_re.procs.insert("rezygiskd".to_string());
        assert_eq!(detect_zygisk(&p_re).provider, "rezygisk");

        let mut p_zn = MockSpoofPlatform::default();
        p_zn.procs.insert("zygiskd".to_string());
        assert_eq!(detect_zygisk(&p_zn).provider, "zygisknext");

        p_zn.paths.insert(MAGISK_DIR.to_string());
        assert_eq!(detect_zygisk(&p_zn).provider, "magisk");

        let _ = fs::remove_dir_all(&dir);
    }
}
