// Copyright (C) 2026-2027 Zexshia
// Modified by Raffxzr for DarkniusX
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

//! Shared JSON configuration for DarkniusX daemons and CLI utilities.

pub mod experimental;
pub mod spoof;
pub mod thermal;

use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

pub const CONFIG_ROOT: &str = "/data/adb/.config/DarkniusX";
pub const CONFIG_DIR: &str = CONFIG_ROOT;
pub const API_DIR: &str = "/data/adb/.config/DarkniusX/API";
pub const TOOLS_DIR: &str = "/data/adb/.config/DarkniusX/tools";
pub const CONFIG_PATH: &str = "/data/adb/.config/DarkniusX/config.json";
pub const CONFIG_LOCK_PATH: &str = "/data/adb/.config/DarkniusX/.config.lock";
pub const APP_API_DIR: &str = "/data/data/zr.darkniusx/API";
pub const APP_CONFIG_MIRROR_PATH: &str = "/data/data/zr.darkniusx/API/config.json";

static TMP_SEQ: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DarkniusConfig {
    pub version: u32,

    pub soc_type: Option<u8>,
    pub debug_mode: bool,
    pub disable_tweak: bool,

    pub auto_mode: bool,
    pub drop_foreground: bool,
    pub profile_notifications: bool,
    pub show_toast: bool,
    pub force_sidepanel: bool,

    pub cpu_limit: bool,
    pub freq_offset: String,
    pub gpu_freq_offset: String,

    pub default_cpu_gov: String,
    pub custom_default_cpu_gov: String,
    pub custom_powersave_cpu_gov: String,
    pub custom_performance_cpu_gov: String,

    pub default_io: String,
    pub custom_default_io: String,
    pub custom_powersave_io: String,
    pub custom_performance_io: String,

    pub default_mali_gov: String,
    pub custom_default_mali_gov: String,
    pub custom_powersave_mali_gov: String,
    pub custom_performance_mali_gov: String,

    pub renderer: String,
    pub scheme_config: String,
    pub sfl: bool,
    pub mali_sched: bool,

    pub app_preload: bool,
    pub preload_budget: String,
    pub clear_bg: bool,
    pub app_priority: bool,
    pub dnd: bool,
    pub fstrim: bool,
    pub thermalcore: bool,

    pub schedtunes: bool,
    pub walttunes: bool,
    pub justintime: bool,
    pub disable_trace: bool,
    pub kill_logd: bool,
    pub disable_thermal: bool,
    pub use_fpsgo: bool,
    pub fpsged: bool,

    #[serde(alias = "bypass_chg")]
    pub standby_chg: bool,
    #[serde(alias = "bypass_path")]
    pub standby_path: String,
}

pub type AZenithConfig = DarkniusConfig;

impl Default for DarkniusConfig {
    fn default() -> Self {
        Self {
            version: 1,

            soc_type: None,
            debug_mode: false,
            disable_tweak: false,

            auto_mode: true,
            drop_foreground: false,
            profile_notifications: true,
            show_toast: false,
            force_sidepanel: false,

            cpu_limit: false,
            freq_offset: "Disabled".to_string(),
            gpu_freq_offset: "Disabled".to_string(),

            default_cpu_gov: String::new(),
            custom_default_cpu_gov: String::new(),
            custom_powersave_cpu_gov: String::new(),
            custom_performance_cpu_gov: String::new(),

            default_io: String::new(),
            custom_default_io: String::new(),
            custom_powersave_io: String::new(),
            custom_performance_io: String::new(),

            default_mali_gov: String::new(),
            custom_default_mali_gov: String::new(),
            custom_powersave_mali_gov: String::new(),
            custom_performance_mali_gov: String::new(),

            renderer: "default".to_string(),
            scheme_config: "1000 1000 1000 1000".to_string(),
            sfl: false,
            mali_sched: false,

            app_preload: false,
            preload_budget: "500M".to_string(),
            clear_bg: false,
            app_priority: true,
            dnd: false,
            fstrim: false,
            thermalcore: true,

            schedtunes: false,
            walttunes: false,
            justintime: false,
            disable_trace: false,
            kill_logd: false,
            disable_thermal: false,
            use_fpsgo: false,
            fpsged: false,

            standby_chg: false,
            standby_path: "NEED_SETUP".to_string(),
        }
    }
}

