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

//! Native tools framework, safe JSON config I/O, CLI dispatcher, and worker reload hooks.

pub mod apps;
pub mod cleaner;
pub mod diagnostics;
pub mod doze;
pub mod experimental;
pub mod flush;
pub mod focus;
pub mod fstrim;
pub mod lod;
pub mod spoof;
pub mod thermal;

#[allow(unused_imports)]
pub use crate::core::{API_DIR, CONFIG_ROOT, TOOLS_DIR};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

pub const KNOWN_TOOLS: [&str; 11] = [
    "lod",
    "flush",
    "focus",
    "cleaner",
    "fstrim",
    "doze",
    "apps",
    "experimental",
    "spoof",
    "thermal",
    "diagnostics",
];

static TMP_SEQ: AtomicU32 = AtomicU32::new(0);
static RELOAD_GEN: AtomicU64 = AtomicU64::new(0);
static GLOBAL_RELOAD_FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
static RELOAD_LISTENERS: OnceLock<Mutex<Vec<Arc<AtomicBool>>>> = OnceLock::new();
static RELOAD_WAIT_PAIR: OnceLock<(Mutex<()>, Condvar)> = OnceLock::new();
static WORKERS_STARTED: AtomicBool = AtomicBool::new(false);

/// JSON response envelope emitted on stdout by `darkniusx-service tool <subcmd>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolResponse {
    pub ok: bool,
    pub data: serde_json::Value,
    pub error: Option<String>,
}

impl ToolResponse {
    pub fn ok(data: serde_json::Value) -> Self {
        Self {
            ok: true,
            data,
            error: None,
        }
    }

    pub fn ok_serialize<T: Serialize>(value: &T) -> Self {
        match serde_json::to_value(value) {
            Ok(data) => Self::ok(data),
            Err(err) => Self::err(format!("failed to serialize tool response data: {err}")),
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: serde_json::Value::Null,
            error: Some(msg.into()),
        }
    }

    /// Serialize to compact single-line JSON so callers can parse stdout line by line.
    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            r#"{"ok":false,"data":null,"error":"failed to serialize tool response"}"#.to_string()
        })
    }
}

pub trait ToolRunner {
    fn name(&self) -> &'static str;
    fn handle_cli(&self, args: &[String]) -> ToolResponse;
    fn restore_on_boot(&self) {}
}

pub fn tool_config_path(filename: &str) -> PathBuf {
    Path::new(TOOLS_DIR).join(filename)
}

pub fn api_file_path(filename: &str) -> PathBuf {
    Path::new(API_DIR).join(filename)
}

/// Read and deserialize JSON from `path`, falling back to `T::default()` with a warning
/// on missing, unreadable, or malformed files so `panic = "abort"` never kills the daemon.
pub fn load_json_or_default<T: Default + DeserializeOwned>(path: &Path) -> T {
    let raw = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            crate::log_debug!(
                "tools",
                "optional config absent, using defaults path={}",
                path.display()
            );
            return T::default();
        }
        Err(err) => {
            crate::log_warn!(
                "tools",
                "config read fallback path={} err={}",
                path.display(),
                err
            );
            return T::default();
        }
    };

    match serde_json::from_str::<T>(&raw) {
        Ok(parsed) => parsed,
        Err(err) => {
            crate::log_warn!(
                "tools",
                "config parse fallback path={} err={}",
                path.display(),
                err
            );
            T::default()
        }
    }
}

/// Write `value` as pretty JSON via a synced temp file in the destination directory
/// and an atomic rename, cleaning up any temp file on failure.
pub fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    bytes.push(b'\n');

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target path has no file name"))?;

    // Unique per-process sequence avoids collisions between concurrent CLI and daemon writes
    // while keeping the temp file in the same directory for atomic rename.
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.{pid}.{seq}.tmp"));

    let write_res = (|| -> io::Result<()> {
        let mut tmp_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        tmp_file.write_all(&bytes)?;
        tmp_file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    Ok(())
}

/// Shared reload flag flipped to `true` whenever `TOOLS_DIR` configs change.
pub fn reload_flag() -> Arc<AtomicBool> {
    GLOBAL_RELOAD_FLAG
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone()
}

/// Allocate an independent reload flag so one worker clearing its flag never hides
/// a pending config reload from another worker.
pub fn subscribe_reload() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let listeners = RELOAD_LISTENERS.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = listeners.lock().unwrap_or_else(|e| e.into_inner());
    guard.push(flag.clone());
    flag
}

