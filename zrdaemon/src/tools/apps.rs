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

//! Multi-user App Freezer and root-manager-aware Systemless Debloater.

use crate::tools::{ToolResponse, load_json_or_default, save_json_atomic, tool_config_path};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const CONFIG_FILE: &str = "debloat.json";
const DEFAULT_MODULE_ROOT: &str = "/data/adb/modules/DarkniusX";
const MAX_ANDROID_PACKAGE_LEN: usize = 255;

const CRITICAL_PACKAGES: [&str; 4] = [
    "zr.darkniusx",
    "android",
    "com.android.systemui",
    "com.android.providers.settings",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RootManager {
    #[default]
    KernelSu,
    Apatch,
    Magisk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaskAction {
    OverlayWhiteout(PathBuf),
    MagiskReplace(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebloatEntry {
    pub user_id: u32,
    pub package: String,
    pub apk_dir: String,
    pub apk_path: Option<String>,
    #[serde(default = "default_true")]
    pub masked: bool,
    pub root_manager: RootManager,
}

impl Default for DebloatEntry {
    fn default() -> Self {
        Self {
            user_id: 0,
            package: String::new(),
            apk_dir: String::new(),
            apk_path: None,
            masked: true,
            root_manager: RootManager::KernelSu,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebloatConfig {
    pub entries: Vec<DebloatEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AndroidUser {
    pub id: u32,
    pub name: String,
    pub running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppPackageInfo {
    pub package: String,
    pub is_system: bool,
    pub frozen: bool,
    pub debloated: bool,
    pub masked: bool,
    pub apk_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListUsersResponse {
    pub users: Vec<AndroidUser>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListPackagesResponse {
    pub user_id: u32,
    pub root_manager: RootManager,
    pub packages: Vec<AppPackageInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FreezeResponse {
    pub package: String,
    pub user_id: u32,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DebloatResponse {
    pub package: String,
    pub user_id: u32,
    pub root_manager: RootManager,
    pub masked: bool,
    pub reboot_required: bool,
    pub apk_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreResponse {
    pub package: String,
    pub user_id: u32,
    pub restored: bool,
    pub mask_removed: bool,
    pub reboot_required: bool,
    pub removed_orphan_entry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayOverlayResponse {
    pub module_root: String,
    pub root_manager: RootManager,
    pub applied_count: usize,
    pub masked_dirs: Vec<String>,
}

trait AppsPlatform {
    fn detect_root_manager(&self) -> RootManager;
    fn list_users_raw(&self) -> Result<String, String>;
    fn list_packages_with_paths_raw(&self, uid: u32) -> Result<String, String>;
    fn list_system_packages_raw(&self, uid: u32) -> Result<String, String>;
    fn dumpsys_packages_raw(&self) -> Option<String>;
    fn resolve_pm_path(&self, uid: u32, pkg: &str) -> Result<String, String>;
    fn resolve_hidden_system_code_path(&self, pkg: &str) -> Option<PathBuf>;
    fn package_has_any_apk(&self, uid: u32, pkg: &str) -> bool;
    fn suspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String>;
    fn unsuspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String>;
    fn uninstall_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String>;
    fn install_existing_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String>;
    fn create_char_whiteout(&mut self, path: &Path) -> Result<(), String>;
}

struct LiveAppsPlatform;

impl AppsPlatform for LiveAppsPlatform {
    fn detect_root_manager(&self) -> RootManager {
        detect_root_manager()
    }

    fn list_users_raw(&self) -> Result<String, String> {
        run_stdout("pm", &["list", "users"])
    }

    fn list_packages_with_paths_raw(&self, uid: u32) -> Result<String, String> {
        let uid_str = uid.to_string();
        run_stdout("pm", &["list", "packages", "--user", &uid_str, "-f"])
    }

    fn list_system_packages_raw(&self, uid: u32) -> Result<String, String> {
        let uid_str = uid.to_string();
        run_stdout("pm", &["list", "packages", "--user", &uid_str, "-s"])
    }

    fn dumpsys_packages_raw(&self) -> Option<String> {
        run_stdout("dumpsys", &["package", "packages"]).ok()
    }

    fn resolve_pm_path(&self, uid: u32, pkg: &str) -> Result<String, String> {
        let uid_str = uid.to_string();
        run_stdout("pm", &["path", "--user", &uid_str, pkg])
    }

    fn resolve_hidden_system_code_path(&self, pkg: &str) -> Option<PathBuf> {
        let raw = run_stdout("dumpsys", &["package", pkg]).ok()?;
        parse_hidden_system_code_path(&raw, pkg)
    }

    fn package_has_any_apk(&self, uid: u32, pkg: &str) -> bool {
        if self
            .resolve_pm_path(uid, pkg)
            .ok()
            .and_then(|raw| parse_pm_path_first_apk(&raw))
            .is_some()
        {
            return true;
        }
        if run_stdout("pm", &["path", pkg])
            .ok()
            .and_then(|raw| parse_pm_path_first_apk(&raw))
            .is_some()
        {
            return true;
        }
        if let Ok(users_raw) = self.list_users_raw() {
            for user in parse_pm_list_users(&users_raw) {
                if user.id != uid
                    && user.id != 0
                    && self
                        .resolve_pm_path(user.id, pkg)
                        .ok()
                        .and_then(|raw| parse_pm_path_first_apk(&raw))
                        .is_some()
                {
                    return true;
                }
            }
        }
        false
    }

    fn suspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
        let uid_str = uid.to_string();
        run_argv("pm", &["suspend", "--user", &uid_str, pkg])
    }

    fn unsuspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
        let uid_str = uid.to_string();
        run_argv("pm", &["unsuspend", "--user", &uid_str, pkg])
    }

    fn uninstall_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
        let uid_str = uid.to_string();
        run_argv("pm", &["uninstall", "-k", "--user", &uid_str, pkg])
    }

    fn install_existing_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
        let uid_str = uid.to_string();
        run_argv(
            "cmd",
            &["package", "install-existing", "--user", &uid_str, pkg],
        )
    }

    fn create_char_whiteout(&mut self, path: &Path) -> Result<(), String> {
        mknod_char_whiteout(path)
    }
}

fn run_output(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    match Command::new(program).args(args).output() {
        Ok(out) => Ok(out),
        Err(err) if !program.starts_with('/') => {
            Command::new(format!("/system/bin/{program}"))
                .args(args)
                .output()
                .map_err(|_| err)
        }
        Err(err) => Err(err),
    }
}

fn run_stdout(program: &str, args: &[&str]) -> Result<String, String> {
    let output = run_output(program, args)
        .map_err(|err| format!("failed to run {program}: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!(
            "{program} {} failed (status={}): {}",
            args.join(" "),
            output.status,
            detail
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run_argv(program: &str, args: &[&str]) -> Result<(), String> {
    run_stdout(program, args).map(|_| ())
}

fn mknod_char_whiteout(path: &Path) -> Result<(), String> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("invalid path with interior NUL byte: {}", path.display()))?;
    // Cast mode_t and dev_t explicitly so Android armv7 (16-bit mode_t) and aarch64/x86_64 compile cleanly.
    let rc = unsafe {
        libc::mknod(
            c_path.as_ptr(),
            libc::S_IFCHR as libc::mode_t,
            0 as libc::dev_t,
        )
    };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!(
            "mknod whiteout failed for {}: {err}",
            path.display()
        ));
    }
    Ok(())
}

pub fn detect_root_manager() -> RootManager {
    let ksu_env = std::env::var("KSU").ok();
    let apatch_env = std::env::var("APATCH").ok();
    detect_root_manager_with(
        ksu_env.as_deref(),
        apatch_env.as_deref(),
        Path::new("/data/adb/ksu").exists(),
        Path::new("/data/adb/ap").exists(),
    )
}

fn detect_root_manager_with(
    ksu_env: Option<&str>,
    apatch_env: Option<&str>,
    ksu_dir_exists: bool,
    ap_dir_exists: bool,
) -> RootManager {
    if ksu_env == Some("true") {
        RootManager::KernelSu
    } else if apatch_env == Some("true") {
        RootManager::Apatch
    } else if ksu_dir_exists {
        RootManager::KernelSu
    } else if ap_dir_exists {
        RootManager::Apatch
    } else {
        RootManager::Magisk
    }
}

/// Map a system app directory to its OverlayFS whiteout or Magisk `.replace` target path.
/// Returns `None` for `/data/app/...`, traversal segments, bare bucket directories, or nested paths.
pub fn compute_mask_action(
    root_mgr: RootManager,
    module_root: &Path,
    apk_dir: &Path,
) -> Option<MaskAction> {
    let raw = apk_dir.to_str()?;
    if !raw.starts_with('/') || raw.contains('\\') || raw.contains('\0') {
        return None;
    }
    if raw.split('/').any(|seg| seg == "." || seg == "..") {
        return None;
    }

    let mut comps = apk_dir.components();
    if !matches!(comps.next(), Some(Component::RootDir)) {
        return None;
    }

    let mut parts: Vec<&str> = Vec::new();
    for comp in comps {
        match comp {
            Component::Normal(s) => parts.push(s.to_str()?),
            _ => return None,
        }
    }

    let (rel_prefix, app_dir) = match parts.as_slice() {
        ["system", bucket @ ("app" | "priv-app"), app_dir] => {
            (format!("system/{bucket}"), *app_dir)
        }
        [
            part @ ("product" | "system_ext" | "vendor" | "odm"),
            bucket @ ("app" | "priv-app"),
            app_dir,
        ]
        | [
            "system",
            part @ ("product" | "system_ext" | "vendor" | "odm"),
            bucket @ ("app" | "priv-app"),
            app_dir,
        ] => (format!("system/{part}/{bucket}"), *app_dir),
        _ => return None,
    };

    if app_dir.is_empty() || app_dir == "." || app_dir == ".." || app_dir == ".replace" {
        return None;
    }

    let target_dir = module_root.join(rel_prefix).join(app_dir);
    match root_mgr {
        RootManager::KernelSu | RootManager::Apatch => Some(MaskAction::OverlayWhiteout(target_dir)),
        RootManager::Magisk => Some(MaskAction::MagiskReplace(target_dir.join(".replace"))),
    }
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= MAX_ANDROID_PACKAGE_LEN
        && pkg.contains('.')
        && !pkg.starts_with('.')
        && !pkg.ends_with('.')
        && !pkg.contains("..")
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

fn is_critical_package(pkg: &str) -> bool {
    CRITICAL_PACKAGES.contains(&pkg)
}

fn parse_uid(raw: &str) -> Result<u32, String> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| format!("invalid Android user id: {raw}"))
}

fn validate_target_package(pkg: &str, action: &str) -> Result<(), String> {
    if is_critical_package(pkg) {
        return Err(format!("refusing to {action} critical system package: {pkg}"));
    }
    if !is_valid_package_name(pkg) {
        return Err(format!("invalid package name: {pkg}"));
    }
    Ok(())
}

fn parse_pm_list_users(raw: &str) -> Vec<AndroidUser> {
    let mut users = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(open_idx) = trimmed.find("UserInfo{") else {
            continue;
        };
        let after_open = &trimmed[open_idx + "UserInfo{".len()..];
        let Some(close_idx) = after_open.find('}') else {
            continue;
        };
        let inner = &after_open[..close_idx];
        let trailing = &after_open[close_idx + 1..];

        let Some((id_str, rest)) = inner.split_once(':') else {
            continue;
        };
        let Ok(id) = id_str.trim().parse::<u32>() else {
            continue;
        };
        let name = match rest.rsplit_once(':') {
            Some((name_part, _flags)) => name_part.to_string(),
            None => rest.to_string(),
        };
        let running = trailing.split_whitespace().any(|tok| tok == "running");
        users.push(AndroidUser { id, name, running });
    }
    users
}

fn parse_pm_list_packages_with_paths(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("package:") else {
            continue;
        };
        // Base64 Android 11+ /data/app paths contain `==`, so split from the right.
        let Some((apk_path, pkg)) = rest.rsplit_once('=') else {
            continue;
        };
        let apk_path = apk_path.trim();
        let pkg = pkg.trim();
        if !apk_path.is_empty() && is_valid_package_name(pkg) {
            map.insert(pkg.to_string(), apk_path.to_string());
        }
    }
    map
}

fn parse_pm_list_packages_names(raw: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(pkg) = trimmed.strip_prefix("package:") else {
            continue;
        };
        let pkg = pkg.trim();
        if is_valid_package_name(pkg) {
            set.insert(pkg.to_string());
        }
    }
    set
}

fn parse_dumpsys_suspended_packages(raw: &str, uid: u32) -> HashSet<String> {
    let mut suspended = HashSet::new();
    let user_prefix = format!("User {uid}:");
    let mut current_pkg: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(after_prefix) = trimmed.strip_prefix("Package [") {
            current_pkg = after_prefix
                .find(']')
                .map(|end| after_prefix[..end].trim().to_string())
                .filter(|pkg| is_valid_package_name(pkg));
            continue;
        }
        if trimmed.starts_with(&user_prefix)
            && let Some(pkg) = current_pkg.as_ref()
            && trimmed
                .split_whitespace()
                .any(|tok| tok == "suspended=true")
        {
            suspended.insert(pkg.clone());
        }
    }

    suspended
}

fn parse_pm_path_first_apk(raw: &str) -> Option<(String, String)> {
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(apk_path) = trimmed.strip_prefix("package:") else {
            continue;
        };
        let apk_path = apk_path.trim();
        if apk_path.is_empty() {
            continue;
        }
        let dir = Path::new(apk_path).parent()?.to_str()?;
        if dir.is_empty() {
            continue;
        }
        return Some((apk_path.to_string(), dir.to_string()));
    }
    None
}

fn normalize_maskable_system_apk_dir(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    if compute_mask_action(RootManager::KernelSu, Path::new(DEFAULT_MODULE_ROOT), path).is_some() {
        return Some(path.to_path_buf());
    }
    if trimmed.ends_with(".apk")
        && let Some(parent) = path.parent()
        && compute_mask_action(RootManager::KernelSu, Path::new(DEFAULT_MODULE_ROOT), parent)
            .is_some()
    {
        return Some(parent.to_path_buf());
    }
    None
}

/// Extract the original system APK directory for a Play-updated system app from
/// the `Hidden system packages:` section of `dumpsys package <pkg>`.
pub fn parse_hidden_system_code_path(dumpsys_output: &str, pkg: &str) -> Option<PathBuf> {
    if !is_valid_package_name(pkg) {
        return None;
    }

    let mut in_hidden_section = false;
    let mut in_target_pkg = false;
    let mut code_path_candidate: Option<PathBuf> = None;
    let mut resource_path_candidate: Option<PathBuf> = None;

    for line in dumpsys_output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "Hidden system packages:" {
            in_hidden_section = true;
            in_target_pkg = false;
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            in_hidden_section = false;
            in_target_pkg = false;
            continue;
        }
        if !in_hidden_section {
            continue;
        }

        if let Some(after_prefix) = trimmed.strip_prefix("Package [") {
            if in_target_pkg && (code_path_candidate.is_some() || resource_path_candidate.is_some()) {
                break;
            }
            let block_pkg = after_prefix.find(']').map(|end| after_prefix[..end].trim());
            in_target_pkg = block_pkg == Some(pkg);
            continue;
        }

        if !in_target_pkg {
            continue;
        }

        if let Some(raw_path) = trimmed.strip_prefix("codePath=") {
            if code_path_candidate.is_none() {
                code_path_candidate = normalize_maskable_system_apk_dir(raw_path);
            }
        } else if let Some(raw_path) = trimmed.strip_prefix("resourcePath=")
            && resource_path_candidate.is_none()
        {
            resource_path_candidate = normalize_maskable_system_apk_dir(raw_path);
        }
    }

    code_path_candidate.or(resource_path_candidate)
}

fn find_apk_in_dir(dir: &Path) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    let mut apks: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
        })
        .collect();
    apks.sort();
    apks.into_iter()
        .next()
        .map(|p| p.to_string_lossy().into_owned())
}

