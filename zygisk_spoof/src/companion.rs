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

//! Root companion handler reading Experimental & Game Spoofer configs with mtime caching.

use crate::protocol::{CompanionResponse, read_request, write_response};
use archconfig::experimental::{
    EXPERIMENTAL_CONFIG_PATH, ExperimentalConfig, try_load_experimental_from,
};
use archconfig::spoof::{
    SPOOF_ALIVE_MARKER_PATH, SPOOF_CONFIG_PATH, SpoofConfig, is_protected_package,
    resolve_profile_for_package, try_load_spoof_from,
};
use std::ffi::c_int;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    dev: u64,
    ino: u64,
    mtime: i64,
    mtime_nsec: i64,
    len: u64,
}

fn read_file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    Some(FileStamp {
        dev: meta.dev(),
        ino: meta.ino(),
        mtime: meta.mtime(),
        mtime_nsec: meta.mtime_nsec(),
        len: meta.len(),
    })
}

#[derive(Default)]
pub struct CompanionCache {
    marker_touched: bool,
    exp_stamp: Option<FileStamp>,
    exp_cfg: ExperimentalConfig,
    spoof_stamp: Option<FileStamp>,
    spoof_cfg: SpoofConfig,
}

impl CompanionCache {
    fn refresh_experimental(&mut self, exp_path: &Path) -> &ExperimentalConfig {
        let stamp = read_file_stamp(exp_path);
        if stamp != self.exp_stamp {
            self.exp_stamp = stamp;
            self.exp_cfg = match stamp {
                Some(_) => try_load_experimental_from(exp_path).unwrap_or_default(),
                None => ExperimentalConfig::default(),
            };
        }
        &self.exp_cfg
    }

    fn refresh_spoof(&mut self, spoof_path: &Path) -> &SpoofConfig {
        let stamp = read_file_stamp(spoof_path);
        if stamp != self.spoof_stamp {
            self.spoof_stamp = stamp;
            self.spoof_cfg = match stamp {
                Some(_) => try_load_spoof_from(spoof_path).unwrap_or_default(),
                None => SpoofConfig::default(),
            };
        }
        &self.spoof_cfg
    }

    fn ensure_alive_marker(&mut self, marker_path: &Path) {
        if self.marker_touched && marker_path.exists() {
            return;
        }
        if let Some(parent) = marker_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(marker_path, b"1\n").is_ok() {
            self.marker_touched = true;
        }
    }
}

static GLOBAL_CACHE: OnceLock<Mutex<CompanionCache>> = OnceLock::new();

pub fn handle_companion(client_fd: c_int) {
    let cache = GLOBAL_CACHE.get_or_init(|| Mutex::new(CompanionCache::default()));
    handle_companion_with(
        client_fd,
        Path::new(EXPERIMENTAL_CONFIG_PATH),
        Path::new(SPOOF_CONFIG_PATH),
        Path::new(SPOOF_ALIVE_MARKER_PATH),
        cache,
    );
}