pub fn reload_generation() -> u64 {
    RELOAD_GEN.load(Ordering::Acquire)
}

fn reload_wait_pair() -> &'static (Mutex<()>, Condvar) {
    RELOAD_WAIT_PAIR.get_or_init(|| (Mutex::new(()), Condvar::new()))
}

pub fn notify_config_reload() {
    RELOAD_GEN.fetch_add(1, Ordering::Release);
    reload_flag().store(true, Ordering::Release);

    if let Some(listeners) = RELOAD_LISTENERS.get() {
        let guard = listeners.lock().unwrap_or_else(|e| e.into_inner());
        for listener in guard.iter() {
            listener.store(true, Ordering::Release);
        }
    }

    {
        let (lock, cvar) = reload_wait_pair();
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        cvar.notify_all();
    }
    thermal::wake_worker();
    focus::wake_worker();
}

/// Sleep until `timeout` elapses or `flag` is signaled by `notify_config_reload`.
/// Consumes the flag and returns `true` when woken by a reload.
pub fn wait_reload_timeout(flag: &AtomicBool, timeout: Duration) -> bool {
    if flag.swap(false, Ordering::AcqRel) {
        return true;
    }
    if timeout.is_zero() {
        return false;
    }
    let (lock, cvar) = reload_wait_pair();
    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let _ = cvar.wait_timeout_while(guard, timeout, |_| !flag.load(Ordering::Acquire));
    flag.swap(false, Ordering::AcqRel)
}

pub fn execute_tool_command(args: &[String]) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing tool subcommand; expected one of: lod, flush, focus, cleaner, fstrim, doze, apps, experimental, spoof, thermal, diagnostics",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "tools": KNOWN_TOOLS,
            "usage": "darkniusx-service tool <subcmd> [args...]"
        })),
        "lod" => lod::handle_cli(&args[1..]),
        "flush" => flush::handle_cli(&args[1..]),
        "focus" => focus::handle_cli(&args[1..]),
        "cleaner" => cleaner::handle_cli(&args[1..]),
        "fstrim" => fstrim::handle_cli(&args[1..]),
        "doze" => doze::handle_cli(&args[1..]),
        "apps" => apps::handle_cli(&args[1..]),
        "experimental" => experimental::handle_cli(&args[1..]),
        "spoof" => spoof::handle_cli(&args[1..]),
        "thermal" => thermal::handle_cli(&args[1..]),
        "diagnostics" => diagnostics::handle_cli(&args[1..]),
        other => ToolResponse::err(format!("unknown tool subcommand: {other}")),
    }
}

/// Execute `darkniusx-service tool <subcmd> [args...]`, emit single-line JSON to stdout,
/// and return process exit code `0` on success or `1` on error.
pub fn dispatch_cli(args: &[String]) -> i32 {
    let response = execute_tool_command(args);
    println!("{}", response.to_json_line());
    if response.ok { 0 } else { 1 }
}

/// Remove `skip_mount` and `skip_mountify` flags so root managers mount systemless overlays.
pub fn ensure_system_mount_enabled(module_root: &Path) {
    for flag in ["skip_mount", "skip_mountify"] {
        let path = module_root.join(flag);
        if path.exists()
            && let Err(err) = fs::remove_file(&path)
        {
            crate::log_warn!(
                "tools",
                "failed to remove mount skip flag path={} err={}",
                path.display(),
                err
            );
        }
    }
}

pub fn restore_on_boot() {
    if let Err(err) = fs::create_dir_all(TOOLS_DIR) {
        crate::log_warn!(
            "tools",
            "failed to create tools directory path={} err={}",
            TOOLS_DIR,
            err
        );
    }
    lod::restore_on_boot();
    doze::restore_on_boot();
    thermal::restore_on_boot();
    focus::restore_on_boot();
    crate::log_info!("tools", "tool boot restore completed");
}

