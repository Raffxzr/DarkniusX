// Copyright (C) 2026 Zexshia
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

use std::collections::HashMap;
use std::ffi::CString;
use std::sync::{LazyLock, Mutex, OnceLock};

use crate::codes::{codes, codes_opt};
use crate::log::{debug, warn};
use crate::ndk::{call, n, str_alloc, P};

static PM: OnceLock<usize> = OnceLock::new();

static UID_CACHE: LazyLock<Mutex<HashMap<i32, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static LABEL_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const MAX_LABEL_CACHE: usize = 128;
const MAX_UID_CACHE: usize = 512;

pub(crate) fn set_pm(b: P) { let _ = PM.set(b as usize); }

fn pm() -> Option<P> { PM.get().map(|v| *v as P) }

pub(crate) fn pkg_of_uid(uid: i32) -> Option<String> {
    if let Some(p) = UID_CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(&uid) {
        return Some(p.clone());
    }
    let pm = pm()?;
    let n = n();
    // Do not hold UID_CACHE across the synchronous binder call.
    let o = call(pm, codes().pm_name, |i| unsafe { (n.AParcel_writeInt32)(i, uid); })?;
    let mut buf: Vec<u8> = Vec::new();
    let r = unsafe { (n.AParcel_readString)(o, &mut buf as *mut Vec<u8> as P, str_alloc) };
    unsafe { (n.AParcel_delete)(o) };
    if r != 0 { warn!("readString getNameForUid failed, status={r}"); return None; }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = String::from_utf8_lossy(&buf[..end]).into_owned();
    if name.is_empty() { return None; }
    let mut g = UID_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() >= MAX_UID_CACHE { g.clear(); }
    g.insert(uid, name.clone());
    Some(name)
}

/// Resolves a package's app label via binder, APK resources (Android 16+), or package name.
pub(crate) fn label_of(pkg: &str) -> String {
    if pkg.is_empty() || pkg == "none" || pkg == "unknown" { return "Unknown".to_string(); }
    if let Some(l) = LABEL_CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(pkg) {
        return l.clone();
    }
    let label = fetch_label(pkg)
        .or_else(|| crate::label::apk_label(pkg))
        .map(|l| sanitize(&l))
        .unwrap_or_else(|| {
            debug!("no label for {pkg}, using the package name");
            pkg.to_string()
        });
    let mut g = LABEL_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() >= MAX_LABEL_CACHE { g.clear(); }
    g.insert(pkg.to_string(), label.clone());
    label
}

/// app_status is line based, so a label must stay on one line.
fn sanitize(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// IPackageManager.getApplicationLabel(packageName, userId).
fn fetch_label(pkg: &str) -> Option<String> {
    let code = codes_opt()?.app_label;
    if code == 0 { return None; }
    let pm = pm()?;
    let n = n();
    let Ok(c) = CString::new(pkg) else { return None };
    let o = call(pm, code, |i| unsafe {
        (n.AParcel_writeString)(i, c.as_ptr());
        (n.AParcel_writeInt32)(i, 0); // user 0 (owner)
    })?;
    // CharSequence wire format: kind (0=null, 1=String, 2=SpannedString, 3=Parcelable) + value.
    let mut kind = 0i32;
    if unsafe { (n.AParcel_readInt32)(o, &mut kind) } != 0 {
        unsafe { (n.AParcel_delete)(o) };
        return None;
    }
    let mut label = String::new();
    if kind == 1 {
        let mut buf: Vec<u8> = Vec::new();
        let r = unsafe { (n.AParcel_readString)(o, &mut buf as *mut Vec<u8> as P, str_alloc) };
        if r == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            label = String::from_utf8_lossy(&buf[..end]).trim().to_string();
        }
    } else if kind != 0 {
        debug!("getApplicationLabel: unsupported CharSequence kind {kind}");
    }
    unsafe { (n.AParcel_delete)(o) };
    (!label.is_empty()).then_some(label)
}