pub fn handle_companion_with(
    client_fd: c_int,
    exp_path: &Path,
    spoof_path: &Path,
    alive_marker_path: &Path,
    cache: &Mutex<CompanionCache>,
) {
    let response = (|| -> CompanionResponse {
        let Ok(proc_name) = read_request(client_fd) else {
            return CompanionResponse::NoSpoof;
        };

        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.ensure_alive_marker(alive_marker_path);

        if is_protected_package(&proc_name) {
            return CompanionResponse::NoSpoof;
        }

        if !guard.refresh_experimental(exp_path).game_spoofer {
            return CompanionResponse::NoSpoof;
        }

        let spoof_cfg = guard.refresh_spoof(spoof_path);
        match resolve_profile_for_package(spoof_cfg, &proc_name) {
            Some(profile) => CompanionResponse::Spoof(profile),
            None => CompanionResponse::NoSpoof,
        }
    })();

    let _ = write_response(client_fd, &response);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{read_response, write_request};
    use archconfig::spoof::PackageSpoofEntry;
    use std::collections::BTreeMap;

    fn query_companion(
        proc_name: &str,
        exp_path: &Path,
        spoof_path: &Path,
        marker_path: &Path,
        cache: &Mutex<CompanionCache>,
    ) -> CompanionResponse {
        let mut fds = [-1 as c_int; 2];
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        write_request(fds[0], proc_name).unwrap();
        handle_companion_with(fds[1], exp_path, spoof_path, marker_path, cache);
        let resp = read_response(fds[0]).unwrap();
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
        resp
    }

    #[test]
    fn companion_respects_experimental_flag_subprocess_denylist_and_corrupt_json() {
        let dir = std::env::temp_dir().join(format!("dx_companion_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let marker_path = dir.join("spoof_zygisk_alive");
        let cache = Mutex::new(CompanionCache::default());

        let mut packages = BTreeMap::new();
        packages.insert(
            "com.tencent.ig".to_string(),
            PackageSpoofEntry {
                preset: "redmagic_10_pro".to_string(),
                custom: None,
            },
        );
        packages.insert(
            "com.google.android.gms".to_string(),
            PackageSpoofEntry {
                preset: "rog_phone_9_pro".to_string(),
                custom: None,
            },
        );
        fs::write(
            &spoof_path,
            serde_json::to_string_pretty(&SpoofConfig {
                version: 1,
                packages,
            })
            .unwrap(),
        )
        .unwrap();

        // Experimental OFF -> NoSpoof, alive marker created, spoof.json untouched.
        fs::write(&exp_path, r#"{"game_spoofer":false}"#).unwrap();
        assert_eq!(
            query_companion("com.tencent.ig", &exp_path, &spoof_path, &marker_path, &cache),
            CompanionResponse::NoSpoof
        );
        assert!(marker_path.exists());
        assert!(fs::read_to_string(&spoof_path).unwrap().contains("com.tencent.ig"));

        // Experimental ON -> matches base package and :subprocess, blocks GMS.
        fs::write(&exp_path, r#"{"game_spoofer":true}"#).unwrap();
        match query_companion("com.tencent.ig:push", &exp_path, &spoof_path, &marker_path, &cache) {
            CompanionResponse::Spoof(p) => assert_eq!(p.model, "NX789J"),
            other => panic!("expected Spoof response, got {other:?}"),
        }
        assert_eq!(
            query_companion(
                "com.google.android.gms:persistent",
                &exp_path,
                &spoof_path,
                &marker_path,
                &cache
            ),
            CompanionResponse::NoSpoof
        );

        // Corrupt JSON fails closed with NoSpoof (no panic).
        fs::write(&spoof_path, "{corrupt json").unwrap();
        assert_eq!(
            query_companion("com.tencent.ig", &exp_path, &spoof_path, &marker_path, &cache),
            CompanionResponse::NoSpoof
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn companion_survives_peer_disconnect_mid_frame_without_sigpipe() {
        let dir = std::env::temp_dir().join(format!("dx_companion_sigpipe_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let marker_path = dir.join("spoof_zygisk_alive");
        let cache = Mutex::new(CompanionCache::default());

        let mut fds = [-1 as c_int; 2];
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        // Send truncated frame header (claims 32 bytes, sends 3) and immediately close client end.
        let mut partial = Vec::new();
        partial.extend_from_slice(&(32u32).to_le_bytes());
        partial.extend_from_slice(b"abc");
        let _ = unsafe {
            libc::send(
                fds[0],
                partial.as_ptr() as *const libc::c_void,
                partial.len(),
                libc::MSG_NOSIGNAL,
            )
        };
        unsafe { libc::close(fds[0]) };

        // Must return cleanly without SIGPIPE or panic even when writing NoSpoof to closed peer.
        handle_companion_with(fds[1], &exp_path, &spoof_path, &marker_path, &cache);
        unsafe { libc::close(fds[1]) };

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn companion_invalidates_cache_on_same_size_atomic_rename() {
        let dir = std::env::temp_dir().join(format!("dx_companion_ino_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let exp_path = dir.join("experimental.json");
        let spoof_path = dir.join("spoof.json");
        let tmp_path = dir.join(".spoof.json.tmp");
        let marker_path = dir.join("spoof_zygisk_alive");
        let cache = Mutex::new(CompanionCache::default());

        fs::write(&exp_path, r#"{"game_spoofer":true}"#).unwrap();

        // Both preset IDs ("rog_phone_9_pro" and "rog_phone_8_pro") are identically 15 bytes long.
        let json_v1 = r#"{"version":1,"packages":{"com.tencent.ig":{"preset":"rog_phone_9_pro"}}}"#;
        let json_v2 = r#"{"version":1,"packages":{"com.tencent.ig":{"preset":"rog_phone_8_pro"}}}"#;
        assert_eq!(json_v1.len(), json_v2.len());

        fs::write(&spoof_path, json_v1).unwrap();
        match query_companion("com.tencent.ig", &exp_path, &spoof_path, &marker_path, &cache) {
            CompanionResponse::Spoof(p) => assert_eq!(p.model, "ASUS_AI2501"),
            other => panic!("expected ROG 9 Pro, got {other:?}"),
        }

        // Atomic replace allocates a new inode even if coarse filesystem mtime and byte length match.
        fs::write(&tmp_path, json_v2).unwrap();
        fs::rename(&tmp_path, &spoof_path).unwrap();
        match query_companion("com.tencent.ig", &exp_path, &spoof_path, &marker_path, &cache) {
            CompanionResponse::Spoof(p) => assert_eq!(p.model, "ASUS_AI2401"),
            other => panic!("expected ROG 8 Pro after atomic rename, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
