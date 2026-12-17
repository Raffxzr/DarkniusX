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

//! Storage Fstrim runner via FITRIM ioctl with fstrim/sm fallback.

use crate::tools::{ToolResponse, api_file_path, save_json_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::process::Command;

const LAST_RUN_FILE: &str = "fstrim_last.json";
const PROC_MOUNTS_PATH: &str = "/proc/mounts";
const TARGET_MOUNT_POINTS: [&str; 4] = ["/data", "/cache", "/system", "/vendor"];

// Cast from u32 so 64-bit glibc c_ulong zero-extends while Android Bionic c_int wraps cleanly.
const FITRIM_REQ: libc::Ioctl = 0xc018_5879_u32 as libc::Ioctl;

#[repr(C)]
struct FstrimRange {
    start: u64,
    len: u64,
    minlen: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MountEntry {
    mount_point: String,
    fs_type: String,
    writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FstrimPartitionResult {
    pub path: String,
    pub status: String,
    pub trimmed_bytes: u64,
    pub method: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FstrimLastRun {
    pub timestamp: String,
    pub ok: bool,
    pub trimmed_bytes: u64,
    pub partitions: Vec<FstrimPartitionResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FstrimStatus {
    pub target_partitions: Vec<String>,
    pub writable_mounts: Vec<String>,
    pub last_run: Option<FstrimLastRun>,
}

trait FstrimPlatform {
    fn read_mounts(&self) -> String;
    fn ioctl_fitrim(&mut self, path: &str) -> Result<u64, i32>;
    fn cmd_fstrim(&mut self, path: &str) -> Option<u64>;
    fn cmd_sm_fstrim(&mut self) -> bool;
    fn timestamp(&self) -> String;
}

struct LiveFstrimPlatform;

impl FstrimPlatform for LiveFstrimPlatform {
    fn read_mounts(&self) -> String {
        fs::read_to_string(PROC_MOUNTS_PATH).unwrap_or_default()
    }

    fn ioctl_fitrim(&mut self, path: &str) -> Result<u64, i32> {
        let file = match fs::File::open(path) {
            Ok(f) => f,
            Err(err) => return Err(err.raw_os_error().unwrap_or(libc::EIO)),
        };
        let mut range = FstrimRange {
            start: 0,
            len: u64::MAX,
            minlen: 0,
        };
        let rc = unsafe { libc::ioctl(file.as_raw_fd(), FITRIM_REQ, &mut range as *mut FstrimRange) };
        if rc == 0 {
            Ok(range.len)
        } else {
            Err(std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::EIO))
        }
    }

    fn cmd_fstrim(&mut self, path: &str) -> Option<u64> {
        let output = Command::new("fstrim").args(["-v", path]).output().ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}\n{stderr}");
        Some(parse_fstrim_output_bytes(&combined))
    }

    fn cmd_sm_fstrim(&mut self) -> bool {
        Command::new("sm")
            .arg("fstrim")
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn timestamp(&self) -> String {
        crate::util::timern()
    }
}

fn unescape_proc_mount_field(raw: &str) -> String {
    raw.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn parse_proc_mounts(content: &str) -> Vec<MountEntry> {
    let mut entries: Vec<MountEntry> = Vec::new();

    for line in content.lines() {
        let mut fields = line.split_whitespace();
        let Some(_device) = fields.next() else {
            continue;
        };
        let Some(raw_mount) = fields.next() else {
            continue;
        };
        let Some(fs_type) = fields.next() else {
            continue;
        };
        let Some(options) = fields.next() else {
            continue;
        };

        let mount_point = unescape_proc_mount_field(raw_mount);
        if !TARGET_MOUNT_POINTS.contains(&mount_point.as_str()) {
            continue;
        }

        let mut has_rw = false;
        let mut has_ro = false;
        for opt in options.split(',') {
            if opt == "rw" {
                has_rw = true;
            } else if opt == "ro" {
                has_ro = true;
            }
        }
        let writable = has_rw && !has_ro;

        let entry = MountEntry {
            mount_point: mount_point.clone(),
            fs_type: fs_type.to_string(),
            writable,
        };

        // Keep the last matching mount entry when multiple filesystems stack on one mount point.
        if let Some(existing) = entries.iter_mut().find(|e| e.mount_point == mount_point) {
            *existing = entry;
        } else {
            entries.push(entry);
        }
    }

    entries
}

fn parse_fstrim_output_bytes(output: &str) -> u64 {
    let tokens: Vec<&str> = output.split_whitespace().collect();
    for pair in tokens.windows(2) {
        let unit = pair[1].trim_end_matches(|c: char| c == ')' || c == ',' || c == '.');
        if unit.eq_ignore_ascii_case("bytes") || unit.eq_ignore_ascii_case("byte") {
            let digits: String = pair[0]
                .trim_start_matches('(')
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            if let Ok(bytes) = digits.parse::<u64>() {
                return bytes;
            }
        }
    }
    0
}

fn load_last_run(path: &Path) -> Option<FstrimLastRun> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<FstrimLastRun>(&raw).ok()
}

fn run_fstrim_with<P: FstrimPlatform>(last_path: &Path, platform: &mut P) -> FstrimLastRun {
    let mounts = parse_proc_mounts(&platform.read_mounts());
    let mut partitions = Vec::with_capacity(TARGET_MOUNT_POINTS.len());
    let mut pending_sm_indices = Vec::new();
    let mut trimmed_count = 0usize;
    let mut failed_count = 0usize;

    for target in TARGET_MOUNT_POINTS {
        let Some(mount) = mounts.iter().find(|m| m.mount_point == target) else {
            partitions.push(FstrimPartitionResult {
                path: target.to_string(),
                status: "skipped_unmounted".to_string(),
                trimmed_bytes: 0,
                method: "none".to_string(),
            });
            continue;
        };

        if !mount.writable {
            partitions.push(FstrimPartitionResult {
                path: target.to_string(),
                status: "skipped_readonly".to_string(),
                trimmed_bytes: 0,
                method: "none".to_string(),
            });
            continue;
        }

        match platform.ioctl_fitrim(target) {
            Ok(bytes) => {
                trimmed_count += 1;
                partitions.push(FstrimPartitionResult {
                    path: target.to_string(),
                    status: "trimmed".to_string(),
                    trimmed_bytes: bytes,
                    method: "ioctl".to_string(),
                });
            }
            Err(_) => {
                if let Some(bytes) = platform.cmd_fstrim(target) {
                    trimmed_count += 1;
                    partitions.push(FstrimPartitionResult {
                        path: target.to_string(),
                        status: "trimmed".to_string(),
                        trimmed_bytes: bytes,
                        method: "fstrim".to_string(),
                    });
                } else {
                    pending_sm_indices.push(partitions.len());
                    partitions.push(FstrimPartitionResult {
                        path: target.to_string(),
                        status: "failed".to_string(),
                        trimmed_bytes: 0,
                        method: "none".to_string(),
                    });
                }
            }
        }
    }

    if !pending_sm_indices.is_empty() {
        let sm_ok = platform.cmd_sm_fstrim();
        for idx in pending_sm_indices {
            if let Some(part) = partitions.get_mut(idx) {
                if sm_ok {
                    part.status = "trimmed".to_string();
                    part.method = "sm_fstrim".to_string();
                    trimmed_count += 1;
                } else {
                    failed_count += 1;
                }
            }
        }
    }

    let trimmed_bytes = partitions.iter().map(|p| p.trimmed_bytes).sum();
    let result = FstrimLastRun {
        timestamp: platform.timestamp(),
        ok: trimmed_count > 0 || failed_count == 0,
        trimmed_bytes,
        partitions,
    };

    if let Err(err) = save_json_atomic(last_path, &result) {
        crate::log_warn!(
            "tools::fstrim",
            "failed to persist last fstrim summary path={} err={}",
            last_path.display(),
            err
        );
    }

    result
}

pub fn handle_cli(args: &[String]) -> ToolResponse {
    let last_path = api_file_path(LAST_RUN_FILE);
    let mut platform = LiveFstrimPlatform;
    handle_cli_with(args, &last_path, &mut platform)
}

fn handle_cli_with<P: FstrimPlatform>(
    args: &[String],
    last_path: &Path,
    platform: &mut P,
) -> ToolResponse {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return ToolResponse::err("missing fstrim subcommand; expected: status, run");
    };

    match subcmd {
        "help" | "--help" | "-h" => ToolResponse::ok(serde_json::json!({
            "subcommands": ["status", "run"]
        })),
        "status" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: status");
            }
            let mounts = parse_proc_mounts(&platform.read_mounts());
            let writable_mounts = mounts
                .into_iter()
                .filter(|m| m.writable)
                .map(|m| m.mount_point)
                .collect();
            let status = FstrimStatus {
                target_partitions: TARGET_MOUNT_POINTS.iter().map(|s| (*s).to_string()).collect(),
                writable_mounts,
                last_run: load_last_run(last_path),
            };
            ToolResponse::ok_serialize(&status)
        }
        "run" => {
            if args.len() != 1 {
                return ToolResponse::err("usage: run");
            }
            let run = run_fstrim_with(last_path, platform);
            ToolResponse::ok_serialize(&run)
        }
        other => ToolResponse::err(format!("unknown fstrim subcommand: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dx_fstrim_test_{name}"));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    struct MockFstrimPlatform {
        mounts: String,
        ioctl_results: HashMap<String, Result<u64, i32>>,
        fstrim_outputs: HashMap<String, Option<String>>,
        sm_ok: bool,
        sm_calls: usize,
    }

    impl FstrimPlatform for MockFstrimPlatform {
        fn read_mounts(&self) -> String {
            self.mounts.clone()
        }

        fn ioctl_fitrim(&mut self, path: &str) -> Result<u64, i32> {
            self.ioctl_results
                .get(path)
                .cloned()
                .unwrap_or(Err(libc::ENOTTY))
        }

        fn cmd_fstrim(&mut self, path: &str) -> Option<u64> {
            self.fstrim_outputs
                .get(path)
                .and_then(|opt| opt.as_deref())
                .map(parse_fstrim_output_bytes)
        }

        fn cmd_sm_fstrim(&mut self) -> bool {
            self.sm_calls += 1;
            self.sm_ok
        }

        fn timestamp(&self) -> String {
            "2026-12-17 12:00:00.000".to_string()
        }
    }

    #[test]
    fn parse_proc_mounts_filters_writable_target_partitions() {
        let sample = "\
rootfs / rootfs ro,seclabel 0 0
/dev/block/dm-0 /system ext4 ro,seclabel,relatime 0 0
/dev/block/dm-1 /vendor erofs ro,seclabel 0 0
/dev/block/sda1 /cache ext4 rw,nosuid,nodev,noatime 0 0
/dev/block/userdata /data f2fs rw,lazytime,nosuid,nodev,noatime 0 0
tmpfs /dev tmpfs rw,nosuid,mode=755 0 0
";
        let entries = parse_proc_mounts(sample);
        assert_eq!(entries.len(), 4);
        assert!(entries.iter().any(|e| e.mount_point == "/data" && e.writable));
        assert!(entries.iter().any(|e| e.mount_point == "/cache" && e.writable));
        assert!(entries.iter().any(|e| e.mount_point == "/system" && !e.writable));
        assert!(entries.iter().any(|e| e.mount_point == "/vendor" && !e.writable));
    }

    #[test]
    fn parse_fstrim_output_bytes_handles_util_linux_and_busybox_formats() {
        assert_eq!(
            parse_fstrim_output_bytes("/data: 1.2 GiB (1288490188 bytes) trimmed\n"),
            1_288_490_188
        );
        assert_eq!(
            parse_fstrim_output_bytes("/cache: 1048576 bytes trimmed"),
            1_048_576
        );
        assert_eq!(
            parse_fstrim_output_bytes("/data: 0 B (0 bytes) trimmed"),
            0
        );
        assert_eq!(
            parse_fstrim_output_bytes("/data: 1,048,576 bytes trimmed"),
            1_048_576
        );
        assert_eq!(parse_fstrim_output_bytes("unexpected output"), 0);
    }

    #[test]
    fn run_fstrim_uses_ioctl_then_fstrim_then_sm_fallback_and_persists_json() {
        let base = temp_dir("fallback_chain");
        let last_path = base.join("api/fstrim_last.json");

        let mut ioctl_results = HashMap::new();
        ioctl_results.insert("/data".to_string(), Ok(4_096_000));
        ioctl_results.insert("/cache".to_string(), Err(libc::ENOTTY));

        let mut fstrim_outputs = HashMap::new();
        fstrim_outputs.insert(
            "/cache".to_string(),
            Some("/cache: 2.0 MiB (2097152 bytes) trimmed\n".to_string()),
        );

        let mut platform = MockFstrimPlatform {
            mounts: "\
/dev/block/dm-0 /system ext4 ro,relatime 0 0
/dev/block/sda1 /cache ext4 rw,noatime 0 0
/dev/block/userdata /data f2fs rw,noatime 0 0
"
            .to_string(),
            ioctl_results,
            fstrim_outputs,
            sm_ok: true,
            sm_calls: 0,
        };

        let run = run_fstrim_with(&last_path, &mut platform);
        assert!(run.ok);
        assert_eq!(run.trimmed_bytes, 4_096_000 + 2_097_152);
        assert_eq!(platform.sm_calls, 0);
        assert_eq!(run.partitions.len(), 4);

        let data_part = run.partitions.iter().find(|p| p.path == "/data").unwrap();
        assert_eq!(data_part.status, "trimmed");
        assert_eq!(data_part.method, "ioctl");
        assert_eq!(data_part.trimmed_bytes, 4_096_000);

        let cache_part = run.partitions.iter().find(|p| p.path == "/cache").unwrap();
        assert_eq!(cache_part.status, "trimmed");
        assert_eq!(cache_part.method, "fstrim");
        assert_eq!(cache_part.trimmed_bytes, 2_097_152);

        let sys_part = run.partitions.iter().find(|p| p.path == "/system").unwrap();
        assert_eq!(sys_part.status, "skipped_readonly");

        let vendor_part = run.partitions.iter().find(|p| p.path == "/vendor").unwrap();
        assert_eq!(vendor_part.status, "skipped_unmounted");

        assert!(last_path.exists());
        let saved: FstrimLastRun =
            serde_json::from_str(&fs::read_to_string(&last_path).unwrap()).unwrap();
        assert_eq!(saved, run);

        let mut sm_platform = MockFstrimPlatform {
            mounts: "/dev/block/userdata /data f2fs rw,noatime 0 0\n".to_string(),
            ioctl_results: HashMap::from([("/data".to_string(), Err(libc::EPERM))]),
            fstrim_outputs: HashMap::new(),
            sm_ok: true,
            sm_calls: 0,
        };
        let sm_run = run_fstrim_with(&last_path, &mut sm_platform);
        assert!(sm_run.ok);
        assert_eq!(sm_platform.sm_calls, 1);
        let sm_data = sm_run.partitions.iter().find(|p| p.path == "/data").unwrap();
        assert_eq!(sm_data.method, "sm_fstrim");
        assert_eq!(sm_data.status, "trimmed");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cli_status_run_roundtrip_and_dispatcher_routing() {
        let base = temp_dir("cli_roundtrip");
        let last_path = base.join("api/fstrim_last.json");
        let mut platform = MockFstrimPlatform {
            mounts: "/dev/block/userdata /data f2fs rw,noatime 0 0\n".to_string(),
            ioctl_results: HashMap::from([("/data".to_string(), Ok(8192))]),
            fstrim_outputs: HashMap::new(),
            sm_ok: false,
            sm_calls: 0,
        };

        let initial = handle_cli_with(&["status".into()], &last_path, &mut platform);
        assert!(initial.ok);
        assert_eq!(initial.data["writable_mounts"], serde_json::json!(["/data"]));
        assert!(initial.data["last_run"].is_null());

        let run = handle_cli_with(&["run".into()], &last_path, &mut platform);
        assert!(run.ok);
        assert_eq!(run.data["ok"], true);
        assert_eq!(run.data["trimmed_bytes"], 8192);

        let after = handle_cli_with(&["status".into()], &last_path, &mut platform);
        assert!(after.ok);
        assert_eq!(after.data["last_run"]["trimmed_bytes"], 8192);

        let help_resp = crate::tools::execute_tool_command(&["fstrim".into(), "--help".into()]);
        assert!(help_resp.ok);
        assert!(help_resp.data["subcommands"].is_array());

        let _ = fs::remove_dir_all(&base);
    }
}
