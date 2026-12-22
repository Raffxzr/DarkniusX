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

//! Minimal C ABI bindings for Zygisk API v4 and Android JNI.
//!
//! Layout matches canonical `topjohnwu/zygisk-module-sample` (`ZYGISK_API_VERSION = 4`),
//! compatible with Magisk Zygisk, ZygiskNext, and ReZygisk.

use std::ffi::{CStr, c_char, c_int, c_long, c_void};

pub const ZYGISK_API_VERSION: c_long = 4;

pub type Jint = i32;
pub type Jlong = i64;
pub type Jboolean = u8;
pub type Jobject = *mut c_void;
pub type Jclass = Jobject;
pub type Jstring = Jobject;
pub type JintArray = Jobject;
pub type JobjectArray = Jobject;
pub type JfieldId = *mut c_void;

/// `JNIEnv` in C is a pointer to a pointer to the `JNINativeInterface_` function table.
pub type JniEnv = *const *const c_void;

/// Verified 0-based vtable indices from standard `<jni.h>` (`JNINativeInterface_`).
pub const JNI_IDX_FIND_CLASS: usize = 6;
pub const JNI_IDX_EXCEPTION_CLEAR: usize = 17;
pub const JNI_IDX_DELETE_LOCAL_REF: usize = 23;
pub const JNI_IDX_GET_STATIC_FIELD_ID: usize = 144;
pub const JNI_IDX_SET_STATIC_OBJECT_FIELD: usize = 154;
pub const JNI_IDX_NEW_STRING_UTF: usize = 167;
pub const JNI_IDX_GET_STRING_UTF_CHARS: usize = 169;
pub const JNI_IDX_RELEASE_STRING_UTF_CHARS: usize = 170;
pub const JNI_IDX_EXCEPTION_CHECK: usize = 228;

#[repr(C)]
pub struct JniNativeMethod {
    pub name: *const c_char,
    pub signature: *const c_char,
    pub fn_ptr: *mut c_void,
}

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ZygiskOption {
    ForceDenylistUnmount = 0,
    DlCloseModuleLibrary = 1,
}

/// Matches `zygisk::AppSpecializeArgs` in canonical `zygisk.hpp` (API v4).
/// C++ references (`T &`) have identical ABI layout to non-null raw pointers (`*mut T`).
#[repr(C)]
pub struct AppSpecializeArgs {
    pub uid: *mut Jint,
    pub gid: *mut Jint,
    pub gids: *mut JintArray,
    pub runtime_flags: *mut Jint,
    pub rlimits: *mut JobjectArray,
    pub mount_external: *mut Jint,
    pub se_info: *mut Jstring,
    pub nice_name: *mut Jstring,
    pub instruction_set: *mut Jstring,
    pub app_data_dir: *mut Jstring,

    pub fds_to_ignore: *const JintArray,
    pub is_child_zygote: *const Jboolean,
    pub is_top_app: *const Jboolean,
    pub pkg_data_info_list: *const JobjectArray,
    pub whitelisted_data_info_list: *const JobjectArray,
    pub mount_data_dirs: *const Jboolean,
    pub mount_storage_dirs: *const Jboolean,
}

/// Matches `zygisk::ServerSpecializeArgs` in canonical `zygisk.hpp` (API v4).
#[repr(C)]
pub struct ServerSpecializeArgs {
    pub uid: *mut Jint,
    pub gid: *mut Jint,
    pub gids: *mut JintArray,
    pub runtime_flags: *mut Jint,
    pub permitted_capabilities: *mut Jlong,
    pub effective_capabilities: *mut Jlong,
}

/// Matches `zygisk::internal::module_abi` in canonical `zygisk.hpp` (API v4).
#[repr(C)]
pub struct ModuleAbi {
    pub api_version: c_long,
    pub impl_ptr: *mut c_void,
    pub pre_app_specialize: unsafe extern "C" fn(*mut c_void, *mut AppSpecializeArgs),
    pub post_app_specialize: unsafe extern "C" fn(*mut c_void, *const AppSpecializeArgs),
    pub pre_server_specialize: unsafe extern "C" fn(*mut c_void, *mut ServerSpecializeArgs),
    pub post_server_specialize: unsafe extern "C" fn(*mut c_void, *const ServerSpecializeArgs),
}

/// Matches `zygisk::internal::api_table` in canonical `zygisk.hpp` (API v4).
#[repr(C)]
pub struct ApiTable {
    pub impl_ptr: *mut c_void,
    pub register_module: Option<unsafe extern "C" fn(*mut ApiTable, *mut ModuleAbi) -> bool>,
    pub hook_jni_native_methods:
        Option<unsafe extern "C" fn(*mut JniEnv, *const c_char, *mut JniNativeMethod, c_int)>,
    pub plt_hook_register:
        Option<unsafe extern "C" fn(libc::dev_t, libc::ino_t, *const c_char, *mut c_void, *mut *mut c_void)>,
    pub exempt_fd: Option<unsafe extern "C" fn(c_int) -> bool>,
    pub plt_hook_commit: Option<unsafe extern "C" fn() -> bool>,
    pub connect_companion: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub set_option: Option<unsafe extern "C" fn(*mut c_void, ZygiskOption)>,
    pub get_module_dir: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub get_flags: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
}