fn is_system_apk_path(path: &str) -> bool {
    const SYSTEM_PREFIXES: [&str; 6] = [
        "/system/",
        "/product/",
        "/system_ext/",
        "/vendor/",
        "/odm/",
        "/apex/",
    ];
    SYSTEM_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
}

fn set_file_mode(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
}

fn remove_existing_target(path: &Path) -> Result<(), String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(format!("failed to inspect {}: {err}", path.display())),
    };
    if meta.file_type().is_dir() {
        fs::remove_dir_all(path)
            .map_err(|err| format!("failed to remove directory {}: {err}", path.display()))
    } else {
        fs::remove_file(path)
            .map_err(|err| format!("failed to remove file {}: {err}", path.display()))
    }
}

fn prune_empty_overlay_dirs(file_path: &Path, module_root: &Path) {
    let mut current = file_path.parent();
    while let Some(dir) = current {
        if dir == module_root || !dir.starts_with(module_root) {
            break;
        }
        match fs::remove_dir(dir) {
            Ok(()) => current = dir.parent(),
            Err(_) => break,
        }
    }
}

fn apply_mask_action(
    root_mgr: RootManager,
    module_root: &Path,
    apk_dir: &Path,
    platform: &mut dyn AppsPlatform,
) -> Result<Option<MaskAction>, String> {
    let Some(action) = compute_mask_action(root_mgr, module_root, apk_dir) else {
        return Ok(None);
    };
    match &action {
        MaskAction::OverlayWhiteout(path) => {
            let Some(parent) = path.parent() else {
                return Err(format!("invalid whiteout path: {}", path.display()));
            };
            fs::create_dir_all(parent).map_err(|err| {
                format!("failed to create whiteout parent {}: {err}", parent.display())
            })?;
            remove_existing_target(path)?;
            platform.create_char_whiteout(path)?;
        }
        MaskAction::MagiskReplace(path) => {
            let Some(parent) = path.parent() else {
                return Err(format!("invalid .replace path: {}", path.display()));
            };
            // Replace any prior OverlayFS char whiteout node at parent before creating the directory.
            if let Ok(meta) = fs::symlink_metadata(parent)
                && !meta.file_type().is_dir()
            {
                remove_existing_target(parent)?;
            }
            fs::create_dir_all(parent).map_err(|err| {
                format!("failed to create replace parent {}: {err}", parent.display())
            })?;
            fs::write(path, b"").map_err(|err| {
                format!("failed to write .replace marker {}: {err}", path.display())
            })?;
            set_file_mode(path, 0o644);
        }
    }
    crate::tools::ensure_system_mount_enabled(module_root);
    Ok(Some(action))
}

