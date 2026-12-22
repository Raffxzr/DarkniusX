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

//! Main daemon loop.

use crate::sysprop::set;
use crate::fileops;use crate::bypass::handle_dynamic_bypass;
use crate::config::resolution::{
    apply_resolution_target, probe_game_capability, restore_resolution_target,
};
use crate::config::rendering::apply_smart_renderer;
use crate::core::{
    DaemonContext, ProfileMode,
    DAEMON_MODES, JAVA_LOCK_PIPE_WRITE, JAVA_LOCK_PIPE_READ,
};
use crate::ipc::{process_inotify_events, setup_inotify_watchers};
use crate::{log_debug, log_error, log_fatal, log_info, log_warn};
use crate::module::{check_module_version, is_kanged, runthermalcore, update_module_description};
use crate::monitor::{read_app_status, reload_gamelist_cache};
use crate::config::state::{restore_daemon_state, save_daemon_state};
use crate::profile::{
    apply_balanced_profile, apply_eco_profile, apply_performance_profile_inner,
    apply_per_app_overrides, get_low_power_state, get_screenstate,
    profile_mode_name, restore_per_app_overrides, run_profiler, show_sidepanel,
    update_game_info,
};
use crate::proc::{get_pids_of, set_priority, setspid};
use crate::shell::systemv;
use crate::tools::lod::{apply_per_app_lod, restore_per_app_lod};
use crate::startup::{
    init_daemon_context, load_initial_config_files, restore_tools_on_boot, validateprop,
    wait_for_java_companion,
};
use crate::util::{checkstate, notify, sighandler};
use crate::{IS_DEFAULT, IS_FALSE, IS_TRUE};

use std::os::raw::c_int;
use std::thread;
use std::time::Duration;