pub fn start_tool_workers() {
    if WORKERS_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Err(err) = fs::create_dir_all(TOOLS_DIR) {
        crate::log_warn!(
            "tools",
            "failed to create tools directory for workers path={} err={}",
            TOOLS_DIR,
            err
        );
    }
    thermal::migrate_legacy_experimental_off_live();
    cleaner::spawn_scheduler_thread(subscribe_reload());
    doze::spawn_deep_sleep_thread(subscribe_reload());
    thermal::spawn_thermal_worker_thread(subscribe_reload());
    focus::spawn_focus_worker_thread(subscribe_reload());
    crate::log_info!("tools", "tool workers initialized");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::Ordering;

    #[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    struct SampleToolConfig {
        enabled: bool,
        level: u8,
    }

    #[test]
    fn load_json_or_default_handles_missing_and_corrupt_files() {
        let dir = std::env::temp_dir().join("dx_tools_test_corrupt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let missing = dir.join("missing.json");
        let val: serde_json::Value = load_json_or_default(&missing);
        assert_eq!(val, serde_json::Value::Null);

        let corrupt = dir.join("corrupt.json");
        fs::write(&corrupt, "{not valid json").unwrap();
        let val2: serde_json::Value = load_json_or_default(&corrupt);
        assert_eq!(val2, serde_json::Value::Null);

        let typed: SampleToolConfig = load_json_or_default(&corrupt);
        assert_eq!(typed, SampleToolConfig::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_json_atomic_writes_valid_json_without_leftover_tmp() {
        let dir = std::env::temp_dir().join("dx_tools_test_atomic");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("sample.json");
        let payload = serde_json::json!({"level": 2});
        save_json_atomic(&path, &payload).unwrap();
        assert!(path.exists());
        assert!(!dir.join("sample.json.tmp").exists());
        let leftover_tmp = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().ends_with(".tmp"));
        assert!(!leftover_tmp);
        let loaded: serde_json::Value = load_json_or_default(&path);
        assert_eq!(loaded["level"], 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tool_response_serializes_as_single_line_json() {
        let ok_resp = ToolResponse::ok(serde_json::json!({"active": true, "level": 3}));
        let ok_line = ok_resp.to_json_line();
        assert!(!ok_line.contains('\n'));
        let parsed_ok: serde_json::Value = serde_json::from_str(&ok_line).unwrap();
        assert_eq!(parsed_ok["ok"], true);
        assert_eq!(parsed_ok["data"]["level"], 3);
        assert!(parsed_ok["error"].is_null());

        let err_resp = ToolResponse::err("invalid\nargument");
        let err_line = err_resp.to_json_line();
        assert!(!err_line.contains('\n'));
        let parsed_err: serde_json::Value = serde_json::from_str(&err_line).unwrap();
        assert_eq!(parsed_err["ok"], false);
        assert!(parsed_err["data"].is_null());
        assert_eq!(parsed_err["error"], "invalid\nargument");

        let cfg_resp = ToolResponse::ok_serialize(&SampleToolConfig {
            enabled: true,
            level: 4,
        });
        assert!(cfg_resp.ok);
        assert_eq!(cfg_resp.data["enabled"], true);
        assert_eq!(cfg_resp.data["level"], 4);
    }

    #[test]
    fn dispatch_cli_handles_help_missing_and_unknown_subcommands() {
        let empty: Vec<String> = Vec::new();
        let empty_resp = execute_tool_command(&empty);
        assert!(!empty_resp.ok);
        assert!(empty_resp.error.is_some());
        assert_eq!(dispatch_cli(&empty), 1);

        let help_args = vec!["--help".to_string()];
        let help_resp = execute_tool_command(&help_args);
        assert!(help_resp.ok);
        let tools = help_resp.data["tools"].as_array().unwrap();
        assert!(tools.iter().any(|v| v == "lod"));
        assert!(tools.iter().any(|v| v == "apps"));
        assert!(tools.iter().any(|v| v == "experimental"));
        assert!(tools.iter().any(|v| v == "spoof"));
        assert!(tools.iter().any(|v| v == "thermal"));
        assert!(tools.iter().any(|v| v == "diagnostics"));
        assert_eq!(dispatch_cli(&help_args), 0);

        let unknown_args = vec!["nonexistent".to_string()];
        let unknown_resp = execute_tool_command(&unknown_args);
        assert!(!unknown_resp.ok);
        assert!(unknown_resp.error.unwrap().contains("nonexistent"));
        assert_eq!(dispatch_cli(&unknown_args), 1);
    }

    #[test]
    fn reload_signal_notifies_all_subscribers_independently() {
        let global = reload_flag();
        let sub_a = subscribe_reload();
        let sub_b = subscribe_reload();
        let before_gen = reload_generation();

        notify_config_reload();

        assert!(reload_generation() > before_gen);
        assert!(global.load(Ordering::Acquire));
        assert!(sub_a.swap(false, Ordering::AcqRel));
        assert!(sub_b.load(Ordering::Acquire));
        assert!(sub_b.swap(false, Ordering::AcqRel));
        assert!(!wait_reload_timeout(&sub_a, Duration::from_millis(1)));
    }
}
