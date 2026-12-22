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

//! Shared Experimental Labs (Pattern A) feature flag schema and helpers.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

pub const EXPERIMENTAL_CONFIG_FILE: &str = "experimental.json";
pub const EXPERIMENTAL_CONFIG_PATH: &str = "/data/adb/.config/DarkniusX/tools/experimental.json";

pub const KNOWN_EXPERIMENTAL_FLAGS: [&str; 2] = ["game_spoofer", "thermal_killer"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExperimentalConfig {
    pub game_spoofer: bool,
    pub thermal_killer: bool,
}

pub fn try_load_experimental_from(path: &Path) -> io::Result<ExperimentalConfig> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str::<ExperimentalConfig>(&raw)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

pub fn load_experimental_from(path: &Path) -> ExperimentalConfig {
    try_load_experimental_from(path).unwrap_or_default()
}

pub fn is_known_experimental_flag(flag: &str) -> bool {
    KNOWN_EXPERIMENTAL_FLAGS.contains(&flag)
}

pub fn set_experimental_flag(
    cfg: &mut ExperimentalConfig,
    flag: &str,
    value: bool,
) -> Result<(), String> {
    match flag {
        "game_spoofer" => {
            cfg.game_spoofer = value;
            Ok(())
        }
        "thermal_killer" => {
            cfg.thermal_killer = value;
            Ok(())
        }
        other => Err(format!(
            "unknown experimental flag '{other}'; expected one of: {}",
            KNOWN_EXPERIMENTAL_FLAGS.join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn experimental_defaults_and_unknown_flag_rejection() {
        let mut cfg = ExperimentalConfig::default();
        assert!(!cfg.game_spoofer);
        assert!(!cfg.thermal_killer);

        let dir = std::env::temp_dir().join(format!("dx_exp_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let missing = dir.join("missing.json");
        assert_eq!(load_experimental_from(&missing), ExperimentalConfig::default());

        let corrupt = dir.join("corrupt.json");
        fs::write(&corrupt, "{bad json").unwrap();
        assert_eq!(load_experimental_from(&corrupt), ExperimentalConfig::default());

        assert!(is_known_experimental_flag("game_spoofer"));
        assert!(is_known_experimental_flag("thermal_killer"));
        assert!(!is_known_experimental_flag("nonexistent"));

        assert!(set_experimental_flag(&mut cfg, "game_spoofer", true).is_ok());
        assert!(cfg.game_spoofer);
        assert!(set_experimental_flag(&mut cfg, "game_spoofer", false).is_ok());
        assert!(!cfg.game_spoofer);
        assert!(set_experimental_flag(&mut cfg, "thermal_killer", true).is_ok());
        assert!(cfg.thermal_killer);
        assert!(set_experimental_flag(&mut cfg, "thermal_killer", false).is_ok());
        assert!(!cfg.thermal_killer);
        assert!(set_experimental_flag(&mut cfg, "unknown_flag", true).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
