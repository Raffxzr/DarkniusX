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

//! Shared Thermal Killer configuration schema, runtime marker paths, and zone guards.

use crate::spoof::{is_protected_package, is_valid_package_name};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const THERMAL_CONFIG_FILE: &str = "thermal.json";
pub const THERMAL_CONFIG_PATH: &str = "/data/adb/.config/DarkniusX/tools/thermal.json";
pub const THERMAL_ACTIVE_MARKER_PATH: &str =
    "/data/adb/.config/DarkniusX/API/thermal_killer_active";
pub const THERMAL_SAFETY_TRIPPED_MARKER_PATH: &str =
    "/data/adb/.config/DarkniusX/API/thermal_killer_safety_tripped";
pub const THERMAL_STATE_FILE: &str = "thermal_killer_state.json";
pub const THERMAL_STATE_PATH: &str =
    "/data/adb/.config/DarkniusX/API/thermal_killer_state.json";
pub const THERMAL_CUTOFF_HISTORY_FILE: &str = "thermal_cutoff_history.json";
pub const THERMAL_CUTOFF_HISTORY_PATH: &str =
    "/data/adb/.config/DarkniusX/API/thermal_cutoff_history.json";
pub const THERMAL_LOCK_PATH: &str = "/data/adb/.config/DarkniusX/API/.thermal.lock";
pub const THERMAL_SPOOF_BACKING_PATH: &str = "/dev/.darkniusx_thermal_spoof_temp";
pub const MAX_CUTOFF_HISTORY_ENTRIES: usize = 25;

pub const SAFETY_HYSTERESIS_C: i32 = 3;
pub const MIN_SPOOF_TEMP_C: i32 = 20;
pub const MAX_SPOOF_TEMP_C: i32 = 40;
pub const DEFAULT_SPOOF_TEMP_C: i32 = 32;
pub const MIN_SAFETY_TEMP_C: i32 = 40;
pub const MAX_SAFETY_TEMP_C: i32 = 55;
pub const DEFAULT_SAFETY_TEMP_C: i32 = 46;
pub const DEFAULT_POLICY: &str = "default";
pub const MAX_POLICY_NAME_LEN: usize = 32;

/// Case-insensitive substrings identifying battery, charger, BMS, USB, fuel-gauge,
/// or wireless-charging thermal zones that must never be modified.
pub const PROTECTED_THERMAL_ZONE_PATTERNS: &[&str] = &[
    "batt",
    "bms",
    "chg",
    "charger",
    "usb",
    "fuel",
    "fg_",
    "wireless",
    "wls",
    "dc_in",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThermalMode {
    #[default]
    Off,
    Auto,
    Static,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThermalZoneAction {
    Off,
    #[default]
    Disable,
    Spoof,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutoffEvent {
    pub timestamp_ms: u64,
    pub battery_temp_c: f32,
    pub threshold_c: i32,
    pub previous_mode: ThermalMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_package: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThermalKillerConfig {
    pub version: u32,
    pub mode: ThermalMode,
    pub zone_action: ThermalZoneAction,
    pub spoof_temp_c: i32,
    pub stop_services: bool,
    pub soc_unlock: bool,
    pub policy: String,
    pub disable_kernel_panic: bool,
    pub safety_enabled: bool,
    pub safety_temp_c: i32,
    pub packages: Vec<String>,
}

impl Default for ThermalKillerConfig {
    fn default() -> Self {
        Self {
            version: 1,
            mode: ThermalMode::Off,
            zone_action: ThermalZoneAction::Disable,
            spoof_temp_c: DEFAULT_SPOOF_TEMP_C,
            stop_services: true,
            soc_unlock: true,
            policy: DEFAULT_POLICY.to_string(),
            disable_kernel_panic: false,
            safety_enabled: true,
            safety_temp_c: DEFAULT_SAFETY_TEMP_C,
            packages: Vec::new(),
        }
    }
}

/// Returns `true` for battery, charger, BMS, USB, fuel-gauge, or wireless-charging
/// thermal zone types that must never be disabled, policy-changed, or bind-mounted.
pub fn is_protected_thermal_zone_type(zone_type: &str) -> bool {
    let lower = zone_type.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    PROTECTED_THERMAL_ZONE_PATTERNS
        .iter()
        .any(|pattern| lower.contains(pattern))
}

/// Validates a kernel thermal governor/policy name (`[a-z0-9_-]`, 1..=32 bytes).
pub fn is_valid_policy_name(policy: &str) -> bool {
    if policy.is_empty() || policy.len() > MAX_POLICY_NAME_LEN {
        return false;
    }
    policy
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Validates a single Auto-mode target package name, rejecting malformed names
/// and protected system/root packages.
pub fn validate_target_package(pkg: &str) -> Result<String, String> {
    let trimmed = pkg.trim();
    if !is_valid_package_name(trimmed) {
        return Err(format!("invalid package name: '{trimmed}'"));
    }
    if is_protected_package(trimmed) {
        return Err(format!("protected package cannot be targeted: '{trimmed}'"));
    }
    Ok(trimmed.to_string())
}

/// Clamps numeric ranges, resets invalid policy names to `"default"`, and
/// filters, sorts, and deduplicates `packages`.
pub fn validate_and_normalize_config(cfg: &mut ThermalKillerConfig) {
    if cfg.version == 0 {
        cfg.version = 1;
    }
    cfg.spoof_temp_c = cfg.spoof_temp_c.clamp(MIN_SPOOF_TEMP_C, MAX_SPOOF_TEMP_C);
    cfg.safety_temp_c = cfg.safety_temp_c.clamp(MIN_SAFETY_TEMP_C, MAX_SAFETY_TEMP_C);

    let trimmed_policy = cfg.policy.trim();
    let replacement = if is_valid_policy_name(trimmed_policy) {
        (trimmed_policy.len() != cfg.policy.len()).then(|| trimmed_policy.to_string())
    } else {
        Some(DEFAULT_POLICY.to_string())
    };
    if let Some(policy) = replacement {
        cfg.policy = policy;
    }

    let mut normalized: Vec<String> = cfg
        .packages
        .iter()
        .filter_map(|pkg| validate_target_package(pkg).ok())
        .collect();
    normalized.sort();
    normalized.dedup();
    cfg.packages = normalized;
}

pub fn parse_mode(raw: &str) -> Option<ThermalMode> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" => Some(ThermalMode::Off),
        "auto" => Some(ThermalMode::Auto),
        "static" => Some(ThermalMode::Static),
        _ => None,
    }
}

pub fn parse_zone_action(raw: &str) -> Option<ThermalZoneAction> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" => Some(ThermalZoneAction::Off),
        "disable" => Some(ThermalZoneAction::Disable),
        "spoof" => Some(ThermalZoneAction::Spoof),
        _ => None,
    }
}

pub fn is_thermal_killer_active() -> bool {
    Path::new(THERMAL_ACTIVE_MARKER_PATH).exists()
}

pub fn is_thermal_killer_safety_tripped() -> bool {
    Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH).exists()
}

