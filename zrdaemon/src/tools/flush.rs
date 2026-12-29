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

//! Native RAM flush, kernel VM cache drop, process protection, and whitelist management.

use crate::tools::{
    ToolResponse, api_file_path, load_json_or_default, save_json_atomic, tool_config_path,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

const WHITELIST_FILE: &str = "flush_whitelist.json";
const LAST_FLUSH_FILE: &str = "flush_last.json";
const MANAGER_PACKAGE: &str = "zr.darkniusx";
const ANDROID_USER_STRIDE: u32 = 100_000;
const FIRST_APP_UID: u32 = 10_000;
const MAX_ANDROID_PACKAGE_LEN: usize = 255;
const MEMINFO_PATH: &str = "/proc/meminfo";
const DROP_CACHES_PATH: &str = "/proc/sys/vm/drop_caches";
const COMPACT_MEMORY_PATH: &str = "/proc/sys/vm/compact_memory";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlushMode {
    Safe,
    Aggressive,
    Extreme,
}

impl FlushMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "safe" => Some(Self::Safe),
            "aggressive" => Some(Self::Aggressive),
            "extreme" => Some(Self::Extreme),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Aggressive => "aggressive",
            Self::Extreme => "extreme",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlushWhitelist {
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProtectionContext {
    pub foreground_pkg: Option<String>,
    pub launcher_pkg: Option<String>,
    pub ime_pkg: Option<String>,
    pub whitelist: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemInfo {
    pub total_kb: u64,
    pub available_kb: u64,
}

impl MemInfo {
    pub fn used_kb(self) -> u64 {
        self.total_kb.saturating_sub(self.available_kb)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcEntry {
    pub pid: i32,
    pub uid: u32,
    pub proc_name: String,
    pub oom_adj: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlushResult {
    pub mode: FlushMode,
    pub before_available_kb: u64,
    pub after_available_kb: u64,
    pub reclaimed_kb: u64,
    pub before_available_mb: u64,
    pub after_available_mb: u64,
    pub reclaimed_mb: u64,
    pub mem_total_mb: u64,
    pub killed_processes: usize,
    pub force_stopped_packages: Vec<String>,
    pub skipped_protected: usize,
    pub drop_caches_ok: bool,
    pub compact_memory_ok: bool,
    pub notification_posted: bool,
    pub timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FlushStatus {
    pub mem_total_kb: u64,
    pub mem_available_kb: u64,
    pub mem_used_kb: u64,
    pub mem_total_mb: u64,
    pub mem_available_mb: u64,
    pub mem_used_mb: u64,
    pub whitelist_count: usize,
    pub whitelist: Vec<String>,
    pub last_flush: Option<FlushResult>,
}

/// Strip `:process` suffix so subprocesses inherit the protection of their base package.
fn base_package_name(proc_name: &str) -> &str {
    let trimmed = proc_name.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    trimmed.split(':').next().unwrap_or("")
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= MAX_ANDROID_PACKAGE_LEN
        && pkg.contains('.')
        && !pkg.starts_with('.')
        && !pkg.ends_with('.')
        && !pkg.contains("..")
        && pkg.split('.').all(|seg| {
            !seg.is_empty()
                && seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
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

pub fn is_protected_process(uid: u32, pkg: &str, oom_adj: i32, ctx: &ProtectionContext) -> bool {
    // Secondary Android users offset app UIDs by 100_000, so modulo keeps system UIDs protected per user.
    if (uid % ANDROID_USER_STRIDE) < FIRST_APP_UID {
        return true;
    }
    // Negative oom_adj marks native, system_server, and persistent framework processes.
    if oom_adj < 0 {
        return true;
    }

    let base = base_package_name(pkg);
    if base.is_empty() || base == MANAGER_PACKAGE {
        return true;
    }

    if ctx.foreground_pkg.as_deref().map(base_package_name) == Some(base)
        || ctx.launcher_pkg.as_deref().map(base_package_name) == Some(base)
        || ctx.ime_pkg.as_deref().map(base_package_name) == Some(base)
    {
        return true;
    }

    ctx.whitelist.iter().any(|w| base_package_name(w) == base)
}

pub fn should_kill_in_mode(mode: FlushMode, oom_adj: i32) -> bool {
    match mode {
        FlushMode::Safe => false,
        FlushMode::Aggressive => oom_adj >= 700,
        FlushMode::Extreme => oom_adj >= 200,
    }
}

pub fn parse_meminfo(content: &str) -> Option<MemInfo> {
    let mut total_kb: Option<u64> = None;
    let mut available_kb: Option<u64> = None;
    let mut free_kb: Option<u64> = None;
    let mut buffers_kb: u64 = 0;
    let mut cached_kb: u64 = 0;

    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(val) = rest
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };
        match key.trim() {
            "MemTotal" => total_kb = Some(val),
            "MemAvailable" => available_kb = Some(val),
            "MemFree" => free_kb = Some(val),
            "Buffers" => buffers_kb = val,
            "Cached" => cached_kb = val,
            _ => {}
        }
    }

    let total = total_kb?;
    let available = available_kb.or_else(|| free_kb.map(|f| f.saturating_add(buffers_kb).saturating_add(cached_kb)))?;
    Some(MemInfo {
        total_kb: total,
        available_kb: available.min(total),
    })
}

pub fn parse_proc_status_uid(content: &str) -> Option<u32> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest
                .split_whitespace()
                .filter_map(|s| s.parse::<u32>().ok())
                .min();
        }
    }
    None
}

pub fn parse_proc_cmdline(bytes: &[u8]) -> Option<String> {
    let first = bytes.split(|&b| b == 0).find(|s| !s.is_empty())?;
    let name = String::from_utf8_lossy(first).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

pub fn parse_oom_score_adj(content: &str) -> Option<i32> {
    content.trim().parse::<i32>().ok()
}

fn extract_pkg_from_component(token: &str) -> Option<String> {
    let cleaned = token
        .trim_matches(|c: char| c == '{' || c == '}' || c == ',' || c.is_whitespace());
    let before_slash = cleaned.split('/').next().unwrap_or("");
    let pkg = before_slash.trim_start_matches("ComponentInfo{");
    if is_valid_package_name(pkg) {
        Some(pkg.to_string())
    } else {
        None
    }
}

pub fn parse_foreground_pkg(dumpsys: &str) -> Option<String> {
    let priorities = [
        "topResumedActivity",
        "mResumedActivity",
        "ResumedActivity",
        "mCurrentFocus",
        "mFocusedApp",
    ];
    for key in priorities {
        for line in dumpsys.lines() {
            if !line.contains(key) {
                continue;
            }
            for token in line.split_whitespace() {
                if token.contains('/')
                    && let Some(pkg) = extract_pkg_from_component(token)
                {
                    return Some(pkg);
                }
            }
        }
    }
    None
}

pub fn parse_launcher_pkg(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
            continue;
        }
        for token in trimmed.split_whitespace() {
            if token.contains('/')
                && let Some(pkg) = extract_pkg_from_component(token)
            {
                return Some(pkg);
            }
        }
    }
    None
}

pub fn parse_ime_pkg(output: &str) -> Option<String> {
    let trimmed = output.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return None;
    }
    extract_pkg_from_component(trimmed).or_else(|| {
        if is_valid_package_name(trimmed) {
            Some(trimmed.to_string())
        } else {
            None
        }
    })
}

fn run_cmd_stdout(bin: &str, args: &[&str]) -> Option<String> {
    let output = match Command::new(bin).args(args).output() {
        Ok(out) => out,
        Err(err) if err.kind() == ErrorKind::NotFound && !bin.starts_with('/') => {
            Command::new(format!("/system/bin/{bin}")).args(args).output().ok()?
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
            match Command::new(format!("/system/bin/{bin}")).args(args).status() {
                Ok(st) => st,
                Err(_) => return false,
            }
        }
        Err(_) => return false,
    };
    status.success()
}

fn resolve_protection_context(whitelist: &[String]) -> ProtectionContext {
    let foreground_pkg = run_cmd_stdout("dumpsys", &["activity", "activities"])
        .and_then(|out| parse_foreground_pkg(&out))
        .or_else(|| {
            run_cmd_stdout("dumpsys", &["window"]).and_then(|out| parse_foreground_pkg(&out))
        });

    let launcher_pkg = run_cmd_stdout("cmd", &["shortcut", "get-default-launcher"])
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
        });

    let ime_pkg = run_cmd_stdout("settings", &["get", "secure", "default_input_method"])
        .and_then(|out| parse_ime_pkg(&out));

    ProtectionContext {
        foreground_pkg,
        launcher_pkg,
        ime_pkg,
        whitelist: normalize_packages(whitelist),
    }
}

fn read_live_meminfo() -> MemInfo {
    fs::read_to_string(MEMINFO_PATH)
        .ok()
        .and_then(|raw| parse_meminfo(&raw))
        .unwrap_or_default()
}

fn scan_proc_entries() -> Vec<ProcEntry> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let self_pid = std::process::id();
    let mut procs = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_u32) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        if pid_u32 <= 1 || pid_u32 == self_pid {
            continue;
        }
        let Ok(pid) = i32::try_from(pid_u32) else {
            continue;
        };

        let proc_dir = entry.path();
        let Ok(status_bytes) = fs::read(proc_dir.join("status")) else {
            continue;
        };
        let status = String::from_utf8_lossy(&status_bytes);
        let Some(uid) = parse_proc_status_uid(&status) else {
            continue;
        };
        let Ok(oom_raw) = fs::read_to_string(proc_dir.join("oom_score_adj")) else {
            continue;
        };
        let Some(oom_adj) = parse_oom_score_adj(&oom_raw) else {
            continue;
        };
        let Ok(cmdline) = fs::read(proc_dir.join("cmdline")) else {
            continue;
        };
        let Some(proc_name) = parse_proc_cmdline(&cmdline) else {
            continue;
        };

        procs.push(ProcEntry {
            pid,
            uid,
            proc_name,
            oom_adj,
        });
    }

    procs
}

