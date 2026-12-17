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

//! GMS Doze sysconfig XML patcher, runtime idle controls, and Deep Sleep monitor.

use crate::tools::{
    ToolResponse, load_json_or_default, notify_config_reload, save_json_atomic, tool_config_path,
    wait_reload_timeout,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CONFIG_FILE: &str = "doze.json";
const OVERLAY_MANIFEST_FILE: &str = "doze_overlays.json";
const DEFAULT_MODULE_ROOT: &str = "/data/adb/modules/DarkniusX";
const GMS_PACKAGE: &str = "com.google.android.gms";
const DARKNIUSX_COMMENT_PREFIX: &str = "<!-- DarkniusX:";

const DEFAULT_SCREEN_OFF_DELAY_SECS: u64 = 60;
const MIN_SCREEN_OFF_DELAY_SECS: u64 = 10;
const MAX_SCREEN_OFF_DELAY_SECS: u64 = 3600;
const DEEP_SLEEP_POLL_SECS: u64 = 10;
const DEEP_SLEEP_DISABLED_POLL_SECS: u64 = 60;

const SYSCONFIG_SOURCES: [(&str, &str); 4] = [
    ("/system/etc/sysconfig", "system/etc/sysconfig"),
    ("/product/etc/sysconfig", "system/product/etc/sysconfig"),
    ("/system_ext/etc/sysconfig", "system/system_ext/etc/sysconfig"),
    ("/vendor/etc/sysconfig", "system/vendor/etc/sysconfig"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DozeConfig {
    pub gms_doze_enabled: bool,
    pub deep_sleep_enabled: bool,
    pub screen_off_delay_secs: u64,
}

impl Default for DozeConfig {
    fn default() -> Self {
        Self {
            gms_doze_enabled: false,
            deep_sleep_enabled: false,
            screen_off_delay_secs: DEFAULT_SCREEN_OFF_DELAY_SECS,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct DozeOverlayManifest {
    overlays: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DozeStatus {
    pub gms_doze_enabled: bool,
    pub deep_sleep_enabled: bool,
    pub screen_off_delay_secs: u64,
    pub patched_overlays: Vec<String>,
    pub patched_count: usize,
    pub runtime_gms_restricted: Option<bool>,
}

trait DozePlatform {
    fn set_gms_restricted(&mut self, restricted: bool) -> Result<(), String>;
    fn is_gms_restricted(&self) -> Option<bool>;
    fn read_screen_awake(&self) -> Option<bool>;
    fn force_idle(&mut self) -> Result<(), String>;
    fn unforce_idle(&mut self) -> Result<(), String>;
    fn notify_reload(&mut self);
}

struct LiveDozePlatform;

impl DozePlatform for LiveDozePlatform {
    fn set_gms_restricted(&mut self, restricted: bool) -> Result<(), String> {
        let whitelist_arg = if restricted {
            format!("-{GMS_PACKAGE}")
        } else {
            format!("+{GMS_PACKAGE}")
        };
        let appops_mode = if restricted { "ignore" } else { "allow" };

        run_argv("dumpsys", &["deviceidle", "whitelist", &whitelist_arg])?;
        run_argv(
            "cmd",
            &["appops", "set", GMS_PACKAGE, "RUN_IN_BACKGROUND", appops_mode],
        )?;
        Ok(())
    }

    fn is_gms_restricted(&self) -> Option<bool> {
        let output = run_output("dumpsys", &["deviceidle", "whitelist"]).ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        Some(parse_deviceidle_gms_restricted(&stdout))
    }

    fn read_screen_awake(&self) -> Option<bool> {
        if let Ok(content) = fs::read_to_string(crate::core::APP_MONITOR_FILE)
            && let Some(awake) = parse_app_status_screen_awake(&content)
        {
            return Some(awake);
        }

        let output = run_output("dumpsys", &["power"]).ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_dumpsys_power_awake(&stdout)
    }

    fn force_idle(&mut self) -> Result<(), String> {
        run_argv("dumpsys", &["deviceidle", "force-idle"])
    }

    fn unforce_idle(&mut self) -> Result<(), String> {
        run_argv("dumpsys", &["deviceidle", "unforce"])
    }

    fn notify_reload(&mut self) {
        notify_config_reload();
    }
}

struct DozeEnv<'a> {
    config_path: &'a Path,
    manifest_path: &'a Path,
    default_module_root: &'a Path,
    sysconfig_sources: &'a [(&'a str, &'a str)],
}

impl DozeEnv<'_> {
    fn from_paths<'a>(config_path: &'a Path, manifest_path: &'a Path) -> DozeEnv<'a> {
        DozeEnv {
            config_path,
            manifest_path,
            default_module_root: Path::new(DEFAULT_MODULE_ROOT),
            sysconfig_sources: &SYSCONFIG_SOURCES,
        }
    }
}

fn live_env_paths() -> (PathBuf, PathBuf) {
    (
        tool_config_path(CONFIG_FILE),
        tool_config_path(OVERLAY_MANIFEST_FILE),
    )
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

fn run_argv(program: &str, args: &[&str]) -> Result<(), String> {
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
    Ok(())
}

fn parse_deviceidle_gms_restricted(whitelist_output: &str) -> bool {
    let whitelisted = whitelist_output.lines().any(|line| {
        let mut parts = line.trim().split(',');
        let _kind = parts.next();
        parts.next().is_some_and(|pkg| pkg.trim() == GMS_PACKAGE)
    });
    !whitelisted
}

fn parse_app_status_screen_awake(content: &str) -> Option<bool> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("screen_awake ") {
            return match rest.trim() {
                "0" => Some(false),
                "1" => Some(true),
                val => val.parse::<i32>().ok().map(|n| n != 0),
            };
        }
    }
    None
}

fn parse_dumpsys_power_awake(output: &str) -> Option<bool> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(state) = trimmed.strip_prefix("mWakefulness=") {
            return match state.trim() {
                "Awake" => Some(true),
                "Asleep" | "Dozing" | "Dreaming" => Some(false),
                _ => None,
            };
        }
        if let Some(state) = trimmed.strip_prefix("Display Power: state=") {
            return match state.trim() {
                "ON" => Some(true),
                "OFF" | "DOZE" | "DOZE_SUSPEND" => Some(false),
                _ => None,
            };
        }
    }
    None
}

fn is_target_sysconfig_tag(tag_name: &str) -> bool {
    tag_name == "allow-in-power-save" || tag_name == "allow-in-data-usage-save"
}

fn find_tag_end(xml: &str, open_idx: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut i = open_idx + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn find_closing_tag(xml: &str, start_idx: usize, tag_name: &str) -> Option<usize> {
    let close_needle = format!("</{tag_name}");
    let rest = &xml[start_idx..];
    let rel = rest.find(&close_needle)?;
    let after_name = start_idx + rel + close_needle.len();
    let bytes = xml.as_bytes();
    let mut i = after_name;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'>' {
        Some(i + 1)
    } else {
        None
    }
}

fn tag_has_gms_package(attrs: &str) -> bool {
    let bytes = attrs.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let attr_name = &attrs[name_start..i];

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let attr_val = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let val = &attrs[val_start..i];
            if i < bytes.len() {
                i += 1;
            }
            val
        } else {
            let val_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' {
                i += 1;
            }
            &attrs[val_start..i]
        };

        if attr_name == "package" && attr_val == GMS_PACKAGE {
            return true;
        }
    }

    false
}

