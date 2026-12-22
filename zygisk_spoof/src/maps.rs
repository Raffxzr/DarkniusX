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

//! `/proc/self/maps` parser locating `(dev_t, ino_t)` pairs for Zygisk PLT hooks.

use std::fs;

/// Encodes `(major, minor)` into the standard Linux/Bionic `dev_t` bit representation
/// across both 32-bit (`armv7-linux-androideabi`) and 64-bit (`aarch64-linux-android`).
pub fn encode_dev(major: u32, minor: u32) -> libc::dev_t {
    let maj = major as u64;
    let min = minor as u64;
    let dev = ((maj & 0x0000_0fff) << 8)
        | ((maj & 0xffff_f000) << 32)
        | (min & 0x0000_00ff)
        | ((min & 0xffff_ff00) << 12);
    dev as libc::dev_t
}

pub fn parse_target_libs_from_maps(
    maps_content: &str,
    target_suffixes: &[&str],
) -> Vec<(libc::dev_t, libc::ino_t)> {
    let mut results: Vec<(libc::dev_t, libc::ino_t)> = Vec::new();

    for line in maps_content.lines() {
        let mut fields = line.split_whitespace();
        let _addr = match fields.next() {
            Some(v) => v,
            None => continue,
        };
        let _perms = match fields.next() {
            Some(v) => v,
            None => continue,
        };
        let _offset = match fields.next() {
            Some(v) => v,
            None => continue,
        };
        let dev_str = match fields.next() {
            Some(v) => v,
            None => continue,
        };
        let inode_str = match fields.next() {
            Some(v) => v,
            None => continue,
        };
        let path = match fields.next() {
            Some(v) => v,
            None => continue,
        };

        if !target_suffixes.iter().any(|suffix| path.ends_with(suffix)) {
            continue;
        }

        let Some((maj_hex, min_hex)) = dev_str.split_once(':') else {
            continue;
        };
        let Ok(major) = u32::from_str_radix(maj_hex, 16) else {
            continue;
        };
        let Ok(minor) = u32::from_str_radix(min_hex, 16) else {
            continue;
        };
        let Ok(inode_u64) = inode_str.parse::<u64>() else {
            continue;
        };
        if inode_u64 == 0 {
            continue;
        }

        let pair = (encode_dev(major, minor), inode_u64 as libc::ino_t);
        if !results.contains(&pair) {
            results.push(pair);
        }
    }

    results
}

pub fn find_loaded_target_libs(target_suffixes: &[&str]) -> Vec<(libc::dev_t, libc::ino_t)> {
    let Ok(content) = fs::read_to_string("/proc/self/maps") else {
        return Vec::new();
    };
    parse_target_libs_from_maps(&content, target_suffixes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_dev_matches_libc_makedev_on_linux() {
        for (maj, min) in [(0, 0), (0xfe, 0x00), (0x103, 0x05), (0x08, 0x10), (0x1234, 0x567)] {
            assert_eq!(encode_dev(maj, min), libc::makedev(maj, min));
        }
    }

    #[test]
    fn parses_and_deduplicates_multi_segment_mappings_with_hex_dev() {
        let sample_maps = "\
7a10000000-7a10050000 r--p 00000000 fe:00 12345 /system/lib64/libandroid_runtime.so
7a10050000-7a10180000 r-xp 00050000 fe:00 12345 /system/lib64/libandroid_runtime.so
7a10180000-7a10190000 rw-p 00180000 fe:00 12345 /system/lib64/libandroid_runtime.so
7a20000000-7a20010000 r-xp 00001000 103:05 67890 /system/lib/libcutils.so
7a20010000-7a20020000 rw-p 00011000 103:05 67890 /system/lib/libcutils.so
7a30000000-7a30010000 r-xp 00000000 fe:00 99999 /system/lib64/libbinder.so
7a40000000-7a40010000 rw-p 00000000 00:00 0 [anon:libc_malloc]
";

        let targets = ["/libandroid_runtime.so", "/libcutils.so"];
        let found = parse_target_libs_from_maps(sample_maps, &targets);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], (encode_dev(0xfe, 0x00), 12345 as libc::ino_t));
        assert_eq!(found[1], (encode_dev(0x103, 0x05), 67890 as libc::ino_t));
    }
}
