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
use std::ffi::{CStr, CString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::RawFd;
use std::path::Path;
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

struct OwnedDirFd(RawFd);

impl OwnedDirFd {
    fn open_path(path: &Path) -> Option<Self> {
        let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let fd = unsafe { libc::open(c_path.as_ptr().cast::<libc::c_char>(), flags) };
        if fd < 0 { None } else { Some(Self(fd)) }
    }

    fn open_at(&self, name: &CStr) -> Option<Self> {
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let fd = unsafe { libc::openat(self.0, name.as_ptr(), flags) };
        if fd < 0 { None } else { Some(Self(fd)) }
    }

    fn as_raw_fd(&self) -> RawFd {
        self.0
    }

    fn read_entry_names(&self) -> Vec<CString> {
        let dup_fd = unsafe { libc::fcntl(self.0, libc::F_DUPFD_CLOEXEC, 0) };
        if dup_fd < 0 {
            return Vec::new();
        }
        let dirp = unsafe { libc::fdopendir(dup_fd) };
        if dirp.is_null() {
            unsafe {
                libc::close(dup_fd);
            }
            return Vec::new();
        }
        let _stream = OwnedDirStream(dirp);
        unsafe {
            libc::rewinddir(dirp);
        }

        let mut names = Vec::new();
        loop {
            let entry = unsafe { libc::readdir(dirp) };
            if entry.is_null() {
                break;
            }
            let c_name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            let bytes = c_name.to_bytes();
            if bytes == b"." || bytes == b".." {
                continue;
            }
            if let Ok(owned) = CString::new(bytes) {
                names.push(owned);
            }
        }
        names
    }
}

impl Drop for OwnedDirFd {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                libc::close(self.0);
            }
        }
    }
}

struct OwnedDirStream(*mut libc::DIR);

impl Drop for OwnedDirStream {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
}

fn stat_at_nofollow(dir: &OwnedDirFd, name: &CStr) -> Option<libc::stat> {
    let mut st = unsafe { std::mem::zeroed::<libc::stat>() };
    let rc = unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            &mut st,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc == 0 { Some(st) } else { None }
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
    if !path.exists() {
        return CleanerConfig::default();
    }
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

/// Remove regular files and emptied subdirectories under `root` without ever
/// following symlinks or deleting `root` itself.
pub fn clean_directory_no_symlink(root: &Path) -> CleanStats {
    let Some(root_fd) = OwnedDirFd::open_path(root) else {
        return CleanStats::default();
    };
    clean_dirfd(&root_fd)
}

fn clean_dirfd(dir: &OwnedDirFd) -> CleanStats {
    let mut stats = CleanStats::default();
    let names = dir.read_entry_names();

    for name in names {
        let Some(st) = stat_at_nofollow(dir, &name) else {
            continue;
        };
        let file_type = (st.st_mode as u32) & (libc::S_IFMT as u32);
        // Never follow or alter symlinks; an app cache symlink can point into private data or system dirs.
        if file_type == (libc::S_IFLNK as u32) {
            continue;
        }
        if file_type == (libc::S_IFDIR as u32) {
            if let Some(sub_fd) = dir.open_at(&name) {
                let sub = clean_dirfd(&sub_fd);
                stats.files_removed += sub.files_removed;
                stats.bytes_reclaimed += sub.bytes_reclaimed;
            }
            // Only remove emptied subdirectories; skipped symlinks stay intact and prevent removal.
            unsafe {
                libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR);
            }
        } else if file_type == (libc::S_IFREG as u32) {
            let len = if st.st_size > 0 { st.st_size as u64 } else { 0 };
            if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) } == 0 {
                stats.files_removed += 1;
                stats.bytes_reclaimed += len;
            }
        }
    }

    stats
}

fn clean_pkg_subdirs(
    pkg_parent: &OwnedDirFd,
    excluded: &HashSet<String>,
    subdirs: &[&CStr],
) -> CleanStats {
    let mut total = CleanStats::default();
    for pkg_cstr in pkg_parent.read_entry_names() {
        let pkg_name = pkg_cstr.to_string_lossy();
        if excluded.contains(pkg_name.as_ref()) {
            continue;
        }
        let Some(pkg_fd) = pkg_parent.open_at(&pkg_cstr) else {
            continue;
        };
        for sub in subdirs {
            if let Some(cache_fd) = pkg_fd.open_at(sub) {
                let stats = clean_dirfd(&cache_fd);
                total.files_removed += stats.files_removed;
                total.bytes_reclaimed += stats.bytes_reclaimed;
            }
        }
    }
    total
}

