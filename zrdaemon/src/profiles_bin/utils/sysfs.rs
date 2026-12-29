// Copyright (C) 2026-2027 Zexshia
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

//! Sysfs node writes. Standard pattern: chmod 644 → write → lock 444.

use crate::profiles_bin::utils::logging::{log_debug, log_warn};
use std::collections::VecDeque;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Shallow, symlink-safe sysfs directory lookup matching entries whose file name
/// ends with `suffix`. Unlike `glob::glob("/sys/.../**")`, never follows directory
/// symlinks when descending (preventing infinite loops on kernel sysfs cycles
/// such as `subsystem -> ../../../bus/platform/devices/...`), and bounds traversal
/// strictly to `max_depth` directory levels below `base`.
pub fn find_sysfs_nodes_by_suffix(
    base: &Path,
    suffix: &str,
    max_depth: usize,
) -> Vec<PathBuf> {
    let mut matches = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((base.to_path_buf(), 0usize));

    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut child_dirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.ends_with(suffix) {
                matches.push(path);
                continue;
            }
            if depth >= max_depth {
                continue;
            }
            // Only descend into real (non-symlink) directories so circular sysfs
            // symlinks (`subsystem`, `driver`, `supplier:*`, `consumer:*`) cannot loop.
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() && !ft.is_symlink() {
                    if matches!(name_str.as_ref(), "power" | "of_node" | "wakeup") {
                        continue;
                    }
                    child_dirs.push(path);
                }
            }
        }
        child_dirs.sort();
        for child in child_dirs {
            queue.push_back((child, depth + 1));
        }
    }

    matches.sort();
    matches
}

pub fn chmod(path: &str, mode: u32) {
    if let Ok(metadata) = fs::metadata(path) {
        let mut perms = metadata.permissions();
        perms.set_mode(mode);
        let _ = fs::set_permissions(path, perms);
    }
}

pub fn write_unlock_core(value: &str, path_str: &str, lock: bool) {
    let path = Path::new(path_str);
    let parent_name = path.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let pathname = if parent_name.is_empty() { file_name.into_owned() } else { format!("{}/{}", parent_name, file_name) };

    if !path.exists() { return; }

    chmod(path_str, 0o644);

    let val_with_newline = format!("{}\n", value);
    
    if fs::write(path, val_with_newline).is_err() {
        log_warn("prop", &format!("write failed path=/{} reason=permission_denied", pathname));
        if lock { chmod(path_str, 0o444); }
        return;
    }

    log_debug("prop", &format!("set path=/{} value={}", pathname, value));
    if lock { chmod(path_str, 0o444); }
}

pub fn write_unlock(value: &str, path_str: &str) {
    write_unlock_core(value, path_str, false);
}

pub fn write_lock(value: &str, path_str: &str) {
    write_unlock_core(value, path_str, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn find_sysfs_nodes_skips_symlink_cycles_and_respects_max_depth() {
        let root = std::env::temp_dir().join(format!("dx_sysfs_cycle_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let platform = root.join("platform");
        let bus = root.join("bus/platform");
        fs::create_dir_all(platform.join("13000000.mali")).unwrap();
        fs::create_dir_all(platform.join("soc/1c500000.mali")).unwrap();
        fs::create_dir_all(platform.join("soc/nested/deep/too_deep.mali")).unwrap();
        fs::create_dir_all(platform.join("dummy_dev")).unwrap();
        fs::create_dir_all(&bus).unwrap();

        // Mimic kernel sysfs circular symlinks:
        // platform/dummy_dev/subsystem -> bus/platform
        // bus/platform/devices -> platform
        symlink(&bus, platform.join("dummy_dev/subsystem")).unwrap();
        symlink(&platform, bus.join("devices")).unwrap();
        symlink(&platform, platform.join("dummy_dev/loop_back")).unwrap();

        let found = find_sysfs_nodes_by_suffix(&platform, ".mali", 2);
        assert_eq!(
            found,
            vec![
                platform.join("13000000.mali"),
                platform.join("soc/1c500000.mali"),
            ]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn find_sysfs_nodes_matches_top_level_devfreq_symlinks_without_descending() {
        let root = std::env::temp_dir().join(format!("dx_devfreq_links_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let devfreq = root.join("devfreq");
        let target = root.join("devices/60000000.gpu");
        let other = root.join("devices/10000000.ddr");
        fs::create_dir_all(&devfreq).unwrap();
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(&other).unwrap();
        // Circular link back from other -> devfreq must never be traversed.
        symlink(&devfreq, other.join("subsystem")).unwrap();
        symlink(&target, devfreq.join("60000000.gpu")).unwrap();
        symlink(&other, devfreq.join("10000000.ddr")).unwrap();

        let found = find_sysfs_nodes_by_suffix(&devfreq, ".gpu", 0);
        assert_eq!(found, vec![devfreq.join("60000000.gpu")]);

        let _ = fs::remove_dir_all(&root);
    }
}