pub fn main_daemon() -> c_int {
    crate::startup::verify_system_integrity();

    unsafe {
        if libc::daemon(0, 0) != 0 {
            log_fatal!("daemon", "daemonize failed errno={}", std::io::Error::last_os_error());
            set("sys.darkniusx.service", "");
            set("sys.darkniusx.state", "stopped");
            return 1;
        }
    }

    unsafe {
        libc::signal(libc::SIGINT, sighandler as *const () as usize);
        libc::signal(libc::SIGTERM, sighandler as *const () as usize);
    }

    let mut ctx = DaemonContext::new();
    init_daemon_context(&mut ctx);
    restore_daemon_state(&mut ctx);
    probe_game_capability();

    // Replay any charge node left ON by an interrupted run before touching bypass state.
    crate::bypass::replay_pending_restore();

    let mut recorder = crate::recorder::Recorder::new();
    recorder.recover(&ctx);
    wait_for_java_companion(&mut ctx);

    let mut java_lock_pipe: [i32; 2] = [-1, -1];
    unsafe {
        if libc::pipe(java_lock_pipe.as_mut_ptr()) != 0 {
            log_error!("daemon", "java lock pipe create failed errno={}", std::io::Error::last_os_error());
        } else {
            JAVA_LOCK_PIPE_WRITE
                .get()
                .unwrap()
                .store(java_lock_pipe[1], std::sync::atomic::Ordering::Relaxed);
            JAVA_LOCK_PIPE_READ
                .get()
                .unwrap()
                .store(java_lock_pipe[0], std::sync::atomic::Ordering::Relaxed);

            let lock_path = ctx.java_lock_path.clone();
            let pipe_write = java_lock_pipe[1];
            thread::spawn(move || {
                java_lock_watcher(lock_path, pipe_write);
            });
        }
    }

    log_debug!("apploader", "reading initial app status cache");
    read_app_status(&mut ctx.current_system_cache);
    {
        let init_focused = ctx.current_system_cache.focused_app_str();
        let init_screen = get_screenstate(&ctx.current_system_cache);
        crate::tools::thermal::update_foreground_state(
            (!init_focused.is_empty()).then_some(init_focused),
            init_screen,
        );
    }
    reload_gamelist_cache(&mut ctx);
    log_info!("apploader", "gamelist cache primed count={}", crate::core::game_cache_count());

    log_info!("daemon", "daemon started pid={}", std::process::id());
    set("persist.sys.rynx.learning_enabled", "true");
    set("persist.sys.rynx.thermalcore-bigdata.path", "/data/adb/.config/DarkniusX/debug");
    set("sys.darkniusx.state", "running");
    notify("Initializing...", "Starting DarkniusX service...", false, 0, None);
    setspid();

    // Migrate legacy persist.sys.darkniusx* props into config.json before loading config.
    validateprop();
    load_initial_config_files(&mut ctx);
    restore_tools_on_boot();

    // Load AI/auto mode from DAEMON_MODES, falling back to ctx.config.auto_mode.
    let mut ai_state_loaded = false;
    if let Ok(fp) = std::fs::File::open(DAEMON_MODES) {
        use std::io::BufRead;
        if let Some(line) = std::io::BufReader::new(fp).lines().next() {
            if let Ok(s) = line {
                let trimmed = s.trim().to_string();
                if !trimmed.is_empty() {
                    let bytes = trimmed.as_bytes();
                    let n = bytes.len().min(ctx.prev_ai_state.len() - 1);
                    ctx.prev_ai_state[..n].copy_from_slice(&bytes[..n]);
                    ctx.prev_ai_state[n] = 0;
                    ai_state_loaded = true;
                }
            }
        }
    }
    if !ai_state_loaded {
        let ai_str = if ctx.config.auto_mode { "1" } else { "0" };
        let bytes = ai_str.as_bytes();
        let n = bytes.len().min(ctx.prev_ai_state.len() - 1);
        ctx.prev_ai_state[..n].copy_from_slice(&bytes[..n]);
        ctx.prev_ai_state[n] = 0;
    }

    let inotify_fd = setup_inotify_watchers();

    checkstate();
    is_kanged();
    check_module_version();
    log_debug!("integrity", "module integrity passed");

    log_info!("daemon", "daemon ready pid={} mode={} profile={}", std::process::id(),
        if ctx.prev_ai_state_str() == "0" { "manual" } else { "auto" },
        profile_mode_name(ctx.profile.cur_mode));
    ctx.need_profile_checkup = true;
    let mut need_loop = true;
    runthermalcore();
    run_profiler(0, &ctx); // PerfCommon
    update_game_info(&ctx);
    update_module_description(std::process::id() as i32);
    fileops::remove_file_best_effort("/dev/.darkniusxSingleInstance");
    crate::tools::start_tool_workers();

    loop {
        let mut poll_timeout = -1i32;
        if need_loop {
            poll_timeout = 0;
        } else if ctx.power.grace_period_active {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            let elapsed = now - ctx.power.screen_off_timer as f64;
            if elapsed < 10.0 {
                poll_timeout = ((10.0 - elapsed) * 1000.0) as i32;
            } else {
                poll_timeout = 0;
            }
        } else if ctx.power.fg_away_active && ctx.game.gamestart.is_some() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            let elapsed = now - ctx.power.fg_away_timer as f64;
            if elapsed < 30.0 {
                poll_timeout = ((30.0 - elapsed) * 1000.0) as i32;
            } else {
                poll_timeout = 0;
            }
        } else if ctx.power.fg_away_active && ctx.game.gamestart.is_none() {
            ctx.power.fg_away_active = false;
            ctx.power.fg_away_timer = 0;
        }

        // Wake at the exact next recorder deadline to avoid fixed-interval drift causing duplicate rows.
        if let Some(ms) = recorder.ms_until_next_tick() {
            if poll_timeout < 0 || poll_timeout > ms {
                poll_timeout = ms;
            }
        }
        // Cap idle poll to 5s so SIGTERM/SIGINT finalization is not blocked until the next inotify event.
        if !need_loop && (poll_timeout < 0 || poll_timeout > 5000) {
            poll_timeout = 5000;
        }

        let should_exit = process_inotify_events(inotify_fd, &mut ctx, &mut recorder, poll_timeout);
        need_loop = false;

        log_debug!("daemon", "tick focused={} screen={} mode={} game={} need_checkup={} poll_timeout={}",
            ctx.current_system_cache.focused_app_str(),
            ctx.display.prev_screen_state,
            profile_mode_name(ctx.profile.cur_mode),
            ctx.game.gamestart.as_deref().unwrap_or("-"),
            ctx.need_profile_checkup,
            poll_timeout
        );

        if crate::core::java_daemon_died() {
            log_fatal!("daemon", "java companion lock released, stopping daemon");
            crate::tools::thermal::shutdown_restore();
            recorder.finalize(&mut ctx, crate::recorder::StopReason::DaemonStop);
            notify("Daemon Error", "Companion monitor crashed. Stopping DarkniusX.", false, 0, None);
            set("sys.darkniusx.service", "");
            set("sys.darkniusx.state", "stopped");
            break;
        }

        if should_exit {
            crate::tools::thermal::shutdown_restore();
            recorder.finalize(&mut ctx, crate::recorder::StopReason::DaemonStop);
            break;
        }

        if crate::util::exit_signal() {
            log_info!("daemon", "shutdown signal received, finalizing recorder");
            crate::tools::thermal::shutdown_restore();
            recorder.finalize(&mut ctx, crate::recorder::StopReason::DaemonStop);
            break;
        }

        // Run recorder tick before any `continue` path so profile logic cannot starve sampling.
        recorder.tick(&mut ctx);

        let real_screen_state = get_screenstate(&ctx.current_system_cache);
        {
            let focused_now = ctx.current_system_cache.focused_app_str();
            crate::tools::thermal::update_foreground_state(
                (!focused_now.is_empty()).then_some(focused_now),
                real_screen_state,
            );
        }

        // Only shell out to applyfreqbalance on state transitions, since systemv() forks every call.
        let freqoffset = ctx.config_freqoffset_str();
        let balance_sig = format!(
            "{}|{}|{}",
            freqoffset,
            real_screen_state as u8,
            ctx.profile.cur_mode as i32,
        );
        if balance_sig != ctx.last_balance_sig {
            let in_balance_or_eco = real_screen_state
                && (ctx.profile.cur_mode == ProfileMode::BalancedProfile
                    || ctx.profile.cur_mode == ProfileMode::EcoMode);
            let should_apply = if freqoffset == "Disabled" {
                // Gate Disabled transitions to Balanced/Eco so toggling mid-game or at startup never clobbers Performance freq locks.
                in_balance_or_eco
                    && ctx.last_freqoffset_str() != "Disabled"
                    && ctx.last_freqoffset_str() != "Initial"
            } else {
                in_balance_or_eco
            };
            if should_apply {
                systemv("darkniusx-profilesettings applyfreqbalance");
            }
            ctx.last_balance_sig = balance_sig;
        }
        let freq = ctx.config_freqoffset_str().to_string();
        let bytes = freq.as_bytes();
        let n = bytes.len().min(ctx.last_freqoffset.len() - 1);
        ctx.last_freqoffset[..n].copy_from_slice(&bytes[..n]);
        ctx.last_freqoffset[n] = 0;

        // Manual mode keeps game detection and gameinfo active while skipping automatic profile switches.
        let is_manual_mode = ctx.prev_ai_state_str() == "0";

        if ctx.need_profile_checkup {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let in_prelaunch_grace = now_ms < ctx.game.prelaunch_until_ms;
            let prelaunched_pkg = ctx.game.prelaunched_pkg.clone();
            let opts = &mut ctx.opts;
            let cache = &ctx.current_system_cache;
            if let Some(current_focused_game) = crate::profile::get_gamestart_with_prelaunch(
                opts,
                cache,
                prelaunched_pkg.as_deref(),
            ) {
                if ctx.game.gamestart.as_deref() == Some(&current_focused_game) {
                    if !ctx.current_system_cache.app_name_str().is_empty() {
                        ctx.game.active_app_name = Some(ctx.current_system_cache.app_name_str().to_string());
                    }
                    ctx.need_profile_checkup = false;
                } else {
                    let old_gs = ctx.game.gamestart.clone();
                    if let Some(gs) = old_gs.as_deref() {
                        if ctx.render.resolution_applied {
                            restore_resolution_target(&mut ctx, gs);
                        }
                    }
                    restore_per_app_lod(&mut ctx);
                    ctx.game.gamestart = Some(current_focused_game.clone());
                    ctx.game.active_app_name = Some(ctx.current_system_cache.app_name_str().to_string());
                    ctx.game.prelaunch_until_ms = 0;
                    log_info!("profile", "game detected pkg={} name={}",
                        ctx.game.gamestart.as_deref().unwrap_or(""),
                        ctx.game.active_app_name.as_deref().unwrap_or("unknown")
                    );
                    ctx.game.game_pids = [0; crate::core::MAX_GAME_PIDS];
                    ctx.game.game_pid_count = 0;
                    ctx.pid_retries = 0;
                    ctx.render.has_applied_renderer = false;
                    ctx.render.manual_sidepanel_shown = false;
                    ctx.need_profile_checkup = true;
                    update_game_info(&ctx);
                }
            } else if in_prelaunch_grace {
                // Keep pre-applied game state while GameSpace prelaunch transitions into `am start`.
                ctx.need_profile_checkup = false;
            } else if is_manual_mode || (ctx.profile.cur_mode != ProfileMode::BalancedProfile && ctx.profile.cur_mode != ProfileMode::EcoMode) {
                ctx.need_profile_checkup = false;
            }
        }

        let mut effective_screen_state: i32 = if real_screen_state { 1 } else { 0 };
        // Handle initial -1 (unknown) as different from any state
        let prev_is_on = ctx.display.prev_screen_state == 1;
        let prev_is_off = ctx.display.prev_screen_state == 0;
        let state_changed = (real_screen_state && !prev_is_on) || (!real_screen_state && !prev_is_off);
        if state_changed {
            log_info!("power", "screen state changed from={} to={}",
                if ctx.display.prev_screen_state == 1 { "on" } else if ctx.display.prev_screen_state == 0 { "off" } else { "unknown" },
                if real_screen_state { "on" } else { "off" }
            );
            if !real_screen_state {
                if ctx.profile.cur_mode == ProfileMode::PerformanceProfile
                    || ctx.game.gamestart.is_some()
                {
                    ctx.power.screen_off_timer = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64;
                    ctx.power.grace_period_active = true;
                    log_info!("power", "grace period started timeout=10s keep_mode={}", profile_mode_name(ctx.profile.cur_mode));
                }
            } else {
                if ctx.power.grace_period_active {
                    log_info!("power", "grace period aborted action=keep_state");
                    ctx.power.grace_period_active = false;
                }
                ctx.power.screen_off_timer = 0;
                if ctx.power.manual_screen_off_dropped_perf {
                    ctx.power.manual_screen_off_dropped_perf = false;
                    if is_manual_mode && ctx.profile.cur_mode == ProfileMode::BalancedProfile {
                        log_info!("power", "screen on action=manual_restore_performance");
                        ctx.profile.cur_mode = ProfileMode::PerformanceProfile;
                        if let Some(gs) = ctx.game.gamestart.as_deref() {
                            crate::tools::thermal::ensure_engaged_for_package_sync(gs);
                        }
                        run_profiler(1, &ctx);
                    }
                }
            }
            ctx.display.prev_screen_state = if real_screen_state { 1 } else { 0 };
        }

        if ctx.power.grace_period_active {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64;
            if now - ctx.power.screen_off_timer < 10 {
                effective_screen_state = 1;
            } else {
                ctx.power.grace_period_active = false;
                ctx.power.screen_off_timer = 0;
                effective_screen_state = 0;
                if is_manual_mode {
                    if ctx.profile.cur_mode == ProfileMode::PerformanceProfile {
                        log_info!("power", "grace period expired action=manual_drop_to_balanced");
                        ctx.profile.cur_mode = ProfileMode::BalancedProfile;
                        ctx.power.manual_screen_off_dropped_perf = true;
                        run_profiler(2, &ctx);
                    } else {
                        log_info!(
                            "power",
                            "grace period expired action=keep_manual_profile mode={}",
                            profile_mode_name(ctx.profile.cur_mode)
                        );
                    }
                } else {
                    log_info!("power", "grace period expired action=drop_performance");
                    ctx.need_profile_checkup = true;
                }
            }
        }
        ctx.power.effective_screen_on = effective_screen_state != 0;

        let gs_clone = ctx.game.gamestart.clone();
        if let Some(gs) = gs_clone.as_deref() {
            let dropforeground_enabled = ctx.config.drop_foreground;

            if dropforeground_enabled {
                let is_focused = ctx.current_system_cache.focused_app_str() == gs;
                if !is_focused {
                    if !ctx.power.fg_away_active {
                        ctx.power.fg_away_timer = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs() as i64;
                        ctx.power.fg_away_active = true;
                        log_debug!("profile", "game left foreground pkg={} action=app_timeout_start timeout=30s", gs);
                    } else {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs() as i64;
                        if now - ctx.power.fg_away_timer >= 30 {
                            log_info!("profile", "app timeout expired pkg={} action={}",
                                ctx.game.active_app_name.as_deref().unwrap_or(gs),
                                if is_manual_mode { "clear_active_app" } else { "clear_active_app_drop_to_balanced" });
                            ctx.power.fg_away_active = false;
                            ctx.power.fg_away_timer = 0;
                            ctx.render.manual_sidepanel_shown = false;
                            restore_resolution_target(&mut ctx, gs);
                            restore_per_app_lod(&mut ctx);
                            ctx.game.gamestart = None;
                            ctx.game.active_app_name = None;
                            ctx.game.prelaunched_pkg = None;
                            ctx.game.prelaunch_until_ms = 0;
                            ctx.need_profile_checkup = true;
                            update_game_info(&ctx);
                        }
                    }
                } else if ctx.power.fg_away_active {
                    ctx.power.fg_away_active = false;
                    ctx.power.fg_away_timer = 0;
                }
            } else if ctx.power.fg_away_active {
                ctx.power.fg_away_active = false;
                ctx.power.fg_away_timer = 0;
            }
        }

        handle_dynamic_bypass(&mut ctx);

        if ctx.is_initialize_complete
            && !is_manual_mode
            && ctx.profile.cur_mode != ProfileMode::PerformanceProfile
            && ctx.game.gamestart.is_none()
            && !ctx.need_profile_checkup
        {
            let is_low_power = get_low_power_state(&ctx.current_system_cache);

            if is_low_power && ctx.profile.cur_mode != ProfileMode::EcoMode {
                apply_eco_profile(&mut ctx);
            } else if !is_low_power && ctx.profile.cur_mode == ProfileMode::EcoMode {
                apply_balanced_profile(&mut ctx);
            } else {
                continue;
            }
        }

        if ctx.is_initialize_complete
            && ctx.game.gamestart.is_some()
            && effective_screen_state != 0
        {
            let gs = ctx.game.gamestart.as_deref().unwrap().to_string();
            if !ctx.need_profile_checkup
                && ctx.profile.cur_mode == ProfileMode::PerformanceProfile
                && ctx.render.has_applied_renderer
                && ctx.game.game_pid_count > 0
            {
                continue;
            }

            if !ctx.render.has_applied_renderer {
                let mut renderer_changed = false;
                if !IS_DEFAULT!(ctx.opts_renderer()) {
                    let renderer = ctx.opts_renderer().to_string();
                    renderer_changed = apply_smart_renderer(
                        &renderer,
                        &mut ctx.profile.saved_renderer,
                        &mut ctx.profile.saved_sys_renderer,
                    );
                    if renderer_changed {
                        ctx.config.renderer = renderer;
                    }
                }

                let mut reso_changed = false;
                if !IS_DEFAULT!(ctx.opts_resolution_downscale()) {
                    let downscale = ctx.opts_resolution_downscale().to_string();
                    let fps = ctx.opts_resolution_fps().to_string();
                    reso_changed = apply_resolution_target(
                        &mut ctx,
                        &gs,
                        &downscale,
                        &fps,
                    );
                }

                let mut lod_changed = false;
                if !IS_DEFAULT!(ctx.opts_pixel_lod()) {
                    let pixel_lod = ctx.opts_pixel_lod().to_string();
                    lod_changed = apply_per_app_lod(&mut ctx, &gs, &pixel_lod);
                }

                if renderer_changed || reso_changed || lod_changed {
                    ctx.render.is_restarting_renderer = true;
                    restart_target_app_inner(&gs);
                    ctx.render.is_restarting_renderer = false;
                    ctx.game.game_pids = [0; crate::core::MAX_GAME_PIDS];
                    ctx.game.game_pid_count = 0;
                    ctx.pid_retries = 0;
                }

                ctx.render.has_applied_renderer = true;
            }

            if ctx.game.game_pid_count == 0 {
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                if ctx.current_system_cache.focused_app_str() == &gs {
                    ctx.game.prelaunch_until_ms = 0;
                    if !ctx.current_system_cache.app_name_str().is_empty() {
                        ctx.game.active_app_name = Some(ctx.current_system_cache.app_name_str().to_string());
                    }
                    ctx.game.game_pid_count = get_pids_of(&gs, &mut ctx.game.game_pids, crate::core::MAX_GAME_PIDS as i32);
                } else if now_ms < ctx.game.prelaunch_until_ms {
                    // Wait for prelaunched game to focus without consuming pid_retries.
                    continue;
                }
                if ctx.game.game_pid_count == 0 {
                    if ctx.pid_retries < 5 {
                        ctx.pid_retries += 1;
                        log_warn!("profile", "game app={} not spawned yet retry={}/5",
                            ctx.game.active_app_name.as_deref().unwrap_or(&gs), ctx.pid_retries);
                        thread::sleep(Duration::from_millis(200));
                        need_loop = true;
                        continue;
                    } else {
                        log_error!("profile", "no pid found app={} after retries=5 action=drop",
                            ctx.game.active_app_name.as_deref().unwrap_or(&gs));
                        restore_per_app_lod(&mut ctx);
                        ctx.game.gamestart = None;
                        ctx.game.active_app_name = None;
                        ctx.game.prelaunched_pkg = None;
                        ctx.game.prelaunch_until_ms = 0;
                        ctx.pid_retries = 0;
                        ctx.render.manual_sidepanel_shown = false;
                        ctx.need_profile_checkup = true;
                        update_game_info(&ctx);
                        continue;
                    }
                }
                ctx.pid_retries = 0;
                update_game_info(&ctx);
                for i in 0..ctx.game.game_pid_count {
                    if IS_TRUE!(ctx.opts_app_priority()) {
                        set_priority(ctx.game.game_pids[i as usize]);
                    } else if !IS_FALSE!(ctx.opts_app_priority()) && ctx.config.app_priority {
                        set_priority(ctx.game.game_pids[i as usize]);
                    }
                }
            }
            if !is_manual_mode {
                apply_performance_profile_inner(&mut ctx);
            } else {
                // Apply per-app overrides and sidepanel in manual mode without altering the user's profile.
                if !ctx.render.manual_sidepanel_shown {
                    apply_per_app_overrides(&mut ctx);
                    save_daemon_state(&ctx);
                    show_sidepanel(ctx.game.active_app_name.as_deref().unwrap_or(gs.as_str()));
                    ctx.render.manual_sidepanel_shown = true;
                }
            }
        } else if !is_manual_mode && ctx.is_initialize_complete && get_low_power_state(&ctx.current_system_cache) {
            apply_eco_profile(&mut ctx);
        } else if !is_manual_mode || !ctx.is_initialize_complete {
            // Run balanced profile once at manual-mode startup to clear the "Initializing..." notification.
            apply_balanced_profile(&mut ctx);
        } else if ctx.game.gamestart.is_none() {
            // In manual mode idle, only restore per-app overrides left by the last game session.
            restore_per_app_overrides(&mut ctx);
        }
    }

    if inotify_fd >= 0 {
        unsafe { libc::close(inotify_fd) };
    }
    0
}

fn restart_target_app_inner(pkg: &str) {
    crate::util::restart_target_app(pkg);
    // util::restart_target_app already sleeps 700ms.
}

fn java_lock_watcher(lock_path: String, pipe_write: i32) {
    let c_path = match std::ffi::CString::new(lock_path.as_str()) {
        Ok(p) => p,
        Err(_) => return,
    };
    let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDWR | libc::O_CREAT, 0o600) };
    if fd >= 0 {
        unsafe {
            let mut fl = std::mem::zeroed::<libc::flock>();
            fl.l_type = libc::F_WRLCK as i16;
            fl.l_whence = libc::SEEK_SET as i16;
            if libc::fcntl(fd, libc::F_SETLKW, &mut fl as *mut libc::flock) != -1 {
                fl.l_type = libc::F_UNLCK as i16;
                libc::fcntl(fd, libc::F_SETLK, &mut fl as *mut libc::flock);
            }
            libc::close(fd);
        }
    }

    let signal_byte: u8 = 1;
    unsafe {
        libc::write(pipe_write, &signal_byte as *const u8 as *const _, 1);
    }
}
