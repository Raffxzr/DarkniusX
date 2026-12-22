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

//! DarkniusX pure-Rust Zygisk API v4 per-app device spoofer.
//!
//! Exports only `zygisk_module_entry` and `zygisk_companion_entry`. Non-target apps,
//! `system_server`, child zygotes, UIDs `< 10000`, and denylisted packages immediately
//! request `DLCLOSE_MODULE_LIBRARY` and leave zero hooks in memory.

pub mod companion;
pub mod hooks;
pub mod maps;
pub mod protocol;
pub mod zygisk_abi;

use crate::companion::handle_companion;
use crate::hooks::{apply_build_fields, install_property_plt_hooks};
use crate::protocol::{CompanionResponse, read_response, write_request};
use crate::zygisk_abi::{
    ApiTable, AppSpecializeArgs, JniEnv, ModuleAbi, ServerSpecializeArgs, ZYGISK_API_VERSION,
    ZygiskOption, jni_read_string,
};
use archconfig::spoof::{DeviceProfile, is_protected_package};
use std::cell::UnsafeCell;
use std::ffi::{c_int, c_void};
use std::ptr;

const FIRST_APP_UID: i32 = 10_000;
const ANDROID_USER_STRIDE: i32 = 100_000;

struct SpoofModule {
    api: *mut ApiTable,
    env: *mut JniEnv,
    pending_profile: Option<DeviceProfile>,
}

impl SpoofModule {
    const fn new() -> Self {
        Self {
            api: ptr::null_mut(),
            env: ptr::null_mut(),
            pending_profile: None,
        }
    }

    unsafe fn unload(&self) {
        if !self.api.is_null() {
            unsafe { (*self.api).set_option(ZygiskOption::DlCloseModuleLibrary) };
        }
    }

    unsafe fn on_pre_app_specialize(&mut self, args: *mut AppSpecializeArgs) {
        if args.is_null() || self.api.is_null() || self.env.is_null() {
            unsafe { self.unload() };
            return;
        }
        let args_ref = unsafe { &*args };

        // Reject system/root UIDs across all Android user profiles.
        if args_ref.uid.is_null() {
            unsafe { self.unload() };
            return;
        }
        let uid = unsafe { *args_ref.uid };
        let app_id = uid % ANDROID_USER_STRIDE;
        if uid < 0 || app_id < FIRST_APP_UID {
            unsafe { self.unload() };
            return;
        }

        // Skip child zygotes (WebView / isolated service zygotes).
        if !args_ref.is_child_zygote.is_null() && unsafe { *args_ref.is_child_zygote != 0 } {
            unsafe { self.unload() };
            return;
        }

        if args_ref.nice_name.is_null() {
            unsafe { self.unload() };
            return;
        }
        let nice_jstr = unsafe { *args_ref.nice_name };
        let Some(proc_name) = (unsafe { jni_read_string(self.env, nice_jstr) }) else {
            unsafe { self.unload() };
            return;
        };
        if proc_name.is_empty() || is_protected_package(&proc_name) {
            unsafe { self.unload() };
            return;
        }

        // Query root companion for experimental gate + package spoof profile.
        let fd = unsafe { (*self.api).connect_companion() };
        if fd < 0 {
            unsafe { self.unload() };
            return;
        }

        let response = (|| -> Option<DeviceProfile> {
            write_request(fd, &proc_name).ok()?;
            match read_response(fd).ok()? {
                CompanionResponse::Spoof(profile) => Some(profile),
                CompanionResponse::NoSpoof => None,
            }
        })();
        unsafe { libc::close(fd) };

        match response {
            Some(profile) => {
                // Keep library resident because postAppSpecialize registers PLT hooks.
                self.pending_profile = Some(profile);
            }
            None => {
                unsafe { self.unload() };
            }
        }
    }

    unsafe fn on_post_app_specialize(&mut self, _args: *const AppSpecializeArgs) {
        let Some(profile) = self.pending_profile.take() else {
            return;
        };
        if self.env.is_null() || self.api.is_null() {
            return;
        }
        unsafe { apply_build_fields(self.env, &profile) };
        let _ = unsafe { install_property_plt_hooks(&mut *self.api, &profile) };
    }

    unsafe fn on_pre_server_specialize(&mut self, _args: *mut ServerSpecializeArgs) {
        unsafe { self.unload() };
    }
}

struct StaticSlot<T>(UnsafeCell<T>);
unsafe impl<T> Sync for StaticSlot<T> {}

static MODULE_INSTANCE: StaticSlot<SpoofModule> = StaticSlot(UnsafeCell::new(SpoofModule::new()));
static MODULE_ABI: StaticSlot<ModuleAbi> = StaticSlot(UnsafeCell::new(ModuleAbi {
    api_version: ZYGISK_API_VERSION,
    impl_ptr: ptr::null_mut(),
    pre_app_specialize: trampoline_pre_app_specialize,
    post_app_specialize: trampoline_post_app_specialize,
    pre_server_specialize: trampoline_pre_server_specialize,
    post_server_specialize: trampoline_post_server_specialize,
}));

unsafe extern "C" fn trampoline_pre_app_specialize(
    module: *mut c_void,
    args: *mut AppSpecializeArgs,
) {
    if !module.is_null() {
        unsafe { (*(module as *mut SpoofModule)).on_pre_app_specialize(args) };
    }
}

unsafe extern "C" fn trampoline_post_app_specialize(
    module: *mut c_void,
    args: *const AppSpecializeArgs,
) {
    if !module.is_null() {
        unsafe { (*(module as *mut SpoofModule)).on_post_app_specialize(args) };
    }
}

unsafe extern "C" fn trampoline_pre_server_specialize(
    module: *mut c_void,
    args: *mut ServerSpecializeArgs,
) {
    if !module.is_null() {
        unsafe { (*(module as *mut SpoofModule)).on_pre_server_specialize(args) };
    }
}

unsafe extern "C" fn trampoline_post_server_specialize(
    _module: *mut c_void,
    _args: *const ServerSpecializeArgs,
) {
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zygisk_module_entry(table: *mut ApiTable, env: *mut JniEnv) {
    if table.is_null() {
        return;
    }
    let module_ptr = MODULE_INSTANCE.0.get();
    let abi_ptr = MODULE_ABI.0.get();
    unsafe {
        (*module_ptr).api = table;
        (*module_ptr).env = env;
        (*module_ptr).pending_profile = None;
        (*abi_ptr).api_version = ZYGISK_API_VERSION;
        (*abi_ptr).impl_ptr = module_ptr as *mut c_void;
        if let Some(register) = (*table).register_module {
            let _ = register(table, abi_ptr);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zygisk_companion_entry(client_fd: c_int) {
    if client_fd >= 0 {
        handle_companion(client_fd);
    }
}