pub fn should_yield_thermal_nodes_at(active_path: &Path, safety_path: &Path) -> bool {
    active_path.exists() || safety_path.exists()
}

pub fn should_yield_thermal_nodes() -> bool {
    should_yield_thermal_nodes_at(
        Path::new(THERMAL_ACTIVE_MARKER_PATH),
        Path::new(THERMAL_SAFETY_TRIPPED_MARKER_PATH),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn thermal_config_defaults_and_clamping() {
        let defaults = ThermalKillerConfig::default();
        assert_eq!(defaults.version, 1);
        assert_eq!(defaults.mode, ThermalMode::Off);
        assert_eq!(defaults.zone_action, ThermalZoneAction::Disable);
        assert_eq!(defaults.spoof_temp_c, 32);
        assert!(defaults.stop_services);
        assert!(defaults.soc_unlock);
        assert_eq!(defaults.policy, "default");
        assert!(!defaults.disable_kernel_panic);
        assert!(defaults.safety_enabled);
        assert_eq!(defaults.safety_temp_c, 46);
        assert_eq!(SAFETY_HYSTERESIS_C, 3);
        assert!(defaults.packages.is_empty());

        let partial: ThermalKillerConfig =
            serde_json::from_str(r#"{"mode":"static","zone_action":"spoof"}"#).unwrap();
        assert_eq!(partial.mode, ThermalMode::Static);
        assert_eq!(partial.zone_action, ThermalZoneAction::Spoof);
        assert_eq!(partial.spoof_temp_c, 32);
        assert_eq!(partial.safety_temp_c, 46);
        assert!(partial.safety_enabled);

        assert_eq!(serde_json::to_string(&ThermalMode::Off).unwrap(), "\"off\"");
        assert_eq!(serde_json::to_string(&ThermalMode::Auto).unwrap(), "\"auto\"");
        assert_eq!(
            serde_json::to_string(&ThermalMode::Static).unwrap(),
            "\"static\""
        );
        assert_eq!(
            serde_json::to_string(&ThermalZoneAction::Off).unwrap(),
            "\"off\""
        );
        assert_eq!(
            serde_json::to_string(&ThermalZoneAction::Disable).unwrap(),
            "\"disable\""
        );
        assert_eq!(
            serde_json::to_string(&ThermalZoneAction::Spoof).unwrap(),
            "\"spoof\""
        );

        let mut low = ThermalKillerConfig {
            version: 0,
            spoof_temp_c: 5,
            safety_temp_c: 10,
            policy: "  step_wise  ".to_string(),
            packages: vec![
                "com.zeta.game".to_string(),
                " com.alpha.game ".to_string(),
                "com.alpha.game".to_string(),
                "zr.darkniusx".to_string(),
                "com.google.android.gms".to_string(),
                "com.android.systemui".to_string(),
                "com.topjohnwu.magisk".to_string(),
                "notapackage".to_string(),
                "bad..pkg".to_string(),
                "com.zeta.game:push".to_string(),
                "".to_string(),
            ],
            ..Default::default()
        };
        validate_and_normalize_config(&mut low);
        assert_eq!(low.version, 1);
        assert_eq!(low.spoof_temp_c, MIN_SPOOF_TEMP_C);
        assert_eq!(low.safety_temp_c, MIN_SAFETY_TEMP_C);
        assert_eq!(low.policy, "step_wise");
        assert_eq!(
            low.packages,
            vec!["com.alpha.game".to_string(), "com.zeta.game".to_string()]
        );

        let mut high = ThermalKillerConfig {
            spoof_temp_c: 99,
            safety_temp_c: 80,
            policy: "../bad".to_string(),
            ..Default::default()
        };
        validate_and_normalize_config(&mut high);
        assert_eq!(high.spoof_temp_c, MAX_SPOOF_TEMP_C);
        assert_eq!(high.safety_temp_c, MAX_SAFETY_TEMP_C);
        assert_eq!(high.policy, "default");

        assert_eq!(parse_mode("off"), Some(ThermalMode::Off));
        assert_eq!(parse_mode(" AUTO "), Some(ThermalMode::Auto));
        assert_eq!(parse_mode("Static"), Some(ThermalMode::Static));
        assert_eq!(parse_mode("turbo"), None);

        assert_eq!(parse_zone_action("off"), Some(ThermalZoneAction::Off));
        assert_eq!(
            parse_zone_action(" Disable "),
            Some(ThermalZoneAction::Disable)
        );
        assert_eq!(parse_zone_action("SPOOF"), Some(ThermalZoneAction::Spoof));
        assert_eq!(parse_zone_action("freeze"), None);

        assert_eq!(
            validate_target_package(" com.alpha.game "),
            Ok("com.alpha.game".to_string())
        );
        assert!(validate_target_package("zr.darkniusx").is_err());
        assert!(validate_target_package("invalid").is_err());
    }

    #[test]
    fn protected_thermal_zone_type_filters_battery_and_charger_variants() {
        for protected in [
            "battery",
            "BATT_THERM",
            "bms",
            "pmic_chg",
            "charger",
            "usb_typec",
            "fuel_gauge",
            "fg_adc",
            "wireless_chg",
            "wls_therm",
            "dc_in",
        ] {
            assert!(
                is_protected_thermal_zone_type(protected),
                "expected zone '{protected}' to be protected"
            );
        }

        for controllable in [
            "cpu0-usr",
            "mtktscpu",
            "soc_max",
            "gpuss-0",
            "skin-therm",
            "ddr",
            "",
        ] {
            assert!(
                !is_protected_thermal_zone_type(controllable),
                "expected zone '{controllable}' to be controllable"
            );
        }
    }

    #[test]
    fn policy_validation_and_marker_yield_check() {
        for valid in ["default", "step_wise", "user_space", "power_allocator"] {
            assert!(
                is_valid_policy_name(valid),
                "expected policy '{valid}' to be valid"
            );
        }
        let max_len_policy = "a".repeat(MAX_POLICY_NAME_LEN);
        assert!(is_valid_policy_name(&max_len_policy));

        let too_long_policy = "a".repeat(MAX_POLICY_NAME_LEN + 1);
        for invalid in ["", "../bad", "space bad", "STEP_WISE", too_long_policy.as_str()] {
            assert!(
                !is_valid_policy_name(invalid),
                "expected policy '{invalid}' to be invalid"
            );
        }

        let dir = std::env::temp_dir().join(format!("dx_thermal_marker_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let active = dir.join("thermal_killer_active");
        let safety = dir.join("thermal_killer_safety_tripped");
        assert!(!should_yield_thermal_nodes_at(&active, &safety));

        fs::write(&active, "1").unwrap();
        assert!(should_yield_thermal_nodes_at(&active, &safety));

        fs::remove_file(&active).unwrap();
        fs::write(&safety, "46").unwrap();
        assert!(should_yield_thermal_nodes_at(&active, &safety));

        fs::write(&active, "1").unwrap();
        assert!(should_yield_thermal_nodes_at(&active, &safety));

        let _ = fs::remove_dir_all(&dir);
    }
}