/// Remove overlay whiteout or `.replace` only after validating `apk_dir` through
/// `compute_mask_action` so a corrupted `debloat.json` cannot delete daemon files.
fn remove_mask_for_apk_dir(module_root: &Path, apk_dir: &Path) -> Result<bool, String> {
    let Some(MaskAction::OverlayWhiteout(whiteout_path)) =
        compute_mask_action(RootManager::KernelSu, module_root, apk_dir)
    else {
        return Ok(false);
    };
    let Some(MaskAction::MagiskReplace(replace_path)) =
        compute_mask_action(RootManager::Magisk, module_root, apk_dir)
    else {
        return Ok(false);
    };

    let mut removed = false;

    if let Ok(meta) = fs::symlink_metadata(&replace_path)
        && !meta.file_type().is_dir()
    {
        fs::remove_file(&replace_path).map_err(|err| {
            format!(
                "failed to remove .replace marker {}: {err}",
                replace_path.display()
            )
        })?;
        prune_empty_overlay_dirs(&replace_path, module_root);
        removed = true;
    }

    if let Ok(meta) = fs::symlink_metadata(&whiteout_path) {
        if !meta.file_type().is_dir() {
            fs::remove_file(&whiteout_path).map_err(|err| {
                format!(
                    "failed to remove whiteout {}: {err}",
                    whiteout_path.display()
                )
            })?;
            prune_empty_overlay_dirs(&whiteout_path, module_root);
            removed = true;
        } else if fs::remove_dir(&whiteout_path).is_ok() {
            prune_empty_overlay_dirs(&whiteout_path, module_root);
            removed = true;
        }
    }

    Ok(removed)
}

fn load_debloat_config(config_path: &Path) -> DebloatConfig {
    if !config_path.exists() {
        return DebloatConfig::default();
    }
    load_json_or_default(config_path)
}

fn save_debloat_config(config_path: &Path, cfg: &mut DebloatConfig) -> Result<(), String> {
    cfg.entries
        .sort_by(|a, b| (a.user_id, &a.package).cmp(&(b.user_id, &b.package)));
    save_json_atomic(config_path, cfg)
        .map_err(|err| format!("failed to save debloat config: {err}"))
}

fn handle_users(platform: &dyn AppsPlatform) -> ToolResponse {
    match platform.list_users_raw() {
        Ok(raw) => ToolResponse::ok_serialize(&ListUsersResponse {
            users: parse_pm_list_users(&raw),
        }),
        Err(err) => ToolResponse::err(err),
    }
}

