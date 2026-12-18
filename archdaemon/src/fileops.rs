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

//! Convenience wrappers around `std::fs` for daemon file I/O.

use std::fs;
use std::io::{BufRead, BufReader};

pub fn read_string(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn read_string_result(path: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(path)
}

pub fn read_first_line(path: &str) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    BufReader::new(file)
        .lines()
        .next()
        .and_then(|l| l.ok())
        .map(|s| s.trim_end_matches('\n').to_string())
}

pub fn read_int(path: &str) -> Option<i32> {
    read_string(path).and_then(|s| s.trim().parse::<i32>().ok())
}

pub fn read_int_or_default(path: &str, default: i32) -> i32 {
    read_int(path).unwrap_or(default)
}

pub fn write_string(path: &str, content: &str) -> Result<(), std::io::Error> {
    fs::write(path, content)
}

pub fn write_string_best_effort(path: &str, content: &str) {
    let _ = fs::write(path, content);
}

pub fn remove_file_best_effort(path: &str) {
    let _ = fs::remove_file(path);
}

pub fn remove_file_result(path: &str) -> Result<(), std::io::Error> {
    fs::remove_file(path)
}

pub fn create_dir_all_best_effort(path: &str) {
    let _ = fs::create_dir_all(path);
}

pub fn exists(path: &str) -> bool {
    fs::metadata(path).is_ok()
}

/// Returns 1 if empty, 0 if non-empty, or -1 on error.
pub fn is_empty(path: &str) -> i32 {
    match fs::metadata(path) {
        Ok(m) if m.len() == 0 => 1,
        Ok(_) => 0,
        Err(_) => -1,
    }
}

pub fn size(path: &str) -> Option<u64> {
    fs::metadata(path).ok().map(|m| m.len())
}

pub fn read_lines_vec(path: &str) -> Option<Vec<String>> {
    let file = fs::File::open(path).ok()?;
    Some(
        BufReader::new(file)
            .lines()
            .map(|l| l.unwrap_or_default())
            .collect(),
    )
}
