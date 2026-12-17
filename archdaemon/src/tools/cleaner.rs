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

//! Symlink-safe application cache cleaner and native interval scheduler.

use crate::tools::{
    ToolResponse, api_file_path, load_json_or_default, notify_config_reload, save_json_atomic,
    tool_config_path, wait_reload_timeout,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CONFIG_FILE: &str = "cleaner.json";
const LAST_RUN_FILE: &str = "cleaner_last.json";
const MAX_INTERVAL_MINUTES: u64 = 43_200;
const SCHEDULER_TICK_SECS: u64 = 60;
const MAX_ANDROID_PACKAGE_LEN: usize = 255;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanStats {
    pub files_removed: u64,
    pub bytes_reclaimed: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanerConfig {
    pub interval_minutes: u64,
    pub excluded_packages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanerLastRun {
    pub timestamp: String,
    pub files_removed: u64,
    pub bytes_reclaimed: u64,
    pub trigger: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CleanerStatus {
    pub interval_minutes: u64,
    pub enabled: bool,
    pub excluded_packages: Vec<String>,
    pub last_run: Option<CleanerLastRun>,
}

struct CacheRoots<'a> {
    data_data: &'a Path,
    user_de: &'a Path,
    sdcard_data: &'a Path,
}

impl CacheRoots<'static> {
    fn android_live() -> Self {
        Self {
            data_data: Path::new("/data/data"),
            user_de: Path::new("/data/user_de"),
            sdcard_data: Path::new("/sdcard/Android/data"),
        }
    }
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

fn load_normalized_config(path: &Path) -> CleanerConfig {
    let mut cfg: CleanerConfig = load_json_or_default(path);
    if cfg.interval_minutes > MAX_INTERVAL_MINUTES {
        cfg.interval_minutes = MAX_INTERVAL_MINUTES;
    }
    cfg.excluded_packages = normalize_packages(&cfg.excluded_packages);
    cfg
}

fn load_last_run(path: &Path) -> Option<CleanerLastRun> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<CleanerLastRun>(&raw).ok()
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| {
            let ft = meta.file_type();
            !ft.is_symlink() && ft.is_dir()
        })
        .unwrap_or(false)
}

fn real_child_dirs(parent: &Path) -> Vec<(String, PathBuf)> {
    if !is_real_dir(parent) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if is_real_dir(&path) {
            let name = entry.file_name().to_string_lossy().into_owned();
            dirs.push((name, path));
        }
    }
    dirs
}

/// Remove regular files and emptied subdirectories under `root` without ever
/// following symlinks or deleting `root` itself.
pub fn clean_directory_no_symlink(root: &Path) -> CleanStats {
    if !is_real_dir(root) {
        return CleanStats::default();
    }
    clean_dir_contents(root, false)
}

fn clean_dir_contents(dir: &Path, remove_self: bool) -> CleanStats {
    let Ok(entries) = fs::read_dir(dir) else {
        return CleanStats::default();
    };

    let mut stats = CleanStats::default();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let ft = meta.file_type();
        // Never follow or alter symlinks; an app cache symlink can point into private data or system dirs.
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            let sub = clean_dir_contents(&path, true);
            stats.files_removed += sub.files_removed;
            stats.bytes_reclaimed += sub.bytes_reclaimed;
        } else if ft.is_file() {
            let len = meta.len();
            if fs::remove_file(&path).is_ok() {
                stats.files_removed += 1;
                stats.bytes_reclaimed += len;
            }
        }
    }

    if remove_self {
        // Only remove emptied subdirectories; skipped symlinks stay intact and prevent removal.
        let _ = fs::remove_dir(dir);
    }

    stats
}

fn collect_app_cache_dirs(roots: &CacheRoots<'_>, excluded: &HashSet<String>) -> Vec<PathBuf> {
    let mut targets = Vec::new();

    for (pkg, pkg_dir) in real_child_dirs(roots.data_data) {
        if excluded.contains(&pkg) {
            continue;
        }
        for sub in ["cache", "code_cache"] {
            let candidate = pkg_dir.join(sub);
            if is_real_dir(&candidate) {
                targets.push(candidate);
            }
        }
    }

    for (_, user_dir) in real_child_dirs(roots.user_de) {
        for (pkg, pkg_dir) in real_child_dirs(&user_dir) {
            if excluded.contains(&pkg) {
                continue;
            }
            let candidate = pkg_dir.join("cache");
            if is_real_dir(&candidate) {
                targets.push(candidate);
            }
        }
    }

    for (pkg, pkg_dir) in real_child_dirs(roots.sdcard_data) {
        if excluded.contains(&pkg) {
            continue;
        }
        let candidate = pkg_dir.join("cache");
        if is_real_dir(&candidate) {
            targets.push(candidate);
        }
    }

    targets
}