pub fn parse_bool_flexible(val: &str) -> Option<bool> {
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl DarkniusConfig {
    pub fn get_key(&self, key: &str) -> Result<String, String> {
        match key {
            "version" => Ok(self.version.to_string()),
            "soc_type" => Ok(self
                .soc_type
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".to_string())),
            "debug_mode" => Ok(self.debug_mode.to_string()),
            "disable_tweak" => Ok(self.disable_tweak.to_string()),
            "auto_mode" => Ok(self.auto_mode.to_string()),
            "drop_foreground" => Ok(self.drop_foreground.to_string()),
            "profile_notifications" => Ok(self.profile_notifications.to_string()),
            "show_toast" => Ok(self.show_toast.to_string()),
            "force_sidepanel" => Ok(self.force_sidepanel.to_string()),
            "cpu_limit" => Ok(self.cpu_limit.to_string()),
            "freq_offset" => Ok(self.freq_offset.clone()),
            "gpu_freq_offset" => Ok(self.gpu_freq_offset.clone()),
            "default_cpu_gov" => Ok(self.default_cpu_gov.clone()),
            "custom_default_cpu_gov" => Ok(self.custom_default_cpu_gov.clone()),
            "custom_powersave_cpu_gov" => Ok(self.custom_powersave_cpu_gov.clone()),
            "custom_performance_cpu_gov" => Ok(self.custom_performance_cpu_gov.clone()),
            "default_io" => Ok(self.default_io.clone()),
            "custom_default_io" => Ok(self.custom_default_io.clone()),
            "custom_powersave_io" => Ok(self.custom_powersave_io.clone()),
            "custom_performance_io" => Ok(self.custom_performance_io.clone()),
            "default_mali_gov" => Ok(self.default_mali_gov.clone()),
            "custom_default_mali_gov" => Ok(self.custom_default_mali_gov.clone()),
            "custom_powersave_mali_gov" => Ok(self.custom_powersave_mali_gov.clone()),
            "custom_performance_mali_gov" => Ok(self.custom_performance_mali_gov.clone()),
            "renderer" => Ok(self.renderer.clone()),
            "scheme_config" => Ok(self.scheme_config.clone()),
            "sfl" => Ok(self.sfl.to_string()),
            "mali_sched" => Ok(self.mali_sched.to_string()),
            "app_preload" => Ok(self.app_preload.to_string()),
            "preload_budget" => Ok(self.preload_budget.clone()),
            "clear_bg" => Ok(self.clear_bg.to_string()),
            "app_priority" => Ok(self.app_priority.to_string()),
            "dnd" => Ok(self.dnd.to_string()),
            "fstrim" => Ok(self.fstrim.to_string()),
            "thermalcore" => Ok(self.thermalcore.to_string()),
            "schedtunes" => Ok(self.schedtunes.to_string()),
            "walttunes" => Ok(self.walttunes.to_string()),
            "justintime" => Ok(self.justintime.to_string()),
            "disable_trace" => Ok(self.disable_trace.to_string()),
            "kill_logd" => Ok(self.kill_logd.to_string()),
            "disable_thermal" => Ok(self.disable_thermal.to_string()),
            "use_fpsgo" => Ok(self.use_fpsgo.to_string()),
            "fpsged" => Ok(self.fpsged.to_string()),
            "standby_chg" | "bypass_chg" => Ok(self.standby_chg.to_string()),
            "standby_path" | "bypass_path" => Ok(self.standby_path.clone()),
            _ => Err(format!("unknown config key: {key}")),
        }
    }

    pub fn set_key(&mut self, key: &str, val: &str) -> Result<(), String> {
        let parse_b = |k: &str, v: &str| -> Result<bool, String> {
            parse_bool_flexible(v).ok_or_else(|| format!("invalid bool for {k}: {v}"))
        };

        match key {
            "version" => {
                self.version = val
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid u32 for version: {val}"))?;
            }
            "soc_type" => {
                let trimmed = val.trim();
                if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") || trimmed.eq_ignore_ascii_case("none") {
                    self.soc_type = None;
                } else {
                    self.soc_type = Some(
                        trimmed
                            .parse::<u8>()
                            .map_err(|_| format!("invalid u8 for soc_type: {val}"))?,
                    );
                }
            }
            "debug_mode" => self.debug_mode = parse_b(key, val)?,
            "disable_tweak" => self.disable_tweak = parse_b(key, val)?,
            "auto_mode" => self.auto_mode = parse_b(key, val)?,
            "drop_foreground" => self.drop_foreground = parse_b(key, val)?,
            "profile_notifications" => self.profile_notifications = parse_b(key, val)?,
            "show_toast" => self.show_toast = parse_b(key, val)?,
            "force_sidepanel" => self.force_sidepanel = parse_b(key, val)?,
            "cpu_limit" => self.cpu_limit = parse_b(key, val)?,
            "freq_offset" => self.freq_offset = val.to_string(),
            "gpu_freq_offset" => self.gpu_freq_offset = val.to_string(),
            "default_cpu_gov" => self.default_cpu_gov = val.to_string(),
            "custom_default_cpu_gov" => self.custom_default_cpu_gov = val.to_string(),
            "custom_powersave_cpu_gov" => self.custom_powersave_cpu_gov = val.to_string(),
            "custom_performance_cpu_gov" => self.custom_performance_cpu_gov = val.to_string(),
            "default_io" => self.default_io = val.to_string(),
            "custom_default_io" => self.custom_default_io = val.to_string(),
            "custom_powersave_io" => self.custom_powersave_io = val.to_string(),
            "custom_performance_io" => self.custom_performance_io = val.to_string(),
            "default_mali_gov" => self.default_mali_gov = val.to_string(),
            "custom_default_mali_gov" => self.custom_default_mali_gov = val.to_string(),
            "custom_powersave_mali_gov" => self.custom_powersave_mali_gov = val.to_string(),
            "custom_performance_mali_gov" => self.custom_performance_mali_gov = val.to_string(),
            "renderer" => self.renderer = val.to_string(),
            "scheme_config" => self.scheme_config = val.to_string(),
            "sfl" => self.sfl = parse_b(key, val)?,
            "mali_sched" => self.mali_sched = parse_b(key, val)?,
            "app_preload" => self.app_preload = parse_b(key, val)?,
            "preload_budget" => self.preload_budget = val.to_string(),
            "clear_bg" => self.clear_bg = parse_b(key, val)?,
            "app_priority" => self.app_priority = parse_b(key, val)?,
            "dnd" => self.dnd = parse_b(key, val)?,
            "fstrim" => self.fstrim = parse_b(key, val)?,
            "thermalcore" => self.thermalcore = parse_b(key, val)?,
            "schedtunes" => self.schedtunes = parse_b(key, val)?,
            "walttunes" => self.walttunes = parse_b(key, val)?,
            "justintime" => self.justintime = parse_b(key, val)?,
            "disable_trace" => self.disable_trace = parse_b(key, val)?,
            "kill_logd" => self.kill_logd = parse_b(key, val)?,
            "disable_thermal" => self.disable_thermal = parse_b(key, val)?,
            "use_fpsgo" => self.use_fpsgo = parse_b(key, val)?,
            "fpsged" => self.fpsged = parse_b(key, val)?,
            "standby_chg" | "bypass_chg" => self.standby_chg = parse_b(key, val)?,
            "standby_path" | "bypass_path" => self.standby_path = val.to_string(),
            _ => return Err(format!("unknown config key: {key}")),
        }
        Ok(())
    }

    /// Apply a legacy `persist.sys.darkniusx*` property; returns `true` if the key matched.
    pub fn apply_legacy_prop(&mut self, prop_name: &str, raw_val: &str) -> bool {
        let val = raw_val.trim();
        if val.is_empty() {
            return false;
        }
        match prop_name {
            "persist.sys.darkniusx.soctype" | "persist.sys.darkniusxdebug.soctype" => {
                if let Ok(v) = val.parse::<u8>() {
                    self.soc_type = Some(v);
                    return true;
                }
                false
            }
            "persist.sys.darkniusx.debugmode" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.debug_mode = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusx.disabletweak" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.disable_tweak = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.AIenabled" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.auto_mode = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusx.dropforeground" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.drop_foreground = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusx.profilenotifications" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.profile_notifications = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.showtoast" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.show_toast = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusx.force_sidepanel" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.force_sidepanel = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.cpulimit" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.cpu_limit = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.freqoffset" => {
                self.freq_offset = val.to_string();
                true
            }
            "persist.sys.darkniusxconf.gpufreqoffset" => {
                self.gpu_freq_offset = val.to_string();
                true
            }
            "persist.sys.darkniusx.default_cpu_gov" => {
                self.default_cpu_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_default_cpu_gov" => {
                self.custom_default_cpu_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_powersave_cpu_gov" => {
                self.custom_powersave_cpu_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_performance_cpu_gov" => {
                self.custom_performance_cpu_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.default_balanced_IO" => {
                self.default_io = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_default_balanced_IO" => {
                self.custom_default_io = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_powersave_IO" => {
                self.custom_powersave_io = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_performance_IO" => {
                self.custom_performance_io = val.to_string();
                true
            }
            "persist.sys.darkniusx.default_maligpu_gov" => {
                self.default_mali_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_default_maligpu_gov" => {
                self.custom_default_mali_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_powersave_maligpu_gov" => {
                self.custom_powersave_mali_gov = val.to_string();
                true
            }
            "persist.sys.darkniusx.custom_performance_maligpu_gov" => {
                self.custom_performance_mali_gov = val.to_string();
                true
            }
            "persist.sys.darkniusxconf.renderer" => {
                self.renderer = val.to_string();
                true
            }
            "persist.sys.darkniusxconf.schemeconfig" => {
                self.scheme_config = val.to_string();
                true
            }
            "persist.sys.darkniusxconf.SFL" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.sfl = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.malisched" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.mali_sched = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.APreload" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.app_preload = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.preloadbudget" => {
                self.preload_budget = val.to_string();
                true
            }
            "persist.sys.darkniusxconf.clearbg" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.clear_bg = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.iosched" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.app_priority = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.dnd" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.dnd = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.fstrim" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.fstrim = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.thermalcore" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.thermalcore = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.schedtunes" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.schedtunes = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.walttunes" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.walttunes = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.justintime" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.justintime = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.disabletrace" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.disable_trace = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.logd" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.kill_logd = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.DThermal" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.disable_thermal = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.usefpsgo" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.use_fpsgo = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.fpsged" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.fpsged = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.bypasschg" => {
                if let Some(b) = parse_bool_flexible(val) {
                    self.standby_chg = b;
                    return true;
                }
                false
            }
            "persist.sys.darkniusxconf.bypasspath" => {
                self.standby_path = val.to_string();
                true
            }
            _ => false,
        }
    }
}

