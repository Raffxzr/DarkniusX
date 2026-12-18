//! Direct file and logcat logger sharing the daemon's rotating log files and line format.
//! `DEBUG` writes to the verbose log only when debug mode is enabled; other levels write to the main log.

use crate::android_ffi;
use crate::utils::props::get_debugmode;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::raw::c_int;
use std::os::unix::io::AsRawFd;

/// Shared with the daemon's main rotating log.
const LOG_FILE: &str = "/data/adb/.config/DarkniusX/debug/DarkniusX.log";
const VERBOSE_FILE: &str = "/data/adb/.config/DarkniusX/debug/DarkniusXVerbose.log";
const LOG_DIR: &str = "/data/adb/.config/DarkniusX/debug";

/// Logcat tag the daemon uses for companion binaries (`LOG_TAG_PROFILE`).
const LOGCAT_TAG: &str = "DarkniusX_Profiles";

/// Must match `LOG_MAX_BYTES` / `LOG_KEEP_FILES` in `archdaemon/src/core.rs`.
const LOG_MAX_BYTES: u64 = 512 * 1024;
const LOG_KEEP_FILES: usize = 2;

/// Ignore rotation errors so logging failures never abort the profiler.
fn rotate_if_needed(path: &str) {
    let Ok(meta) = fs::metadata(path) else { return };
    if meta.len() < LOG_MAX_BYTES {
        return;
    }

    for i in (1..=LOG_KEEP_FILES).rev() {
        let src = if i == 1 { path.to_string() } else { format!("{}.{}", path, i - 1) };
        let dst = format!("{}.{}", path, i);

        let _ = fs::remove_file(&dst);
        let _ = fs::rename(&src, &dst);
    }
}

/// Append one line under an exclusive `flock` shared with the daemon.
fn append(path: &str, line: &str) {
    rotate_if_needed(path);

    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else { return };
    let fd = file.as_raw_fd();
    android_ffi::lock_fd(fd);
    let _ = file.write_all(line.as_bytes());
    android_ffi::unlock_fd(fd);
}

fn write_line(level: &str, prio: c_int, verbose: bool, component: &str, message: &str) {
    let _ = fs::create_dir_all(LOG_DIR);

    // Same fallback the daemon uses for empty component tags.
    let component = if component.is_empty() { "daemon" } else { component };

    let line = format!("{} {} [{}] {}\n", android_ffi::timestamp(), level, component, message);
    append(if verbose { VERBOSE_FILE } else { LOG_FILE }, &line);

    android_ffi::logcat(prio, LOGCAT_TAG, &format!("[{component}] {message}"));
}

/// Emitted only when debug mode is enabled; written to the verbose log.
pub fn log_debug(component: &str, message: &str) {
    if get_debugmode() {
        write_line("DEBUG", android_ffi::ANDROID_LOG_DEBUG, true, component, message);
    }
}

pub fn log_info(component: &str, message: &str) {
    write_line("INFO", android_ffi::ANDROID_LOG_INFO, false, component, message);
}

pub fn log_warn(component: &str, message: &str) {
    write_line("WARN", android_ffi::ANDROID_LOG_WARN, false, component, message);
}

pub fn log_error(component: &str, message: &str) {
    write_line("ERROR", android_ffi::ANDROID_LOG_ERROR, false, component, message);
}
