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

//! JNI `android.os.Build` patching and Zygisk PLT hooks for `SystemProperties`.

use crate::maps::find_loaded_target_libs;
use crate::zygisk_abi::{
    ApiTable, JniEnv, jni_delete_local_ref, jni_find_class, jni_get_static_field_id,
    jni_new_string_utf, jni_set_static_object_field,
};
use zrconfig::spoof::{ANDROID_PROP_VALUE_MAX, DeviceProfile, build_property_overrides};
use std::cell::UnsafeCell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

const PROP_HOOK_LIBS: [&str; 2] = ["/libandroid_runtime.so", "/libcutils.so"];
const MAX_HOOK_SLOTS: usize = 8;

type PropCallbackFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u32);
type ReadCallbackFn = unsafe extern "C" fn(*const c_void, PropCallbackFn, *mut c_void);
type PropGetFn = unsafe extern "C" fn(*const c_char, *mut c_char) -> c_int;

#[repr(transparent)]
struct HookSlot(UnsafeCell<*mut c_void>);

unsafe impl Sync for HookSlot {}

impl HookSlot {
    const fn new() -> Self {
        Self(UnsafeCell::new(ptr::null_mut()))
    }

    fn as_mut_ptr(&self) -> *mut *mut c_void {
        self.0.get()
    }

    fn get(&self) -> *mut c_void {
        unsafe { *self.0.get() }
    }
}

static PROP_TABLE: OnceLock<Vec<(CString, CString)>> = OnceLock::new();
static ORIG_READ_CALLBACK: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIG_PROP_GET: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

// Stable static slots passed as `oldFunc` to `pltHookRegister` (populated during `pltHookCommit`).
static READ_CB_SLOTS: [HookSlot; MAX_HOOK_SLOTS] = [
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
];
static PROP_GET_SLOTS: [HookSlot; MAX_HOOK_SLOTS] = [
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
    HookSlot::new(),
];

fn compile_prop_table(profile: &DeviceProfile) -> Vec<(CString, CString)> {
    build_property_overrides(profile)
        .into_iter()
        .filter_map(|(k, v)| Some((CString::new(k).ok()?, CString::new(v).ok()?)))
        .collect()
}

fn lookup_in_table<'a>(table: &'a [(CString, CString)], key: &CStr) -> Option<&'a CStr> {
    table
        .iter()
        .find(|(k, _)| k.as_c_str() == key)
        .map(|(_, v)| v.as_c_str())
}

fn lookup_spoofed_value(name: *const c_char) -> Option<&'static CStr> {
    if name.is_null() {
        return None;
    }
    let table = PROP_TABLE.get()?;
    let key = unsafe { CStr::from_ptr(name) };
    lookup_in_table(table, key)
}

fn copy_cstr_truncated(src: &CStr, dst: *mut c_char, max_len: usize) -> c_int {
    let bytes = src.to_bytes();
    let copy_len = bytes.len().min(max_len);
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr() as *const c_char, dst, copy_len);
        *dst.add(copy_len) = 0;
    }
    copy_len as c_int
}

#[repr(C)]
struct CallbackCtx {
    orig_callback: PropCallbackFn,
    orig_cookie: *mut c_void,
}

unsafe extern "C" fn intercept_prop_callback(
    cookie: *mut c_void,
    name: *const c_char,
    value: *const c_char,
    serial: u32,
) {
    let ctx = unsafe { &*(cookie as *const CallbackCtx) };
    let effective = lookup_spoofed_value(name)
        .map(CStr::as_ptr)
        .unwrap_or(value);
    unsafe { (ctx.orig_callback)(ctx.orig_cookie, name, effective, serial) };
}

unsafe extern "C" fn hooked_system_property_read_callback(
    pi: *const c_void,
    callback: PropCallbackFn,
    cookie: *mut c_void,
) {
    let mut orig_ptr = ORIG_READ_CALLBACK.load(Ordering::Acquire);
    if orig_ptr.is_null() {
        orig_ptr = unsafe {
            libc::dlsym(
                libc::RTLD_DEFAULT,
                c"__system_property_read_callback".as_ptr(),
            )
        };
    }
    if orig_ptr.is_null() {
        return;
    }
    let orig_fn: ReadCallbackFn = unsafe { std::mem::transmute(orig_ptr) };
    let mut ctx = CallbackCtx {
        orig_callback: callback,
        orig_cookie: cookie,
    };
    unsafe {
        orig_fn(
            pi,
            intercept_prop_callback,
            (&mut ctx as *mut CallbackCtx) as *mut c_void,
        )
    };
}

