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

//! Focus Mode: restricts non-whitelisted third-party background apps (AppOps,
//! standby bucket, and optional strict force-stop) during gaming or manual mode,
//! and restores their exact previous state when disengaged.

use crate::tools::flush::{
    is_valid_package_name, parse_foreground_pkg, parse_ime_pkg, parse_launcher_pkg,
};
use crate::tools::{
    ToolResponse, api_file_path, load_json_or_default, notify_config_reload, save_json_atomic,
    tool_config_path,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

pub const FOCUS_CONFIG_FILE: &str = "focus.json";
pub const FOCUS_STATE_FILE: &str = "focus_state.json";
const FOCUS_LOCK_PATH: &str = "/data/adb/.config/DarkniusX/API/.focus.lock";
const IDLE_POLL_SECS: u64 = 30;

const BUILTIN_PROTECTED_PACKAGES: [&str; 6] = [
    "zr.darkniusx",
    "com.topjohnwu.magisk",
    "me.weishu.kernelsu",
    "com.rifsxd.ksunext",
    "me.bmax.apatch",
    "com.sukisu.ultra",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusMode {
    #[default]
    Off,
    Auto,
    Manual,
}

impl FocusMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "auto" => Some(Self::Auto),
            "manual" => Some(Self::Manual),
            _ => None,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FocusConfig {
    pub mode: FocusMode,
    #[serde(default = "default_true")]
    pub strict: bool,
    pub whitelist: Vec<String>,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self {
            mode: FocusMode::Off,
            strict: true,
            whitelist: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RestrictedPackageRecord {
    pub package: String,
    pub prev_run_any_mode: String,
    pub prev_standby_bucket: String,
    pub force_stopped: bool,
}

impl Default for RestrictedPackageRecord {
    fn default() -> Self {
        Self {
            package: String::new(),
            prev_run_any_mode: "allow".to_string(),
            prev_standby_bucket: "working_set".to_string(),
            force_stopped: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FocusRuntimeState {
    pub engaged: bool,
    pub reason: String,
    pub active_game: Option<String>,
    pub session_override: Option<bool>,
    pub restricted_count: usize,
    pub force_stopped_count: usize,
    pub restricted_packages: Vec<RestrictedPackageRecord>,
    pub last_updated: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FocusStatus {
    pub config: FocusConfig,
    pub runtime: FocusRuntimeState,
}

#[derive(Debug, Clone, Default)]
struct FocusSharedContext {
    active_game: Option<String>,
}

static WORKER_STATE: OnceLock<(Mutex<FocusSharedContext>, Condvar)> = OnceLock::new();
static WORKER_WAKE: OnceLock<Arc<AtomicBool>> = OnceLock::new();

fn worker_pair() -> &'static (Mutex<FocusSharedContext>, Condvar) {
    WORKER_STATE.get_or_init(|| (Mutex::new(FocusSharedContext::default()), Condvar::new()))
}

fn worker_wake_flag() -> &'static Arc<AtomicBool> {
    WORKER_WAKE.get_or_init(|| Arc::new(AtomicBool::new(false)))
}

pub fn wake_worker() {
    worker_wake_flag().store(true, Ordering::Release);
    let (lock, cvar) = worker_pair();
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    cvar.notify_all();
}

pub fn update_game_session(active_game: Option<&str>) {
    let next = active_game
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "NULL")
        .map(str::to_string);
    let (lock, cvar) = worker_pair();
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if guard.active_game != next {
        guard.active_game = next;
        worker_wake_flag().store(true, Ordering::Release);
        cvar.notify_all();
    }
}

fn current_active_game() -> Option<String> {
    let (lock, _) = worker_pair();
    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    guard.active_game.clone().or_else(|| {
        crate::profile::read_gameinfo_session().map(|(pkg, _, _)| pkg)
    })
}

struct FocusFileLock {
    _file: Option<File>,
}

impl FocusFileLock {
    fn acquire(path: &Path) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(path)
            .ok();
        if let Some(ref f) = file {
            unsafe {
                libc::flock(f.as_raw_fd(), libc::LOCK_EX);
            }
        }
        Self { _file: file }
    }
}

impl Drop for FocusFileLock {
    fn drop(&mut self) {
        if let Some(ref f) = self._file {
            unsafe {
                libc::flock(f.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}

fn normalize_whitelist(packages: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in packages {
        let pkg = raw.trim();
        if is_valid_package_name(pkg) && seen.insert(pkg.to_string()) {
            out.push(pkg.to_string());
        }
    }
    out.sort();
    out
}

pub fn load_config(path: &Path) -> FocusConfig {
    let mut cfg: FocusConfig = load_json_or_default(path);
    cfg.whitelist = normalize_whitelist(&cfg.whitelist);
    cfg
}

pub fn load_state(path: &Path) -> FocusRuntimeState {
    let mut state: FocusRuntimeState = load_json_or_default(path);
    state.restricted_count = state.restricted_packages.len();
    state.force_stopped_count = state
        .restricted_packages
        .iter()
        .filter(|r| r.force_stopped)
        .count();
    state
}

pub fn parse_third_party_packages(output: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut pkgs = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let pkg = trimmed.strip_prefix("package:").unwrap_or(trimmed).trim();
        if is_valid_package_name(pkg) && seen.insert(pkg.to_string()) {
            pkgs.push(pkg.to_string());
        }
    }
    pkgs.sort();
    pkgs
}

pub fn standby_bucket_name_from_code(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "5" | "exempted" => "active".to_string(),
        "10" | "active" => "active".to_string(),
        "20" | "working_set" => "working_set".to_string(),
        "30" | "frequent" => "frequent".to_string(),
        "40" | "rare" => "rare".to_string(),
        "45" | "restricted" => "restricted".to_string(),
        _ => "working_set".to_string(),
    }
}

pub fn parse_standby_buckets(output: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some((pkg, bucket_raw)) = trimmed.split_once(':') else {
            continue;
        };
        let pkg = pkg.trim();
        if is_valid_package_name(pkg) {
            map.insert(pkg.to_string(), standby_bucket_name_from_code(bucket_raw));
        }
    }
    map
}

pub fn parse_ignored_run_any_packages(output: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if is_valid_package_name(trimmed) {
            out.insert(trimmed.to_string());
        }
    }
    out
}

pub fn is_builtin_protected(
    pkg: &str,
    foreground_pkg: Option<&str>,
    active_game: Option<&str>,
    launcher_pkg: Option<&str>,
    ime_pkg: Option<&str>,
) -> bool {
    let lower = pkg.trim().to_ascii_lowercase();
    if BUILTIN_PROTECTED_PACKAGES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(&lower))
    {
        return true;
    }
    foreground_pkg.is_some_and(|p| p.eq_ignore_ascii_case(pkg))
        || active_game.is_some_and(|p| p.eq_ignore_ascii_case(pkg))
        || launcher_pkg.is_some_and(|p| p.eq_ignore_ascii_case(pkg))
        || ime_pkg.is_some_and(|p| p.eq_ignore_ascii_case(pkg))
}

trait FocusPlatform {
    fn list_third_party_packages(&self) -> Vec<String>;
    fn read_standby_buckets(&self) -> BTreeMap<String, String>;
    fn read_ignored_run_any(&self) -> HashSet<String>;
    fn foreground_pkg(&self) -> Option<String>;
    fn launcher_pkg(&self) -> Option<String>;
    fn ime_pkg(&self) -> Option<String>;
    fn set_run_any_background(&mut self, pkg: &str, mode: &str) -> bool;
    fn set_standby_bucket(&mut self, pkg: &str, bucket: &str) -> bool;
    fn force_stop(&mut self, pkg: &str) -> bool;
    fn timestamp(&self) -> String;
}

fn run_cmd_stdout(bin: &str, args: &[&str]) -> Option<String> {
    let output = match Command::new(bin).args(args).output() {
        Ok(out) => out,
        Err(err) if err.kind() == ErrorKind::NotFound && !bin.starts_with('/') => {
            Command::new(format!("/system/bin/{bin}"))
                .args(args)
                .output()
                .ok()?
        }
        Err(_) => return None,
    };
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run_cmd_status(bin: &str, args: &[&str]) -> bool {
    let status = match Command::new(bin).args(args).status() {
        Ok(st) => st,
        Err(err) if err.kind() == ErrorKind::NotFound && !bin.starts_with('/') => {
            match Command::new(format!("/system/bin/{bin}"))
                .args(args)
                .status()
            {
                Ok(st) => st,
                Err(_) => return false,
            }
        }
        Err(_) => return false,
    };
    status.success()
}

struct LiveFocusPlatform;

impl FocusPlatform for LiveFocusPlatform {
    fn list_third_party_packages(&self) -> Vec<String> {
        run_cmd_stdout("pm", &["list", "packages", "-3"])
            .map(|out| parse_third_party_packages(&out))
            .unwrap_or_default()
    }

    fn read_standby_buckets(&self) -> BTreeMap<String, String> {
        run_cmd_stdout("am", &["get-standby-bucket"])
            .map(|out| parse_standby_buckets(&out))
            .unwrap_or_default()
    }

    fn read_ignored_run_any(&self) -> HashSet<String> {
        let user_id = crate::util::current_user_id().to_string();
        run_cmd_stdout(
            "appops",
            &[
                "query-op",
                "--user",
                &user_id,
                "RUN_ANY_IN_BACKGROUND",
                "ignore",
            ],
        )
        .map(|out| parse_ignored_run_any_packages(&out))
        .unwrap_or_default()
    }

    fn foreground_pkg(&self) -> Option<String> {
        run_cmd_stdout("dumpsys", &["activity", "activities"])
            .and_then(|out| parse_foreground_pkg(&out))
            .or_else(|| {
                run_cmd_stdout("dumpsys", &["window"]).and_then(|out| parse_foreground_pkg(&out))
            })
    }

    fn launcher_pkg(&self) -> Option<String> {
        run_cmd_stdout("cmd", &["shortcut", "get-default-launcher"])
            .and_then(|out| parse_launcher_pkg(&out))
            .or_else(|| {
                run_cmd_stdout(
                    "cmd",
                    &[
                        "package",
                        "resolve-activity",
                        "--brief",
                        "-c",
                        "android.intent.category.HOME",
                    ],
                )
                .and_then(|out| parse_launcher_pkg(&out))
            })
    }

    fn ime_pkg(&self) -> Option<String> {
        run_cmd_stdout("settings", &["get", "secure", "default_input_method"])
            .and_then(|out| parse_ime_pkg(&out))
    }

    fn set_run_any_background(&mut self, pkg: &str, mode: &str) -> bool {
        run_cmd_status("appops", &["set", pkg, "RUN_ANY_IN_BACKGROUND", mode])
    }

    fn set_standby_bucket(&mut self, pkg: &str, bucket: &str) -> bool {
        run_cmd_status("am", &["set-standby-bucket", pkg, bucket])
    }

    fn force_stop(&mut self, pkg: &str) -> bool {
        run_cmd_status("am", &["force-stop", pkg])
    }

    fn timestamp(&self) -> String {
        crate::util::timern()
    }
}

fn restore_record<P: FocusPlatform>(record: &RestrictedPackageRecord, platform: &mut P) {
    if record.prev_run_any_mode != "ignore" {
        let mode = if record.prev_run_any_mode.is_empty() {
            "allow"
        } else {
            record.prev_run_any_mode.as_str()
        };
        let _ = platform.set_run_any_background(&record.package, mode);
    }
    if record.prev_standby_bucket != "restricted" {
        let bucket = if record.prev_standby_bucket.is_empty() {
            "working_set"
        } else {
            record.prev_standby_bucket.as_str()
        };
        let _ = platform.set_standby_bucket(&record.package, bucket);
    }
}

fn engage_focus_with<P: FocusPlatform>(
    cfg: &FocusConfig,
    state: &mut FocusRuntimeState,
    reason: &str,
    active_game: Option<&str>,
    platform: &mut P,
) {
    let third_party = platform.list_third_party_packages();
    let buckets = platform.read_standby_buckets();
    let ignored_run_any = platform.read_ignored_run_any();
    let fg = platform.foreground_pkg();
    let launcher = platform.launcher_pkg();
    let ime = platform.ime_pkg();
    let wl: HashSet<&str> = cfg.whitelist.iter().map(String::as_str).collect();

    // If a previously restricted package became the active game, foreground app,
    // or whitelisted app, restore it first so it is never kept restricted.
    let mut kept = Vec::with_capacity(state.restricted_packages.len());
    for rec in state.restricted_packages.drain(..) {
        let should_release = wl.contains(rec.package.as_str())
            || is_builtin_protected(
                &rec.package,
                fg.as_deref(),
                active_game,
                launcher.as_deref(),
                ime.as_deref(),
            );
        if should_release {
            restore_record(&rec, platform);
        } else {
            kept.push(rec);
        }
    }
    state.restricted_packages = kept;

    let mut already_restricted: HashSet<String> = state
        .restricted_packages
        .iter()
        .map(|r| r.package.clone())
        .collect();

    for pkg in third_party {
        if wl.contains(pkg.as_str())
            || is_builtin_protected(
                &pkg,
                fg.as_deref(),
                active_game,
                launcher.as_deref(),
                ime.as_deref(),
            )
        {
            continue;
        }
        if already_restricted.contains(&pkg) {
            continue;
        }

        let prev_run_any_mode = if ignored_run_any.contains(&pkg) {
            "ignore".to_string()
        } else {
            "allow".to_string()
        };
        let prev_standby_bucket = buckets
            .get(&pkg)
            .cloned()
            .unwrap_or_else(|| "working_set".to_string());

        let _ = platform.set_run_any_background(&pkg, "ignore");
        let _ = platform.set_standby_bucket(&pkg, "restricted");
        let force_stopped = if cfg.strict {
            platform.force_stop(&pkg)
        } else {
            false
        };

        already_restricted.insert(pkg.clone());
        state.restricted_packages.push(RestrictedPackageRecord {
            package: pkg,
            prev_run_any_mode,
            prev_standby_bucket,
            force_stopped,
        });
    }

    state.engaged = true;
    state.reason = reason.to_string();
    state.active_game = active_game.map(str::to_string);
    state.restricted_count = state.restricted_packages.len();
    state.force_stopped_count = state
        .restricted_packages
        .iter()
        .filter(|r| r.force_stopped)
        .count();
    state.last_updated = platform.timestamp();
}

fn restore_focus_with<P: FocusPlatform>(
    state: &mut FocusRuntimeState,
    reason: &str,
    platform: &mut P,
) {
    for rec in state.restricted_packages.drain(..) {
        restore_record(&rec, platform);
    }
    state.engaged = false;
    state.reason = reason.to_string();
    state.active_game = None;
    state.restricted_count = 0;
    state.force_stopped_count = 0;
    state.last_updated = platform.timestamp();
}

fn save_state_best_effort(state_path: &Path, state: &FocusRuntimeState) {
    if let Err(err) = save_json_atomic(state_path, state) {
        crate::log_warn!(
            "tools::focus",
            "failed to save focus state path={} err={}",
            state_path.display(),
            err
        );
    }
}

fn reconcile_with<P: FocusPlatform>(
    cfg_path: &Path,
    state_path: &Path,
    active_game: Option<&str>,
    platform: &mut P,
) -> FocusStatus {
    let cfg = load_config(cfg_path);
    let mut state = load_state(state_path);

    // Clear per-session Sidepanel override once no game session is active.
    if active_game.is_none() && state.session_override.is_some() {
        state.session_override = None;
    }

    let (should_engage, reason) = match state.session_override {
        Some(true) => (true, "session"),
        Some(false) => (false, "session_paused"),
        None => match cfg.mode {
            FocusMode::Off => (false, "off"),
            FocusMode::Manual => (true, "manual"),
            FocusMode::Auto => {
                if active_game.is_some() {
                    (true, "gaming")
                } else {
                    (false, "idle")
                }
            }
        },
    };

    if should_engage {
        let game_changed = state.active_game.as_deref() != active_game;
        if !state.engaged || game_changed || state.reason != reason {
            engage_focus_with(&cfg, &mut state, reason, active_game, platform);
            save_state_best_effort(state_path, &state);
        }
    } else if state.engaged || !state.restricted_packages.is_empty() || state.reason != reason {
        restore_focus_with(&mut state, reason, platform);
        save_state_best_effort(state_path, &state);
    }

    FocusStatus {
        config: cfg,
        runtime: state,
    }
}

pub fn restore_on_boot() {
    let _guard = FocusFileLock::acquire(Path::new(FOCUS_LOCK_PATH));
    let cfg_path = tool_config_path(FOCUS_CONFIG_FILE);
    let state_path = api_file_path(FOCUS_STATE_FILE);
    let cfg = load_config(&cfg_path);
    let mut state = load_state(&state_path);
    let mut platform = LiveFocusPlatform;

    // Clear stale per-session overrides after reboot.
    state.session_override = None;

    if state.engaged && cfg.mode != FocusMode::Manual {
        restore_focus_with(&mut state, if cfg.mode == FocusMode::Auto { "idle" } else { "off" }, &mut platform);
        save_state_best_effort(&state_path, &state);
        crate::log_info!("tools::focus", "restored stale focus restrictions on boot");
    } else if cfg.mode == FocusMode::Manual && !state.engaged {
        engage_focus_with(&cfg, &mut state, "manual", None, &mut platform);
        save_state_best_effort(&state_path, &state);
        crate::log_info!("tools::focus", "re-engaged manual focus mode on boot");
    }
}

pub fn shutdown_restore() {
    let _guard = FocusFileLock::acquire(Path::new(FOCUS_LOCK_PATH));
    let cfg_path = tool_config_path(FOCUS_CONFIG_FILE);
    let state_path = api_file_path(FOCUS_STATE_FILE);
    let cfg = load_config(&cfg_path);
    let mut state = load_state(&state_path);
    let mut platform = LiveFocusPlatform;

    if state.engaged && cfg.mode != FocusMode::Manual {
        state.session_override = None;
        restore_focus_with(&mut state, "shutdown", &mut platform);
        save_state_best_effort(&state_path, &state);
        crate::log_info!("tools::focus", "restored focus restrictions on daemon shutdown");
    }
}

pub fn spawn_focus_worker_thread(reload_flag: Arc<AtomicBool>) {
    let _ = thread::Builder::new()
        .name("dx-focus-worker".to_string())
        .spawn(move || {
            let cfg_path = tool_config_path(FOCUS_CONFIG_FILE);
            let state_path = api_file_path(FOCUS_STATE_FILE);
            let wake_flag = worker_wake_flag().clone();
            loop {
                {
                    let active_game = current_active_game();
                    let _guard = FocusFileLock::acquire(Path::new(FOCUS_LOCK_PATH));
                    let mut platform = LiveFocusPlatform;
                    let _ = reconcile_with(&cfg_path, &state_path, active_game.as_deref(), &mut platform);
                }

                let (lock, cvar) = worker_pair();
                let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                let _ = cvar.wait_timeout_while(
                    guard,
                    Duration::from_secs(IDLE_POLL_SECS),
                    |_| {
                        !wake_flag.load(Ordering::Acquire)
                            && !reload_flag.load(Ordering::Acquire)
                    },
                );
                wake_flag.store(false, Ordering::Release);
                reload_flag.store(false, Ordering::Release);
            }
        });
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let _guard = FocusFileLock::acquire(Path::new(FOCUS_LOCK_PATH));
    let cfg_path = tool_config_path(FOCUS_CONFIG_FILE);
    let state_path = api_file_path(FOCUS_STATE_FILE);
    let active_game = current_active_game();
    let mut platform = LiveFocusPlatform;
    let resp = handle_cli_with(
        args,
        &cfg_path,
        &state_path,
        active_game.as_deref(),
        &mut platform,
    );
    if resp.ok
        && matches!(
            args.first().map(String::as_str),
            Some("set-mode" | "set-strict" | "whitelist-toggle" | "apply" | "restore")
        )
    {
        notify_config_reload();
    }
    resp
}

fn handle_cli_with<P: FocusPlatform>(
    args: &[String],
    cfg_path: &Path,
    state_path: &Path,
    active_game: Option<&str>,
    platform: &mut P,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing focus subcommand; expected: status, set-mode, set-strict, whitelist-list, whitelist-toggle, apply, restore",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "set-mode <off|auto|manual>",
                "set-strict <true|false>",
                "whitelist-list",
                "whitelist-toggle <pkg>",
                "apply [active_game_pkg]",
                "restore"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let cfg = load_config(cfg_path);
            let runtime = load_state(state_path);
            ToolResponse::ok_serialize(&FocusStatus { config: cfg, runtime })
        }
        "set-mode" => {
            let [_, raw_mode] = args else {
                return ToolResponse::err("usage: set-mode <off|auto|manual>");
            };
            let Some(mode) = FocusMode::parse(raw_mode) else {
                return ToolResponse::err("invalid focus mode; expected 'off', 'auto', or 'manual'");
            };
            let mut cfg = load_config(cfg_path);
            cfg.mode = mode;
            if let Err(err) = save_json_atomic(cfg_path, &cfg) {
                return ToolResponse::err(format!("failed to save focus config: {err}"));
            }
            // Explicit global mode change clears any temporary sidepanel session override.
            let mut state = load_state(state_path);
            if state.session_override.is_some() {
                state.session_override = None;
                save_state_best_effort(state_path, &state);
            }
            let status = reconcile_with(cfg_path, state_path, active_game, platform);
            ToolResponse::ok_serialize(&status)
        }
        "set-strict" => {
            let [_, raw_val] = args else {
                return ToolResponse::err("usage: set-strict <true|false>");
            };
            let strict = match raw_val.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "on" => true,
                "false" | "0" | "off" => false,
                _ => return ToolResponse::err("invalid boolean; expected 'true' or 'false'"),
            };
            let mut cfg = load_config(cfg_path);
            cfg.strict = strict;
            if let Err(err) = save_json_atomic(cfg_path, &cfg) {
                return ToolResponse::err(format!("failed to save focus config: {err}"));
            }
            let runtime = load_state(state_path);
            ToolResponse::ok_serialize(&FocusStatus { config: cfg, runtime })
        }
        "whitelist-list" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: whitelist-list");
            }
            let cfg = load_config(cfg_path);
            ToolResponse::ok(serde_json::json!({
                "packages": cfg.whitelist,
                "count": cfg.whitelist.len(),
            }))
        }
        "whitelist-toggle" => {
            let [_, raw_pkg] = args else {
                return ToolResponse::err("usage: whitelist-toggle <pkg>");
            };
            let pkg = raw_pkg.trim();
            if !is_valid_package_name(pkg) {
                return ToolResponse::err("invalid package name; expected dotted [A-Za-z0-9._]+");
            }
            let mut cfg = load_config(cfg_path);
            let before = cfg.whitelist.len();
            cfg.whitelist.retain(|p| p != pkg);
            let whitelisted = cfg.whitelist.len() == before;
            if whitelisted {
                cfg.whitelist.push(pkg.to_string());
                cfg.whitelist.sort();
            }
            if let Err(err) = save_json_atomic(cfg_path, &cfg) {
                return ToolResponse::err(format!("failed to save focus whitelist: {err}"));
            }

            let mut state = load_state(state_path);
            if state.engaged {
                if whitelisted {
                    if let Some(pos) = state
                        .restricted_packages
                        .iter()
                        .position(|r| r.package == pkg)
                    {
                        let rec = state.restricted_packages.remove(pos);
                        restore_record(&rec, platform);
                        state.restricted_count = state.restricted_packages.len();
                        state.force_stopped_count = state
                            .restricted_packages
                            .iter()
                            .filter(|r| r.force_stopped)
                            .count();
                        state.last_updated = platform.timestamp();
                        save_state_best_effort(state_path, &state);
                    }
                } else {
                    let reason = if state.reason.is_empty() {
                        "manual".to_string()
                    } else {
                        state.reason.clone()
                    };
                    let game = state.active_game.clone();
                    engage_focus_with(&cfg, &mut state, &reason, game.as_deref(), platform);
                    save_state_best_effort(state_path, &state);
                }
            }

            ToolResponse::ok(serde_json::json!({
                "package": pkg,
                "whitelisted": whitelisted,
                "packages": cfg.whitelist,
                "count": cfg.whitelist.len(),
            }))
        }
        "apply" => {
            if args.len() > 2 {
                return ToolResponse::err("usage: apply [active_game_pkg]");
            }
            let passed_game = args
                .get(1)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && is_valid_package_name(s));
            let target_game = passed_game.or(active_game);
            let cfg = load_config(cfg_path);
            let mut state = load_state(state_path);
            if target_game.is_some() {
                state.session_override = Some(true);
            }
            let reason = if target_game.is_some() {
                "session"
            } else {
                "manual"
            };
            engage_focus_with(&cfg, &mut state, reason, target_game, platform);
            save_state_best_effort(state_path, &state);
            ToolResponse::ok_serialize(&FocusStatus {
                config: cfg,
                runtime: state,
            })
        }
        "restore" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: restore");
            }
            let cfg = load_config(cfg_path);
            let mut state = load_state(state_path);
            if active_game.is_some() && cfg.mode == FocusMode::Auto {
                state.session_override = Some(false);
            } else {
                state.session_override = None;
            }
            restore_focus_with(&mut state, "restored", platform);
            save_state_best_effort(state_path, &state);
            ToolResponse::ok_serialize(&FocusStatus {
                config: cfg,
                runtime: state,
            })
        }
        other => ToolResponse::err(format!("unknown focus subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_focus_test_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    struct MockFocusPlatform {
        third_party: Vec<String>,
        buckets: BTreeMap<String, String>,
        ignored_run_any: HashSet<String>,
        fg: Option<String>,
        launcher: Option<String>,
        ime: Option<String>,
        appops_calls: Vec<(String, String)>,
        bucket_calls: Vec<(String, String)>,
        force_stop_calls: Vec<String>,
    }

    impl MockFocusPlatform {
        fn new(third_party: Vec<&str>) -> Self {
            Self {
                third_party: third_party.into_iter().map(str::to_string).collect(),
                buckets: BTreeMap::new(),
                ignored_run_any: HashSet::new(),
                fg: None,
                launcher: Some("com.sec.android.app.launcher".to_string()),
                ime: Some("com.google.android.inputmethod.latin".to_string()),
                appops_calls: Vec::new(),
                bucket_calls: Vec::new(),
                force_stop_calls: Vec::new(),
            }
        }
    }

    impl FocusPlatform for MockFocusPlatform {
        fn list_third_party_packages(&self) -> Vec<String> {
            self.third_party.clone()
        }
        fn read_standby_buckets(&self) -> BTreeMap<String, String> {
            self.buckets.clone()
        }
        fn read_ignored_run_any(&self) -> HashSet<String> {
            self.ignored_run_any.clone()
        }
        fn foreground_pkg(&self) -> Option<String> {
            self.fg.clone()
        }
        fn launcher_pkg(&self) -> Option<String> {
            self.launcher.clone()
        }
        fn ime_pkg(&self) -> Option<String> {
            self.ime.clone()
        }
        fn set_run_any_background(&mut self, pkg: &str, mode: &str) -> bool {
            self.appops_calls.push((pkg.to_string(), mode.to_string()));
            true
        }
        fn set_standby_bucket(&mut self, pkg: &str, bucket: &str) -> bool {
            self.bucket_calls.push((pkg.to_string(), bucket.to_string()));
            true
        }
        fn force_stop(&mut self, pkg: &str) -> bool {
            self.force_stop_calls.push(pkg.to_string());
            true
        }
        fn timestamp(&self) -> String {
            "2026-12-30 21:00:00".to_string()
        }
    }

    #[test]
    fn parsers_handle_packages_buckets_and_ignored_ops() {
        let pkgs = parse_third_party_packages(
            "package:com.zhiliaoapp.musically\npackage:com.whatsapp\npackage:invalid\n",
        );
        assert_eq!(pkgs, vec!["com.whatsapp", "com.zhiliaoapp.musically"]);

        let buckets = parse_standby_buckets(
            "com.whatsapp: 10\ncom.zhiliaoapp.musically: 30\ncom.test.rare: 40\n",
        );
        assert_eq!(buckets.get("com.whatsapp").map(String::as_str), Some("active"));
        assert_eq!(
            buckets.get("com.zhiliaoapp.musically").map(String::as_str),
            Some("frequent")
        );
        assert_eq!(buckets.get("com.test.rare").map(String::as_str), Some("rare"));

        let ignored = parse_ignored_run_any_packages("com.already.restricted\nnot_a_pkg\n");
        assert!(ignored.contains("com.already.restricted"));
        assert_eq!(ignored.len(), 1);
    }

    #[test]
    fn auto_mode_restricts_non_whitelist_during_game_and_restores_exact_state_on_exit() {
        let dir = temp_dir("auto_cycle");
        let cfg_path = dir.join(FOCUS_CONFIG_FILE);
        let state_path = dir.join(FOCUS_STATE_FILE);

        let mut plat = MockFocusPlatform::new(vec![
            "com.zhiliaoapp.musically",
            "com.whatsapp",
            "com.mobile.legends",
            "zr.darkniusx",
            "com.already.restricted",
        ]);
        plat.buckets.insert("com.zhiliaoapp.musically".to_string(), "active".to_string());
        plat.buckets.insert("com.already.restricted".to_string(), "restricted".to_string());
        plat.ignored_run_any.insert("com.already.restricted".to_string());

        // Whitelist WhatsApp and enable auto mode.
        let r1 = handle_cli_with(
            &["whitelist-toggle".into(), "com.whatsapp".into()],
            &cfg_path,
            &state_path,
            None,
            &mut plat,
        );
        assert!(r1.ok);
        let r2 = handle_cli_with(
            &["set-mode".into(), "auto".into()],
            &cfg_path,
            &state_path,
            None,
            &mut plat,
        );
        assert!(r2.ok);
        assert_eq!(r2.data["runtime"]["engaged"], false);

        // Enter game session.
        let st_game = reconcile_with(&cfg_path, &state_path, Some("com.mobile.legends"), &mut plat);
        assert!(st_game.runtime.engaged);
        assert_eq!(st_game.runtime.reason, "gaming");
        assert_eq!(st_game.runtime.restricted_count, 2); // tiktok + already.restricted
        assert!(plat.force_stop_calls.contains(&"com.zhiliaoapp.musically".to_string()));
        assert!(!plat.force_stop_calls.contains(&"com.whatsapp".to_string()));
        assert!(!plat.force_stop_calls.contains(&"com.mobile.legends".to_string()));
        assert!(!plat.force_stop_calls.contains(&"zr.darkniusx".to_string()));

        // Clear recorded calls to inspect restore calls cleanly.
        plat.appops_calls.clear();
        plat.bucket_calls.clear();

        // Exit game session -> TikTok restored to allow/active; already.restricted untouched.
        let st_idle = reconcile_with(&cfg_path, &state_path, None, &mut plat);
        assert!(!st_idle.runtime.engaged);
        assert_eq!(st_idle.runtime.restricted_count, 0);
        assert!(plat.appops_calls.contains(&("com.zhiliaoapp.musically".to_string(), "allow".to_string())));
        assert!(plat.bucket_calls.contains(&("com.zhiliaoapp.musically".to_string(), "active".to_string())));
        assert!(!plat.appops_calls.iter().any(|(p, _)| p == "com.already.restricted"));
        assert!(!plat.bucket_calls.iter().any(|(p, _)| p == "com.already.restricted"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn whitelist_toggle_while_engaged_restores_package_immediately() {
        let dir = temp_dir("live_wl");
        let cfg_path = dir.join(FOCUS_CONFIG_FILE);
        let state_path = dir.join(FOCUS_STATE_FILE);

        let mut plat = MockFocusPlatform::new(vec!["com.zhiliaoapp.musically", "com.discord"]);
        let r = handle_cli_with(
            &["set-mode".into(), "manual".into()],
            &cfg_path,
            &state_path,
            None,
            &mut plat,
        );
        assert!(r.ok);
        assert_eq!(r.data["runtime"]["restricted_count"], 2);

        plat.appops_calls.clear();
        let wl = handle_cli_with(
            &["whitelist-toggle".into(), "com.discord".into()],
            &cfg_path,
            &state_path,
            None,
            &mut plat,
        );
        assert!(wl.ok);
        assert_eq!(wl.data["whitelisted"], true);
        assert!(plat.appops_calls.contains(&("com.discord".to_string(), "allow".to_string())));
        let state = load_state(&state_path);
        assert_eq!(state.restricted_count, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidepanel_apply_and_restore_respect_game_session_override() {
        let dir = temp_dir("sidepanel");
        let cfg_path = dir.join(FOCUS_CONFIG_FILE);
        let state_path = dir.join(FOCUS_STATE_FILE);

        let mut plat = MockFocusPlatform::new(vec!["com.zhiliaoapp.musically", "com.mobile.legends"]);
        // Global mode is Off, user toggles Focus Mode ON from Sidepanel during a game.
        let applied = handle_cli_with(
            &["apply".into(), "com.mobile.legends".into()],
            &cfg_path,
            &state_path,
            Some("com.mobile.legends"),
            &mut plat,
        );
        assert!(applied.ok);
        assert_eq!(applied.data["runtime"]["engaged"], true);
        assert_eq!(applied.data["runtime"]["restricted_count"], 1);

        // Game exits -> session override clears and Focus Mode auto-restores.
        let after_exit = reconcile_with(&cfg_path, &state_path, None, &mut plat);
        assert!(!after_exit.runtime.engaged);
        assert_eq!(after_exit.runtime.session_override, None);

        let _ = fs::remove_dir_all(&dir);
    }
}
