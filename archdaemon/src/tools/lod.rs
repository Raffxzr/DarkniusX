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

//! Pixel LOD Scaler tool for ANGLE texture LOD offset overrides.

use crate::tools::{ToolResponse, load_json_or_default, save_json_atomic, tool_config_path};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

const CONFIG_FILE: &str = "lod.json";
const ANGLE_FEATURE_OVERRIDES_PROP: &str = "debug.angle.feature_overrides_enabled";
const MAX_ANDROID_PACKAGE_LEN: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LodScope {
    Global,
    #[default]
    Selected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodConfig {
    pub level: u8,
    pub scope: LodScope,
    pub packages: Vec<String>,
}

impl Default for LodConfig {
    fn default() -> Self {
        Self {
            level: 0,
            scope: LodScope::Selected,
            packages: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LodApplyPlan {
    pub prop_override: Option<String>,
    pub global_all_angle: bool,
    pub selection_pkgs: String,
    pub selection_values: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LodStatus {
    pub level: u8,
    pub scope: LodScope,
    pub packages: Vec<String>,
    pub active_flag: Option<&'static str>,
    pub effective_active: bool,
}

impl From<&LodConfig> for LodStatus {
    fn from(cfg: &LodConfig) -> Self {
        let level = if lod_flag(cfg.level).is_some() {
            cfg.level
        } else {
            0
        };
        let packages = normalize_packages(&cfg.packages);
        let normalized = LodConfig {
            level,
            scope: cfg.scope,
            packages: packages.clone(),
        };
        let plan = build_apply_plan(&normalized);
        Self {
            level,
            scope: cfg.scope,
            packages,
            active_flag: lod_flag(level),
            effective_active: plan.prop_override.is_some(),
        }
    }
}

pub fn lod_flag(level: u8) -> Option<&'static str> {
    match level {
        1 => Some("ForceTextureLodOffset1"),
        2 => Some("ForceTextureLodOffset2"),
        3 => Some("ForceTextureLodOffset3"),
        4 => Some("ForceTextureLodOffset4"),
        _ => None,
    }
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= MAX_ANDROID_PACKAGE_LEN
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

fn normalize_packages(packages: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in packages {
        let pkg = raw.trim();
        if is_valid_package_name(pkg) && seen.insert(pkg.to_string()) {
            out.push(pkg.to_string());
        }
    }
    out
}

pub fn build_apply_plan(cfg: &LodConfig) -> LodApplyPlan {
    let Some(flag) = lod_flag(cfg.level) else {
        return LodApplyPlan {
            prop_override: None,
            global_all_angle: false,
            selection_pkgs: String::new(),
            selection_values: String::new(),
        };
    };

    match cfg.scope {
        LodScope::Global => LodApplyPlan {
            prop_override: Some(flag.to_string()),
            global_all_angle: true,
            selection_pkgs: String::new(),
            selection_values: String::new(),
        },
        LodScope::Selected => {
            let pkgs = normalize_packages(&cfg.packages);
            if pkgs.is_empty() {
                // Keep ANGLE driver overrides cleared until at least one package is selected.
                return LodApplyPlan {
                    prop_override: None,
                    global_all_angle: false,
                    selection_pkgs: String::new(),
                    selection_values: String::new(),
                };
            }
            let values = vec!["angle"; pkgs.len()].join(",");
            LodApplyPlan {
                prop_override: Some(flag.to_string()),
                global_all_angle: false,
                selection_pkgs: pkgs.join(","),
                selection_values: values,
            }
        }
    }
}

pub fn build_angle_commands(cfg: &LodConfig) -> Vec<(&'static str, String)> {
    let plan = build_apply_plan(cfg);
    let all_angle = if plan.global_all_angle { "1" } else { "0" };
    let prop_val = plan.prop_override.unwrap_or_default();

    vec![
        (
            "shell",
            format!("settings put global angle_gl_driver_all_angle {all_angle}"),
        ),
        (
            "shell",
            format!(
                "settings put global angle_gl_driver_selection_pkgs '{}'",
                plan.selection_pkgs
            ),
        ),
        (
            "shell",
            format!(
                "settings put global angle_gl_driver_selection_values '{}'",
                plan.selection_values
            ),
        ),
        (ANGLE_FEATURE_OVERRIDES_PROP, prop_val),
    ]
}

pub fn apply_config(cfg: &LodConfig) -> Result<(), String> {
    let commands = build_angle_commands(cfg);
    for (kind, value) in &commands {
        if *kind == "shell" {
            let res = crate::shell::capture_tool_both("sh", &["-c", value]);
            if res.exit_code != 0 {
                return Err(format!(
                    "command failed (exit {}): {} [{}]",
                    res.exit_code, value, res.output
                ));
            }
        } else if !crate::sysprop::set(kind, value) {
            return Err(format!("failed to set property {kind}"));
        }
    }
    Ok(())
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let path = tool_config_path(CONFIG_FILE);
    handle_cli_with(args, &path, apply_config)
}

fn handle_cli_with<F>(args: &[String], config_path: &Path, mut apply_fn: F) -> ToolResponse
where
    F: FnMut(&LodConfig) -> Result<(), String>,
{
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing lod subcommand; expected: status, set-level, set-scope, toggle-pkg, apply",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "set-level <0-4>",
                "set-scope <global|selected>",
                "toggle-pkg <pkg>",
                "apply"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let cfg = load_normalized_config(config_path);
            ToolResponse::ok_serialize(&LodStatus::from(&cfg))
        }
        "set-level" => {
            let [_, raw_level] = args else {
                return ToolResponse::err("usage: set-level <0-4>");
            };
            let Ok(level) = raw_level.parse::<u8>() else {
                return ToolResponse::err("invalid LOD level; expected integer 0..=4");
            };
            if level > 4 {
                return ToolResponse::err("invalid LOD level; expected integer 0..=4");
            }
            let mut cfg = load_normalized_config(config_path);
            cfg.level = level;
            persist_and_apply(&cfg, config_path, &mut apply_fn)
        }
        "set-scope" => {
            let [_, raw_scope] = args else {
                return ToolResponse::err("usage: set-scope <global|selected>");
            };
            let scope = match raw_scope.to_ascii_lowercase().as_str() {
                "global" => LodScope::Global,
                "selected" => LodScope::Selected,
                _ => return ToolResponse::err("invalid scope; expected 'global' or 'selected'"),
            };
            let mut cfg = load_normalized_config(config_path);
            cfg.scope = scope;
            persist_and_apply(&cfg, config_path, &mut apply_fn)
        }
        "toggle-pkg" => {
            let [_, pkg] = args else {
                return ToolResponse::err("usage: toggle-pkg <pkg>");
            };
            if !is_valid_package_name(pkg) {
                return ToolResponse::err("invalid package name; expected [A-Za-z0-9._]+");
            }
            let mut cfg = load_normalized_config(config_path);
            let before_len = cfg.packages.len();
            cfg.packages.retain(|p| p != pkg);
            if cfg.packages.len() == before_len {
                cfg.packages.push(pkg.to_string());
            }
            persist_and_apply(&cfg, config_path, &mut apply_fn)
        }
        "apply" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: apply");
            }
            let cfg = load_normalized_config(config_path);
            if let Err(err) = apply_fn(&cfg) {
                return ToolResponse::err(err);
            }
            ToolResponse::ok_serialize(&LodStatus::from(&cfg))
        }
        other => ToolResponse::err(format!("unknown lod subcommand: {other}")),
    }
}

fn load_normalized_config(config_path: &Path) -> LodConfig {
    let mut cfg: LodConfig = load_json_or_default(config_path);
    if lod_flag(cfg.level).is_none() {
        cfg.level = 0;
    }
    cfg.packages = normalize_packages(&cfg.packages);
    cfg
}

fn persist_and_apply<F>(cfg: &LodConfig, config_path: &Path, apply_fn: &mut F) -> ToolResponse
where
    F: FnMut(&LodConfig) -> Result<(), String>,
{
    if let Err(err) = save_json_atomic(config_path, cfg) {
        return ToolResponse::err(format!("failed to save lod config: {err}"));
    }
    if let Err(err) = apply_fn(cfg) {
        return ToolResponse::err(err);
    }
    ToolResponse::ok_serialize(&LodStatus::from(cfg))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerAppLodOverride {
    Inherit,
    Off,
    Level(u8),
}

pub fn parse_per_app_override(raw: &str) -> PerAppLodOverride {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "0" => PerAppLodOverride::Off,
        "1" => PerAppLodOverride::Level(1),
        "2" => PerAppLodOverride::Level(2),
        "3" => PerAppLodOverride::Level(3),
        "4" => PerAppLodOverride::Level(4),
        _ => PerAppLodOverride::Inherit,
    }
}

pub fn build_per_app_config(pkg: &str, raw_override: &str) -> Option<LodConfig> {
    match parse_per_app_override(raw_override) {
        PerAppLodOverride::Inherit => None,
        PerAppLodOverride::Off => Some(LodConfig {
            level: 0,
            scope: LodScope::Selected,
            packages: Vec::new(),
        }),
        PerAppLodOverride::Level(level) => {
            if !is_valid_package_name(pkg) {
                return None;
            }
            Some(LodConfig {
                level,
                scope: LodScope::Selected,
                packages: vec![pkg.to_string()],
            })
        }
    }
}

pub fn baseline_differs_for_pkg(baseline: &LodConfig, target: &LodConfig, pkg: &str) -> bool {
    let base_plan = build_apply_plan(baseline);
    let target_plan = build_apply_plan(target);

    let base_active_for_pkg = base_plan.prop_override.is_some()
        && (base_plan.global_all_angle || base_plan.selection_pkgs.split(',').any(|p| p == pkg));
    let target_active_for_pkg = target_plan.prop_override.is_some()
        && (target_plan.global_all_angle || target_plan.selection_pkgs.split(',').any(|p| p == pkg));

    if !base_active_for_pkg && !target_active_for_pkg {
        return false;
    }
    if base_active_for_pkg != target_active_for_pkg {
        return true;
    }
    base_plan.prop_override != target_plan.prop_override
}

/// Apply a temporary per-app ANGLE LOD override without mutating `lod.json`.
/// Returns `true` when the active override for `pkg` changed and the app should restart.
pub fn apply_per_app_lod(
    ctx: &mut crate::core::DaemonContext,
    pkg: &str,
    raw_override: &str,
) -> bool {
    let Some(override_cfg) = build_per_app_config(pkg, raw_override) else {
        return false;
    };
    let baseline = load_normalized_config(&tool_config_path(CONFIG_FILE));
    if !baseline_differs_for_pkg(&baseline, &override_cfg, pkg) {
        return false;
    }
    if let Err(err) = apply_config(&override_cfg) {
        crate::log_warn!(
            "tools::lod",
            "per-app override failed pkg={pkg} value={raw_override} err={err}"
        );
        return false;
    }
    ctx.render.pixel_lod_applied = true;
    crate::log_info!(
        "tools::lod",
        "per-app override applied pkg={pkg} value={raw_override}"
    );
    true
}

/// Restore the saved `lod.json` configuration after a per-app override session ends.
pub fn restore_per_app_lod(ctx: &mut crate::core::DaemonContext) {
    if !ctx.render.pixel_lod_applied {
        return;
    }
    let baseline = load_normalized_config(&tool_config_path(CONFIG_FILE));
    if let Err(err) = apply_config(&baseline) {
        crate::log_warn!("tools::lod", "per-app restore failed err={err}");
        return;
    }
    ctx.render.pixel_lod_applied = false;
    crate::log_info!(
        "tools::lod",
        "per-app override restored level={} scope={:?} pkgs={}",
        baseline.level,
        baseline.scope,
        baseline.packages.len()
    );
}

/// Re-apply saved LOD state on boot because `debug.*` properties reset across reboots.
pub fn restore_on_boot() {
    let path = tool_config_path(CONFIG_FILE);
    if !path.exists() {
        return;
    }
    let cfg = load_normalized_config(&path);
    if let Err(err) = apply_config(&cfg) {
        crate::log_warn!("tools::lod", "boot restore failed err={err}");
    } else {
        crate::log_info!(
            "tools::lod",
            "boot restore applied level={} scope={:?} pkgs={}",
            cfg.level,
            cfg.scope,
            cfg.packages.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_config_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_lod_test_{name}"));
        let _ = fs::remove_dir_all(&dir);
        dir.join("lod.json")
    }

    #[test]
    fn lod_level_maps_to_angle_flag_and_clamps_invalid() {
        assert_eq!(lod_flag(0), None);
        assert_eq!(lod_flag(1), Some("ForceTextureLodOffset1"));
        assert_eq!(lod_flag(4), Some("ForceTextureLodOffset4"));
        assert_eq!(lod_flag(9), None);
    }

    #[test]
    fn selected_scope_builds_package_list_without_touching_global_all() {
        let cfg = LodConfig {
            level: 3,
            scope: LodScope::Selected,
            packages: vec![
                "com.kurogame.wutheringwaves.global".into(),
                "com.miHoYo.GenshinImpact".into(),
            ],
        };
        let plan = build_apply_plan(&cfg);
        assert_eq!(plan.prop_override.as_deref(), Some("ForceTextureLodOffset3"));
        assert!(!plan.global_all_angle);
        assert_eq!(
            plan.selection_pkgs,
            "com.kurogame.wutheringwaves.global,com.miHoYo.GenshinImpact"
        );
        assert_eq!(plan.selection_values, "angle,angle");
    }

    #[test]
    fn level_zero_clears_angle_override() {
        let cfg = LodConfig {
            level: 0,
            scope: LodScope::Global,
            packages: vec![],
        };
        let plan = build_apply_plan(&cfg);
        assert_eq!(plan.prop_override, None);
        assert!(!plan.global_all_angle);
        assert_eq!(plan.selection_pkgs, "");
        assert_eq!(plan.selection_values, "");
    }

    #[test]
    fn global_scope_enables_all_angle_without_package_list() {
        let cfg = LodConfig {
            level: 2,
            scope: LodScope::Global,
            packages: vec!["com.example.ignored".into()],
        };
        let plan = build_apply_plan(&cfg);
        assert_eq!(plan.prop_override.as_deref(), Some("ForceTextureLodOffset2"));
        assert!(plan.global_all_angle);
        assert_eq!(plan.selection_pkgs, "");
        assert_eq!(plan.selection_values, "");
    }

    #[test]
    fn selected_scope_with_empty_packages_clears_override() {
        let cfg = LodConfig {
            level: 4,
            scope: LodScope::Selected,
            packages: vec![],
        };
        let plan = build_apply_plan(&cfg);
        assert_eq!(plan.prop_override, None);
        assert!(!plan.global_all_angle);
        assert_eq!(plan.selection_pkgs, "");
        assert_eq!(plan.selection_values, "");
    }

    #[test]
    fn build_angle_commands_formats_settings_and_prop() {
        let cfg = LodConfig {
            level: 1,
            scope: LodScope::Selected,
            packages: vec!["com.example.game".into(), "com.example.game".into()],
        };
        let cmds = build_angle_commands(&cfg);
        assert_eq!(
            cmds,
            vec![
                (
                    "shell",
                    "settings put global angle_gl_driver_all_angle 0".to_string()
                ),
                (
                    "shell",
                    "settings put global angle_gl_driver_selection_pkgs 'com.example.game'"
                        .to_string()
                ),
                (
                    "shell",
                    "settings put global angle_gl_driver_selection_values 'angle'".to_string()
                ),
                (
                    "debug.angle.feature_overrides_enabled",
                    "ForceTextureLodOffset1".to_string()
                ),
            ]
        );
    }

    #[test]
    fn toggle_pkg_adds_removes_and_rejects_invalid_names() {
        let path = temp_config_path("toggle_pkg");
        let add_args = vec!["toggle-pkg".into(), "com.example.game_1".into()];
        let add_resp = handle_cli_with(&add_args, &path, |_| Ok(()));
        assert!(add_resp.ok);
        assert_eq!(
            add_resp.data["packages"],
            serde_json::json!(["com.example.game_1"])
        );

        let rm_args = vec!["toggle-pkg".into(), "com.example.game_1".into()];
        let rm_resp = handle_cli_with(&rm_args, &path, |_| Ok(()));
        assert!(rm_resp.ok);
        assert_eq!(rm_resp.data["packages"], serde_json::json!([]));

        for bad in ["", "com.bad;rm", "com.bad space", "com.bad,pkg", "a'b"] {
            let bad_args = vec!["toggle-pkg".into(), bad.into()];
            let bad_resp = handle_cli_with(&bad_args, &path, |_| Ok(()));
            assert!(!bad_resp.ok, "expected rejection for {bad:?}");
        }

        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn cli_set_level_set_scope_and_status_roundtrip() {
        let path = temp_config_path("cli_roundtrip");

        let resp = handle_cli_with(&["set-level".into(), "3".into()], &path, |_| Ok(()));
        assert!(resp.ok);
        assert_eq!(resp.data["level"], 3);
        assert_eq!(resp.data["active_flag"], "ForceTextureLodOffset3");
        assert_eq!(resp.data["effective_active"], false);

        let scope_resp =
            handle_cli_with(&["set-scope".into(), "global".into()], &path, |_| Ok(()));
        assert!(scope_resp.ok);
        assert_eq!(scope_resp.data["scope"], "global");
        assert_eq!(scope_resp.data["effective_active"], true);

        let bad_level = handle_cli_with(&["set-level".into(), "5".into()], &path, |_| Ok(()));
        assert!(!bad_level.ok);

        let bad_scope =
            handle_cli_with(&["set-scope".into(), "unknown".into()], &path, |_| Ok(()));
        assert!(!bad_scope.ok);

        let status_resp = handle_cli_with(&["status".into()], &path, |_| Ok(()));
        assert!(status_resp.ok);
        assert_eq!(status_resp.data["level"], 3);
        assert_eq!(status_resp.data["scope"], "global");

        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn corrupt_config_falls_back_to_safe_default_and_strips_bad_packages() {
        let path = temp_config_path("corrupt_fallback");
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(&path, "{broken json").unwrap();

        let status = handle_cli_with(&["status".into()], &path, |_| Ok(()));
        assert!(status.ok);
        assert_eq!(status.data["level"], 0);
        assert_eq!(status.data["scope"], "selected");
        assert_eq!(status.data["packages"], serde_json::json!([]));

        fs::write(
            &path,
            r#"{"level": 99, "scope": "selected", "packages": ["com.ok.app", "bad;cmd", "com.ok.app", " "]}"#,
        )
        .unwrap();
        let cleaned = handle_cli_with(&["apply".into()], &path, |cfg| {
            assert_eq!(cfg.level, 0);
            assert_eq!(cfg.packages, vec!["com.ok.app"]);
            Ok(())
        });
        assert!(cleaned.ok);
        assert_eq!(cleaned.data["level"], 0);
        assert_eq!(cleaned.data["packages"], serde_json::json!(["com.ok.app"]));

        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn per_app_override_parsing_and_diffing() {
        assert_eq!(parse_per_app_override("default"), PerAppLodOverride::Inherit);
        assert_eq!(parse_per_app_override(""), PerAppLodOverride::Inherit);
        assert_eq!(parse_per_app_override("invalid"), PerAppLodOverride::Inherit);
        assert_eq!(parse_per_app_override("off"), PerAppLodOverride::Off);
        assert_eq!(parse_per_app_override("0"), PerAppLodOverride::Off);
        assert_eq!(parse_per_app_override("2"), PerAppLodOverride::Level(2));
        assert_eq!(parse_per_app_override("4"), PerAppLodOverride::Level(4));

        assert_eq!(build_per_app_config("com.example.game", "default"), None);
        assert_eq!(build_per_app_config("bad;pkg", "2"), None);
        assert_eq!(
            build_per_app_config("com.example.game", "off"),
            Some(LodConfig {
                level: 0,
                scope: LodScope::Selected,
                packages: Vec::new(),
            })
        );
        assert_eq!(
            build_per_app_config("com.example.game", "3"),
            Some(LodConfig {
                level: 3,
                scope: LodScope::Selected,
                packages: vec!["com.example.game".into()],
            })
        );

        let pkg = "com.example.game";
        let base_off = LodConfig::default();
        let target_off = build_per_app_config(pkg, "off").unwrap();
        let target_l2 = build_per_app_config(pkg, "2").unwrap();
        let target_l3 = build_per_app_config(pkg, "3").unwrap();
        assert!(!baseline_differs_for_pkg(&base_off, &target_off, pkg));
        assert!(baseline_differs_for_pkg(&base_off, &target_l2, pkg));

        let base_other = LodConfig {
            level: 2,
            scope: LodScope::Selected,
            packages: vec!["com.other.game".into()],
        };
        assert!(!baseline_differs_for_pkg(&base_other, &target_off, pkg));
        assert!(baseline_differs_for_pkg(&base_other, &target_l2, pkg));

        let base_global_l2 = LodConfig {
            level: 2,
            scope: LodScope::Global,
            packages: Vec::new(),
        };
        assert!(!baseline_differs_for_pkg(&base_global_l2, &target_l2, pkg));
        assert!(baseline_differs_for_pkg(&base_global_l2, &target_l3, pkg));
        assert!(baseline_differs_for_pkg(&base_global_l2, &target_off, pkg));
    }

    #[test]
    fn dispatcher_routes_lod_help() {
        let resp = crate::tools::execute_tool_command(&["lod".into(), "--help".into()]);
        assert!(resp.ok);
        assert!(resp.data["subcommands"].is_array());
    }
}