unsafe extern "C" fn hooked_system_property_get(name: *const c_char, value: *mut c_char) -> c_int {
    if !name.is_null()
        && !value.is_null()
        && let Some(spoofed) = lookup_spoofed_value(name)
    {
        return copy_cstr_truncated(spoofed, value, ANDROID_PROP_VALUE_MAX);
    }

    let mut orig_ptr = ORIG_PROP_GET.load(Ordering::Acquire);
    if orig_ptr.is_null() {
        orig_ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"__system_property_get".as_ptr()) };
    }
    if orig_ptr.is_null() {
        return 0;
    }
    let orig_fn: PropGetFn = unsafe { std::mem::transmute(orig_ptr) };
    unsafe { orig_fn(name, value) }
}

/// Overwrite static `String` fields on `android.os.Build` via JNI.
/// All field lookups clear pending JNI exceptions so older Android APIs (10-11 without `SOC_MODEL`) never crash.
pub unsafe fn apply_build_fields(env: *mut JniEnv, profile: &DeviceProfile) {
    let build_cls = unsafe { jni_find_class(env, c"android/os/Build") };
    if build_cls.is_null() {
        return;
    }

    let fields: [(&CStr, &str); 11] = [
        (c"MANUFACTURER", &profile.manufacturer),
        (c"BRAND", &profile.brand),
        (c"MODEL", &profile.model),
        (c"DEVICE", &profile.device),
        (c"PRODUCT", &profile.product),
        (c"HARDWARE", &profile.hardware),
        (c"BOARD", &profile.board),
        (c"FINGERPRINT", &profile.fingerprint),
        (c"ID", &profile.id),
        (c"SOC_MODEL", &profile.soc_model),
        (c"SOC_MANUFACTURER", &profile.soc_manufacturer),
    ];

    let str_sig = c"Ljava/lang/String;";
    for (field_name, value) in fields {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(c_val) = CString::new(trimmed) else {
            continue;
        };
        let fid = unsafe { jni_get_static_field_id(env, build_cls, field_name, str_sig) };
        if fid.is_null() {
            continue;
        }
        let jstr = unsafe { jni_new_string_utf(env, &c_val) };
        if jstr.is_null() {
            continue;
        }
        let _ = unsafe { jni_set_static_object_field(env, build_cls, fid, jstr) };
        unsafe { jni_delete_local_ref(env, jstr) };
    }

    unsafe { jni_delete_local_ref(env, build_cls) };
}