trait FlushPlatform {
    fn read_meminfo(&self) -> MemInfo;
    fn resolve_context(&self, whitelist: &[String]) -> ProtectionContext;
    fn scan_procs(&self) -> Vec<ProcEntry>;
    fn drop_vm_caches(&mut self) -> (bool, bool);
    fn kill_pid(&mut self, pid: i32) -> bool;
    fn am_kill(&mut self, pkg: &str) -> bool;
    fn am_force_stop(&mut self, pkg: &str) -> bool;
    fn post_notification(&mut self, summary: &str) -> bool;
    fn timestamp(&self) -> String;
}

struct LiveFlushPlatform;

impl FlushPlatform for LiveFlushPlatform {
    fn read_meminfo(&self) -> MemInfo {
        read_live_meminfo()
    }

    fn resolve_context(&self, whitelist: &[String]) -> ProtectionContext {
        resolve_protection_context(whitelist)
    }

    fn scan_procs(&self) -> Vec<ProcEntry> {
        scan_proc_entries()
    }

    fn drop_vm_caches(&mut self) -> (bool, bool) {
        // Flush dirty pages to backing store before asking the kernel to drop page caches.
        unsafe {
            libc::sync();
        }
        let drop_ok = fs::write(DROP_CACHES_PATH, "3").is_ok();
        let compact_ok = fs::write(COMPACT_MEMORY_PATH, "1").is_ok();
        (drop_ok, compact_ok)
    }

