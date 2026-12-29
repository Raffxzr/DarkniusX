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

//! Shared Game Spoofer (device identity) configuration, curated presets, validation, and denylist.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

pub const SPOOF_CONFIG_FILE: &str = "spoof.json";
pub const SPOOF_CONFIG_PATH: &str = "/data/adb/.config/DarkniusX/tools/spoof.json";
pub const SPOOF_ALIVE_MARKER_PATH: &str = "/data/adb/.config/DarkniusX/API/spoof_zygisk_alive";

pub const MAX_PACKAGE_LEN: usize = 255;
pub const MAX_PROFILE_FIELD_LEN: usize = 128;
pub const ANDROID_PROP_VALUE_MAX: usize = 91;

/// Packages that must never be spoofed or force-stopped by Game Spoofer.
pub const PROTECTED_PACKAGES: &[&str] = &[
    "zr.darkniusx",
    "android",
    "system",
    "com.android.systemui",
    "com.android.vending",
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.android.providers.settings",
    "com.topjohnwu.magisk",
    "me.weishu.kernelsu",
    "com.rifsxd.ksunext",
    "me.bmax.apatch",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceProfile {
    pub name: String,
    pub manufacturer: String,
    pub brand: String,
    pub model: String,
    pub device: String,
    pub product: String,
    pub hardware: String,
    pub board: String,
    pub fingerprint: String,
    pub id: String,
    pub soc_model: String,
    pub soc_manufacturer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SpoofPreset {
    pub id: &'static str,
    pub display_name: &'static str,
    pub short_name: &'static str,
    pub manufacturer: &'static str,
    pub brand: &'static str,
    pub model: &'static str,
    pub device: &'static str,
    pub product: &'static str,
    pub hardware: &'static str,
    pub board: &'static str,
    pub fingerprint: &'static str,
    pub id_prop: &'static str,
    pub soc_model: &'static str,
    pub soc_manufacturer: &'static str,
}

impl SpoofPreset {
    pub fn to_device_profile(&self) -> DeviceProfile {
        DeviceProfile {
            name: self.display_name.to_string(),
            manufacturer: self.manufacturer.to_string(),
            brand: self.brand.to_string(),
            model: self.model.to_string(),
            device: self.device.to_string(),
            product: self.product.to_string(),
            hardware: self.hardware.to_string(),
            board: self.board.to_string(),
            fingerprint: self.fingerprint.to_string(),
            id: self.id_prop.to_string(),
            soc_model: self.soc_model.to_string(),
            soc_manufacturer: self.soc_manufacturer.to_string(),
        }
    }
}

pub const BUILTIN_PRESETS: &[SpoofPreset] = &[
    SpoofPreset {
        id: "rog_phone_9_pro",
        display_name: "ASUS ROG Phone 9 Pro",
        short_name: "ROG 9 Pro",
        manufacturer: "asus",
        brand: "asus",
        model: "ASUS_AI2501",
        device: "AI2501",
        product: "WW_AI2501",
        hardware: "qcom",
        board: "sun",
        fingerprint: "asus/WW_AI2501/AI2501:15/AQ3A.240829.003/35.1810.1810.220:user/release-keys",
        id_prop: "AQ3A.240829.003",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "rog_phone_8_pro",
        display_name: "ASUS ROG Phone 8 Pro",
        short_name: "ROG 8 Pro",
        manufacturer: "asus",
        brand: "asus",
        model: "ASUS_AI2401",
        device: "AI2401",
        product: "WW_AI2401",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "asus/WW_AI2401/AI2401:14/UKQ1.230917.001/34.1420.1420.418:user/release-keys",
        id_prop: "UKQ1.230917.001",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "redmagic_10_pro",
        display_name: "Nubia RedMagic 10 Pro",
        short_name: "RedMagic 10 Pro",
        manufacturer: "nubia",
        brand: "nubia",
        model: "NX789J",
        device: "NX789J",
        product: "NX789J-EEA",
        hardware: "qcom",
        board: "sun",
        fingerprint: "nubia/NX789J-EEA/NX789J:15/AQ3A.240812.002/20250115.141022:user/release-keys",
        id_prop: "AQ3A.240812.002",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "redmagic_9_pro",
        display_name: "Nubia RedMagic 9 Pro",
        short_name: "RedMagic 9 Pro",
        manufacturer: "nubia",
        brand: "nubia",
        model: "NX769J",
        device: "NX769J",
        product: "NX769J-EEA",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "nubia/NX769J-EEA/NX769J:14/UKQ1.230917.001/20240820.112015:user/release-keys",
        id_prop: "UKQ1.230917.001",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "galaxy_s25_ultra",
        display_name: "Samsung Galaxy S25 Ultra",
        short_name: "S25 Ultra",
        manufacturer: "samsung",
        brand: "samsung",
        model: "SM-S938B",
        device: "pa3q",
        product: "pa3qxxx",
        hardware: "qcom",
        board: "sun",
        fingerprint: "samsung/pa3qxxx/pa3q:15/AP3A.240905.015.A2/S938BXXU1AYB4:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "galaxy_s24_ultra",
        display_name: "Samsung Galaxy S24 Ultra",
        short_name: "S24 Ultra",
        manufacturer: "samsung",
        brand: "samsung",
        model: "SM-S928B",
        device: "e3q",
        product: "e3qxxx",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "samsung/e3qxxx/e3q:14/UP1A.231005.007/S928BXXS3AXHD:user/release-keys",
        id_prop: "UP1A.231005.007",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "xiaomi_15_ultra",
        display_name: "Xiaomi 15 Ultra",
        short_name: "Xiaomi 15 Ultra",
        manufacturer: "Xiaomi",
        brand: "Xiaomi",
        model: "25010PN30G",
        device: "xuanyuan",
        product: "xuanyuan_global",
        hardware: "qcom",
        board: "sun",
        fingerprint: "Xiaomi/xuanyuan_global/xuanyuan:15/AQ3A.240627.003/OS2.0.104.0.VOAMIXM:user/release-keys",
        id_prop: "AQ3A.240627.003",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "oneplus_13",
        display_name: "OnePlus 13",
        short_name: "OnePlus 13",
        manufacturer: "OnePlus",
        brand: "OnePlus",
        model: "CPH2653",
        device: "OP5D0DL1",
        product: "CPH2653",
        hardware: "qcom",
        board: "sun",
        fingerprint: "OnePlus/CPH2653/OP5D0DL1:15/AP3A.240617.008/V.1d4e60d-429e1-429e2:user/release-keys",
        id_prop: "AP3A.240617.008",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "iqoo_13",
        display_name: "iQOO 13",
        short_name: "iQOO 13",
        manufacturer: "vivo",
        brand: "iQOO",
        model: "I2401",
        device: "PD2408F_EX",
        product: "PD2408F_EX",
        hardware: "qcom",
        board: "sun",
        fingerprint: "iQOO/PD2408F_EX/PD2408F_EX:15/AP3A.240905.015.A2/compiler02141530:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "poco_f6_pro",
        display_name: "POCO F6 Pro",
        short_name: "POCO F6 Pro",
        manufacturer: "Xiaomi",
        brand: "POCO",
        model: "23113RKC6G",
        device: "vermeer",
        product: "vermeer_global",
        hardware: "qcom",
        board: "kalama",
        fingerprint: "POCO/vermeer_global/vermeer:14/UKQ1.230804.001/OS1.0.9.0.UNKMIXM:user/release-keys",
        id_prop: "UKQ1.230804.001",
        soc_model: "SM8550",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "galaxy_z_fold_5",
        display_name: "Samsung Galaxy Z Fold 5",
        short_name: "Z Fold 5",
        manufacturer: "samsung",
        brand: "samsung",
        model: "SM-F946B",
        device: "q5q",
        product: "q5qxxx",
        hardware: "qcom",
        board: "kalama",
        fingerprint: "samsung/q5qxxx/q5q:15/AP3A.240905.015.A2/F946BXXS5EYF1:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "SM8550",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "galaxy_z_fold_6",
        display_name: "Samsung Galaxy Z Fold 6",
        short_name: "Z Fold 6",
        manufacturer: "samsung",
        brand: "samsung",
        model: "SM-F956B",
        device: "q6q",
        product: "q6qxxx",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "samsung/q6qxxx/q6q:15/AP3A.240905.015.A2/F956BXXS2BYB2:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "infinix_gt_50_pro",
        display_name: "Infinix GT 50 Pro",
        short_name: "GT 50 Pro",
        manufacturer: "Infinix",
        brand: "Infinix",
        model: "Infinix X6891",
        device: "Infinix-X6891",
        product: "X6891-OP",
        hardware: "mt6899",
        board: "mt6899",
        fingerprint: "Infinix/X6891-OP/Infinix-X6891:16/BP2A.250605.031.A3/301550032:user/release-keys",
        id_prop: "BP2A.250605.031.A3",
        soc_model: "MT6899",
        soc_manufacturer: "MediaTek",
    },
    SpoofPreset {
        id: "infinix_gt_30_pro",
        display_name: "Infinix GT 30 Pro",
        short_name: "GT 30 Pro",
        manufacturer: "Infinix",
        brand: "Infinix",
        model: "Infinix X6873",
        device: "Infinix-X6873",
        product: "X6873-OP",
        hardware: "mt6897",
        board: "mt6897",
        fingerprint: "Infinix/X6873-OP/Infinix-X6873:15/AP3A.240905.015.A2/116116:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "MT6897",
        soc_manufacturer: "MediaTek",
    },
    SpoofPreset {
        id: "poco_f7_ultra",
        display_name: "POCO F7 Ultra",
        short_name: "POCO F7 Ultra",
        manufacturer: "Xiaomi",
        brand: "POCO",
        model: "24122RKC7G",
        device: "miro",
        product: "miro_global",
        hardware: "qcom",
        board: "sun",
        fingerprint: "POCO/miro_global/miro:15/AQ3A.240912.001/OS2.0.103.0.VOMMIXM:user/release-keys",
        id_prop: "AQ3A.240912.001",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "poco_f7_pro",
        display_name: "POCO F7 Pro",
        short_name: "POCO F7 Pro",
        manufacturer: "Xiaomi",
        brand: "POCO",
        model: "24117RK2CG",
        device: "zorn",
        product: "zorn_global",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "POCO/zorn_global/zorn:15/AQ3A.240912.001/OS2.0.102.0.VOKMIXM:user/release-keys",
        id_prop: "AQ3A.240912.001",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "realme_gt_7_pro",
        display_name: "Realme GT 7 Pro",
        short_name: "GT 7 Pro",
        manufacturer: "realme",
        brand: "realme",
        model: "RMX5011",
        device: "RE601FL1",
        product: "RMX5011EEA",
        hardware: "qcom",
        board: "sun",
        fingerprint: "realme/RMX5011EEA/RE601FL1:15/AP3A.240617.008/V.R4T2.1d6e52a-1-2:user/release-keys",
        id_prop: "AP3A.240617.008",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "vivo_x200_pro",
        display_name: "Vivo X200 Pro",
        short_name: "X200 Pro",
        manufacturer: "vivo",
        brand: "vivo",
        model: "V2413",
        device: "PD2405F_EX",
        product: "PD2405F_EX",
        hardware: "mt6991",
        board: "mt6991",
        fingerprint: "vivo/PD2405F_EX/PD2405F_EX:15/AP3A.240905.015.A2/compiler02101120:user/release-keys",
        id_prop: "AP3A.240905.015.A2",
        soc_model: "MT6991",
        soc_manufacturer: "MediaTek",
    },
    SpoofPreset {
        id: "xperia_1_vi",
        display_name: "Sony Xperia 1 VI",
        short_name: "Xperia 1 VI",
        manufacturer: "Sony",
        brand: "Sony",
        model: "XQ-EC72",
        device: "XQ-EC72",
        product: "XQ-EC72_EEA",
        hardware: "qcom",
        board: "pineapple",
        fingerprint: "Sony/XQ-EC72_EEA/XQ-EC72:15/69.1.A.2.160/069001A002016002833443003:user/release-keys",
        id_prop: "69.1.A.2.160",
        soc_model: "SM8650",
        soc_manufacturer: "Qualcomm",
    },
    SpoofPreset {
        id: "xiaomi_15_pro",
        display_name: "Xiaomi 15 Pro",
        short_name: "Xiaomi 15 Pro",
        manufacturer: "Xiaomi",
        brand: "Xiaomi",
        model: "24101PNB7C",
        device: "haotian",
        product: "haotian",
        hardware: "qcom",
        board: "sun",
        fingerprint: "Xiaomi/haotian/haotian:15/AQ3A.240627.003/OS2.0.105.0.VOBCNXM:user/release-keys",
        id_prop: "AQ3A.240627.003",
        soc_model: "SM8750",
        soc_manufacturer: "Qualcomm",
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSpoofEntry {
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<DeviceProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpoofConfig {
    pub version: u32,
    pub packages: BTreeMap<String, PackageSpoofEntry>,
}

impl Default for SpoofConfig {
    fn default() -> Self {
        Self {
            version: 1,
            packages: BTreeMap::new(),
        }
    }
}

pub fn builtin_presets() -> &'static [SpoofPreset] {
    BUILTIN_PRESETS
}

pub fn find_preset(id: &str) -> Option<&'static SpoofPreset> {
    BUILTIN_PRESETS.iter().find(|p| p.id == id)
}

/// Strip `:subprocess` suffix from Android process `nice_name` so helper processes
/// inherit the package's denylist check and spoof configuration.
pub fn normalize_process_name(raw: &str) -> &str {
    let trimmed = raw.trim();
    match trimmed.split_once(':') {
        Some((pkg, _)) => pkg,
        None => trimmed,
    }
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    let trimmed = pkg.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_PACKAGE_LEN {
        return false;
    }
    let mut segment_count = 0usize;
    for segment in trimmed.split('.') {
        if segment.is_empty() {
            return false;
        }
        if !segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return false;
        }
        segment_count += 1;
    }
    segment_count >= 2
}

pub fn is_protected_package(pkg_or_proc: &str) -> bool {
    let base = normalize_process_name(pkg_or_proc);
    if base.is_empty() {
        return true;
    }
    PROTECTED_PACKAGES
        .iter()
        .any(|protected| protected.eq_ignore_ascii_case(base))
}

fn validate_field(field_name: &str, value: &str, required: bool) -> Result<(), String> {
    let trimmed = value.trim();
    if required && trimmed.is_empty() {
        return Err(format!("field '{field_name}' is required"));
    }
    if value.len() > MAX_PROFILE_FIELD_LEN {
        return Err(format!(
            "field '{field_name}' exceeds {MAX_PROFILE_FIELD_LEN} characters"
        ));
    }
    if !value.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err(format!(
            "field '{field_name}' must contain only printable ASCII characters"
        ));
    }
    Ok(())
}

pub fn validate_device_profile(profile: &DeviceProfile) -> Result<(), String> {
    validate_field("name", &profile.name, false)?;
    validate_field("manufacturer", &profile.manufacturer, true)?;
    validate_field("brand", &profile.brand, true)?;
    validate_field("model", &profile.model, true)?;
    validate_field("device", &profile.device, true)?;
    validate_field("product", &profile.product, true)?;
    validate_field("hardware", &profile.hardware, false)?;
    validate_field("board", &profile.board, false)?;
    validate_field("fingerprint", &profile.fingerprint, false)?;
    validate_field("id", &profile.id, false)?;
    validate_field("soc_model", &profile.soc_model, false)?;
    validate_field("soc_manufacturer", &profile.soc_manufacturer, false)?;
    Ok(())
}

pub fn trim_device_profile(profile: &DeviceProfile) -> DeviceProfile {
    DeviceProfile {
        name: profile.name.trim().to_string(),
        manufacturer: profile.manufacturer.trim().to_string(),
        brand: profile.brand.trim().to_string(),
        model: profile.model.trim().to_string(),
        device: profile.device.trim().to_string(),
        product: profile.product.trim().to_string(),
        hardware: profile.hardware.trim().to_string(),
        board: profile.board.trim().to_string(),
        fingerprint: profile.fingerprint.trim().to_string(),
        id: profile.id.trim().to_string(),
        soc_model: profile.soc_model.trim().to_string(),
        soc_manufacturer: profile.soc_manufacturer.trim().to_string(),
    }
}

pub fn resolve_profile_for_package(cfg: &SpoofConfig, pkg_or_proc: &str) -> Option<DeviceProfile> {
    let base = normalize_process_name(pkg_or_proc);
    if !is_valid_package_name(base) || is_protected_package(base) {
        return None;
    }
    let entry = cfg.packages.get(base)?;
    if entry.preset == "custom" {
        let custom = entry.custom.as_ref()?;
        let cleaned = trim_device_profile(custom);
        validate_device_profile(&cleaned).ok()?;
        Some(cleaned)
    } else {
        find_preset(&entry.preset).map(SpoofPreset::to_device_profile)
    }
}

/// Build the exact system property key/value override list derived from a validated `DeviceProfile`.
pub fn build_property_overrides(profile: &DeviceProfile) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::with_capacity(28);

    let mut push_non_empty = |key: &'static str, val: &str| {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            out.push((key, trimmed.to_string()));
        }
    };

    for key in [
        "ro.product.manufacturer",
        "ro.product.system.manufacturer",
        "ro.product.vendor.manufacturer",
        "ro.product.odm.manufacturer",
    ] {
        push_non_empty(key, &profile.manufacturer);
    }

    for key in [
        "ro.product.brand",
        "ro.product.system.brand",
        "ro.product.vendor.brand",
        "ro.product.odm.brand",
    ] {
        push_non_empty(key, &profile.brand);
    }

    for key in [
        "ro.product.model",
        "ro.product.system.model",
        "ro.product.vendor.model",
        "ro.product.odm.model",
    ] {
        push_non_empty(key, &profile.model);
    }

    for key in [
        "ro.product.device",
        "ro.product.system.device",
        "ro.product.vendor.device",
        "ro.product.odm.device",
    ] {
        push_non_empty(key, &profile.device);
    }

    for key in [
        "ro.product.name",
        "ro.product.system.name",
        "ro.product.vendor.name",
        "ro.product.odm.name",
    ] {
        push_non_empty(key, &profile.product);
    }

    push_non_empty("ro.hardware", &profile.hardware);
    push_non_empty("ro.product.board", &profile.board);
    push_non_empty("ro.build.fingerprint", &profile.fingerprint);
    push_non_empty("ro.system.build.fingerprint", &profile.fingerprint);
    push_non_empty("ro.vendor.build.fingerprint", &profile.fingerprint);
    push_non_empty("ro.build.id", &profile.id);
    push_non_empty("ro.soc.model", &profile.soc_model);
    push_non_empty("ro.soc.manufacturer", &profile.soc_manufacturer);

    out
}