fn handle_list(uid_raw: &str, config_path: &Path, platform: &dyn AppsPlatform) -> ToolResponse {
    let uid = match parse_uid(uid_raw) {
        Ok(id) => id,
        Err(err) => return ToolResponse::err(err),
    };

    let raw_with_paths = match platform.list_packages_with_paths_raw(uid) {
        Ok(raw) => raw,
        Err(err) => return ToolResponse::err(err),
    };
    let installed_paths = parse_pm_list_packages_with_paths(&raw_with_paths);

    let system_pkgs = platform
        .list_system_packages_raw(uid)
        .map(|raw| parse_pm_list_packages_names(&raw))
        .unwrap_or_default();

    let suspended_pkgs = platform
        .dumpsys_packages_raw()
        .map(|raw| parse_dumpsys_suspended_packages(&raw, uid))
        .unwrap_or_default();

    let mut packages: BTreeMap<String, AppPackageInfo> = BTreeMap::new();
    for (pkg, apk_path) in installed_paths {
        let is_system = system_pkgs.contains(&pkg) || is_system_apk_path(&apk_path);
        let frozen = suspended_pkgs.contains(&pkg);
        packages.insert(
            pkg.clone(),
            AppPackageInfo {
                package: pkg,
                is_system,
                frozen,
                debloated: false,
                masked: false,
                apk_path: Some(apk_path),
            },
        );
    }

    let cfg = load_debloat_config(config_path);
    for entry in cfg.entries {
        if entry.user_id != uid || !is_valid_package_name(&entry.package) {
            continue;
        }
        if let Some(existing) = packages.get_mut(&entry.package) {
            existing.debloated = true;
            existing.masked = entry.masked;
            if entry.masked {
                existing.is_system = true;
            }
            if existing.apk_path.is_none() {
                existing.apk_path = entry.apk_path.or_else(|| {
                    (!entry.apk_dir.is_empty()).then_some(entry.apk_dir.clone())
                });
            }
        } else {
            let is_system = entry.masked || is_system_apk_path(&entry.apk_dir);
            let apk_path = entry
                .apk_path
                .or_else(|| (!entry.apk_dir.is_empty()).then_some(entry.apk_dir.clone()));
            packages.insert(
                entry.package.clone(),
                AppPackageInfo {
                    package: entry.package,
                    is_system,
                    frozen: false,
                    debloated: true,
                    masked: entry.masked,
                    apk_path,
                },
            );
        }
    }

    ToolResponse::ok_serialize(&ListPackagesResponse {
        user_id: uid,
        root_manager: platform.detect_root_manager(),
        packages: packages.into_values().collect(),
    })
}

fn handle_freeze(
    uid_raw: &str,
    pkg: &str,
    freeze: bool,
    platform: &mut dyn AppsPlatform,
) -> ToolResponse {
    let uid = match parse_uid(uid_raw) {
        Ok(id) => id,
        Err(err) => return ToolResponse::err(err),
    };
    let res = if freeze {
        validate_target_package(pkg, "freeze")
    } else if !is_valid_package_name(pkg) {
        Err(format!("invalid package name: {pkg}"))
    } else {
        Ok(())
    };
    if let Err(err) = res {
        return ToolResponse::err(err);
    }

    let op_res = if freeze {
        platform.suspend_package(uid, pkg)
    } else {
        platform.unsuspend_package(uid, pkg)
    };
    if let Err(err) = op_res {
        return ToolResponse::err(err);
    }

    ToolResponse::ok_serialize(&FreezeResponse {
        package: pkg.to_string(),
        user_id: uid,
        frozen: freeze,
    })
}

fn handle_debloat(
    uid_raw: &str,
    pkg: &str,
    config_path: &Path,
    module_root: &Path,
    platform: &mut dyn AppsPlatform,
) -> ToolResponse {
    let uid = match parse_uid(uid_raw) {
        Ok(id) => id,
        Err(err) => return ToolResponse::err(err),
    };
    if let Err(err) = validate_target_package(pkg, "debloat") {
        return ToolResponse::err(err);
    }

    let mut cfg = load_debloat_config(config_path);
    let root_mgr = platform.detect_root_manager();

    let (mut apk_path, mut apk_dir) = match platform
        .resolve_pm_path(uid, pkg)
        .ok()
        .and_then(|raw| parse_pm_path_first_apk(&raw))
    {
        Some((path, dir)) => (Some(path), dir),
        None => {
            if let Some(existing) = cfg
                .entries
                .iter()
                .find(|e| e.package == pkg && !e.apk_dir.is_empty())
            {
                (existing.apk_path.clone(), existing.apk_dir.clone())
            } else {
                return ToolResponse::err(format!("package {pkg} not found for user {uid}"));
            }
        }
    };

    // Play-updated system apps resolve pm path under /data/app; fall back to
    // the underlying hidden system partition directory so masking still applies.
    if compute_mask_action(root_mgr, module_root, Path::new(&apk_dir)).is_none()
        && let Some(hidden_dir) = platform.resolve_hidden_system_code_path(pkg)
        && compute_mask_action(root_mgr, module_root, &hidden_dir).is_some()
    {
        apk_dir = hidden_dir.to_string_lossy().into_owned();
        if let Some(system_apk) = find_apk_in_dir(&hidden_dir) {
            apk_path = Some(system_apk);
        }
    }

    let had_existing_mask = cfg
        .entries
        .iter()
        .any(|e| e.masked && e.apk_dir == apk_dir);

    let masked_action =
        match apply_mask_action(root_mgr, module_root, Path::new(&apk_dir), platform) {
            Ok(action) => action,
            Err(err) => return ToolResponse::err(err),
        };
    let masked = masked_action.is_some();

    if let Err(err) = platform.uninstall_for_user(uid, pkg) {
        // Avoid leaving an unreferenced overlay mask behind when uninstall fails.
        if masked && !had_existing_mask {
            let _ = remove_mask_for_apk_dir(module_root, Path::new(&apk_dir));
        }
        return ToolResponse::err(err);
    }

    cfg.entries
        .retain(|e| !(e.user_id == uid && e.package == pkg));
    cfg.entries.push(DebloatEntry {
        user_id: uid,
        package: pkg.to_string(),
        apk_dir: apk_dir.clone(),
        apk_path,
        masked,
        root_manager: root_mgr,
    });
    if let Err(err) = save_debloat_config(config_path, &mut cfg) {
        return ToolResponse::err(err);
    }

    ToolResponse::ok_serialize(&DebloatResponse {
        package: pkg.to_string(),
        user_id: uid,
        root_manager: root_mgr,
        masked,
        reboot_required: masked,
        apk_dir,
    })
}

fn handle_restore(
    uid_raw: &str,
    pkg: &str,
    config_path: &Path,
    module_root: &Path,
    platform: &mut dyn AppsPlatform,
) -> ToolResponse {
    let uid = match parse_uid(uid_raw) {
        Ok(id) => id,
        Err(err) => return ToolResponse::err(err),
    };
    if !is_valid_package_name(pkg) {
        return ToolResponse::err(format!("invalid package name: {pkg}"));
    }

    let mut cfg = load_debloat_config(config_path);
    let existing = cfg
        .entries
        .iter()
        .find(|e| e.user_id == uid && e.package == pkg)
        .cloned();

    let mut mask_removed = false;
    if let Some(entry) = &existing
        && entry.masked
    {
        let still_shared = cfg.entries.iter().any(|other| {
            (other.user_id, other.package.as_str()) != (uid, pkg)
                && other.masked
                && other.apk_dir == entry.apk_dir
        });
        if !still_shared && !entry.apk_dir.is_empty() {
            match remove_mask_for_apk_dir(module_root, Path::new(&entry.apk_dir)) {
                Ok(removed) => mask_removed = removed,
                Err(err) => return ToolResponse::err(err),
            }
        }
    }

    let install_res = platform.install_existing_for_user(uid, pkg);
    let restored = install_res.is_ok();
    let mut removed_orphan_entry = false;

    if !restored && !mask_removed {
        // Single-user uninstall removes /data/app entirely; clear the stale entry
        // once no APK remains anywhere on the device.
        let is_unmasked_orphan = existing.as_ref().is_some_and(|entry| !entry.masked)
            && !platform.package_has_any_apk(uid, pkg);
        if is_unmasked_orphan {
            removed_orphan_entry = true;
        } else if let Err(err) = install_res {
            return ToolResponse::err(err);
        }
    }

    let before_len = cfg.entries.len();
    cfg.entries
        .retain(|e| !(e.user_id == uid && e.package == pkg));
    if cfg.entries.len() != before_len
        && let Err(err) = save_debloat_config(config_path, &mut cfg)
    {
        return ToolResponse::err(err);
    }

    ToolResponse::ok_serialize(&RestoreResponse {
        package: pkg.to_string(),
        user_id: uid,
        restored,
        mask_removed,
        reboot_required: mask_removed || (!restored && !removed_orphan_entry),
        removed_orphan_entry,
    })
}