struct FlockGuard {
    file: File,
}

impl FlockGuard {
    fn acquire(lock_path: &Path) -> io::Result<Self> {
        if let Some(parent) = lock_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { file })
    }
}

impl Drop for FlockGuard {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

fn chmod_c(path: &Path, mode: u32) {
    if let Some(s) = path.to_str() {
        if let Ok(c) = CString::new(s) {
            unsafe {
                libc::chmod(c.as_ptr(), mode as libc::mode_t);
            }
        }
    }
}

/// Atomically write `bytes` to `dest` via a same-directory temp file, `fsync`, and `rename`.
pub fn write_atomic_in_dir(dest: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "dest has no parent"))?;
    fs::create_dir_all(parent)?;

    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.json");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_path = parent.join(format!(".{file_name}.{pid}.{seq}.tmp"));

    let mut tmp_file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp_path)?;

    if let Err(e) = tmp_file.write_all(bytes).and_then(|_| tmp_file.sync_all()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(tmp_file);

    chmod_c(&tmp_path, mode);

    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    chmod_c(dest, mode);
    Ok(())
}

/// Best-effort atomic mirror of `config.json` into the manager app's API dir,
/// inheriting its uid/gid and SELinux context.
pub fn mirror_to_app_api(mirror_path: &Path, bytes: &[u8]) {
    let Some(api_dir) = mirror_path.parent() else {
        return;
    };
    let Some(app_data_dir) = api_dir.parent() else {
        return;
    };

    let Some(app_meta) = fs::metadata(app_data_dir).ok() else {
        return;
    };
    let _ = fs::create_dir_all(api_dir);
    chmod_c(api_dir, 0o777);

    if write_atomic_in_dir(mirror_path, bytes, 0o644).is_err() {
        return;
    }

    // Match the manager app's uid/gid and SELinux label so the unprivileged app can read the mirror.
    {
        let meta = &app_meta;
        let uid = meta.uid();
        let gid = meta.gid();
        if let Some(s) = mirror_path.to_str() {
            if let Ok(c) = CString::new(s) {
                unsafe {
                    libc::chown(c.as_ptr(), uid, gid);
                }
            }
        }
        copy_selinux_context(app_data_dir, api_dir);
        copy_selinux_context(app_data_dir, mirror_path);
    }
    chmod_c(mirror_path, 0o644);
}

