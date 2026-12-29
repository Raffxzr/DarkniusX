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

//! Experimental Labs (Pattern A) feature flags CLI handler.

use crate::tools::{ToolResponse, load_json_or_default, save_json_atomic, tool_config_path};
use zrconfig::experimental::{
    EXPERIMENTAL_CONFIG_FILE, ExperimentalConfig, KNOWN_EXPERIMENTAL_FLAGS, set_experimental_flag,
};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ExperimentalStatusResponse {
    game_spoofer: bool,
    thermal_killer: bool,
}

fn build_status(cfg: &ExperimentalConfig) -> ExperimentalStatusResponse {
    ExperimentalStatusResponse {
        game_spoofer: cfg.game_spoofer,
        thermal_killer: cfg.thermal_killer,
    }
}

fn parse_bool_arg(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" | "yes" => Some(true),
        "false" | "0" | "off" | "no" => Some(false),
        _ => None,
    }
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let path = tool_config_path(EXPERIMENTAL_CONFIG_FILE);
    handle_cli_with_restore(args, &path, crate::tools::thermal::restore_from_cli_if_active)
}

fn handle_cli_with_restore<F>(
    args: &[String],
    config_path: &Path,
    on_thermal_killer_disabled: F,
) -> ToolResponse
where
    F: FnOnce(),
{
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing experimental subcommand; expected: status, set <flag> <true|false>",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": ["status", "set <flag> <true|false>"],
            "flags": KNOWN_EXPERIMENTAL_FLAGS
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let cfg: ExperimentalConfig = load_json_or_default(config_path);
            ToolResponse::ok_serialize(&build_status(&cfg))
        }
        "set" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: set <flag> <true|false>");
            }
            let flag = args[1].trim();
            let Some(val) = parse_bool_arg(&args[2]) else {
                return ToolResponse::err(format!(
                    "invalid boolean value '{}'; expected true or false",
                    args[2]
                ));
            };

            let mut cfg: ExperimentalConfig = load_json_or_default(config_path);
            if let Err(err) = set_experimental_flag(&mut cfg, flag, val) {
                return ToolResponse::err(err);
            }
            if let Err(err) = save_json_atomic(config_path, &cfg) {
                return ToolResponse::err(format!("failed to save experimental config: {err}"));
            }
            crate::tools::notify_config_reload();
            if flag == "thermal_killer" && !val {
                on_thermal_killer_disabled();
            }
            crate::log_info!("tools", "experimental flag updated flag={} value={}", flag, val);
            ToolResponse::ok_serialize(&build_status(&cfg))
        }
        other => ToolResponse::err(format!("unknown experimental subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn experimental_cli_defaults_toggles_and_rejects_invalid_inputs() {
        let dir = std::env::temp_dir().join(format!("dx_exp_cli_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("experimental.json");
        let restore_calls = AtomicUsize::new(0);
        let on_disable = || {
            restore_calls.fetch_add(1, Ordering::Relaxed);
        };

        let status = handle_cli_with_restore(&["status".to_string()], &cfg_path, on_disable);
        assert!(status.ok);
        assert_eq!(status.data["game_spoofer"], false);
        assert_eq!(status.data["thermal_killer"], false);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 0);

        let enable = handle_cli_with_restore(
            &["set".to_string(), "game_spoofer".to_string(), "true".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(enable.ok);
        assert_eq!(enable.data["game_spoofer"], true);
        assert_eq!(enable.data["thermal_killer"], false);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 0);

        let persisted = handle_cli_with_restore(&["status".to_string()], &cfg_path, on_disable);
        assert!(persisted.ok);
        assert_eq!(persisted.data["game_spoofer"], true);
        assert_eq!(persisted.data["thermal_killer"], false);

        let disable = handle_cli_with_restore(
            &["set".to_string(), "game_spoofer".to_string(), "false".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(disable.ok);
        assert_eq!(disable.data["game_spoofer"], false);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 0);

        let tk_enable = handle_cli_with_restore(
            &["set".to_string(), "thermal_killer".to_string(), "true".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(tk_enable.ok);
        assert_eq!(tk_enable.data["thermal_killer"], true);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 0);

        let tk_persisted = handle_cli_with_restore(&["status".to_string()], &cfg_path, on_disable);
        assert!(tk_persisted.ok);
        assert_eq!(tk_persisted.data["thermal_killer"], true);

        let tk_disable = handle_cli_with_restore(
            &["set".to_string(), "thermal_killer".to_string(), "false".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(tk_disable.ok);
        assert_eq!(tk_disable.data["thermal_killer"], false);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 1);

        let bad_flag = handle_cli_with_restore(
            &["set".to_string(), "bogus".to_string(), "true".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(!bad_flag.ok);

        let bad_bool = handle_cli_with_restore(
            &["set".to_string(), "game_spoofer".to_string(), "maybe".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(!bad_bool.ok);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn experimental_cli_parses_boolean_aliases_and_validates_arity() {
        let dir = std::env::temp_dir().join(format!("dx_exp_alias_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("experimental.json");

        for (raw, expected) in [
            ("1", true),
            ("0", false),
            ("ON", true),
            ("OFF", false),
            ("yes", true),
            ("no", false),
        ] {
            let res = handle_cli_with_restore(
                &["set".to_string(), "game_spoofer".to_string(), raw.to_string()],
                &cfg_path,
                || {},
            );
            assert!(res.ok, "expected alias '{raw}' to succeed");
            assert_eq!(res.data["game_spoofer"], expected);
        }

        assert!(!handle_cli_with_restore(&[], &cfg_path, || {}).ok);
        assert!(!handle_cli_with_restore(&["unknown".to_string()], &cfg_path, || {}).ok);
        assert!(!handle_cli_with_restore(&["status".to_string(), "extra".to_string()], &cfg_path, || {}).ok);
        assert!(!handle_cli_with_restore(&["set".to_string(), "game_spoofer".to_string()], &cfg_path, || {}).ok);

        let help = handle_cli_with_restore(&["help".to_string()], &cfg_path, || {});
        assert!(help.ok);
        let flags = help.data["flags"].as_array().unwrap();
        assert!(flags.iter().any(|v| v == "game_spoofer"));
        assert!(flags.iter().any(|v| v == "thermal_killer"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn experimental_cli_recovers_from_corrupt_json_and_only_restores_on_thermal_disable() {
        let dir = std::env::temp_dir().join(format!("dx_exp_corrupt_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("experimental.json");
        fs::write(&cfg_path, "{corrupt json").unwrap();

        let restore_calls = AtomicUsize::new(0);
        let on_disable = || {
            restore_calls.fetch_add(1, Ordering::Relaxed);
        };

        let status = handle_cli_with_restore(&["status".to_string()], &cfg_path, on_disable);
        assert!(status.ok);
        assert_eq!(status.data["game_spoofer"], false);
        assert_eq!(status.data["thermal_killer"], false);

        let enable_tk = handle_cli_with_restore(
            &["set".to_string(), "thermal_killer".to_string(), "1".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(enable_tk.ok);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 0);

        let disable_tk = handle_cli_with_restore(
            &["set".to_string(), "thermal_killer".to_string(), "0".to_string()],
            &cfg_path,
            on_disable,
        );
        assert!(disable_tk.ok);
        assert_eq!(restore_calls.load(Ordering::Relaxed), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