/// Register and commit Zygisk PLT hooks for `SystemProperties` in `libandroid_runtime.so` and `libcutils.so`.
pub unsafe fn install_property_plt_hooks(api: &mut ApiTable, profile: &DeviceProfile) -> bool {
    let table = compile_prop_table(profile);
    if table.is_empty() {
        return false;
    }
    let _ = PROP_TABLE.set(table);

    let targets = find_loaded_target_libs(&PROP_HOOK_LIBS);
    if targets.is_empty() {
        return false;
    }

    let count = targets.len().min(MAX_HOOK_SLOTS);
    for (idx, &(dev, inode)) in targets.iter().take(count).enumerate() {
        unsafe {
            api.plt_hook_register(
                dev,
                inode,
                c"__system_property_read_callback".as_ptr(),
                hooked_system_property_read_callback as *mut c_void,
                READ_CB_SLOTS[idx].as_mut_ptr(),
            );
            api.plt_hook_register(
                dev,
                inode,
                c"__system_property_get".as_ptr(),
                hooked_system_property_get as *mut c_void,
                PROP_GET_SLOTS[idx].as_mut_ptr(),
            );
        }
    }

    if !unsafe { api.plt_hook_commit() } {
        return false;
    }

    for slot in READ_CB_SLOTS.iter().take(count) {
        let p = slot.get();
        if !p.is_null() {
            ORIG_READ_CALLBACK.store(p, Ordering::Release);
            break;
        }
    }
    for slot in PROP_GET_SLOTS.iter().take(count) {
        let p = slot.get();
        if !p.is_null() {
            ORIG_PROP_GET.store(p, Ordering::Release);
            break;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use zrconfig::spoof::find_preset;

    #[test]
    fn property_table_lookup_and_truncation_safety() {
        let profile = find_preset("rog_phone_9_pro").unwrap().to_device_profile();
        let table = compile_prop_table(&profile);

        assert_eq!(
            lookup_in_table(&table, c"ro.product.model").map(|s| s.to_str().unwrap()),
            Some("ASUS_AI2501")
        );
        assert_eq!(
            lookup_in_table(&table, c"ro.soc.model").map(|s| s.to_str().unwrap()),
            Some("SM8750")
        );
        assert!(lookup_in_table(&table, c"ro.unrelated.prop").is_none());

        let long_str = CString::new("X".repeat(120)).unwrap();
        let mut buf = [0 as c_char; ANDROID_PROP_VALUE_MAX + 1];
        let written = copy_cstr_truncated(&long_str, buf.as_mut_ptr(), ANDROID_PROP_VALUE_MAX);
        assert_eq!(written as usize, ANDROID_PROP_VALUE_MAX);
        let read_back = unsafe { CStr::from_ptr(buf.as_ptr()) };
        assert_eq!(read_back.to_bytes().len(), ANDROID_PROP_VALUE_MAX);
    }

    #[test]
    fn property_table_covers_partition_variants_and_new_presets() {
        let fold5 = find_preset("galaxy_z_fold_5").unwrap().to_device_profile();
        let fold5_table = compile_prop_table(&fold5);
        for key in [
            c"ro.product.model",
            c"ro.product.system.model",
            c"ro.product.vendor.model",
            c"ro.product.odm.model",
        ] {
            assert_eq!(
                lookup_in_table(&fold5_table, key).map(|s| s.to_str().unwrap()),
                Some("SM-F946B")
            );
        }
        assert_eq!(
            lookup_in_table(&fold5_table, c"ro.product.device").map(|s| s.to_str().unwrap()),
            Some("q5q")
        );
        assert_eq!(
            lookup_in_table(&fold5_table, c"ro.build.fingerprint").map(|s| s.to_str().unwrap()),
            Some(fold5.fingerprint.as_str())
        );

        let gt50 = find_preset("infinix_gt_50_pro").unwrap().to_device_profile();
        let gt50_table = compile_prop_table(&gt50);
        assert_eq!(
            lookup_in_table(&gt50_table, c"ro.product.model").map(|s| s.to_str().unwrap()),
            Some("Infinix X6891")
        );
        assert_eq!(
            lookup_in_table(&gt50_table, c"ro.soc.model").map(|s| s.to_str().unwrap()),
            Some("MT6899")
        );
        assert_eq!(
            lookup_in_table(&gt50_table, c"ro.soc.manufacturer").map(|s| s.to_str().unwrap()),
            Some("MediaTek")
        );
    }

    #[test]
    fn copy_cstr_truncated_handles_empty_exact_and_overlong_buffers() {
        let empty = CString::new("").unwrap();
        let mut buf = [b'Z' as c_char; ANDROID_PROP_VALUE_MAX + 1];
        assert_eq!(
            copy_cstr_truncated(&empty, buf.as_mut_ptr(), ANDROID_PROP_VALUE_MAX),
            0
        );
        assert_eq!(buf[0], 0);

        let exact = CString::new("A".repeat(ANDROID_PROP_VALUE_MAX)).unwrap();
        let written = copy_cstr_truncated(&exact, buf.as_mut_ptr(), ANDROID_PROP_VALUE_MAX);
        assert_eq!(written as usize, ANDROID_PROP_VALUE_MAX);
        let exact_read = unsafe { CStr::from_ptr(buf.as_ptr()) };
        assert_eq!(exact_read.to_bytes().len(), ANDROID_PROP_VALUE_MAX);
        assert_eq!(buf[ANDROID_PROP_VALUE_MAX], 0);
    }

    #[test]
    fn lookup_spoofed_value_handles_null_pointer_safely() {
        assert!(lookup_spoofed_value(ptr::null()).is_none());
    }
}