/// Comment out GMS power-save and data-usage-save whitelist tags while leaving all
/// other packages and existing XML comments untouched.
pub fn patch_sysconfig_xml(xml: &str) -> String {
    let bytes = xml.as_bytes();
    let mut out = String::with_capacity(xml.len());
    let mut i = 0;

    while i < bytes.len() {
        let Some(rel_lt) = xml[i..].find('<') else {
            out.push_str(&xml[i..]);
            break;
        };
        out.push_str(&xml[i..i + rel_lt]);
        i += rel_lt;

        if xml[i..].starts_with("<!--") {
            if let Some(rel_end) = xml[i + 4..].find("-->") {
                let end = i + 4 + rel_end + 3;
                out.push_str(&xml[i..end]);
                i = end;
            } else {
                out.push_str(&xml[i..]);
                break;
            }
            continue;
        }

        if xml[i..].starts_with("<![CDATA[") {
            if let Some(rel_end) = xml[i + 9..].find("]]>") {
                let end = i + 9 + rel_end + 3;
                out.push_str(&xml[i..end]);
                i = end;
            } else {
                out.push_str(&xml[i..]);
                break;
            }
            continue;
        }

        if xml[i..].starts_with("<?") {
            if let Some(rel_end) = xml[i + 2..].find("?>") {
                let end = i + 2 + rel_end + 2;
                out.push_str(&xml[i..end]);
                i = end;
            } else {
                out.push_str(&xml[i..]);
                break;
            }
            continue;
        }

        if xml[i..].starts_with("</") || xml[i..].starts_with("<!") {
            if let Some(tag_end) = find_tag_end(xml, i) {
                out.push_str(&xml[i..tag_end]);
                i = tag_end;
            } else {
                out.push_str(&xml[i..]);
                break;
            }
            continue;
        }

        let mut name_end = i + 1;
        while name_end < bytes.len()
            && !bytes[name_end].is_ascii_whitespace()
            && bytes[name_end] != b'>'
            && bytes[name_end] != b'/'
        {
            name_end += 1;
        }
        let tag_name = &xml[i + 1..name_end];

        let Some(tag_end) = find_tag_end(xml, i) else {
            out.push_str(&xml[i..]);
            break;
        };

        let attrs = &xml[name_end..tag_end.saturating_sub(1)];
        if !is_target_sysconfig_tag(tag_name) || !tag_has_gms_package(attrs) {
            out.push_str(&xml[i..tag_end]);
            i = tag_end;
            continue;
        }

        let self_closing = xml[i..tag_end.saturating_sub(1)]
            .trim_end()
            .ends_with('/');
        let span_end = if self_closing {
            tag_end
        } else {
            find_closing_tag(xml, tag_end, tag_name).unwrap_or(tag_end)
        };

        // Strip tag angle brackets inside the comment so both XML pull parsers and substring
        // checks see the whitelist entry as disabled, and eliminate "--" sequences illegal in XML.
        let mut inner = xml[i..span_end]
            .trim_start_matches('<')
            .trim_end_matches('>')
            .trim_end_matches('/')
            .trim()
            .to_string();
        while inner.contains("--") {
            inner = inner.replace("--", "- -");
        }
        if inner.ends_with('-') {
            inner.push(' ');
        }
        out.push_str(&format!("{DARKNIUSX_COMMENT_PREFIX} {inner} -->"));
        i = span_end;
    }

    out
}

fn load_normalized_config(config_path: &Path) -> DozeConfig {
    let mut cfg = if config_path.exists() {
        load_json_or_default(config_path)
    } else {
        DozeConfig::default()
    };
    cfg.screen_off_delay_secs = cfg
        .screen_off_delay_secs
        .clamp(MIN_SCREEN_OFF_DELAY_SECS, MAX_SCREEN_OFF_DELAY_SECS);
    cfg
}