    fn kill_pid(&mut self, pid: i32) -> bool {
        if pid <= 1 || pid as u32 == std::process::id() {
            return false;
        }
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) == 0 }
    }

    fn am_kill(&mut self, pkg: &str) -> bool {
        run_cmd_status("am", &["kill", pkg])
    }

    fn am_force_stop(&mut self, pkg: &str) -> bool {
        run_cmd_status("am", &["force-stop", pkg])
    }

    fn post_notification(&mut self, summary: &str) -> bool {
        run_cmd_status(
            "cmd",
            &["notification", "post", "-t", "DarkniusX", "darkniusx_flush", summary],
        )
    }

    fn timestamp(&self) -> String {
        crate::util::timern()
    }
}

fn load_normalized_whitelist(path: &Path) -> FlushWhitelist {
    let mut wl: FlushWhitelist = load_json_or_default(path);
    wl.packages = normalize_packages(&wl.packages);
    wl
}

fn load_last_flush(path: &Path) -> Option<FlushResult> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<FlushResult>(&raw).ok()
}

fn run_flush_with<P: FlushPlatform>(
    mode: FlushMode,
    whitelist_path: &Path,
    last_path: &Path,
    platform: &mut P,
) -> FlushResult {
    let wl = load_normalized_whitelist(whitelist_path);
    let before = platform.read_meminfo();
    let ctx = platform.resolve_context(&wl.packages);

    let mut killed_processes = 0usize;
    let mut skipped_protected = 0usize;
    let mut target_packages = Vec::new();
    let mut seen_targets = HashSet::new();
    // Track any package with a protected or below-threshold process so package-wide am commands skip it.
    let mut blocked_packages = HashSet::new();

    if mode != FlushMode::Safe {
        let procs = platform.scan_procs();
        for proc_entry in procs {
            let base = base_package_name(&proc_entry.proc_name);
            if is_protected_process(proc_entry.uid, &proc_entry.proc_name, proc_entry.oom_adj, &ctx) {
                skipped_protected += 1;
                if !base.is_empty() {
                    blocked_packages.insert(base.to_string());
                }
                continue;
            }
            if !should_kill_in_mode(mode, proc_entry.oom_adj) {
                if !base.is_empty() {
                    blocked_packages.insert(base.to_string());
                }
                continue;
            }
            if platform.kill_pid(proc_entry.pid) {
                killed_processes += 1;
            }
            if is_valid_package_name(base) && seen_targets.insert(base.to_string()) {
                target_packages.push(base.to_string());
            }
        }
    }

    let eligible_packages: Vec<String> = target_packages
        .into_iter()
        .filter(|pkg| !blocked_packages.contains(pkg))
        .collect();

    let mut force_stopped_packages = Vec::new();
    match mode {
        FlushMode::Safe => {}
        FlushMode::Aggressive => {
            for pkg in eligible_packages {
                let _ = platform.am_kill(&pkg);
            }
        }
        FlushMode::Extreme => {
            for pkg in eligible_packages {
                if platform.am_force_stop(&pkg) {
                    force_stopped_packages.push(pkg);
                }
            }
        }
    }

    let (drop_caches_ok, compact_memory_ok) = platform.drop_vm_caches();
    let after = platform.read_meminfo();
    let reclaimed_kb = after.available_kb.saturating_sub(before.available_kb);
    let reclaimed_mb = reclaimed_kb / 1024;

    let summary = format!(
        "RAM flush ({}) finished: reclaimed {} MB, cleared {} processes",
        mode.as_str(),
        reclaimed_mb,
        killed_processes
    );
    let notification_posted = platform.post_notification(&summary);

    let result = FlushResult {
        mode,
        before_available_kb: before.available_kb,
        after_available_kb: after.available_kb,
        reclaimed_kb,
        before_available_mb: before.available_kb / 1024,
        after_available_mb: after.available_kb / 1024,
        reclaimed_mb,
        mem_total_mb: after.total_kb.max(before.total_kb) / 1024,
        killed_processes,
        force_stopped_packages,
        skipped_protected,
        drop_caches_ok,
        compact_memory_ok,
        notification_posted,
        timestamp: platform.timestamp(),
    };

    if let Err(err) = save_json_atomic(last_path, &result) {
        crate::log_warn!(
            "tools::flush",
            "failed to persist last flush summary path={} err={}",
            last_path.display(),
            err
        );
    }

    result
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let wl_path = tool_config_path(WHITELIST_FILE);
    let last_path = api_file_path(LAST_FLUSH_FILE);
    let mut platform = LiveFlushPlatform;
    handle_cli_with(args, &wl_path, &last_path, &mut platform)
}

