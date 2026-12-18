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

//! Process utilities.
use crate::sysprop::set;
use std::io::BufRead;
use std::os::unix::fs::MetadataExt;


pub fn get_pids_of(name: &str, pids: &mut [i32], max_pids: i32) -> i32 {
    get_pids_of_at(name, "/data/adb/.config/DarkniusX/background_apps", pids, max_pids)
}

pub fn get_pids_of_at(name: &str, path: &str, pids: &mut [i32], max_pids: i32) -> i32 {
    if name.is_empty() || pids.is_empty() || max_pids < 1 {
        return 0;
    }

    let Ok(fp) = std::fs::File::open(path) else {
        return 0;
    };

    let mut count = 0i32;
    for line in std::io::BufReader::new(fp).lines().flatten() {
        if count >= max_pids {
            break;
        }
        let mut parts = line.split_whitespace();
        let pkg = parts.next().unwrap_or("");
        let pid = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
        let uid = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);

        if pkg == name && pid > 0 {
            // Verify `/proc/{pid}` and uid so a stale or recycled PID cannot keep a game session stuck.
            let alive = std::fs::metadata(format!("/proc/{pid}"))
                .map(|m| m.uid() as i32 == uid)
                .unwrap_or(false);
            if alive {
                pids[count as usize] = pid;
                count += 1;
            }
        }
    }

    count
}

pub fn uidof(pid: i32) -> i32 {
    if pid <= 0 {
        return -1;
    }

    let Ok(fp) = std::fs::File::open("/data/adb/.config/DarkniusX/background_apps") else {
        return -1;
    };

    for line in std::io::BufReader::new(fp).lines().flatten() {
        let mut parts = line.split_whitespace();
        let _pkg = parts.next().unwrap_or("");
        let current_pid = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
        let current_uid = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);

        if current_pid == pid {
            return current_uid;
        }
    }

    -1
}

pub fn setspid() {
    let pid = std::process::id();
    let _ = set("sys.darkniusx.service", &pid.to_string());
}

pub fn set_priority(pid: i32) {
    unsafe {
        if libc::setpriority(libc::PRIO_PROCESS, pid as u32, -20) == -1 {
            crate::log_error!("priority", "setpriority failed pid={} errno={}", pid, std::io::Error::last_os_error());
        }
        if libc::syscall(
            libc::SYS_ioprio_set as libc::c_long,
            1 as libc::c_long,
            pid as libc::c_long,
            ((1 << 13) | 0) as libc::c_long,
        ) == -1 {
            crate::log_error!("priority", "ioprio_set failed pid={} errno={}", pid, std::io::Error::last_os_error());
        }
    }
}
