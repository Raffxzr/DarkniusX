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

//! Process and thread CPU/I/O prioritization utilities.

use crate::sysprop::set;
use std::fs;
use std::path::Path;

const IOPRIO_WHO_PROCESS: libc::c_long = 1;
const IOPRIO_CLASS_RT: libc::c_long = 1;
const IOPRIO_CLASS_BE: libc::c_long = 2;
const IOPRIO_CLASS_SHIFT: u32 = 13;

const CRITICAL_NICE: libc::c_int = -20;
const WORKER_NICE: libc::c_int = -10;
const COMPOSITOR_NICE: libc::c_int = -12;

/// Priority class for a thread inside an active game process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadTier {
    /// Main UI/game loop, GPU render, Vulkan/GL, audio, and input threads.
    Critical,
    /// General engine worker, physics, networking, and asset streaming threads.
    Worker,
    /// ART GC, JIT, profiler, and binder housekeeping threads (never promoted above game threads).
    Housekeeping,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PriorityReport {
    pub critical: usize,
    pub worker: usize,
    pub skipped: usize,
}

const HOUSEKEEPING_PATTERNS: &[&str] = &[
    "heaptaskdaemon",
    "finalizer",
    "referencequeue",
    "profile saver",
    "jit thread",
    "signal catcher",
    "jdwp",
    "adb",
    "binder:",
    "perfetto",
    "trace",
];

const CRITICAL_PATTERNS: &[&str] = &[
    "unitymain",
    "unitygfx",
    "renderthread",
    "rhithread",
    "gamethread",
    "glthread",
    "vulkan",
    "vk_",
    "opengl",
    "audio",
    "fmod",
    "wwise",
    "sound",
    "choreographer",
    "input",
    "shader",
    "frame",
    "mali",
    "adreno",
    "gputhread",
    "compositor",
];

/// Classify a game thread by its TID and `/proc/<pid>/task/<tid>/comm` name.
pub fn classify_game_thread(pid: i32, tid: i32, comm: &str) -> ThreadTier {
    if tid == pid {
        return ThreadTier::Critical;
    }
    let lower = comm.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return ThreadTier::Worker;
    }
    if HOUSEKEEPING_PATTERNS.iter().any(|p| lower.contains(p)) {
        return ThreadTier::Housekeeping;
    }
    if CRITICAL_PATTERNS.iter().any(|p| lower.contains(p)) {
        return ThreadTier::Critical;
    }
    ThreadTier::Worker
}

fn collect_task_threads_from(task_dir: &Path) -> Vec<(i32, String)> {
    let Ok(entries) = fs::read_dir(task_dir) else {
        return Vec::new();
    };
    let mut threads = Vec::new();
    for entry in entries.flatten() {
        let Ok(tid) = entry.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        if tid <= 0 {
            continue;
        }
        let comm = fs::read_to_string(entry.path().join("comm"))
            .unwrap_or_default()
            .trim()
            .to_string();
        threads.push((tid, comm));
    }
    threads.sort_unstable_by_key(|(tid, _)| *tid);
    threads
}

fn apply_tid_priority(tid: i32, nice: libc::c_int, ioprio_class: libc::c_long, ioprio_data: libc::c_long) -> bool {
    unsafe {
        let prio_rc = libc::setpriority(libc::PRIO_PROCESS, tid as u32, nice);
        if prio_rc == -1 {
            let err = std::io::Error::last_os_error();
            // Short-lived threads frequently exit between readdir and setpriority.
            if err.raw_os_error() == Some(libc::ESRCH) {
                return false;
            }
            crate::log_debug!("priority", "setpriority failed tid={} errno={}", tid, err);
            return false;
        }
        let ioprio = (ioprio_class << IOPRIO_CLASS_SHIFT) | ioprio_data;
        let io_rc = libc::syscall(
            libc::SYS_ioprio_set as libc::c_long,
            IOPRIO_WHO_PROCESS,
            tid as libc::c_long,
            ioprio,
        );
        if io_rc == -1 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(libc::ESRCH) {
                crate::log_debug!("priority", "ioprio_set failed tid={} errno={}", tid, err);
            }
        }
    }
    true
}

/// Ensure the active game PID belongs to `top-app` cgroups so ROM schedulers
/// cannot leave a game throttled in `foreground` or `background`.
fn ensure_top_app_cgroup(pid: i32) {
    let pid_str = pid.to_string();
    for path in &[
        "/dev/cpuctl/top-app/cgroup.procs",
        "/dev/cpuset/top-app/cgroup.procs",
    ] {
        if Path::new(path).exists() {
            let _ = fs::write(path, &pid_str);
        }
    }
}