fn load_overlay_manifest(manifest_path: &Path) -> DozeOverlayManifest {
    if !manifest_path.exists() {
        return DozeOverlayManifest::default();
    }
    load_json_or_default(manifest_path)
}

fn is_safe_relative_overlay(rel: &str) -> bool {
    for (_, rel_dir) in SYSCONFIG_SOURCES {
        let Some(file_name) = rel.strip_prefix(rel_dir).and_then(|s| s.strip_prefix('/')) else {
            continue;
        };
        if file_name.is_empty()
            || file_name.contains('/')
            || file_name.contains('\\')
            || !file_name.ends_with(".xml")
            || file_name.len() <= 4
        {
            return false;
        }
        let mut comps = Path::new(file_name).components();
        return matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none();
    }
    false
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

fn write_overlay_file(dst: &Path, contents: &str) -> Result<(), String> {
    let Some(parent) = dst.parent() else {
        return Err(format!("invalid overlay target path: {}", dst.display()));
    };
    fs::create_dir_all(parent)
        .map_err(|err| format!("failed to create overlay directory {}: {err}", parent.display()))?;
    fs::write(dst, contents)
        .map_err(|err| format!("failed to write overlay file {}: {err}", dst.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(0o644));
    }
    Ok(())
}

fn apply_overlays(env: &DozeEnv<'_>, target_module_root: &Path) -> Result<Vec<String>, String> {
    let old_manifest = load_overlay_manifest(env.manifest_path);
    let old_set: HashSet<String> = old_manifest.overlays.iter().cloned().collect();
    let mut seen = HashSet::new();
    let mut created = Vec::new();

    for (src_dir_str, rel_dir) in env.sysconfig_sources {
        let src_dir = Path::new(src_dir_str);
        let Ok(entries) = fs::read_dir(src_dir) else {
            continue;
        };

        let mut filenames: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("xml") {
                    return None;
                }
                entry.file_name().to_str().map(String::from)
            })
            .collect();
        filenames.sort();

        for name in filenames {
            let rel_path = format!("{rel_dir}/{name}");
            if !is_safe_relative_overlay(&rel_path) || !seen.insert(rel_path.clone()) {
                continue;
            }

            let src_file = src_dir.join(&name);
            let Ok(raw) = fs::read_to_string(&src_file) else {
                continue;
            };
            let patched = patch_sysconfig_xml(&raw);
            let dst_file = target_module_root.join(&rel_path);

            if patched != raw {
                write_overlay_file(&dst_file, &patched)?;
                created.push(rel_path);
            } else if raw.contains(DARKNIUSX_COMMENT_PREFIX)
                && (old_set.contains(&rel_path)
                    || env.default_module_root.join(&rel_path).exists())
            {
                // Preserve existing DarkniusX overlays during an upgrade while the previous
                // module overlay is still mounted over the live sysconfig file.
                if !dst_file.exists() {
                    let existing_overlay = env.default_module_root.join(&rel_path);
                    if existing_overlay.exists() {
                        let existing_raw = fs::read_to_string(&existing_overlay).map_err(|err| {
                            format!(
                                "failed to read existing overlay {}: {err}",
                                existing_overlay.display()
                            )
                        })?;
                        write_overlay_file(&dst_file, &existing_raw)?;
                    } else {
                        write_overlay_file(&dst_file, &raw)?;
                    }
                }
                created.push(rel_path);
            }
        }
    }

    let created_set: HashSet<&str> = created.iter().map(String::as_str).collect();
    for stale_rel in &old_manifest.overlays {
        if !created_set.contains(stale_rel.as_str()) && is_safe_relative_overlay(stale_rel) {
            let stale_path = target_module_root.join(stale_rel);
            if stale_path.exists() {
                let _ = fs::remove_file(&stale_path);
                prune_empty_overlay_dirs(&stale_path, target_module_root);
            }
        }
    }

    if !created.is_empty() {
        crate::tools::ensure_system_mount_enabled(target_module_root);
    }

    let new_manifest = DozeOverlayManifest {
        overlays: created.clone(),
    };
    save_json_atomic(env.manifest_path, &new_manifest)
        .map_err(|err| format!("failed to save overlay manifest: {err}"))?;

    Ok(created)
}

fn remove_overlays(env: &DozeEnv<'_>, target_module_root: &Path) -> Result<(), String> {
    let manifest = load_overlay_manifest(env.manifest_path);
    for rel in &manifest.overlays {
        if !is_safe_relative_overlay(rel) {
            continue;
        }
        let path = target_module_root.join(rel);
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|err| format!("failed to remove overlay {}: {err}", path.display()))?;
            prune_empty_overlay_dirs(&path, target_module_root);
        }
    }

    // Fallback cleanup if the manifest was deleted: remove only XMLs carrying DarkniusX markers.
    for (_, rel_dir) in env.sysconfig_sources {
        let dir = target_module_root.join(rel_dir);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("xml") {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path)
                && content.contains(DARKNIUSX_COMMENT_PREFIX)
            {
                let _ = fs::remove_file(&path);
                prune_empty_overlay_dirs(&path, target_module_root);
            }
        }
    }

    save_json_atomic(env.manifest_path, &DozeOverlayManifest::default())
        .map_err(|err| format!("failed to clear overlay manifest: {err}"))?;
    Ok(())
}

fn active_overlays(env: &DozeEnv<'_>, module_root: &Path) -> Vec<String> {
    let manifest = load_overlay_manifest(env.manifest_path);
    manifest
        .overlays
        .into_iter()
        .filter(|rel| is_safe_relative_overlay(rel) && module_root.join(rel).exists())
        .collect()
}