impl ApiTable {
    pub unsafe fn set_option(&mut self, opt: ZygiskOption) {
        if let Some(f) = self.set_option {
            unsafe { f(self.impl_ptr, opt) };
        }
    }

    pub unsafe fn connect_companion(&mut self) -> c_int {
        match self.connect_companion {
            Some(f) => unsafe { f(self.impl_ptr) },
            None => -1,
        }
    }

    pub unsafe fn plt_hook_register(
        &mut self,
        dev: libc::dev_t,
        inode: libc::ino_t,
        symbol: *const c_char,
        new_func: *mut c_void,
        old_func: *mut *mut c_void,
    ) {
        if let Some(f) = self.plt_hook_register {
            unsafe { f(dev, inode, symbol, new_func, old_func) };
        }
    }

    pub unsafe fn plt_hook_commit(&mut self) -> bool {
        match self.plt_hook_commit {
            Some(f) => unsafe { f() },
            None => false,
        }
    }
}

#[inline]
unsafe fn jni_fn(env: *mut JniEnv, idx: usize) -> Option<*const c_void> {
    if env.is_null() {
        return None;
    }
    let table = unsafe { *env };
    if table.is_null() {
        return None;
    }
    let ptr = unsafe { *table.add(idx) };
    if ptr.is_null() { None } else { Some(ptr) }
}

pub unsafe fn jni_exception_check(env: *mut JniEnv) -> bool {
    let Some(f_ptr) = (unsafe { jni_fn(env, JNI_IDX_EXCEPTION_CHECK) }) else {
        return false;
    };
    let f: unsafe extern "C" fn(*mut JniEnv) -> Jboolean = unsafe { std::mem::transmute(f_ptr) };
    unsafe { f(env) != 0 }
}

pub unsafe fn jni_exception_clear(env: *mut JniEnv) {
    if let Some(f_ptr) = unsafe { jni_fn(env, JNI_IDX_EXCEPTION_CLEAR) } {
        let f: unsafe extern "C" fn(*mut JniEnv) = unsafe { std::mem::transmute(f_ptr) };
        unsafe { f(env) };
    }
}

pub unsafe fn jni_clear_if_pending(env: *mut JniEnv) -> bool {
    if unsafe { jni_exception_check(env) } {
        unsafe { jni_exception_clear(env) };
        true
    } else {
        false
    }
}

pub unsafe fn jni_delete_local_ref(env: *mut JniEnv, obj: Jobject) {
    if obj.is_null() {
        return;
    }
    if let Some(f_ptr) = unsafe { jni_fn(env, JNI_IDX_DELETE_LOCAL_REF) } {
        let f: unsafe extern "C" fn(*mut JniEnv, Jobject) = unsafe { std::mem::transmute(f_ptr) };
        unsafe { f(env, obj) };
    }
}

pub unsafe fn jni_find_class(env: *mut JniEnv, name: &CStr) -> Jclass {
    let Some(f_ptr) = (unsafe { jni_fn(env, JNI_IDX_FIND_CLASS) }) else {
        return std::ptr::null_mut();
    };
    let f: unsafe extern "C" fn(*mut JniEnv, *const c_char) -> Jclass =
        unsafe { std::mem::transmute(f_ptr) };
    let cls = unsafe { f(env, name.as_ptr()) };
    if unsafe { jni_clear_if_pending(env) } {
        return std::ptr::null_mut();
    }
    cls
}

pub unsafe fn jni_get_static_field_id(
    env: *mut JniEnv,
    clazz: Jclass,
    name: &CStr,
    sig: &CStr,
) -> JfieldId {
    if clazz.is_null() {
        return std::ptr::null_mut();
    }
    let Some(f_ptr) = (unsafe { jni_fn(env, JNI_IDX_GET_STATIC_FIELD_ID) }) else {
        return std::ptr::null_mut();
    };
    let f: unsafe extern "C" fn(*mut JniEnv, Jclass, *const c_char, *const c_char) -> JfieldId =
        unsafe { std::mem::transmute(f_ptr) };
    let fid = unsafe { f(env, clazz, name.as_ptr(), sig.as_ptr()) };
    if unsafe { jni_clear_if_pending(env) } {
        return std::ptr::null_mut();
    }
    fid
}