/// Nudge `surfaceflinger` priority when not already boosted so frame presentation
/// remains responsive under 100% CPU contention.
pub fn boost_compositor() {
    let Ok(entries) = fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        if pid <= 1 {
            continue;
        }
        let Ok(comm) = fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        if comm.trim() == "surfaceflinger" {
            let _ = apply_tid_priority(pid, COMPOSITOR_NICE, IOPRIO_CLASS_RT, 2);
            break;
        }
    }
}

// ---------------------------------------------------------------------------
// setspid
// ---------------------------------------------------------------------------
pub fn setspid() {
    let pid = std::process::id();
    let _ = set("sys.darkniusx.service", &pid.to_string());
}

// ---------------------------------------------------------------------------
// set_priority / refresh_game_priority
// ---------------------------------------------------------------------------
fn boost_process_threads(pid: i32) -> PriorityReport {
    if pid <= 0 {
        return PriorityReport::default();
    }
    ensure_top_app_cgroup(pid);

    let task_dir = Path::new("/proc").join(pid.to_string()).join("task");
    let mut threads = collect_task_threads_from(&task_dir);
    if threads.is_empty() {
        threads.push((pid, String::new()));
    }

    let mut report = PriorityReport::default();
    for (tid, comm) in threads {
        match classify_game_thread(pid, tid, &comm) {
            ThreadTier::Critical => {
                if apply_tid_priority(tid, CRITICAL_NICE, IOPRIO_CLASS_RT, 0) {
                    report.critical += 1;
                }
            }
            ThreadTier::Worker => {
                if apply_tid_priority(tid, WORKER_NICE, IOPRIO_CLASS_BE, 0) {
                    report.worker += 1;
                }
            }
            ThreadTier::Housekeeping => {
                report.skipped += 1;
            }
        }
    }
    report
}

/// Apply initial all-thread CPU/I/O priority boost for a focused game PID and
/// keep `surfaceflinger` responsive under 100% CPU load.
pub fn set_priority(pid: i32) {
    let report = boost_process_threads(pid);
    boost_compositor();
    crate::log_info!(
        "priority",
        "game threads boosted pid={} critical={} worker={} skipped={}",
        pid,
        report.critical,
        report.worker,
        report.skipped
    );
}

/// Lightweight periodic re-scan during an active game session so late-spawned
/// Unity/Unreal/Vulkan render and worker threads also receive priority boost.
pub fn refresh_game_priority(pid: i32) -> PriorityReport {
    let report = boost_process_threads(pid);
    crate::log_debug!(
        "priority",
        "refreshed game threads pid={} critical={} worker={} skipped={}",
        pid,
        report.critical,
        report.worker,
        report.skipped
    );
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_game_thread_separates_critical_worker_and_housekeeping() {
        assert_eq!(classify_game_thread(4200, 4200, "com.game.app"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4201, "UnityMain"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4202, "UnityGfxDeviceW"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4203, "RenderThread"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4204, "RHIThread"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4205, "GameThread"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4206, "AudioTrack"), ThreadTier::Critical);
        assert_eq!(classify_game_thread(4200, 4207, "VulkanSwapchain"), ThreadTier::Critical);

        assert_eq!(classify_game_thread(4200, 4210, "Job.Worker 0"), ThreadTier::Worker);
        assert_eq!(classify_game_thread(4200, 4211, "Thread-14"), ThreadTier::Worker);
        assert_eq!(classify_game_thread(4200, 4212, ""), ThreadTier::Worker);

        assert_eq!(classify_game_thread(4200, 4220, "HeapTaskDaemon"), ThreadTier::Housekeeping);
        assert_eq!(classify_game_thread(4200, 4221, "FinalizerDaemon"), ThreadTier::Housekeeping);
        assert_eq!(classify_game_thread(4200, 4222, "Jit thread pool"), ThreadTier::Housekeeping);
        assert_eq!(classify_game_thread(4200, 4223, "Profile Saver"), ThreadTier::Housekeeping);
        assert_eq!(classify_game_thread(4200, 4224, "Binder:4200_2"), ThreadTier::Housekeeping);
    }

    #[test]
    fn collect_task_threads_reads_and_sorts_numeric_tids() {
        let base = std::env::temp_dir().join(format!("darkniusx_proc_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("5003")).unwrap();
        fs::create_dir_all(base.join("5001")).unwrap();
        fs::create_dir_all(base.join("not_a_tid")).unwrap();
        fs::write(base.join("5003/comm"), "RenderThread\n").unwrap();
        fs::write(base.join("5001/comm"), "UnityMain\n").unwrap();

        let threads = collect_task_threads_from(&base);
        assert_eq!(
            threads,
            vec![
                (5001, "UnityMain".to_string()),
                (5003, "RenderThread".to_string()),
            ]
        );
        let _ = fs::remove_dir_all(&base);
    }
}
