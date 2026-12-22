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
use archconfig::experimental::{
    EXPERIMENTAL_CONFIG_FILE, ExperimentalConfig, KNOWN_EXPERIMENTAL_FLAGS, set_experimental_flag,
};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ExperimentalStatusResponse {
    game_spoofer: bool,
}

fn build_status(cfg: &ExperimentalConfig) -> ExperimentalStatusResponse {
    ExperimentalStatusResponse {
        game_spoofer: cfg.game_spoofer,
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
    handle_cli_with(args, &path)
}

fn handle_cli_with(args: &[String], config_path: &Path) -> ToolResponse {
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

    #[test]
    fn experimental_cli_defaults_toggles_and_rejects_invalid_inputs() {
        let dir = std::env::temp_dir().join(format!("dx_exp_cli_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("experimental.json");

        let status = handle_cli_with(&["status".to_string()], &cfg_path);
        assert!(status.ok);
        assert_eq!(status.data["game_spoofer"], false);

        let enable = handle_cli_with(
            &["set".to_string(), "game_spoofer".to_string(), "true".to_string()],
            &cfg_path,
        );
        assert!(enable.ok);
        assert_eq!(enable.data["game_spoofer"], true);

        let persisted = handle_cli_with(&["status".to_string()], &cfg_path);
        assert!(persisted.ok);
        assert_eq!(persisted.data["game_spoofer"], true);

        let disable = handle_cli_with(
            &["set".to_string(), "game_spoofer".to_string(), "false".to_string()],
            &cfg_path,
        );
        assert!(disable.ok);
        assert_eq!(disable.data["game_spoofer"], false);

        let bad_flag = handle_cli_with(
            &["set".to_string(), "bogus".to_string(), "true".to_string()],
            &cfg_path,
        );
        assert!(!bad_flag.ok);

        let bad_bool = handle_cli_with(
            &["set".to_string(), "game_spoofer".to_string(), "maybe".to_string()],
            &cfg_path,
        );
        assert!(!bad_bool.ok);

        let _ = fs::remove_dir_all(&dir);
    }
}