fn clean_app_caches_streaming(roots: &CacheRoots<'_>, excluded: &HashSet<String>) -> CleanStats {
    let mut total = CleanStats::default();

    if let Some(data_fd) = OwnedDirFd::open_path(roots.data_data) {
        let stats = clean_pkg_subdirs(&data_fd, excluded, &[c"cache", c"code_cache"]);
        total.files_removed += stats.files_removed;
        total.bytes_reclaimed += stats.bytes_reclaimed;
    }

    if let Some(user_de_fd) = OwnedDirFd::open_path(roots.user_de) {
        for user_cstr in user_de_fd.read_entry_names() {
            let Some(user_fd) = user_de_fd.open_at(&user_cstr) else {
                continue;
            };
            let stats = clean_pkg_subdirs(&user_fd, excluded, &[c"cache"]);
            total.files_removed += stats.files_removed;
            total.bytes_reclaimed += stats.bytes_reclaimed;
        }
    }

    if let Some(sdcard_fd) = OwnedDirFd::open_path(roots.sdcard_data) {
        let stats = clean_pkg_subdirs(&sdcard_fd, excluded, &[c"cache"]);
        total.files_removed += stats.files_removed;
        total.bytes_reclaimed += stats.bytes_reclaimed;
    }

    total
}

fn run_clean_with(
    config_path: &Path,
    last_path: &Path,
    roots: &CacheRoots<'_>,
    trigger: &str,
) -> CleanerLastRun {
    let cfg = load_normalized_config(config_path);
    let excluded: HashSet<String> = cfg.excluded_packages.into_iter().collect();
    let total = clean_app_caches_streaming(roots, &excluded);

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
    fn step(&mut self, interval_minutes: u64, now: Instant) -> SchedulerAction {
        if interval_minutes == 0 {
            self.next_run = None;
            self.last_interval_mins = Some(0);
            return SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS));
        }

        let interval = Duration::from_secs(interval_minutes.saturating_mul(60));
        // Only reset the deadline when the interval actually changes so unrelated TOOLS_DIR reloads
        // cannot starve a running schedule.
        if self.last_interval_mins != Some(interval_minutes) || self.next_run.is_none() {
            self.last_interval_mins = Some(interval_minutes);
            self.next_run = now.checked_add(interval);
        }

        let target = self.next_run.unwrap_or(now);
        if now >= target {
            self.next_run = now.checked_add(interval);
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

    while !stop_flag.load(Ordering::Acquire) {
        let cfg = load_normalized_config(config_path);
        match state.step(cfg.interval_minutes, Instant::now()) {
            SchedulerAction::RunNow => {
                run_fn();
            }
            SchedulerAction::Sleep(dur) => {
                let wait_dur = dur.min(tick_cap);
                let _ = wait_reload_timeout(reload_flag, wait_dur);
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
    use std::path::PathBuf;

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
        symlink(base.join("nonexistent_target"), sub_b.join("dangling_link")).unwrap();

        let stats = clean_directory_no_symlink(&cache_dir);
        assert_eq!(stats.files_removed, 2);
        assert_eq!(stats.bytes_reclaimed, 1000);
        assert!(cache_dir.exists(), "root cache dir must remain");
        assert!(
            !cache_dir.join("shaders").exists(),
            "empty nested subdirs should be removed"
        );
        assert!(sub_b.exists(), "subdir containing skipped symlinks stays intact");
        assert!(outside_file.exists(), "file symlink target must never be deleted");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn clean_app_caches_streaming_scans_android_paths_respects_exclusions_and_skips_symlinks() {
        let base = temp_dir("streaming_dirs");
        let data_data = base.join("data/data");
        let user_de = base.join("data/user_de");
        let sdcard_data = base.join("sdcard/Android/data");

        fs::create_dir_all(data_data.join("com.app.one/cache")).unwrap();
        fs::create_dir_all(data_data.join("com.app.one/code_cache")).unwrap();
        fs::create_dir_all(data_data.join("com.app.excluded/cache")).unwrap();
        fs::create_dir_all(user_de.join("0/com.app.two/cache")).unwrap();
        fs::create_dir_all(sdcard_data.join("com.app.three/cache")).unwrap();

        fs::write(data_data.join("com.app.one/cache/c1.bin"), vec![0u8; 100]).unwrap();
        fs::write(data_data.join("com.app.one/code_cache/c2.bin"), vec![0u8; 200]).unwrap();
        fs::write(user_de.join("0/com.app.two/cache/c3.bin"), vec![0u8; 300]).unwrap();
        fs::write(sdcard_data.join("com.app.three/cache/c4.bin"), vec![0u8; 400]).unwrap();

        let excluded_file = data_data.join("com.app.excluded/cache/keep.bin");
        fs::write(&excluded_file, vec![0u8; 500]).unwrap();

        let victim_pkg = base.join("victim_pkg");
        fs::create_dir_all(victim_pkg.join("cache")).unwrap();
        let victim_pkg_file = victim_pkg.join("cache/keep_pkg.bin");
        fs::write(&victim_pkg_file, b"keep").unwrap();
        symlink(&victim_pkg, data_data.join("com.app.sympkg")).unwrap();

        let victim_cache = base.join("victim_cache");
        fs::create_dir_all(&victim_cache).unwrap();
        let victim_cache_file = victim_cache.join("keep_cache.bin");
        fs::write(&victim_cache_file, b"keep").unwrap();
        fs::create_dir_all(data_data.join("com.app.symcache")).unwrap();
        symlink(&victim_cache, data_data.join("com.app.symcache/cache")).unwrap();

        let roots = CacheRoots {
            data_data: &data_data,
            user_de: &user_de,
            sdcard_data: &sdcard_data,
        };
        let mut excluded = HashSet::new();
        excluded.insert("com.app.excluded".to_string());

        let stats = clean_app_caches_streaming(&roots, &excluded);
        assert_eq!(stats.files_removed, 4);
        assert_eq!(stats.bytes_reclaimed, 1000);
        assert!(excluded_file.exists(), "excluded package cache must remain");
        assert!(victim_pkg_file.exists(), "symlinked pkg target must remain");
        assert!(victim_cache_file.exists(), "symlinked cache target must remain");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn schedule_config_validation_and_missing_or_corrupt_fallback() {
        let base = temp_dir("config_validation");
        fs::create_dir_all(&base).unwrap();
        let config_path = base.join("cleaner.json");
        let last_path = base.join("cleaner_last.json");
        let roots = CacheRoots {
            data_data: &base.join("data"),
            user_de: &base.join("user_de"),
            sdcard_data: &base.join("sdcard"),
        };

        // Missing file returns default cleanly without creating the file.
        let missing_cfg = load_normalized_config(&config_path);
        assert_eq!(missing_cfg, CleanerConfig::default());
        assert!(!config_path.exists());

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
    fn scheduler_state_machine_preserves_deadline_across_unrelated_reloads() {
        let mut state = SchedulerState::default();
        let t0 = Instant::now();

        assert_eq!(
            state.step(0, t0),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );

        let t1 = t0 + Duration::from_secs(10);
        assert_eq!(
            state.step(60, t1),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );

        // Waking midway (e.g. from unrelated lod.json or exclude-toggle reload) must not push back t1 + 60m.
        let t_mid = t1 + Duration::from_secs(30 * 60);
        assert_eq!(
            state.step(60, t_mid),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );
        let t_near = t1 + Duration::from_secs(59 * 60 + 45);
        assert_eq!(
            state.step(60, t_near),
            SchedulerAction::Sleep(Duration::from_secs(15))
        );

        let t_due = t1 + Duration::from_secs(60 * 60);
        assert_eq!(state.step(60, t_due), SchedulerAction::RunNow);

        // Changing interval_minutes resets the deadline to the new interval immediately.
        let t_change = t_due + Duration::from_secs(30);
        assert_eq!(
            state.step(120, t_change),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );
        assert_eq!(
            state.step(120, t_change + Duration::from_secs(60 * 60)),
            SchedulerAction::Sleep(Duration::from_secs(SCHEDULER_TICK_SECS))
        );
        assert_eq!(
            state.step(120, t_change + Duration::from_secs(120 * 60)),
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