fn handle_cli_with<P: FlushPlatform>(
    args: &[String],
    whitelist_path: &Path,
    last_path: &Path,
    platform: &mut P,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing flush subcommand; expected: status, run, whitelist-list, whitelist-toggle",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "run <safe|aggressive|extreme>",
                "whitelist-list",
                "whitelist-toggle <pkg>"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let mem = platform.read_meminfo();
            let used_kb = mem.used_kb();
            let wl = load_normalized_whitelist(whitelist_path);
            let last_flush = load_last_flush(last_path);
            let status = FlushStatus {
                mem_total_kb: mem.total_kb,
                mem_available_kb: mem.available_kb,
                mem_used_kb: used_kb,
                mem_total_mb: mem.total_kb / 1024,
                mem_available_mb: mem.available_kb / 1024,
                mem_used_mb: used_kb / 1024,
                whitelist_count: wl.packages.len(),
                whitelist: wl.packages,
                last_flush,
            };
            ToolResponse::ok_serialize(&status)
        }
        "run" => {
            let [_, raw_mode] = args else {
                return ToolResponse::err("usage: run <safe|aggressive|extreme>");
            };
            let Some(mode) = FlushMode::parse(raw_mode) else {
                return ToolResponse::err(
                    "invalid flush mode; expected 'safe', 'aggressive', or 'extreme'",
                );
            };
            let result = run_flush_with(mode, whitelist_path, last_path, platform);
            ToolResponse::ok_serialize(&result)
        }
        "whitelist-list" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: whitelist-list");
            }
            let wl = load_normalized_whitelist(whitelist_path);
            ToolResponse::ok(serde_json::json!({
                "packages": wl.packages,
                "count": wl.packages.len(),
            }))
        }
        "whitelist-toggle" => {
            let [_, pkg] = args else {
                return ToolResponse::err("usage: whitelist-toggle <pkg>");
            };
            let pkg = pkg.trim();
            if !is_valid_package_name(pkg) {
                return ToolResponse::err("invalid package name; expected dotted [A-Za-z0-9._]+");
            }
            let mut wl = load_normalized_whitelist(whitelist_path);
            let before_len = wl.packages.len();
            wl.packages.retain(|p| p != pkg);
            let whitelisted = wl.packages.len() == before_len;
            if whitelisted {
                wl.packages.push(pkg.to_string());
            }
            if let Err(err) = save_json_atomic(whitelist_path, &wl) {
                return ToolResponse::err(format!("failed to save flush whitelist: {err}"));
            }
            ToolResponse::ok(serde_json::json!({
                "package": pkg,
                "whitelisted": whitelisted,
                "packages": wl.packages,
                "count": wl.packages.len(),
            }))
        }
        other => ToolResponse::err(format!("unknown flush subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_flush_test_{name}"));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    struct MockFlushPlatform {
        mem_reads: Vec<MemInfo>,
        mem_idx: usize,
        ctx: ProtectionContext,
        procs: Vec<ProcEntry>,
        killed_pids: Vec<i32>,
        am_killed_packages: Vec<String>,
        force_stopped: Vec<String>,
        notifications: Vec<String>,
    }

    impl MockFlushPlatform {
        fn new(before: MemInfo, after: MemInfo, ctx: ProtectionContext, procs: Vec<ProcEntry>) -> Self {
            Self {
                mem_reads: vec![before, after],
                mem_idx: 0,
                ctx,
                procs,
                killed_pids: Vec::new(),
                am_killed_packages: Vec::new(),
                force_stopped: Vec::new(),
                notifications: Vec::new(),
            }
        }
    }

    impl FlushPlatform for MockFlushPlatform {
        fn read_meminfo(&self) -> MemInfo {
            let idx = if self.killed_pids.is_empty()
                && self.am_killed_packages.is_empty()
                && self.mem_idx == 0
            {
                0
            } else {
                self.mem_reads.len().saturating_sub(1)
            };
            self.mem_reads[idx]
        }

        fn resolve_context(&self, whitelist: &[String]) -> ProtectionContext {
            let mut ctx = self.ctx.clone();
            ctx.whitelist = normalize_packages(whitelist);
            ctx
        }

        fn scan_procs(&self) -> Vec<ProcEntry> {
            self.procs.clone()
        }

        fn drop_vm_caches(&mut self) -> (bool, bool) {
            self.mem_idx = 1;
            (true, true)
        }

        fn kill_pid(&mut self, pid: i32) -> bool {
            self.killed_pids.push(pid);
            true
        }

        fn am_kill(&mut self, pkg: &str) -> bool {
            self.am_killed_packages.push(pkg.to_string());
            true
        }

        fn am_force_stop(&mut self, pkg: &str) -> bool {
            self.force_stopped.push(pkg.to_string());
            true
        }

        fn post_notification(&mut self, summary: &str) -> bool {
            self.notifications.push(summary.to_string());
            true
        }

        fn timestamp(&self) -> String {
            "2026-12-17 07:00:00.000".to_string()
        }
    }

    #[test]
    fn protects_system_uid_manager_foreground_launcher_ime_and_whitelist() {
        let ctx = ProtectionContext {
            foreground_pkg: Some("com.game.active".into()),
            launcher_pkg: Some("com.android.launcher3".into()),
            ime_pkg: Some("com.google.android.inputmethod.latin".into()),
            whitelist: vec!["com.whatsapp".into()],
        };
        assert!(is_protected_process(1000, "android.process.acore", 0, &ctx));
        assert!(is_protected_process(10200, "zr.darkniusx", 900, &ctx));
        assert!(is_protected_process(10201, "com.game.active", 0, &ctx));
        assert!(is_protected_process(10202, "com.android.launcher3", 200, &ctx));
        assert!(is_protected_process(10203, "com.google.android.inputmethod.latin", 200, &ctx));
        assert!(is_protected_process(10204, "com.whatsapp", 900, &ctx));
        assert!(!is_protected_process(10205, "com.example.cached", 900, &ctx));
    }

    #[test]
    fn safe_mode_never_marks_processes_for_kill() {
        assert!(!should_kill_in_mode(FlushMode::Safe, 900));
        assert!(should_kill_in_mode(FlushMode::Aggressive, 900));
        assert!(!should_kill_in_mode(FlushMode::Aggressive, 100));
        assert!(should_kill_in_mode(FlushMode::Extreme, 200));
    }

    #[test]
    fn protects_subprocesses_multiuser_system_uids_and_negative_oom_adj() {
        let ctx = ProtectionContext {
            foreground_pkg: Some("com.game.active".into()),
            launcher_pkg: Some("com.android.launcher3".into()),
            ime_pkg: Some("com.google.android.inputmethod.latin".into()),
            whitelist: vec!["com.whatsapp".into()],
        };
        assert!(is_protected_process(10200, "zr.darkniusx:service", 900, &ctx));
        assert!(is_protected_process(10201, "com.game.active:remote", 700, &ctx));
        assert!(is_protected_process(10204, "com.whatsapp:push", 900, &ctx));
        assert!(is_protected_process(101000, "com.android.systemui", 0, &ctx));
        assert!(is_protected_process(109999, "com.android.shell", 900, &ctx));
        assert!(is_protected_process(10205, "com.vendor.persistent", -800, &ctx));
        assert!(!is_protected_process(110205, "com.example.workapp", 900, &ctx));
        assert!(!should_kill_in_mode(FlushMode::Extreme, 100));
    }

    #[test]
    fn parses_proc_meminfo_status_cmdline_and_oom_adj() {
        let meminfo = "\
MemTotal:       12288000 kB
MemFree:         1024000 kB
MemAvailable:    4096000 kB
Buffers:          100000 kB
";
        let parsed = parse_meminfo(meminfo).unwrap();
        assert_eq!(parsed.total_kb, 12_288_000);
        assert_eq!(parsed.available_kb, 4_096_000);

        let status = "Name:\tcom.example.app\nUmask:\t0077\nState:\tS (sleeping)\nUid:\t10245\t10245\t10245\t10245\n";
        assert_eq!(parse_proc_status_uid(status), Some(10245));

        assert_eq!(
            parse_proc_cmdline(b"com.example.app:remote\0--arg\0"),
            Some("com.example.app:remote".to_string())
        );
        assert_eq!(parse_proc_cmdline(b""), None);
        assert_eq!(parse_oom_score_adj("  900\n"), Some(900));
        assert_eq!(parse_oom_score_adj("-1000\n"), Some(-1000));
    }

    #[test]
    fn parses_android_protection_context_outputs() {
        let dumpsys = "\
  mFocusedApp=ActivityRecord{123 u0 com.game.active/.MainActivity t45}
  topResumedActivity=ActivityRecord{456 u0 com.game.top/.GameActivity t46}
";
        assert_eq!(parse_foreground_pkg(dumpsys).as_deref(), Some("com.game.top"));

        let window_dumpsys = "  mCurrentFocus=Window{789 u0 com.whatsapp/com.whatsapp.HomeActivity}\n";
        assert_eq!(
            parse_foreground_pkg(window_dumpsys).as_deref(),
            Some("com.whatsapp")
        );

        let resolve_home = "priority=0 preferredOrder=0 match=0x108000\ncom.android.launcher3/.Launcher\n";
        assert_eq!(
            parse_launcher_pkg(resolve_home).as_deref(),
            Some("com.android.launcher3")
        );

        let shortcut_home = "Launcher: ComponentInfo{com.teslacoilsw.launcher/com.teslacoilsw.launcher.NovaLauncher}\n";
        assert_eq!(
            parse_launcher_pkg(shortcut_home).as_deref(),
            Some("com.teslacoilsw.launcher")
        );

        let ime = "com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME\n";
        assert_eq!(
            parse_ime_pkg(ime).as_deref(),
            Some("com.google.android.inputmethod.latin")
        );
    }

    #[test]
    fn whitelist_toggle_persists_and_validates_package_names() {
        let dir = temp_dir("whitelist");
        let wl_path = dir.join("flush_whitelist.json");
        let last_path = dir.join("flush_last.json");
        let mut mock = MockFlushPlatform::new(
            MemInfo { total_kb: 8_388_608, available_kb: 4_194_304 },
            MemInfo { total_kb: 8_388_608, available_kb: 4_194_304 },
            ProtectionContext::default(),
            Vec::new(),
        );

        let add = handle_cli_with(
            &["whitelist-toggle".into(), "com.whatsapp".into()],
            &wl_path,
            &last_path,
            &mut mock,
        );
        assert!(add.ok);
        assert_eq!(add.data["whitelisted"], true);
        assert_eq!(add.data["packages"], serde_json::json!(["com.whatsapp"]));

        let list = handle_cli_with(&["whitelist-list".into()], &wl_path, &last_path, &mut mock);
        assert!(list.ok);
        assert_eq!(list.data["count"], 1);
        assert_eq!(list.data["packages"], serde_json::json!(["com.whatsapp"]));

        let rm = handle_cli_with(
            &["whitelist-toggle".into(), "com.whatsapp".into()],
            &wl_path,
            &last_path,
            &mut mock,
        );
        assert!(rm.ok);
        assert_eq!(rm.data["whitelisted"], false);
        assert_eq!(rm.data["packages"], serde_json::json!([]));

        for bad in ["", "singleword", ".leading.dot", "trailing.dot.", "a..b", "com.bad;rm", "com.bad space"] {
            let resp = handle_cli_with(
                &["whitelist-toggle".into(), bad.into()],
                &wl_path,
                &last_path,
                &mut mock,
            );
            assert!(!resp.ok, "expected rejection for {bad:?}");
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn flush_modes_respect_protection_and_persist_last_summary() {
        let dir = temp_dir("modes");
        let wl_path = dir.join("flush_whitelist.json");
        let last_path = dir.join("flush_last.json");

        save_json_atomic(
            &wl_path,
            &FlushWhitelist {
                packages: vec!["com.whatsapp".into()],
            },
        )
        .unwrap();

        let sample_procs = vec![
            ProcEntry { pid: 100, uid: 1000, proc_name: "system_server".into(), oom_adj: -900 },
            ProcEntry { pid: 101, uid: 10200, proc_name: "zr.darkniusx:service".into(), oom_adj: 900 },
            ProcEntry { pid: 102, uid: 10201, proc_name: "com.game.active".into(), oom_adj: 0 },
            ProcEntry { pid: 103, uid: 10202, proc_name: "com.android.launcher3".into(), oom_adj: 600 },
            ProcEntry { pid: 104, uid: 10203, proc_name: "com.google.android.inputmethod.latin".into(), oom_adj: 200 },
            ProcEntry { pid: 105, uid: 10204, proc_name: "com.whatsapp:push".into(), oom_adj: 900 },
            ProcEntry { pid: 106, uid: 10205, proc_name: "com.example.cached".into(), oom_adj: 900 },
            ProcEntry { pid: 107, uid: 10206, proc_name: "com.example.perceptible".into(), oom_adj: 200 },
            ProcEntry { pid: 108, uid: 10207, proc_name: "com.example.visible".into(), oom_adj: 100 },
        ];
        let ctx = ProtectionContext {
            foreground_pkg: Some("com.game.active".into()),
            launcher_pkg: Some("com.android.launcher3".into()),
            ime_pkg: Some("com.google.android.inputmethod.latin".into()),
            whitelist: Vec::new(),
        };
        let before = MemInfo { total_kb: 8_388_608, available_kb: 2_097_152 };
        let after = MemInfo { total_kb: 8_388_608, available_kb: 3_145_728 };

        let mut safe_mock = MockFlushPlatform::new(before, after, ctx.clone(), sample_procs.clone());
        let safe_resp = handle_cli_with(
            &["run".into(), "safe".into()],
            &wl_path,
            &last_path,
            &mut safe_mock,
        );
        assert!(safe_resp.ok);
        assert!(safe_mock.killed_pids.is_empty());
        assert!(safe_mock.am_killed_packages.is_empty());
        assert!(safe_mock.force_stopped.is_empty());

        let mut agg_mock = MockFlushPlatform::new(before, after, ctx.clone(), sample_procs.clone());
        let agg_resp = handle_cli_with(
            &["run".into(), "aggressive".into()],
            &wl_path,
            &last_path,
            &mut agg_mock,
        );
        assert!(agg_resp.ok);
        assert_eq!(agg_mock.killed_pids, vec![106]);
        assert_eq!(agg_mock.am_killed_packages, vec!["com.example.cached"]);
        assert!(agg_mock.force_stopped.is_empty());

        let mut ext_mock = MockFlushPlatform::new(before, after, ctx, sample_procs);
        let ext_resp = handle_cli_with(
            &["run".into(), "extreme".into()],
            &wl_path,
            &last_path,
            &mut ext_mock,
        );
        assert!(ext_resp.ok);
        assert_eq!(ext_mock.killed_pids, vec![106, 107]);
        assert!(ext_mock.am_killed_packages.is_empty());
        assert_eq!(
            ext_mock.force_stopped,
            vec!["com.example.cached", "com.example.perceptible"]
        );
        assert_eq!(ext_resp.data["reclaimed_mb"], 1024);

        let status = handle_cli_with(&["status".into()], &wl_path, &last_path, &mut ext_mock);
        assert!(status.ok);
        assert_eq!(status.data["whitelist_count"], 1);
        assert_eq!(status.data["last_flush"]["mode"], "extreme");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn skips_am_package_actions_when_any_subprocess_is_protected_or_below_threshold() {
        let dir = temp_dir("mixed_subprocs");
        let wl_path = dir.join("flush_whitelist.json");
        let last_path = dir.join("flush_last.json");

        let procs = vec![
            ProcEntry { pid: 201, uid: 10210, proc_name: "com.example.hybrid".into(), oom_adj: 100 },
            ProcEntry { pid: 202, uid: 10210, proc_name: "com.example.hybrid:cached".into(), oom_adj: 900 },
            ProcEntry { pid: 203, uid: 10211, proc_name: "com.example.mixed:native".into(), oom_adj: -800 },
            ProcEntry { pid: 204, uid: 10211, proc_name: "com.example.mixed:worker".into(), oom_adj: 900 },
            ProcEntry { pid: 205, uid: 10212, proc_name: "com.example.pure".into(), oom_adj: 900 },
            ProcEntry { pid: 206, uid: 10212, proc_name: "com.example.pure:bg".into(), oom_adj: 950 },
        ];
        let before = MemInfo { total_kb: 8_388_608, available_kb: 2_097_152 };
        let after = MemInfo { total_kb: 8_388_608, available_kb: 2_621_440 };

        let mut agg_mock = MockFlushPlatform::new(before, after, ProtectionContext::default(), procs.clone());
        let agg_resp = handle_cli_with(
            &["run".into(), "aggressive".into()],
            &wl_path,
            &last_path,
            &mut agg_mock,
        );
        assert!(agg_resp.ok);
        assert_eq!(agg_mock.killed_pids, vec![202, 204, 205, 206]);
        assert_eq!(agg_mock.am_killed_packages, vec!["com.example.pure"]);
        assert!(agg_mock.force_stopped.is_empty());

        let mut ext_mock = MockFlushPlatform::new(before, after, ProtectionContext::default(), procs);
        let ext_resp = handle_cli_with(
            &["run".into(), "extreme".into()],
            &wl_path,
            &last_path,
            &mut ext_mock,
        );
        assert!(ext_resp.ok);
        assert_eq!(ext_mock.killed_pids, vec![202, 204, 205, 206]);
        assert_eq!(ext_mock.force_stopped, vec!["com.example.pure"]);
        assert_eq!(ext_resp.data["force_stopped_packages"], serde_json::json!(["com.example.pure"]));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dispatcher_routes_flush_help_and_rejects_bad_mode() {
        let help = crate::tools::execute_tool_command(&["flush".into(), "--help".into()]);
        assert!(help.ok);
        assert!(help.data["subcommands"].is_array());

        let bad = crate::tools::execute_tool_command(&["flush".into(), "run".into(), "turbo".into()]);
        assert!(!bad.ok);
    }
}