pub unsafe fn jni_new_string_utf(env: *mut JniEnv, text: &CStr) -> Jstring {
    let Some(f_ptr) = (unsafe { jni_fn(env, JNI_IDX_NEW_STRING_UTF) }) else {
        return std::ptr::null_mut();
    };
    let f: unsafe extern "C" fn(*mut JniEnv, *const c_char) -> Jstring =
        unsafe { std::mem::transmute(f_ptr) };
    let jstr = unsafe { f(env, text.as_ptr()) };
    if unsafe { jni_clear_if_pending(env) } {
        return std::ptr::null_mut();
    }
    jstr
}

pub unsafe fn jni_set_static_object_field(
    env: *mut JniEnv,
    clazz: Jclass,
    field_id: JfieldId,
    value: Jobject,
) -> bool {
    if clazz.is_null() || field_id.is_null() || value.is_null() {
        return false;
    }
    let Some(f_ptr) = (unsafe { jni_fn(env, JNI_IDX_SET_STATIC_OBJECT_FIELD) }) else {
        return false;
    };
    let f: unsafe extern "C" fn(*mut JniEnv, Jclass, JfieldId, Jobject) =
        unsafe { std::mem::transmute(f_ptr) };
    unsafe { f(env, clazz, field_id, value) };
    !unsafe { jni_clear_if_pending(env) }
}

/// Safely read a JNI `jstring` into a Rust `String`, releasing UTF chars and clearing exceptions.
pub unsafe fn jni_read_string(env: *mut JniEnv, jstr: Jstring) -> Option<String> {
    if jstr.is_null() {
        return None;
    }
    let get_ptr = unsafe { jni_fn(env, JNI_IDX_GET_STRING_UTF_CHARS)? };
    let rel_ptr = unsafe { jni_fn(env, JNI_IDX_RELEASE_STRING_UTF_CHARS)? };

    let get_chars: unsafe extern "C" fn(*mut JniEnv, Jstring, *mut Jboolean) -> *const c_char =
        unsafe { std::mem::transmute(get_ptr) };
    let release_chars: unsafe extern "C" fn(*mut JniEnv, Jstring, *const c_char) =
        unsafe { std::mem::transmute(rel_ptr) };

    let chars = unsafe { get_chars(env, jstr, std::ptr::null_mut()) };
    if chars.is_null() || unsafe { jni_clear_if_pending(env) } {
        return None;
    }
    let out = unsafe { CStr::from_ptr(chars) }.to_string_lossy().into_owned();
    unsafe { release_chars(env, jstr, chars) };
    let _ = unsafe { jni_clear_if_pending(env) };
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn zygisk_v4_abi_struct_layouts_match_canonical_header() {
        let ptr_sz = size_of::<*mut c_void>();

        assert_eq!(ZYGISK_API_VERSION, 4);
        assert_eq!(size_of::<ApiTable>(), 10 * ptr_sz);
        assert_eq!(offset_of!(ApiTable, register_module), ptr_sz);
        assert_eq!(offset_of!(ApiTable, plt_hook_register), 3 * ptr_sz);
        assert_eq!(offset_of!(ApiTable, plt_hook_commit), 5 * ptr_sz);
        assert_eq!(offset_of!(ApiTable, connect_companion), 6 * ptr_sz);
        assert_eq!(offset_of!(ApiTable, set_option), 7 * ptr_sz);

        assert_eq!(size_of::<ModuleAbi>(), size_of::<c_long>() + 5 * ptr_sz);
        assert_eq!(size_of::<AppSpecializeArgs>(), 17 * ptr_sz);
        // Critical regression guard: `rlimits` precedes `mount_external`, placing `nice_name` at index 7.
        assert_eq!(offset_of!(AppSpecializeArgs, rlimits), 4 * ptr_sz);
        assert_eq!(offset_of!(AppSpecializeArgs, nice_name), 7 * ptr_sz);
        assert_eq!(offset_of!(AppSpecializeArgs, is_child_zygote), 11 * ptr_sz);

        assert_eq!(size_of::<ServerSpecializeArgs>(), 6 * ptr_sz);
    }

    #[test]
    fn jni_vtable_indices_match_standard_jni_h() {
        assert_eq!(JNI_IDX_FIND_CLASS, 6);
        assert_eq!(JNI_IDX_EXCEPTION_CLEAR, 17);
        assert_eq!(JNI_IDX_DELETE_LOCAL_REF, 23);
        assert_eq!(JNI_IDX_GET_STATIC_FIELD_ID, 144);
        assert_eq!(JNI_IDX_SET_STATIC_OBJECT_FIELD, 154);
        assert_eq!(JNI_IDX_NEW_STRING_UTF, 167);
        assert_eq!(JNI_IDX_GET_STRING_UTF_CHARS, 169);
        assert_eq!(JNI_IDX_RELEASE_STRING_UTF_CHARS, 170);
        assert_eq!(JNI_IDX_EXCEPTION_CHECK, 228);
    }
}