fn copy_selinux_context(src: &Path, dst: &Path) {
    let (Some(src_s), Some(dst_s)) = (src.to_str(), dst.to_str()) else {
        return;
    };
    let (Ok(c_src), Ok(c_dst), Ok(c_attr)) = (
        CString::new(src_s),
        CString::new(dst_s),
        CString::new("security.selinux"),
    ) else {
        return;
    };

    let mut buf = [0u8; 256];
    let len = unsafe {
        libc::getxattr(
            c_src.as_ptr(),
            c_attr.as_ptr(),
            buf.as_mut_ptr() as *mut libc::c_void,
            buf.len(),
        )
    };
    if len > 0 {
        unsafe {
            libc::setxattr(
                c_dst.as_ptr(),
                c_attr.as_ptr(),
                buf.as_ptr() as *const libc::c_void,
                len as usize,
                0,
            );
        }
    }
}

/// Load `CONFIG_PATH`, falling back to defaults if missing or invalid.
pub fn load() -> DarkniusConfig {
    load_from(Path::new(CONFIG_PATH))
}

/// Load `path`, falling back to defaults on error.
pub fn load_from(path: &Path) -> DarkniusConfig {
    try_load_from(path).unwrap_or_default()
}

pub fn try_load_from(path: &Path) -> io::Result<DarkniusConfig> {
    let content = fs::read_to_string(path)?;
    serde_json::from_str::<DarkniusConfig>(&content)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Atomically update `CONFIG_PATH` under `flock` and mirror to the app API dir.
pub fn update<F>(mutator: F) -> io::Result<DarkniusConfig>
where
    F: FnOnce(&mut DarkniusConfig),
{
    update_at(
        Path::new(CONFIG_PATH),
        Path::new(CONFIG_LOCK_PATH),
        Some(Path::new(APP_CONFIG_MIRROR_PATH)),
        mutator,
    )
}

/// Atomically overwrite `CONFIG_PATH` under `flock` and mirror to the app API dir.
pub fn save(cfg: &DarkniusConfig) -> io::Result<()> {
    let cloned = cfg.clone();
    update(|c| *c = cloned).map(|_| ())
}

/// Sync `CONFIG_PATH` to `/data/data/zr.darkniusx/API/config.json` (used by `--setup-access`).
pub fn sync_mirror() {
    if let Ok(bytes) = fs::read(CONFIG_PATH) {
        mirror_to_app_api(Path::new(APP_CONFIG_MIRROR_PATH), &bytes);
    }
}

pub fn update_at<F>(
    config_path: &Path,
    lock_path: &Path,
    mirror_path: Option<&Path>,
    mutator: F,
) -> io::Result<DarkniusConfig>
where
    F: FnOnce(&mut DarkniusConfig),
{
    let _guard = FlockGuard::acquire(lock_path)?;

    let mut cfg = try_load_from(config_path).unwrap_or_default();
    mutator(&mut cfg);

    let mut json = serde_json::to_string_pretty(&cfg)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    json.push('\n');

    write_atomic_in_dir(config_path, json.as_bytes(), 0o644)?;

    if let Some(mirror) = mirror_path {
        mirror_to_app_api(mirror, json.as_bytes());
    }

    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_order_and_defaults_serialize_cleanly() {
        let cfg = DarkniusConfig::default();
        let json = serde_json::to_string_pretty(&cfg).unwrap();

        let idx_version = json.find("\"version\"").unwrap();
        let idx_soc = json.find("\"soc_type\"").unwrap();
        let idx_auto = json.find("\"auto_mode\"").unwrap();
        let idx_cpu_limit = json.find("\"cpu_limit\"").unwrap();
        let idx_freq_offset = json.find("\"freq_offset\"").unwrap();
        let idx_gpu_freq_offset = json.find("\"gpu_freq_offset\"").unwrap();
        let idx_def_cpu = json.find("\"default_cpu_gov\"").unwrap();
        let idx_def_io = json.find("\"default_io\"").unwrap();
        let idx_def_mali = json.find("\"default_mali_gov\"").unwrap();
        let idx_renderer = json.find("\"renderer\"").unwrap();
        let idx_preload = json.find("\"app_preload\"").unwrap();
        let idx_sched = json.find("\"schedtunes\"").unwrap();
        let idx_standby = json.find("\"standby_chg\"").unwrap();
        let idx_path = json.find("\"standby_path\"").unwrap();

        assert!(idx_version < idx_soc);
        assert!(idx_soc < idx_auto);
        assert!(idx_auto < idx_cpu_limit);
        assert!(idx_cpu_limit < idx_freq_offset);
        assert!(idx_freq_offset < idx_gpu_freq_offset);
        assert!(idx_gpu_freq_offset < idx_def_cpu);
        assert!(idx_def_cpu < idx_def_io);
        assert!(idx_def_io < idx_def_mali);
        assert!(idx_def_mali < idx_renderer);
        assert!(idx_renderer < idx_preload);
        assert!(idx_preload < idx_sched);
        assert!(idx_sched < idx_standby);
        assert!(idx_standby < idx_path);
    }

    #[test]
    fn atomic_update_and_mirror_work() {
        let dir = std::env::temp_dir().join(format!("darkniusx_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let cfg_path = dir.join("config.json");
        let lock_path = dir.join(".config.lock");
        let app_data_dir = dir.join("app_data");
        let mirror_dir = app_data_dir.join("API");
        let mirror_path = mirror_dir.join("config.json");

        // Mirror skips when the manager app data directory does not exist yet.
        let _ = update_at(&cfg_path, &lock_path, Some(&mirror_path), |c| {
            c.soc_type = Some(1);
        })
        .unwrap();
        assert!(!mirror_path.exists());

        fs::create_dir_all(&app_data_dir).unwrap();

        let updated = update_at(&cfg_path, &lock_path, Some(&mirror_path), |c| {
            c.soc_type = Some(2);
            c.freq_offset = "80".to_string();
            c.gpu_freq_offset = "90".to_string();
            c.standby_chg = true;
        })
        .unwrap();

        assert_eq!(updated.soc_type, Some(2));
        assert_eq!(updated.freq_offset, "80");
        assert_eq!(updated.gpu_freq_offset, "90");
        assert!(updated.standby_chg);

        let loaded = try_load_from(&cfg_path).unwrap();
        assert_eq!(loaded, updated);

        let mirrored = try_load_from(&mirror_path).unwrap();
        assert_eq!(mirrored, updated);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gpu_freq_offset_key_and_legacy_prop_roundtrip() {
        let mut cfg = DarkniusConfig::default();
        assert_eq!(cfg.get_key("gpu_freq_offset").unwrap(), "Disabled");

        cfg.set_key("gpu_freq_offset", "80").unwrap();
        assert_eq!(cfg.get_key("gpu_freq_offset").unwrap(), "80");

        assert!(cfg.apply_legacy_prop("persist.sys.darkniusxconf.gpufreqoffset", "70"));
        assert_eq!(cfg.gpu_freq_offset, "70");

        // Older config.json files without gpu_freq_offset default cleanly to Disabled.
        let legacy: DarkniusConfig = serde_json::from_str(r#"{"version":1,"freq_offset":"90"}"#).unwrap();
        assert_eq!(legacy.freq_offset, "90");
        assert_eq!(legacy.gpu_freq_offset, "Disabled");
    }
}