fn run_clean_with(
    config_path: &Path,
    last_path: &Path,
    roots: &CacheRoots<'_>,
    trigger: &str,
) -> CleanerLastRun {
    let cfg = load_normalized_config(config_path);
    let excluded: HashSet<String> = cfg.excluded_packages.into_iter().collect();
    let targets = collect_app_cache_dirs(roots, &excluded);

    let mut total = CleanStats::default();
    for dir in targets {
        let stats = clean_directory_no_symlink(&dir);
        total.files_removed += stats.files_removed;
        total.bytes_reclaimed += stats.bytes_reclaimed;
    }

    let summary = CleanerLastRun {
        timestamp: crate::util::timern(),
        files_removed: total.files_removed,
        bytes_reclaimed: total.bytes_reclaimed,
        trigger: trigger.to_string(),
    };

    if let Err(err) = save_json_atomic(last_path, &summary) {
        crate::log_warn!(
            "tools::cleaner",
            "failed to persist last clean summary path={} err={}",
            last_path.display(),
            err
        );
    }

    summary
}

#[derive(Debug, Default)]
struct SchedulerState {
    next_run: Option<Instant>,
    last_interval_mins: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SchedulerAction {
    RunNow,
    Sleep(Duration),
}

impl SchedulerState {
    fn step(&mut self, interval_minutes: u64, now: Instant, reloaded: bool) -> SchedulerAction {
        if reloaded {
            self.next_run = None;
        }

        if interval_minutes == 0 {
            self.next_run = None;
            self.last_interval_mins = Some(0);
            return SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS));
        }

        let interval = Duration::from_secs(interval_minutes.saturating_mul(60));
        if self.last_interval_mins != Some(interval_minutes) || self.next_run.is_none() {
            self.last_interval_mins = Some(interval_minutes);
            self.next_run = Some(now + interval);
        }

        let target = self.next_run.unwrap_or(now);
        if now >= target {
            self.next_run = Some(now + interval);
            return SchedulerAction::RunNow;
        }

        let remaining = target.saturating_duration_since(now);
        SchedulerAction::Sleep(remaining.min(Duration::from_secs(SCHEDULER_TICK_SECS)))
    }
}

fn run_scheduler_loop_with<FRun>(
    reload_flag: &Arc<AtomicBool>,
    stop_flag: &AtomicBool,
    config_path: &Path,
    tick_cap: Duration,
    mut run_fn: FRun,
) where
    FRun: FnMut(),
{
    let mut state = SchedulerState::default();
    let mut reloaded = false;

    while !stop_flag.load(Ordering::Acquire) {
        let cfg = load_normalized_config(config_path);
        match state.step(cfg.interval_minutes, Instant::now(), reloaded) {
            SchedulerAction::RunNow => {
                reloaded = false;
                run_fn();
            }
            SchedulerAction::Sleep(dur) => {
                let wait_dur = dur.min(tick_cap);
                reloaded = wait_reload_timeout(reload_flag, wait_dur);
            }
        }
    }
}

pub fn spawn_scheduler_thread(reload_flag: Arc<AtomicBool>) {
    let builder = std::thread::Builder::new().name("darkniusx-cleaner".to_string());
    let res = builder.spawn(move || {
        let config_path = tool_config_path(CONFIG_FILE);
        let last_path = api_file_path(LAST_RUN_FILE);
        let roots = CacheRoots::android_live();
        let never_stop = AtomicBool::new(false);

        crate::log_info!("tools::cleaner", "cache cleaner scheduler thread started");
        run_scheduler_loop_with(
            &reload_flag,
            &never_stop,
            &config_path,
            Duration::from_secs(SCHEDULER_TICK_SECS),
            || {
                let summary = run_clean_with(&config_path, &last_path, &roots, "scheduled");
                crate::log_info!(
                    "tools::cleaner",
                    "scheduled clean completed files={} bytes={}",
                    summary.files_removed,
                    summary.bytes_reclaimed
                );
            },
        );
    });

    if let Err(err) = res {
        crate::log_warn!("tools::cleaner", "failed to spawn cleaner scheduler err={err}");
    }
}