fn handle_replay_overlay(
    args: &[String],
    config_path: &Path,
    default_module_root: &Path,
    platform: &mut dyn AppsPlatform,
) -> ToolResponse {
    let mut module_root = default_module_root.to_path_buf();
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--module-root" => {
                let Some(val) = args.get(idx + 1).filter(|s| !s.trim().is_empty()) else {
                    return ToolResponse::err("missing path after --module-root");
                };
                module_root = PathBuf::from(val);
                idx += 2;
            }
            other => {
                return ToolResponse::err(format!("unknown replay-overlay argument: {other}"));
            }
        }
    }

    let cfg = load_debloat_config(config_path);
    let root_mgr = platform.detect_root_manager();
    let mut unique_dirs = BTreeSet::new();
    for entry in &cfg.entries {
        if entry.masked && !entry.apk_dir.is_empty() {
            unique_dirs.insert(entry.apk_dir.clone());
        }
    }

    let mut masked_dirs = Vec::new();
    for apk_dir in unique_dirs {
        match apply_mask_action(root_mgr, &module_root, Path::new(&apk_dir), platform) {
            Ok(Some(_)) => masked_dirs.push(apk_dir),
            Ok(None) => {}
            Err(err) => return ToolResponse::err(err),
        }
    }

    if !masked_dirs.is_empty() {
        crate::tools::ensure_system_mount_enabled(&module_root);
    }

    ToolResponse::ok_serialize(&ReplayOverlayResponse {
        module_root: module_root.display().to_string(),
        root_manager: root_mgr,
        applied_count: masked_dirs.len(),
        masked_dirs,
    })
}

