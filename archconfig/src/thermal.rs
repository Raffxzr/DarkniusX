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
pub const THERMAL_LOCK_PATH: &str = "/data/adb/.config/DarkniusX/API/.thermal.lock";
pub const THERMAL_SPOOF_BACKING_PATH: &str = "/dev/.darkniusx_thermal_spoof_temp";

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