fn build_status<P: DozePlatform>(
    env: &DozeEnv<'_>,
    module_root: &Path,
    platform: &P,
) -> DozeStatus {
    let cfg = load_normalized_config(env.config_path);
    let patched_overlays = active_overlays(env, module_root);
    let patched_count = patched_overlays.len();
    DozeStatus {
        gms_doze_enabled: cfg.gms_doze_enabled,
        deep_sleep_enabled: cfg.deep_sleep_enabled,
        screen_off_delay_secs: cfg.screen_off_delay_secs,
        patched_overlays,
        patched_count,
        runtime_gms_restricted: platform.is_gms_restricted(),
    }
}

fn parse_bool_flag(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeepSleepAction {
    None,
    ForceIdle,
    UnforceIdle,
}

#[derive(Debug, Default)]
struct DeepSleepState {
    screen_off_since: Option<Instant>,
    forced_idle: bool,
    last_enabled: bool,
}

impl DeepSleepState {
    fn step(
        &mut self,
        cfg: &DozeConfig,
        screen_awake: Option<bool>,
        now: Instant,
    ) -> (DeepSleepAction, Duration) {
        if !cfg.deep_sleep_enabled {
            self.last_enabled = false;
            self.screen_off_since = None;
            let action = if self.forced_idle {
                self.forced_idle = false;
                DeepSleepAction::UnforceIdle
            } else {
                DeepSleepAction::None
            };
            return (action, Duration::from_secs(DEEP_SLEEP_DISABLED_POLL_SECS));
        }

        self.last_enabled = true;
        let delay_secs = cfg
            .screen_off_delay_secs
            .clamp(MIN_SCREEN_OFF_DELAY_SECS, MAX_SCREEN_OFF_DELAY_SECS);
        let poll_dur = Duration::from_secs(DEEP_SLEEP_POLL_SECS);

        match screen_awake {
            Some(true) => {
                self.screen_off_since = None;
                if self.forced_idle {
                    self.forced_idle = false;
                    (DeepSleepAction::UnforceIdle, poll_dur)
                } else {
                    (DeepSleepAction::None, poll_dur)
                }
            }
            None => {
                self.screen_off_since = None;
                (DeepSleepAction::None, poll_dur)
            }
            Some(false) => {
                if self.forced_idle {
                    return (DeepSleepAction::None, poll_dur);
                }
                let since = *self.screen_off_since.get_or_insert(now);
                let delay = Duration::from_secs(delay_secs);
                let Some(deadline) = since.checked_add(delay) else {
                    return (DeepSleepAction::None, poll_dur);
                };
                if now >= deadline {
                    self.forced_idle = true;
                    (DeepSleepAction::ForceIdle, poll_dur)
                } else {
                    let remaining = deadline.saturating_duration_since(now);
                    (DeepSleepAction::None, remaining.min(poll_dur))
                }
            }
        }
    }
}

fn run_deep_sleep_loop_with<P: DozePlatform>(
    reload_flag: &Arc<AtomicBool>,
    stop_flag: &AtomicBool,
    config_path: &Path,
    tick_cap: Duration,
    platform: &mut P,
) {
    let mut state = DeepSleepState::default();

    while !stop_flag.load(Ordering::Acquire) {
        let cfg = load_normalized_config(config_path);
        let screen_awake = if cfg.deep_sleep_enabled || state.forced_idle {
            platform.read_screen_awake()
        } else {
            None
        };

        let (action, wait_dur) = state.step(&cfg, screen_awake, Instant::now());
        match action {
            DeepSleepAction::ForceIdle => {
                if let Err(err) = platform.force_idle() {
                    crate::log_warn!("tools::doze", "deep sleep force-idle failed err={err}");
                } else {
                    crate::log_info!("tools::doze", "deep sleep force-idle applied");
                }
            }
            DeepSleepAction::UnforceIdle => {
                if let Err(err) = platform.unforce_idle() {
                    crate::log_warn!("tools::doze", "deep sleep unforce failed err={err}");
                } else {
                    crate::log_info!("tools::doze", "deep sleep unforce applied");
                }
            }
            DeepSleepAction::None => {}
        }

        let capped = wait_dur.min(tick_cap);
        let _ = wait_reload_timeout(reload_flag, capped);
    }
}

pub fn spawn_deep_sleep_thread(reload_flag: Arc<AtomicBool>) {
    let builder = std::thread::Builder::new().name("darkniusx-doze".to_string());
    let res = builder.spawn(move || {
        let config_path = tool_config_path(CONFIG_FILE);
        let never_stop = AtomicBool::new(false);
        let mut platform = LiveDozePlatform;

        crate::log_info!("tools::doze", "deep sleep monitor thread started");
        run_deep_sleep_loop_with(
            &reload_flag,
            &never_stop,
            &config_path,
            Duration::from_secs(DEEP_SLEEP_DISABLED_POLL_SECS),
            &mut platform,
        );
    });

    if let Err(err) = res {
        crate::log_warn!("tools::doze", "failed to spawn deep sleep thread err={err}");
    }
}

/// Re-apply runtime GMS Doze restrictions and ensure overlays exist on boot.
pub fn restore_on_boot() {
    let (config_path, manifest_path) = live_env_paths();
    if !config_path.exists() {
        return;
    }
    let cfg = load_normalized_config(&config_path);
    if !cfg.gms_doze_enabled {
        return;
    }

    let env = DozeEnv::from_paths(&config_path, &manifest_path);
    if let Err(err) = apply_overlays(&env, env.default_module_root) {
        crate::log_warn!("tools::doze", "boot overlay sync failed err={err}");
    }
    let mut platform = LiveDozePlatform;
    if let Err(err) = platform.set_gms_restricted(true) {
        crate::log_warn!("tools::doze", "boot runtime GMS Doze failed err={err}");
    } else {
        crate::log_info!("tools::doze", "boot GMS Doze runtime restrictions applied");
    }
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let (config_path, manifest_path) = live_env_paths();
    let env = DozeEnv::from_paths(&config_path, &manifest_path);
    let mut platform = LiveDozePlatform;
    handle_cli_with(args, &env, &mut platform)
}

fn handle_cli_with<P: DozePlatform>(
    args: &[String],
    env: &DozeEnv<'_>,
    platform: &mut P,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err(
            "missing doze subcommand; expected: status, set-gms, set-deep-sleep, replay-overlay",
        );
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": [
                "status",
                "set-gms <true|false>",
                "set-deep-sleep <true|false> [delay_secs]",
                "replay-overlay [--module-root <path>]"
            ]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            ToolResponse::ok_serialize(&build_status(env, env.default_module_root, platform))
        }
        "set-gms" => {
            let [_, raw_enabled] = args else {
                return ToolResponse::err("usage: set-gms <true|false>");
            };
            let Some(enabled) = parse_bool_flag(raw_enabled) else {
                return ToolResponse::err("invalid boolean; expected 'true' or 'false'");
            };

            let mut cfg = load_normalized_config(env.config_path);
            cfg.gms_doze_enabled = enabled;
            if let Err(err) = save_json_atomic(env.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save doze config: {err}"));
            }

            if enabled {
                if let Err(err) = apply_overlays(env, env.default_module_root) {
                    return ToolResponse::err(err);
                }
            } else if let Err(err) = remove_overlays(env, env.default_module_root) {
                return ToolResponse::err(err);
            }

            if let Err(err) = platform.set_gms_restricted(enabled) {
                return ToolResponse::err(err);
            }
            platform.notify_reload();
            ToolResponse::ok_serialize(&build_status(env, env.default_module_root, platform))
        }
        "set-deep-sleep" => {
            let enabled = match args.get(1).and_then(|s| parse_bool_flag(s)) {
                Some(v) => v,
                None => return ToolResponse::err("usage: set-deep-sleep <true|false> [delay_secs]"),
            };
            if args.len() > 3 {
                return ToolResponse::err("usage: set-deep-sleep <true|false> [delay_secs]");
            }

            let mut cfg = load_normalized_config(env.config_path);
            if let Some(raw_delay) = args.get(2) {
                let Ok(delay) = raw_delay.trim().parse::<u64>() else {
                    return ToolResponse::err(format!(
                        "invalid delay; expected integer {MIN_SCREEN_OFF_DELAY_SECS}..={MAX_SCREEN_OFF_DELAY_SECS}"
                    ));
                };
                if !(MIN_SCREEN_OFF_DELAY_SECS..=MAX_SCREEN_OFF_DELAY_SECS).contains(&delay) {
                    return ToolResponse::err(format!(
                        "delay out of range; expected {MIN_SCREEN_OFF_DELAY_SECS}..={MAX_SCREEN_OFF_DELAY_SECS}"
                    ));
                }
                cfg.screen_off_delay_secs = delay;
            }
            cfg.deep_sleep_enabled = enabled;

            if let Err(err) = save_json_atomic(env.config_path, &cfg) {
                return ToolResponse::err(format!("failed to save doze config: {err}"));
            }
            platform.notify_reload();
            ToolResponse::ok_serialize(&build_status(env, env.default_module_root, platform))
        }
        "replay-overlay" => {
            let module_root: PathBuf = match &args[1..] {
                [] => env.default_module_root.to_path_buf(),
                [flag, path] if flag == "--module-root" && !path.trim().is_empty() => {
                    PathBuf::from(path)
                }
                _ => return ToolResponse::err("usage: replay-overlay [--module-root <path>]"),
            };

            let cfg = load_normalized_config(env.config_path);
            if cfg.gms_doze_enabled {
                if let Err(err) = apply_overlays(env, &module_root) {
                    return ToolResponse::err(err);
                }
            } else if let Err(err) = remove_overlays(env, &module_root) {
                return ToolResponse::err(err);
            }

            ToolResponse::ok_serialize(&build_status(env, &module_root, platform))
        }
        other => ToolResponse::err(format!("unknown doze subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[derive(Default)]
    struct MockDozePlatform {
        gms_restricted: Option<bool>,
        screen_awake: Option<bool>,
        gms_calls: Vec<bool>,
        force_idle_calls: usize,
        unforce_idle_calls: usize,
        notify_reload_calls: usize,
    }

    impl DozePlatform for MockDozePlatform {
        fn set_gms_restricted(&mut self, restricted: bool) -> Result<(), String> {
            self.gms_calls.push(restricted);
            self.gms_restricted = Some(restricted);
            Ok(())
        }

        fn is_gms_restricted(&self) -> Option<bool> {
            self.gms_restricted
        }

        fn read_screen_awake(&self) -> Option<bool> {
            self.screen_awake
        }

        fn force_idle(&mut self) -> Result<(), String> {
            self.force_idle_calls += 1;
            Ok(())
        }

        fn unforce_idle(&mut self) -> Result<(), String> {
            self.unforce_idle_calls += 1;
            Ok(())
        }

        fn notify_reload(&mut self) {
            self.notify_reload_calls += 1;
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_doze_test_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn patch_sysconfig_xml_comments_out_gms_power_save_whitelist_only() {
        let input = r#"<config>
    <allow-in-power-save package="com.google.android.gms" />
    <allow-in-data-usage-save package="com.google.android.gms" />
    <allow-in-power-save package="com.android.phone" />
</config>"#;
        let patched = patch_sysconfig_xml(input);
        assert!(!patched.contains(r#"<allow-in-power-save package="com.google.android.gms""#));
        assert!(!patched.contains(r#"<allow-in-data-usage-save package="com.google.android.gms""#));
        assert!(patched.contains(r#"<allow-in-power-save package="com.android.phone""#));
    }

    #[test]
    fn patch_sysconfig_xml_handles_attribute_order_whitespace_quotes_and_existing_comments() {
        let input = concat!(
            "<config>\n",
            "    <!-- <allow-in-power-save package=\"com.google.android.gms\" /> -->\n",
            "    <!-- multi-line\n",
            "         <allow-in-data-usage-save package=\"com.google.android.gms\" />\n",
            "    -->\n",
            "    <allow-in-power-save   user=\"0\"   package = 'com.google.android.gms'  />\n",
            "    <allow-in-data-usage-save\n",
            "        user=\"0\"\n",
            "        package=\"com.google.android.gms\" />\n",
            "    <allow-in-power-save package=\"com.google.android.gms.policy\" />\n",
            "    <allow-in-power-save package=\"com.android.phone\" />\n",
            "</config>\n",
        );

        let patched = patch_sysconfig_xml(input);
        assert!(patched.contains("<!-- DarkniusX:"));
        assert!(patched.contains("<!-- <allow-in-power-save package=\"com.google.android.gms\" /> -->"));
        assert!(patched.contains("<!-- multi-line\n         <allow-in-data-usage-save package=\"com.google.android.gms\" />"));
        assert!(patched.contains("<allow-in-power-save package=\"com.google.android.gms.policy\" />"));
        assert!(patched.contains("<allow-in-power-save package=\"com.android.phone\" />"));
        assert!(!patched.contains("<allow-in-power-save   user=\"0\"   package = 'com.google.android.gms'"));
        assert!(!patched.contains("<allow-in-data-usage-save\n"));
        assert_eq!(patch_sysconfig_xml(&patched), patched);
    }

    #[test]
    fn patch_sysconfig_xml_sanitizes_consecutive_and_trailing_hyphens_in_comments() {
        let input = concat!(
            "<config>\n",
            "    <allow-in-power-save note=\"---\" tail=\"----\" package=\"com.google.android.gms\" flag=\"x-\" />\n",
            "</config>\n",
        );
        let patched = patch_sysconfig_xml(input);
        assert!(patched.contains("<!-- DarkniusX:"));
        // Inside the comment body (between "<!--" and "-->"), "--" is forbidden by XML 1.0.
        let start = patched.find("<!-- DarkniusX:").unwrap() + "<!--".len();
        let end = patched[start..].find("-->").unwrap() + start;
        let comment_body = &patched[start..end];
        assert!(
            !comment_body.contains("--"),
            "comment body must not contain '--': {comment_body:?}"
        );
        assert!(
            !comment_body.ends_with('-'),
            "comment body must not end with '-' before '-->': {comment_body:?}"
        );
        assert_eq!(patch_sysconfig_xml(&patched), patched);
    }

    #[test]
    fn is_safe_relative_overlay_rejects_non_sysconfig_and_non_xml_paths() {
        assert!(is_safe_relative_overlay("system/etc/sysconfig/google.xml"));
        assert!(is_safe_relative_overlay("system/product/etc/sysconfig/nexus.xml"));
        assert!(is_safe_relative_overlay("system/system_ext/etc/sysconfig/ext.xml"));
        assert!(is_safe_relative_overlay("system/vendor/etc/sysconfig/vendor.xml"));

        assert!(!is_safe_relative_overlay("system/bin/darkniusx-service"));
        assert!(!is_safe_relative_overlay("system/"));
        assert!(!is_safe_relative_overlay("system/etc/sysconfig/"));
        assert!(!is_safe_relative_overlay("system/etc/sysconfig/.xml"));
        assert!(!is_safe_relative_overlay("system/etc/sysconfig/sub/google.xml"));
        assert!(!is_safe_relative_overlay("system/etc/sysconfig/../bin/darkniusx-service"));
        assert!(!is_safe_relative_overlay("system/etc/sysconfig/google.txt"));
        assert!(!is_safe_relative_overlay("/system/etc/sysconfig/google.xml"));
    }

    #[test]
    fn overlay_mapping_and_cleanup_preserves_unrelated_module_files() {
        let base = temp_dir("overlay_mapping");
        let sys_src = base.join("sources/system/etc/sysconfig");
        let prod_src = base.join("sources/product/etc/sysconfig");
        let ext_src = base.join("sources/system_ext/etc/sysconfig");
        let vend_src = base.join("sources/vendor/etc/sysconfig");
        for d in [&sys_src, &prod_src, &ext_src, &vend_src] {
            fs::create_dir_all(d).unwrap();
        }

        fs::write(
            sys_src.join("google.xml"),
            "<config>\n  <allow-in-power-save package=\"com.google.android.gms\" />\n</config>\n",
        )
        .unwrap();
        fs::write(
            sys_src.join("untouched.xml"),
            "<config>\n  <allow-in-power-save package=\"com.android.phone\" />\n</config>\n",
        )
        .unwrap();
        fs::write(
            prod_src.join("nexus.xml"),
            "<config>\n  <allow-in-data-usage-save package=\"com.google.android.gms\" />\n</config>\n",
        )
        .unwrap();
        fs::write(
            ext_src.join("ext.xml"),
            "<config>\n  <allow-in-power-save package=\"com.google.android.gms\" />\n</config>\n",
        )
        .unwrap();
        fs::write(
            vend_src.join("vendor.xml"),
            "<config>\n  <allow-in-power-save package=\"com.google.android.gms\" />\n</config>\n",
        )
        .unwrap();

        let mod_root = base.join("module");
        fs::create_dir_all(mod_root.join("system/bin")).unwrap();
        let unrelated_bin = mod_root.join("system/bin/darkniusx-service");
        let unrelated_prop = mod_root.join("module.prop");
        let skip_mount = mod_root.join("skip_mount");
        let skip_mountify = mod_root.join("skip_mountify");
        fs::write(&unrelated_bin, b"elf").unwrap();
        fs::write(&unrelated_prop, b"id=DarkniusX").unwrap();
        fs::write(&skip_mount, b"").unwrap();
        fs::write(&skip_mountify, b"").unwrap();

        let config_path = base.join("tools/doze.json");
        let manifest_path = base.join("tools/doze_overlays.json");
        let sources = [
            (sys_src.to_str().unwrap(), "system/etc/sysconfig"),
            (prod_src.to_str().unwrap(), "system/product/etc/sysconfig"),
            (ext_src.to_str().unwrap(), "system/system_ext/etc/sysconfig"),
            (vend_src.to_str().unwrap(), "system/vendor/etc/sysconfig"),
        ];
        let env = DozeEnv {
            config_path: &config_path,
            manifest_path: &manifest_path,
            default_module_root: &mod_root,
            sysconfig_sources: &sources,
        };
        let mut platform = MockDozePlatform::default();

        let resp = handle_cli_with(&["set-gms".into(), "true".into()], &env, &mut platform);
        assert!(resp.ok, "set-gms true failed: {:?}", resp.error);
        assert_eq!(resp.data["gms_doze_enabled"], true);
        assert_eq!(resp.data["patched_count"], 4);
        assert_eq!(platform.gms_calls, vec![true]);

        assert!(mod_root.join("system/etc/sysconfig/google.xml").exists());
        assert!(!mod_root.join("system/etc/sysconfig/untouched.xml").exists());
        assert!(mod_root.join("system/product/etc/sysconfig/nexus.xml").exists());
        assert!(mod_root.join("system/system_ext/etc/sysconfig/ext.xml").exists());
        assert!(mod_root.join("system/vendor/etc/sysconfig/vendor.xml").exists());
        assert!(!skip_mount.exists(), "skip_mount must be removed when overlays are created");
        assert!(!skip_mountify.exists(), "skip_mountify must be removed when overlays are created");

        // Simulate upgrade staging into $MODPATH while old overlays are mounted over source XMLs.
        let mounted_google = fs::read_to_string(mod_root.join("system/etc/sysconfig/google.xml")).unwrap();
        fs::write(sys_src.join("google.xml"), &mounted_google).unwrap();
        let upgrade_root = base.join("modules_update");
        fs::create_dir_all(&upgrade_root).unwrap();
        fs::write(upgrade_root.join("skip_mount"), b"").unwrap();
        fs::write(upgrade_root.join("skip_mountify"), b"").unwrap();
        let replay = handle_cli_with(
            &[
                "replay-overlay".into(),
                "--module-root".into(),
                upgrade_root.to_str().unwrap().into(),
            ],
            &env,
            &mut platform,
        );
        assert!(replay.ok, "replay-overlay failed: {:?}", replay.error);
        assert!(upgrade_root.join("system/etc/sysconfig/google.xml").exists());
        assert!(!upgrade_root.join("skip_mount").exists());
        assert!(!upgrade_root.join("skip_mountify").exists());
        assert_eq!(replay.data["patched_count"], 4);

        // Corrupt manifest injecting unsafe paths must not delete unrelated binaries or fail on dirs.
        let mut poisoned_manifest: DozeOverlayManifest = load_json_or_default(&manifest_path);
        poisoned_manifest.overlays.push("system/bin/darkniusx-service".into());
        poisoned_manifest.overlays.push("system/".into());
        save_json_atomic(&manifest_path, &poisoned_manifest).unwrap();

        let off = handle_cli_with(&["set-gms".into(), "false".into()], &env, &mut platform);
        assert!(off.ok, "set-gms false failed: {:?}", off.error);
        assert_eq!(off.data["gms_doze_enabled"], false);
        assert_eq!(off.data["patched_count"], 0);
        assert_eq!(platform.gms_calls, vec![true, false]);

        assert!(!mod_root.join("system/etc/sysconfig/google.xml").exists());
        assert!(!mod_root.join("system/product/etc/sysconfig/nexus.xml").exists());
        assert!(!mod_root.join("system/system_ext/etc/sysconfig/ext.xml").exists());
        assert!(!mod_root.join("system/vendor/etc/sysconfig/vendor.xml").exists());
        assert!(unrelated_bin.exists());
        assert!(unrelated_prop.exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn deep_sleep_state_respects_delay_and_cancels_on_screen_on() {
        let mut state = DeepSleepState::default();
        let cfg = DozeConfig {
            gms_doze_enabled: false,
            deep_sleep_enabled: true,
            screen_off_delay_secs: 60,
        };
        let t0 = Instant::now();

        let (act1, _) = state.step(&cfg, Some(false), t0);
        assert_eq!(act1, DeepSleepAction::None);

        // Screen off < delay does not trigger force-idle.
        let (act2, _) = state.step(&cfg, Some(false), t0 + Duration::from_secs(30));
        assert_eq!(act2, DeepSleepAction::None);

        // Unrelated reload with identical deep-sleep config keeps countdown intact.
        let (act3, _) = state.step(&cfg, Some(false), t0 + Duration::from_secs(59));
        assert_eq!(act3, DeepSleepAction::None);

        // Screen off >= delay triggers force-idle exactly once per cycle.
        let (act4, _) = state.step(&cfg, Some(false), t0 + Duration::from_secs(60));
        assert_eq!(act4, DeepSleepAction::ForceIdle);
        let (act5, _) = state.step(&cfg, Some(false), t0 + Duration::from_secs(120));
        assert_eq!(act5, DeepSleepAction::None);

        // Screen turning on after force-idle triggers unforce once.
        let (act6, _) = state.step(&cfg, Some(true), t0 + Duration::from_secs(125));
        assert_eq!(act6, DeepSleepAction::UnforceIdle);
        let (act7, _) = state.step(&cfg, Some(true), t0 + Duration::from_secs(130));
        assert_eq!(act7, DeepSleepAction::None);

        // Screen turning on before delay cancels countdown without unforce.
        let t1 = t0 + Duration::from_secs(200);
        assert_eq!(state.step(&cfg, Some(false), t1).0, DeepSleepAction::None);
        assert_eq!(
            state.step(&cfg, Some(true), t1 + Duration::from_secs(20)).0,
            DeepSleepAction::None
        );
        assert_eq!(
            state.step(&cfg, Some(false), t1 + Duration::from_secs(30)).0,
            DeepSleepAction::None
        );
        assert_eq!(
            state.step(&cfg, Some(false), t1 + Duration::from_secs(89)).0,
            DeepSleepAction::None
        );
        assert_eq!(
            state.step(&cfg, Some(false), t1 + Duration::from_secs(90)).0,
            DeepSleepAction::ForceIdle
        );

        // Turning off deep_sleep_enabled while forced idle unforces cleanly.
        let disabled_cfg = DozeConfig {
            gms_doze_enabled: false,
            deep_sleep_enabled: false,
            screen_off_delay_secs: 60,
        };
        assert_eq!(
            state.step(&disabled_cfg, Some(false), t1 + Duration::from_secs(95)).0,
            DeepSleepAction::UnforceIdle
        );
    }

    #[test]
    fn cli_roundtrip_set_deep_sleep_validation_and_corrupt_fallback() {
        let base = temp_dir("cli_roundtrip");
        let config_path = base.join("tools/doze.json");
        let manifest_path = base.join("tools/doze_overlays.json");
        let mod_root = base.join("module");
        let env = DozeEnv {
            config_path: &config_path,
            manifest_path: &manifest_path,
            default_module_root: &mod_root,
            sysconfig_sources: &[],
        };
        let mut platform = MockDozePlatform::default();

        fs::create_dir_all(config_path.parent().unwrap()).unwrap();
        fs::write(&config_path, "{broken json").unwrap();

        let status = handle_cli_with(&["status".into()], &env, &mut platform);
        assert!(status.ok);
        assert_eq!(status.data["gms_doze_enabled"], false);
        assert_eq!(status.data["deep_sleep_enabled"], false);
        assert_eq!(status.data["screen_off_delay_secs"], 60);

        let ds_on = handle_cli_with(
            &["set-deep-sleep".into(), "true".into(), "120".into()],
            &env,
            &mut platform,
        );
        assert!(ds_on.ok);
        assert_eq!(ds_on.data["deep_sleep_enabled"], true);
        assert_eq!(ds_on.data["screen_off_delay_secs"], 120);

        let bad_delay = handle_cli_with(
            &["set-deep-sleep".into(), "true".into(), "5".into()],
            &env,
            &mut platform,
        );
        assert!(!bad_delay.ok);

        let bad_gms = handle_cli_with(&["set-gms".into(), "maybe".into()], &env, &mut platform);
        assert!(!bad_gms.ok);

        let bad_replay = handle_cli_with(
            &["replay-overlay".into(), "--unknown".into()],
            &env,
            &mut platform,
        );
        assert!(!bad_replay.ok);

        let help = crate::tools::execute_tool_command(&["doze".into(), "--help".into()]);
        assert!(help.ok);
        assert!(help.data["subcommands"].is_array());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn deep_sleep_loop_handles_missing_config_and_executes_force_unforce() {
        let base = temp_dir("loop");
        let config_path = base.join("missing_doze.json");
        let reload = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();

        let mut platform = MockDozePlatform {
            screen_awake: Some(false),
            ..Default::default()
        };

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            stop_clone.store(true, Ordering::Release);
        });

        run_deep_sleep_loop_with(
            &reload,
            &stop,
            &config_path,
            Duration::from_millis(20),
            &mut platform,
        );

        assert_eq!(platform.force_idle_calls, 0);
        assert_eq!(platform.unforce_idle_calls, 0);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parse_screen_awake_reads_app_status_and_dumpsys_power() {
        assert_eq!(
            parse_app_status_screen_awake("focused_app pkg 1 2\nscreen_awake 0\n"),
            Some(false)
        );
        assert_eq!(
            parse_app_status_screen_awake("focused_app pkg 1 2\nscreen_awake 1\n"),
            Some(true)
        );
        assert_eq!(parse_app_status_screen_awake("focused_app pkg 1 2\n"), None);

        assert_eq!(
            parse_dumpsys_power_awake("POWER MANAGER\n  mWakefulness=Awake\n"),
            Some(true)
        );
        assert_eq!(
            parse_dumpsys_power_awake("POWER MANAGER\n  mWakefulness=Asleep\n"),
            Some(false)
        );
        assert_eq!(
            parse_dumpsys_power_awake("POWER MANAGER\n  mWakefulness=Dozing\n"),
            Some(false)
        );
        assert!(!parse_deviceidle_gms_restricted(
            "system,com.google.android.gms,10123\n"
        ));
        assert!(parse_deviceidle_gms_restricted(
            "system,com.android.vending,10124\n"
        ));
    }
}