fn handle_cli_with(
    args: &[String],
    config_path: &Path,
    module_root: &Path,
    platform: &mut dyn AppsPlatform,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing apps subcommand; expected one of: users, list, freeze, unfreeze, debloat, restore, replay-overlay",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "usage": [
                "darkniusx-service tool apps users",
                "darkniusx-service tool apps list <uid>",
                "darkniusx-service tool apps freeze <uid> <pkg>",
                "darkniusx-service tool apps unfreeze <uid> <pkg>",
                "darkniusx-service tool apps debloat <uid> <pkg>",
                "darkniusx-service tool apps restore <uid> <pkg>",
                "darkniusx-service tool apps replay-overlay [--module-root <path>]"
            ]
        })),
        "users" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: darkniusx-service tool apps users");
            }
            handle_users(platform)
        }
        "list" => {
            if args.len() != 2 {
                return ToolResponse::err("usage: darkniusx-service tool apps list <uid>");
            }
            handle_list(&args[1], config_path, platform)
        }
        "freeze" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: darkniusx-service tool apps freeze <uid> <pkg>");
            }
            handle_freeze(&args[1], &args[2], true, platform)
        }
        "unfreeze" => {
            if args.len() != 3 {
                return ToolResponse::err(
                    "usage: darkniusx-service tool apps unfreeze <uid> <pkg>",
                );
            }
            handle_freeze(&args[1], &args[2], false, platform)
        }
        "debloat" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: darkniusx-service tool apps debloat <uid> <pkg>");
            }
            handle_debloat(&args[1], &args[2], config_path, module_root, platform)
        }
        "restore" => {
            if args.len() != 3 {
                return ToolResponse::err("usage: darkniusx-service tool apps restore <uid> <pkg>");
            }
            handle_restore(&args[1], &args[2], config_path, module_root, platform)
        }
        "replay-overlay" => handle_replay_overlay(&args[1..], config_path, module_root, platform),
        other => ToolResponse::err(format!("unknown apps subcommand: {other}")),
    }
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let config_path = tool_config_path(CONFIG_FILE);
    let mut platform = LiveAppsPlatform;
    handle_cli_with(
        args,
        &config_path,
        Path::new(DEFAULT_MODULE_ROOT),
        &mut platform,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;

    struct MockAppsPlatform {
        root_manager: RootManager,
        users_raw: String,
        packages_f: HashMap<u32, String>,
        packages_s: HashMap<u32, String>,
        dumpsys_raw: Option<String>,
        pm_paths: HashMap<(u32, String), String>,
        package_dumpsys: HashMap<String, String>,
        calls: Vec<String>,
        whiteouts_created: Vec<PathBuf>,
        fail_uninstall: bool,
        fail_install_existing: bool,
    }

    impl MockAppsPlatform {
        fn new(root_manager: RootManager) -> Self {
            Self {
                root_manager,
                users_raw: "Users:\n\tUserInfo{0:Owner:4c13} running\n".to_string(),
                packages_f: HashMap::new(),
                packages_s: HashMap::new(),
                dumpsys_raw: None,
                pm_paths: HashMap::new(),
                package_dumpsys: HashMap::new(),
                calls: Vec::new(),
                whiteouts_created: Vec::new(),
                fail_uninstall: false,
                fail_install_existing: false,
            }
        }
    }

    impl AppsPlatform for MockAppsPlatform {
        fn detect_root_manager(&self) -> RootManager {
            self.root_manager
        }

        fn list_users_raw(&self) -> Result<String, String> {
            Ok(self.users_raw.clone())
        }

        fn list_packages_with_paths_raw(&self, uid: u32) -> Result<String, String> {
            Ok(self.packages_f.get(&uid).cloned().unwrap_or_default())
        }

        fn list_system_packages_raw(&self, uid: u32) -> Result<String, String> {
            Ok(self.packages_s.get(&uid).cloned().unwrap_or_default())
        }

        fn dumpsys_packages_raw(&self) -> Option<String> {
            self.dumpsys_raw.clone()
        }

        fn resolve_pm_path(&self, uid: u32, pkg: &str) -> Result<String, String> {
            self.pm_paths
                .get(&(uid, pkg.to_string()))
                .cloned()
                .ok_or_else(|| format!("package {pkg} not found for user {uid}"))
        }

        fn resolve_hidden_system_code_path(&self, pkg: &str) -> Option<PathBuf> {
            self.package_dumpsys
                .get(pkg)
                .and_then(|raw| parse_hidden_system_code_path(raw, pkg))
        }

        fn package_has_any_apk(&self, uid: u32, pkg: &str) -> bool {
            if self
                .resolve_pm_path(uid, pkg)
                .ok()
                .and_then(|raw| parse_pm_path_first_apk(&raw))
                .is_some()
            {
                return true;
            }
            self.pm_paths
                .iter()
                .any(|((_, p), raw)| p == pkg && parse_pm_path_first_apk(raw).is_some())
        }

        fn suspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
            self.calls.push(format!("suspend:{uid}:{pkg}"));
            Ok(())
        }

        fn unsuspend_package(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
            self.calls.push(format!("unsuspend:{uid}:{pkg}"));
            Ok(())
        }

        fn uninstall_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
            self.calls.push(format!("uninstall:{uid}:{pkg}"));
            if self.fail_uninstall {
                return Err("mock uninstall failure".to_string());
            }
            Ok(())
        }

        fn install_existing_for_user(&mut self, uid: u32, pkg: &str) -> Result<(), String> {
            self.calls.push(format!("install_existing:{uid}:{pkg}"));
            if self.fail_install_existing {
                return Err("mock install-existing failure".to_string());
            }
            Ok(())
        }

        fn create_char_whiteout(&mut self, path: &Path) -> Result<(), String> {
            // Unprivileged test processes lack CAP_MKNOD, so write a regular placeholder file
            // to exercise mask creation and restore cleanup on disk.
            fs::write(path, b"").map_err(|e| e.to_string())?;
            self.whiteouts_created.push(path.to_path_buf());
            Ok(())
        }
    }

    fn temp_test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_apps_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn maps_system_and_product_app_paths_per_root_manager() {
        let mod_root = Path::new("/data/adb/modules/DarkniusX");
        let apk_dir = Path::new("/product/priv-app/BloatApp");

        assert_eq!(
            compute_mask_action(RootManager::KernelSu, mod_root, apk_dir),
            Some(MaskAction::OverlayWhiteout(
                mod_root.join("system/product/priv-app/BloatApp")
            ))
        );
        assert_eq!(
            compute_mask_action(RootManager::Apatch, mod_root, apk_dir),
            Some(MaskAction::OverlayWhiteout(
                mod_root.join("system/product/priv-app/BloatApp")
            ))
        );
        assert_eq!(
            compute_mask_action(RootManager::Magisk, mod_root, apk_dir),
            Some(MaskAction::MagiskReplace(
                mod_root.join("system/product/priv-app/BloatApp/.replace")
            ))
        );
        assert_eq!(
            compute_mask_action(
                RootManager::KernelSu,
                mod_root,
                Path::new("/system/app/PreloadApp")
            ),
            Some(MaskAction::OverlayWhiteout(
                mod_root.join("system/app/PreloadApp")
            ))
        );
        assert_eq!(
            compute_mask_action(
                RootManager::Magisk,
                mod_root,
                Path::new("/system/system_ext/priv-app/ExtApp")
            ),
            Some(MaskAction::MagiskReplace(
                mod_root.join("system/system_ext/priv-app/ExtApp/.replace")
            ))
        );
        assert_eq!(
            compute_mask_action(
                RootManager::KernelSu,
                mod_root,
                Path::new("/vendor/app/VendorApp")
            ),
            Some(MaskAction::OverlayWhiteout(
                mod_root.join("system/vendor/app/VendorApp")
            ))
        );
        assert_eq!(
            compute_mask_action(
                RootManager::KernelSu,
                mod_root,
                Path::new("/odm/priv-app/OdmApp")
            ),
            Some(MaskAction::OverlayWhiteout(
                mod_root.join("system/odm/priv-app/OdmApp")
            ))
        );
        assert_eq!(
            compute_mask_action(
                RootManager::KernelSu,
                mod_root,
                Path::new("/data/app/com.user.app")
            ),
            None
        );
    }

    #[test]
    fn rejects_traversal_nonsystem_and_nested_apk_paths() {
        let mod_root = Path::new("/data/adb/modules/DarkniusX");
        for bad in [
            "/data/app/~~abc==/com.user.app",
            "/product/priv-app",
            "/product/priv-app/.",
            "/product/priv-app/..",
            "/product/priv-app/BloatApp/sub",
            "/product/priv-app/../bin/evil",
            "/product/priv-app/./BloatApp",
            "product/priv-app/BloatApp",
            "/system/bin/darkniusx-service",
            "/system/etc/sysconfig",
            "/system/app\\BloatApp",
        ] {
            assert_eq!(
                compute_mask_action(RootManager::KernelSu, mod_root, Path::new(bad)),
                None,
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn detects_root_manager_from_env_and_paths() {
        assert_eq!(
            detect_root_manager_with(Some("true"), None, false, false),
            RootManager::KernelSu
        );
        assert_eq!(
            detect_root_manager_with(None, None, true, false),
            RootManager::KernelSu
        );
        assert_eq!(
            detect_root_manager_with(None, Some("true"), false, false),
            RootManager::Apatch
        );
        assert_eq!(
            detect_root_manager_with(None, None, false, true),
            RootManager::Apatch
        );
        assert_eq!(
            detect_root_manager_with(None, None, false, false),
            RootManager::Magisk
        );
    }

    #[test]
    fn parses_pm_list_users_packages_and_suspended_state() {
        let users = parse_pm_list_users(
            "Users:\n\tUserInfo{0:Owner:4c13} running\n\tUserInfo{10:Work:Profile:1030} running\n\tUserInfo{11:Guest:104}\n",
        );
        assert_eq!(
            users,
            vec![
                AndroidUser {
                    id: 0,
                    name: "Owner".to_string(),
                    running: true,
                },
                AndroidUser {
                    id: 10,
                    name: "Work:Profile".to_string(),
                    running: true,
                },
                AndroidUser {
                    id: 11,
                    name: "Guest".to_string(),
                    running: false,
                },
            ]
        );

        let pkgs = parse_pm_list_packages_with_paths(
            "package:/data/app/~~abc==/com.user.app-xyz==/base.apk=com.user.app\npackage:/product/priv-app/BloatApp/BloatApp.apk=com.bloat.app\n",
        );
        assert_eq!(
            pkgs.get("com.user.app").map(String::as_str),
            Some("/data/app/~~abc==/com.user.app-xyz==/base.apk")
        );
        assert_eq!(
            pkgs.get("com.bloat.app").map(String::as_str),
            Some("/product/priv-app/BloatApp/BloatApp.apk")
        );

        let suspended = parse_dumpsys_suspended_packages(
            "Packages:\n  Package [com.user.app] (123):\n    User 0: ceDataInode=1 suspended=true stopped=true\n  Package [com.other.app] (456):\n    User 0: ceDataInode=2 suspended=false\n    User 10: ceDataInode=3 suspended=true\n",
            0,
        );
        assert!(suspended.contains("com.user.app"));
        assert!(!suspended.contains("com.other.app"));
    }

    #[test]
    fn blocks_critical_packages_and_invalid_inputs() {
        let dir = temp_test_dir("critical_guard");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::KernelSu);

        for critical in CRITICAL_PACKAGES {
            let freeze_resp = handle_cli_with(
                &["freeze".into(), "0".into(), critical.into()],
                &cfg_path,
                &mod_root,
                &mut platform,
            );
            assert!(!freeze_resp.ok);
            assert!(freeze_resp.error.unwrap().contains("critical"));

            let debloat_resp = handle_cli_with(
                &["debloat".into(), "0".into(), critical.into()],
                &cfg_path,
                &mod_root,
                &mut platform,
            );
            assert!(!debloat_resp.ok);
            assert!(debloat_resp.error.unwrap().contains("critical"));
        }

        for bad_pkg in ["nodot", ".leading.dot", "trailing.dot.", "a..b", "a;id"] {
            let resp = handle_cli_with(
                &["freeze".into(), "0".into(), bad_pkg.into()],
                &cfg_path,
                &mod_root,
                &mut platform,
            );
            assert!(!resp.ok, "expected invalid package error for {bad_pkg}");
        }

        let bad_uid = handle_cli_with(
            &["list".into(), "abc".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(!bad_uid.ok);
        assert!(platform.calls.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn freeze_unfreeze_and_list_merge_installed_and_debloated_apps() {
        let dir = temp_test_dir("list_freeze");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::KernelSu);
        platform.packages_f.insert(
            0,
            "package:/data/app/~~abc==/com.user.app-xyz==/base.apk=com.user.app\npackage:/product/priv-app/KeepSys/KeepSys.apk=com.sys.keep\n".to_string(),
        );
        platform
            .packages_s
            .insert(0, "package:com.sys.keep\n".to_string());
        platform.dumpsys_raw = Some(
            "Package [com.user.app] (1):\n  User 0: installed=true suspended=true\n".to_string(),
        );
        save_json_atomic(
            &cfg_path,
            &DebloatConfig {
                entries: vec![DebloatEntry {
                    user_id: 0,
                    package: "com.bloat.app".to_string(),
                    apk_dir: "/product/priv-app/BloatApp".to_string(),
                    apk_path: Some("/product/priv-app/BloatApp/BloatApp.apk".to_string()),
                    masked: true,
                    root_manager: RootManager::KernelSu,
                }],
            },
        )
        .unwrap();

        let freeze_resp = handle_cli_with(
            &["freeze".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(freeze_resp.ok);
        assert_eq!(freeze_resp.data["frozen"], true);

        let unfreeze_resp = handle_cli_with(
            &["unfreeze".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(unfreeze_resp.ok);
        assert_eq!(unfreeze_resp.data["frozen"], false);
        assert_eq!(
            platform.calls,
            vec!["suspend:0:com.user.app", "unsuspend:0:com.user.app"]
        );

        let list_resp = handle_cli_with(
            &["list".into(), "0".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(list_resp.ok);
        assert_eq!(list_resp.data["user_id"], 0);
        assert_eq!(list_resp.data["root_manager"], "kernelsu");
        let pkgs = list_resp.data["packages"].as_array().unwrap();
        assert_eq!(pkgs.len(), 3);
        assert_eq!(pkgs[0]["package"], "com.bloat.app");
        assert_eq!(pkgs[0]["debloated"], true);
        assert_eq!(pkgs[0]["masked"], true);
        assert_eq!(pkgs[0]["is_system"], true);
        assert_eq!(pkgs[1]["package"], "com.sys.keep");
        assert_eq!(pkgs[1]["is_system"], true);
        assert_eq!(pkgs[1]["masked"], false);
        assert_eq!(pkgs[1]["frozen"], false);
        assert_eq!(pkgs[2]["package"], "com.user.app");
        assert_eq!(pkgs[2]["is_system"], false);
        assert_eq!(pkgs[2]["masked"], false);
        assert_eq!(pkgs[2]["frozen"], true);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn debloat_restore_multi_user_shared_mask_and_replay_overlay() {
        let dir = temp_test_dir("multiuser_debloat");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        fs::create_dir_all(mod_root.join("system/bin")).unwrap();
        fs::write(mod_root.join("system/bin/darkniusx-service"), b"bin").unwrap();
        fs::write(mod_root.join("skip_mount"), b"").unwrap();
        fs::write(mod_root.join("skip_mountify"), b"").unwrap();

        let mut platform = MockAppsPlatform::new(RootManager::Magisk);
        platform.pm_paths.insert(
            (0, "com.bloat.app".to_string()),
            "package:/product/priv-app/BloatApp/BloatApp.apk\n".to_string(),
        );
        platform.pm_paths.insert(
            (10, "com.bloat.app".to_string()),
            "package:/product/priv-app/BloatApp/BloatApp.apk\n".to_string(),
        );

        let deb0 = handle_cli_with(
            &["debloat".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(deb0.ok);
        assert_eq!(deb0.data["masked"], true);
        assert_eq!(deb0.data["reboot_required"], true);
        assert_eq!(deb0.data["root_manager"], "magisk");
        let replace_marker = mod_root.join("system/product/priv-app/BloatApp/.replace");
        assert!(replace_marker.exists());
        assert!(!mod_root.join("skip_mount").exists());
        assert!(!mod_root.join("skip_mountify").exists());

        let deb10 = handle_cli_with(
            &["debloat".into(), "10".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(deb10.ok);

        // User 0 restore must keep the shared mask because user 10 still needs it.
        let res0 = handle_cli_with(
            &["restore".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(res0.ok);
        assert_eq!(res0.data["restored"], true);
        assert_eq!(res0.data["mask_removed"], false);
        assert!(replace_marker.exists());

        // User 10 restore removes the mask and empty overlay parent dirs.
        let res10 = handle_cli_with(
            &["restore".into(), "10".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(res10.ok);
        assert_eq!(res10.data["restored"], true);
        assert_eq!(res10.data["mask_removed"], true);
        assert!(!replace_marker.exists());
        assert!(!mod_root.join("system/product").exists());

        // Poisoned debloat.json entry pointing at system/bin must never delete daemon binaries.
        save_json_atomic(
            &cfg_path,
            &DebloatConfig {
                entries: vec![
                    DebloatEntry {
                        user_id: 0,
                        package: "com.evil.poison".to_string(),
                        apk_dir: "/system/bin/darkniusx-service".to_string(),
                        apk_path: None,
                        masked: true,
                        root_manager: RootManager::KernelSu,
                    },
                    DebloatEntry {
                        user_id: 0,
                        package: "com.bloat.app".to_string(),
                        apk_dir: "/product/priv-app/BloatApp".to_string(),
                        apk_path: None,
                        masked: true,
                        root_manager: RootManager::KernelSu,
                    },
                ],
            },
        )
        .unwrap();

        let poisoned_restore = handle_cli_with(
            &["restore".into(), "0".into(), "com.evil.poison".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(poisoned_restore.ok);
        assert_eq!(poisoned_restore.data["mask_removed"], false);
        assert!(mod_root.join("system/bin/darkniusx-service").exists());

        // Replay-overlay into fresh staged module root under KernelSU whiteout mode.
        let staged = dir.join("staged");
        fs::create_dir_all(&staged).unwrap();
        fs::write(staged.join("skip_mount"), b"").unwrap();
        let mut ksu_platform = MockAppsPlatform::new(RootManager::KernelSu);
        let replay = handle_cli_with(
            &[
                "replay-overlay".into(),
                "--module-root".into(),
                staged.to_string_lossy().into_owned(),
            ],
            &cfg_path,
            &mod_root,
            &mut ksu_platform,
        );
        assert!(replay.ok);
        assert_eq!(replay.data["applied_count"], 1);
        assert_eq!(
            ksu_platform.whiteouts_created,
            vec![staged.join("system/product/priv-app/BloatApp")]
        );
        assert!(!staged.join("skip_mount").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn debloat_rolls_back_fresh_mask_when_pm_uninstall_fails() {
        let dir = temp_test_dir("rollback");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::Magisk);
        platform.fail_uninstall = true;
        platform.pm_paths.insert(
            (0, "com.bloat.app".to_string()),
            "package:/product/priv-app/BloatApp/BloatApp.apk\n".to_string(),
        );

        let resp = handle_cli_with(
            &["debloat".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(!resp.ok);
        assert!(!mod_root.join("system/product/priv-app/BloatApp/.replace").exists());
        assert!(!cfg_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dispatcher_routes_apps_help_and_user_app_debloat_skips_mask() {
        let help = crate::tools::execute_tool_command(&["apps".into(), "--help".into()]);
        assert!(help.ok);
        assert!(help.data["usage"].as_array().is_some());

        let dir = temp_test_dir("user_app_debloat");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::KernelSu);
        platform.pm_paths.insert(
            (0, "com.user.app".to_string()),
            "package:/data/app/~~abc==/com.user.app-xyz==/base.apk\n".to_string(),
        );

        let deb = handle_cli_with(
            &["debloat".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(deb.ok);
        assert_eq!(deb.data["masked"], false);
        assert_eq!(deb.data["reboot_required"], false);
        assert!(platform.whiteouts_created.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn re_debloat_failure_preserves_persisted_mask() {
        let dir = temp_test_dir("re_debloat_preserve");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::Magisk);
        platform.pm_paths.insert(
            (0, "com.bloat.app".to_string()),
            "package:/product/priv-app/BloatApp/BloatApp.apk\n".to_string(),
        );

        let initial = handle_cli_with(
            &["debloat".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(initial.ok);
        let replace_marker = mod_root.join("system/product/priv-app/BloatApp/.replace");
        assert!(replace_marker.exists());

        // Package is already uninstalled for user 0, so pm path fails and uninstall errors out.
        platform.pm_paths.remove(&(0, "com.bloat.app".to_string()));
        platform.fail_uninstall = true;

        let retry = handle_cli_with(
            &["debloat".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(!retry.ok);
        assert!(replace_marker.exists());

        let saved: DebloatConfig = load_json_or_default(&cfg_path);
        assert_eq!(saved.entries.len(), 1);
        assert_eq!(saved.entries[0].user_id, 0);
        assert_eq!(saved.entries[0].package, "com.bloat.app");
        assert!(saved.entries[0].masked);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_hidden_system_code_path_and_ignores_active_data_app() {
        let dumpsys = "\
Packages:
  Package [com.bloat.app] (abcdef1):
    codePath=/data/app/~~abc==/com.bloat.app-xyz==
    resourcePath=/data/app/~~abc==/com.bloat.app-xyz==

Hidden system packages:
  Package [com.other.app] (1111111):
    codePath=/system/app/OtherApp
  Package [com.bloat.app] (2222222):
    codePath=/product/priv-app/BloatApp
    resourcePath=/product/priv-app/BloatApp

Shared users:
  SharedUser [android.uid.system] (3333333):
    codePath=/system/framework
";
        assert_eq!(
            parse_hidden_system_code_path(dumpsys, "com.bloat.app"),
            Some(PathBuf::from("/product/priv-app/BloatApp"))
        );

        let resource_fallback = "\
Hidden system packages:
  Package [com.bloat.app] (2222222):
    codePath=/data/app/~~stale==/com.bloat.app-xyz==
    resourcePath=/system/system_ext/app/ExtPreload/ExtPreload.apk
";
        assert_eq!(
            parse_hidden_system_code_path(resource_fallback, "com.bloat.app"),
            Some(PathBuf::from("/system/system_ext/app/ExtPreload"))
        );

        let only_active = "\
Packages:
  Package [com.user.app] (abcdef1):
    codePath=/data/app/~~abc==/com.user.app-xyz==
";
        assert_eq!(
            parse_hidden_system_code_path(only_active, "com.user.app"),
            None
        );

        let traversal = "\
Hidden system packages:
  Package [com.evil.app] (4444444):
    codePath=/product/priv-app/../bin/evil
";
        assert_eq!(
            parse_hidden_system_code_path(traversal, "com.evil.app"),
            None
        );
    }

    #[test]
    fn debloat_play_updated_system_app_masks_hidden_system_dir_and_lists_masked() {
        let dir = temp_test_dir("play_updated_system");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::KernelSu);
        platform.pm_paths.insert(
            (0, "com.bloat.app".to_string()),
            "package:/data/app/~~abc==/com.bloat.app-xyz==/base.apk\n".to_string(),
        );
        platform.package_dumpsys.insert(
            "com.bloat.app".to_string(),
            "\
Packages:
  Package [com.bloat.app] (abcdef1):
    codePath=/data/app/~~abc==/com.bloat.app-xyz==

Hidden system packages:
  Package [com.bloat.app] (1234567):
    codePath=/product/priv-app/BloatApp
    resourcePath=/product/priv-app/BloatApp
"
            .to_string(),
        );

        let deb = handle_cli_with(
            &["debloat".into(), "0".into(), "com.bloat.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(deb.ok);
        assert_eq!(deb.data["masked"], true);
        assert_eq!(deb.data["reboot_required"], true);
        assert_eq!(deb.data["apk_dir"], "/product/priv-app/BloatApp");
        assert_eq!(
            platform.whiteouts_created,
            vec![mod_root.join("system/product/priv-app/BloatApp")]
        );

        let list_resp = handle_cli_with(
            &["list".into(), "0".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(list_resp.ok);
        let pkgs = list_resp.data["packages"].as_array().unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0]["package"], "com.bloat.app");
        assert_eq!(pkgs[0]["is_system"], true);
        assert_eq!(pkgs[0]["debloated"], true);
        assert_eq!(pkgs[0]["masked"], true);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_unmasked_user_app_removes_orphan_when_apk_gone_but_errors_when_apk_exists() {
        let dir = temp_test_dir("orphan_user_restore");
        let cfg_path = dir.join("debloat.json");
        let mod_root = dir.join("mod");
        let mut platform = MockAppsPlatform::new(RootManager::KernelSu);
        platform.pm_paths.insert(
            (0, "com.user.app".to_string()),
            "package:/data/app/~~abc==/com.user.app-xyz==/base.apk\n".to_string(),
        );

        let deb = handle_cli_with(
            &["debloat".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(deb.ok);
        assert_eq!(deb.data["masked"], false);
        assert_eq!(deb.data["reboot_required"], false);

        let list_resp = handle_cli_with(
            &["list".into(), "0".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(list_resp.ok);
        let pkgs = list_resp.data["packages"].as_array().unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0]["package"], "com.user.app");
        assert_eq!(pkgs[0]["is_system"], false);
        assert_eq!(pkgs[0]["debloated"], true);
        assert_eq!(pkgs[0]["masked"], false);

        // When an APK still exists (e.g. another user holds it) and install-existing fails,
        // surface the error and retain the entry.
        platform.pm_paths.remove(&(0, "com.user.app".to_string()));
        platform.pm_paths.insert(
            (10, "com.user.app".to_string()),
            "package:/data/app/~~abc==/com.user.app-xyz==/base.apk\n".to_string(),
        );
        platform.fail_install_existing = true;

        let err_restore = handle_cli_with(
            &["restore".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(!err_restore.ok);
        assert_eq!(load_debloat_config(&cfg_path).entries.len(), 1);

        // Once the APK is completely gone from the device, restore clears the orphaned entry.
        platform.pm_paths.remove(&(10, "com.user.app".to_string()));

        let orphan_restore = handle_cli_with(
            &["restore".into(), "0".into(), "com.user.app".into()],
            &cfg_path,
            &mod_root,
            &mut platform,
        );
        assert!(orphan_restore.ok);
        assert_eq!(orphan_restore.data["restored"], false);
        assert_eq!(orphan_restore.data["mask_removed"], false);
        assert_eq!(orphan_restore.data["reboot_required"], false);
        assert_eq!(orphan_restore.data["removed_orphan_entry"], true);
        assert!(load_debloat_config(&cfg_path).entries.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