pub fn try_load_spoof_from(path: &Path) -> io::Result<SpoofConfig> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str::<SpoofConfig>(&raw)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

pub fn load_spoof_from(path: &Path) -> SpoofConfig {
    try_load_spoof_from(path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_builtin_presets_are_unique_and_valid() {
        let presets = builtin_presets();
        assert_eq!(presets.len(), 20);
        let mut ids = HashSet::new();
        for preset in presets {
            assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
            let profile = preset.to_device_profile();
            assert!(
                validate_device_profile(&profile).is_ok(),
                "invalid preset {}",
                preset.id
            );
            assert!(
                preset.fingerprint.len() <= ANDROID_PROP_VALUE_MAX,
                "fingerprint exceeds PROP_VALUE_MAX for {}",
                preset.id
            );
            assert!(find_preset(preset.id).is_some());
        }

        let fold5 = find_preset("galaxy_z_fold_5").expect("Galaxy Z Fold 5 preset missing");
        assert_eq!(fold5.model, "SM-F946B");
        assert_eq!(fold5.device, "q5q");

        let gt50 = find_preset("infinix_gt_50_pro").expect("Infinix GT 50 Pro preset missing");
        assert_eq!(gt50.model, "Infinix X6891");
        assert_eq!(gt50.soc_manufacturer, "MediaTek");
    }

    #[test]
    fn resolve_profile_trims_valid_custom_and_rejects_invalid_custom() {
        let mut cfg = SpoofConfig::default();
        cfg.packages.insert(
            "com.example.good".to_string(),
            PackageSpoofEntry {
                preset: "custom".to_string(),
                custom: Some(DeviceProfile {
                    name: "  Custom Fold  ".to_string(),
                    manufacturer: " samsung ".to_string(),
                    brand: " samsung ".to_string(),
                    model: " SM-F946B ".to_string(),
                    device: " q5q ".to_string(),
                    product: " q5qxxx ".to_string(),
                    ..Default::default()
                }),
            },
        );
        cfg.packages.insert(
            "com.example.bad".to_string(),
            PackageSpoofEntry {
                preset: "custom".to_string(),
                custom: Some(DeviceProfile {
                    manufacturer: "samsung".to_string(),
                    brand: "samsung".to_string(),
                    model: "   ".to_string(),
                    device: "q5q".to_string(),
                    product: "q5qxxx".to_string(),
                    ..Default::default()
                }),
            },
        );
        cfg.packages.insert(
            "com.example.unknown".to_string(),
            PackageSpoofEntry {
                preset: "does_not_exist".to_string(),
                custom: None,
            },
        );

        let good = resolve_profile_for_package(&cfg, "com.example.good:game").unwrap();
        assert_eq!(good.name, "Custom Fold");
        assert_eq!(good.model, "SM-F946B");
        assert!(resolve_profile_for_package(&cfg, "com.example.bad").is_none());
        assert!(resolve_profile_for_package(&cfg, "com.example.unknown").is_none());
    }

    #[test]
    fn validate_profile_rejects_empty_required_control_chars_and_overlong() {
        let valid = find_preset("rog_phone_9_pro").unwrap().to_device_profile();
        assert!(validate_device_profile(&valid).is_ok());

        let mut missing_model = valid.clone();
        missing_model.model = "   ".to_string();
        assert!(validate_device_profile(&missing_model).is_err());

        let mut missing_manufacturer = valid.clone();
        missing_manufacturer.manufacturer.clear();
        assert!(validate_device_profile(&missing_manufacturer).is_err());

        let mut with_nul = valid.clone();
        with_nul.model = "ROG\0Phone".to_string();
        assert!(validate_device_profile(&with_nul).is_err());

        let mut with_newline = valid.clone();
        with_newline.brand = "asus\nevil".to_string();
        assert!(validate_device_profile(&with_newline).is_err());

        let mut too_long = valid.clone();
        too_long.model = "A".repeat(MAX_PROFILE_FIELD_LEN + 1);
        assert!(validate_device_profile(&too_long).is_err());
    }

    #[test]
    fn normalize_and_denylist_handles_subprocesses() {
        assert_eq!(normalize_process_name("com.tencent.ig:push"), "com.tencent.ig");
        assert_eq!(normalize_process_name("com.mobile.legends"), "com.mobile.legends");

        assert!(is_protected_package("zr.darkniusx"));
        assert!(is_protected_package("com.google.android.gms:persistent"));
        assert!(is_protected_package("com.android.vending:background"));
        assert!(is_protected_package("com.android.systemui"));
        assert!(is_protected_package(""));
        assert!(!is_protected_package("com.tencent.ig:push"));

        let mut cfg = SpoofConfig::default();
        cfg.packages.insert(
            "com.google.android.gms".to_string(),
            PackageSpoofEntry {
                preset: "rog_phone_9_pro".to_string(),
                custom: None,
            },
        );
        cfg.packages.insert(
            "com.tencent.ig".to_string(),
            PackageSpoofEntry {
                preset: "redmagic_10_pro".to_string(),
                custom: None,
            },
        );

        assert!(resolve_profile_for_package(&cfg, "com.google.android.gms").is_none());
        assert!(resolve_profile_for_package(&cfg, "com.google.android.gms:persistent").is_none());
        let resolved = resolve_profile_for_package(&cfg, "com.tencent.ig:push").unwrap();
        assert_eq!(resolved.model, "NX789J");
    }

    #[test]
    fn property_overrides_map_required_and_optional_fields() {
        let minimal = DeviceProfile {
            manufacturer: "asus".to_string(),
            brand: "asus".to_string(),
            model: "ASUS_AI2501".to_string(),
            device: "AI2501".to_string(),
            product: "WW_AI2501".to_string(),
            ..Default::default()
        };
        let props = build_property_overrides(&minimal);
        assert!(props.iter().any(|(k, v)| *k == "ro.product.model" && v == "ASUS_AI2501"));
        assert!(props.iter().any(|(k, v)| *k == "ro.product.system.model" && v == "ASUS_AI2501"));
        assert!(props.iter().any(|(k, v)| *k == "ro.product.vendor.model" && v == "ASUS_AI2501"));
        assert!(props.iter().any(|(k, v)| *k == "ro.product.odm.model" && v == "ASUS_AI2501"));
        assert!(!props.iter().any(|(k, _)| *k == "ro.build.fingerprint"));
        assert!(!props.iter().any(|(k, _)| *k == "ro.soc.model"));

        let full = find_preset("galaxy_s25_ultra").unwrap().to_device_profile();
        let full_props = build_property_overrides(&full);
        assert!(full_props.iter().any(|(k, v)| *k == "ro.build.fingerprint" && v.contains("pa3q")));
        assert!(full_props.iter().any(|(k, v)| *k == "ro.soc.model" && v == "SM8750"));
        assert!(full_props.iter().any(|(k, v)| *k == "ro.soc.manufacturer" && v == "Qualcomm"));
    }
}