fn build_status(config_path: &Path, last_path: &Path) -> CleanerStatus {
    let cfg = load_normalized_config(config_path);
    CleanerStatus {
        interval_minutes: cfg.interval_minutes,
        enabled: cfg.interval_minutes > 0,
        excluded_packages: cfg.excluded_packages,
        last_run: load_last_run(last_path),
    }
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let config_path = tool_config_path(CONFIG_FILE);
    let last_path = api_file_path(LAST_RUN_FILE);
    let roots = CacheRoots::android_live();
    handle_cli_with(args, &config_path, &last_path, &roots)
}

fn handle_cli_with(
    args: &[String],
    config_path: &Path,
    last_path: &Path,
    roots: &CacheRoots<'_>,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing cleaner subcommand; expected: status, run, set-schedule, exclude-toggle",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "run",
                "set-schedule <minutes>",
                "exclude-toggle <pkg>"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            ToolResponse::ok_serialize(&build_status(config_path, last_path))
        }
        "run" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: run");
            }
            let summary = run_clean_with(config_path, last_path, roots, "manual");
            ToolResponse::ok_serialize(&summary)
        }
        "set-schedule" => {
            let [_, raw_minutes] = args else {
                return ToolResponse::err("usage: set-schedule <minutes>");
            };
            let Ok(minutes) = raw_minutes.trim().parse::<u64>() else {
                return ToolResponse::err(format!(
                    "invalid schedule interval; expected integer 0..={MAX_INTERVAL_MINUTES}"
                ));
            };
            if minutes > MAX_INTERVAL_MINUTES {
                return ToolResponse::err(format!(
                    "schedule interval exceeds maximum {MAX_INTERVAL_MINUTES} minutes"
                ));
            }
            let mut cfg = load_normalized_config(config_path);
            cfg.interval_minutes = minutes;
            if let Err(err) = save_json_atomic(config_path, &cfg) {
                return ToolResponse::err(format!("failed to save cleaner config: {err}"));
            }
            notify_config_reload();
            ToolResponse::ok_serialize(&build_status(config_path, last_path))
        }
        "exclude-toggle" => {
            let [_, pkg] = args else {
                return ToolResponse::err("usage: exclude-toggle <pkg>");
            };
            let pkg = pkg.trim();
            if !is_valid_package_name(pkg) {
                return ToolResponse::err("invalid package name; expected dotted [A-Za-z0-9._]+");
            }
            let mut cfg = load_normalized_config(config_path);
            let before_len = cfg.excluded_packages.len();
            cfg.excluded_packages.retain(|p| p != pkg);
            if cfg.excluded_packages.len() == before_len {
                cfg.excluded_packages.push(pkg.to_string());
            }
            if let Err(err) = save_json_atomic(config_path, &cfg) {
                return ToolResponse::err(format!("failed to save cleaner config: {err}"));
            }
            notify_config_reload();
            ToolResponse::ok_serialize(&build_status(config_path, last_path))
        }
        other => ToolResponse::err(format!("unknown cleaner subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_cleaner_test_{name}"));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn clean_directory_deletes_files_but_never_follows_symlinks() {
        let base = std::env::temp_dir().join("dx_cleaner_symlink_test");
        let _ = fs::remove_dir_all(&base);
        let cache_dir = base.join("cache");
        let victim_dir = base.join("victim");
        fs::create_dir_all(&cache_dir).unwrap();
        fs::create_dir_all(&victim_dir).unwrap();

        fs::write(cache_dir.join("junk.bin"), vec![0u8; 1024]).unwrap();
        let victim_file = victim_dir.join("keep.txt");
        fs::write(&victim_file, b"important").unwrap();
        symlink(&victim_dir, cache_dir.join("escape_link")).unwrap();

        let stats = clean_directory_no_symlink(&cache_dir);
        assert!(stats.bytes_reclaimed >= 1024);
        assert!(!cache_dir.join("junk.bin").exists());
        assert!(victim_file.exists(), "symlink target must never be deleted");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn clean_directory_ignores_symlink_root_and_non_directories() {
        let base = temp_dir("symlink_root");
        let real_dir = base.join("real");
        fs::create_dir_all(&real_dir).unwrap();
        let real_file = real_dir.join("stay.bin");
        fs::write(&real_file, vec![1u8; 512]).unwrap();

        let root_link = base.join("link_root");
        symlink(&real_dir, &root_link).unwrap();

        let link_stats = clean_directory_no_symlink(&root_link);
        assert_eq!(link_stats, CleanStats::default());
        assert!(real_file.exists(), "symlinked root target must stay intact");

        let file_stats = clean_directory_no_symlink(&real_file);
        assert_eq!(file_stats, CleanStats::default());
        assert!(real_file.exists());

        let missing_stats = clean_directory_no_symlink(&base.join("does_not_exist"));
        assert_eq!(missing_stats, CleanStats::default());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn clean_directory_removes_nested_subdirs_and_preserves_root() {
        let base = temp_dir("nested");
        let cache_dir = base.join("cache");
        let sub_a = cache_dir.join("shaders/v1");
        let sub_b = cache_dir.join("images");
        let outside = base.join("outside");
        fs::create_dir_all(&sub_a).unwrap();
        fs::create_dir_all(&sub_b).unwrap();
        fs::create_dir_all(&outside).unwrap();

        fs::write(sub_a.join("a.bin"), vec![0u8; 300]).unwrap();
        fs::write(sub_b.join("b.bin"), vec![0u8; 700]).unwrap();
        let outside_file = outside.join("secret.db");
        fs::write(&outside_file, b"keep").unwrap();
        symlink(&outside_file, sub_b.join("file_link")).unwrap();

        let stats = clean_directory_no_symlink(&cache_dir);
        assert_eq!(stats.files_removed, 2);
        assert_eq!(stats.bytes_reclaimed, 1000);
        assert!(cache_dir.exists(), "root cache dir must remain");
        assert!(
            !cache_dir.join("shaders").exists(),
            "empty nested subdirs should be removed"
        );
        assert!(outside_file.exists(), "file symlink target must never be deleted");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn collect_app_cache_dirs_scans_android_paths_respects_exclusions_and_skips_symlinks() {
        let base = temp_dir("collect_dirs");
        let data_data = base.join("data/data");
        let user_de = base.join("data/user_de");
        let sdcard_data = base.join("sdcard/Android/data");

        fs::create_dir_all(data_data.join("com.app.one/cache")).unwrap();
        fs::create_dir_all(data_data.join("com.app.one/code_cache")).unwrap();
        fs::create_dir_all(data_data.join("com.app.excluded/cache")).unwrap();
        fs::create_dir_all(user_de.join("0/com.app.two/cache")).unwrap();
        fs::create_dir_all(sdcard_data.join("com.app.three/cache")).unwrap();

        let victim = base.join("victim");
        fs::create_dir_all(&victim).unwrap();
        symlink(&victim, data_data.join("com.app.sympkg")).unwrap();
        fs::create_dir_all(data_data.join("com.app.symcache")).unwrap();
        symlink(&victim, data_data.join("com.app.symcache/cache")).unwrap();

        let roots = CacheRoots {
            data_data: &data_data,
            user_de: &user_de,
            sdcard_data: &sdcard_data,
        };
        let mut excluded = HashSet::new();
        excluded.insert("com.app.excluded".to_string());

        let dirs = collect_app_cache_dirs(&roots, &excluded);
        assert!(dirs.contains(&data_data.join("com.app.one/cache")));
        assert!(dirs.contains(&data_data.join("com.app.one/code_cache")));
        assert!(dirs.contains(&user_de.join("0/com.app.two/cache")));
        assert!(dirs.contains(&sdcard_data.join("com.app.three/cache")));
        assert!(!dirs.contains(&data_data.join("com.app.excluded/cache")));
        assert!(!dirs.iter().any(|p| p.to_string_lossy().contains("sympkg")));
        assert!(!dirs.iter().any(|p| p.to_string_lossy().contains("symcache")));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn schedule_config_validation_and_corrupt_fallback() {
        let base = temp_dir("config_validation");
        fs::create_dir_all(&base).unwrap();
        let config_path = base.join("cleaner.json");
        let last_path = base.join("cleaner_last.json");
        let roots = CacheRoots {
            data_data: &base.join("data"),
            user_de: &base.join("user_de"),
            sdcard_data: &base.join("sdcard"),
        };

        fs::write(&config_path, "{corrupt json").unwrap();
        let cfg = load_normalized_config(&config_path);
        assert_eq!(cfg.interval_minutes, 0);
        assert!(cfg.excluded_packages.is_empty());

        fs::write(&config_path, r#"{"interval_minutes": 9999999}"#).unwrap();
        let clamped = load_normalized_config(&config_path);
        assert_eq!(clamped.interval_minutes, MAX_INTERVAL_MINUTES);

        for bad in ["-10", "abc", "999999"] {
            let resp = handle_cli_with(
                &["set-schedule".into(), bad.into()],
                &config_path,
                &last_path,
                &roots,
            );
            assert!(!resp.ok, "expected failure for {bad}");
        }

        let missing_arg =
            handle_cli_with(&["set-schedule".into()], &config_path, &last_path, &roots);
        assert!(!missing_arg.ok);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cli_set_schedule_run_and_status_roundtrip() {
        let base = temp_dir("cli_roundtrip");
        let config_path = base.join("tools/cleaner.json");
        let last_path = base.join("api/cleaner_last.json");
        let data_data = base.join("data/data");
        let user_de = base.join("data/user_de");
        let sdcard_data = base.join("sdcard/Android/data");
        fs::create_dir_all(data_data.join("com.example.game/cache")).unwrap();
        fs::write(data_data.join("com.example.game/cache/tmp.dat"), vec![0u8; 2048]).unwrap();

        let roots = CacheRoots {
            data_data: &data_data,
            user_de: &user_de,
            sdcard_data: &sdcard_data,
        };

        let sched = handle_cli_with(
            &["set-schedule".into(), "180".into()],
            &config_path,
            &last_path,
            &roots,
        );
        assert!(sched.ok);
        assert_eq!(sched.data["interval_minutes"], 180);
        assert_eq!(sched.data["enabled"], true);

        let run = handle_cli_with(&["run".into()], &config_path, &last_path, &roots);
        assert!(run.ok);
        assert_eq!(run.data["files_removed"], 1);
        assert_eq!(run.data["bytes_reclaimed"], 2048);
        assert_eq!(run.data["trigger"], "manual");
        assert!(last_path.exists());

        let status = handle_cli_with(&["status".into()], &config_path, &last_path, &roots);
        assert!(status.ok);
        assert_eq!(status.data["interval_minutes"], 180);
        assert_eq!(status.data["enabled"], true);
        assert_eq!(status.data["last_run"]["files_removed"], 1);
        assert_eq!(status.data["last_run"]["bytes_reclaimed"], 2048);
        assert_eq!(status.data["last_run"]["trigger"], "manual");

        let disable = handle_cli_with(
            &["set-schedule".into(), "0".into()],
            &config_path,
            &last_path,
            &roots,
        );
        assert!(disable.ok);
        assert_eq!(disable.data["interval_minutes"], 0);
        assert_eq!(disable.data["enabled"], false);

        let help_resp = crate::tools::execute_tool_command(&["cleaner".into(), "--help".into()]);
        assert!(help_resp.ok);
        assert!(help_resp.data["subcommands"].is_array());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scheduler_state_machine_handles_reload_and_due_runs() {
        let mut state = SchedulerState::default();
        let t0 = Instant::now();

        assert_eq!(
            state.step(0, t0, false),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );

        let t1 = t0 + Duration::from_secs(10);
        assert_eq!(
            state.step(60, t1, true),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );

        let t_due = t1 + Duration::from_secs(60 * 60);
        assert_eq!(state.step(60, t_due, false), SchedulerAction::RunNow);

        // A config reload resets the deadline immediately rather than waiting for the old schedule.
        let t_reload = t_due + Duration::from_secs(30);
        assert_eq!(
            state.step(120, t_reload, true),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );
        assert_eq!(
            state.step(120, t_reload + Duration::from_secs(60 * 60), false),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );
        assert_eq!(
            state.step(120, t_reload + Duration::from_secs(120 * 60), false),
            SchedulerAction::RunNow
        );
    }

    #[test]
    fn scheduler_wakes_immediately_on_reload_and_stops_cleanly() {
        let base = temp_dir("scheduler_wake");
        fs::create_dir_all(&base).unwrap();
        let config_path = base.join("cleaner.json");
        fs::write(&config_path, r#"{"interval_minutes": 0}"#).unwrap();

        let reload_flag = crate::tools::subscribe_reload();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = stop_flag.clone();
        let reload_clone = reload_flag.clone();
        let path_clone = config_path.clone();
        let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let runs_clone = runs.clone();

        let handle = std::thread::spawn(move || {
            run_scheduler_loop_with(
                &reload_clone,
                &stop_clone,
                &path_clone,
                Duration::from_secs(30),
                || {
                    runs_clone.fetch_add(1, Ordering::SeqCst);
                },
            );
        });

        std::thread::sleep(Duration::from_millis(30));
        fs::write(&config_path, r#"{"interval_minutes": 60}"#).unwrap();
        crate::tools::notify_config_reload();
        std::thread::sleep(Duration::from_millis(30));
        stop_flag.store(true, Ordering::Release);
        crate::tools::notify_config_reload();

        handle.join().expect("scheduler thread should exit promptly on stop");
        assert_eq!(runs.load(Ordering::SeqCst), 0);

        let _ = fs::remove_dir_all(&base);
    }
}
