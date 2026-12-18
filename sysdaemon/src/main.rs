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

// Pure-binder app monitor daemon: observes foreground/background apps, system state, and FPS.
mod codes;
mod dex;
mod focused;
mod fps;
mod label;
mod lock;
mod log;
mod ndk;
mod observer;
mod pkg;
mod procs;
mod recent;
mod state;
mod status;
mod inotify;

use std::fs;

use std::ptr::null_mut;
use std::thread;

use crate::codes::{codes, load_codes, set_codes};
use crate::log::{debug, error, info, level_name, log_init, warn};
use crate::ndk::{call, class, n, service};
use crate::observer::{on_am_died, on_observer};
use crate::pkg::{label_of, set_pm};
use crate::state::seed;
use crate::status::init_status;

pub(crate) const CFG_DIR: &str = "/data/adb/.config/DarkniusX";
pub(crate) const STATUS_FILE: &str = "/data/adb/.config/DarkniusX/app_status";
pub(crate) const BACKGROUND_FILE: &str = "/data/adb/.config/DarkniusX/background_apps";
/// Shared lock name kept for compatibility with the C daemon.
pub(crate) const LOCK_FILE: &str = "/data/adb/.config/DarkniusX/java.lock";

fn main() {
    if unsafe { libc::getuid() } != 0 {
        eprintln!("run as root");
        std::process::exit(1);
    }
    if std::env::args().any(|a| a == "--clearlogs") {
        log::clear_logs();
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--label") {
        let Some(pkg) = args.get(i + 1) else {
            eprintln!("usage: {} --label <package>", args[0]);
            std::process::exit(2);
        };
        let t0 = std::time::Instant::now();
        println!("{}", label_of(pkg));
        eprintln!("({} ms)", t0.elapsed().as_millis());
        return;
    }
    if args.iter().any(|a| a == "--recents") {
        let Some(c) = load_codes() else {
            eprintln!("load_codes_failed");
            std::process::exit(1);
        };
        set_codes(c);
        let known: Vec<String> = procs::scan_apps().iter().map(|a| a.pkg.clone()).collect();
        eprintln!("known={}", known.len());
        let task = service(c"activity_task", c"android.app.IActivityTaskManager");
        let code = codes().tasks;
        eprintln!("getTasks code={code}");
        let list = if !task.is_null() && code != 0 {
            recent::task_packages(task, code, &known)
        } else {
            None
        };
        let list = list.or_else(|| {
            let am = service(c"activity", c"android.app.IActivityManager");
            if am.is_null() {
                eprintln!("am_null");
                std::process::exit(1);
            }
            let code = codes().recent_tasks;
            eprintln!("getRecentTasks code={code}");
            recent::recent_packages(am, code, &known)
        });
        match list {
            Some(list) => {
                eprintln!("OK_LIST={}", list.len());
                for p in &list {
                    println!("{p}");
                }
            }
            None => {
                eprintln!("recents_unavailable");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--focused") {
        let Some(c) = load_codes() else {
            eprintln!("load_codes_failed");
            std::process::exit(1);
        };
        set_codes(c);
        match focused::probe() {
            Some((pkg, pid, uid)) => println!("{pkg} {pid} {uid}"),
            None => {
                eprintln!("focused_task_unavailable");
                std::process::exit(1);
            }
        }
        return;
    }
    let _ = fs::create_dir_all(CFG_DIR);
    let _ = fs::create_dir_all(format!("{CFG_DIR}/debug"));

    log::redirect_stdio();

    // Check before forking so the caller gets a non-zero exit code.
    if lock::held_by_other(LOCK_FILE) {
        eprintln!("another instance is already running ({LOCK_FILE})");
        std::process::exit(1);
    }

    // Detach with noclose=1 because stdio is already redirected to the log file.
    if unsafe { libc::daemon(0, 1) } != 0 {
        eprintln!("daemon() failed");
        std::process::exit(1);
    }

    // Acquire the fcntl lock after daemon() because POSIX record locks are not inherited over fork().
    let _lock = match lock::acquire(LOCK_FILE) {
        Some(l) => l,
        None => std::process::exit(1),
    };

    log_init();
    log::install_panic_hook();
    info!("daemon starting (pid {}, log level {})", std::process::id(), level_name());
    fps::start();
    state::capture_previous();
    ensure_current_modes();

    let Some(c) = load_codes() else {
        error!("failed to resolve the transaction codes natively from VDEX/DEX");
        std::process::exit(1);
    };
    set_codes(c);

    let n = n();
    let am = service(c"activity", c"android.app.IActivityManager");
    if am.is_null() {
        error!("activity service unavailable");
        std::process::exit(1);
    }
    let pm = service(c"package", c"android.content.pm.IPackageManager");
    if pm.is_null() {
        error!("package service unavailable");
        std::process::exit(1);
    }
    set_pm(pm);

    unsafe {
        let rec = (n.AIBinder_DeathRecipient_new)(on_am_died);
        let r = (n.AIBinder_linkToDeath)(am, rec, null_mut());
        if r == 0 { debug!("linkToDeath registered on ActivityManager"); }
        else { warn!("linkToDeath failed, status={r}"); }
    }

    // Start the event worker before registering the observer so initial callbacks are not dropped.
    observer::start();

    thread::spawn(move || {
        // Prefer getTasks; getRecentTasks only returns the focused task on Android 16.
        let task = service(c"activity_task", c"android.app.IActivityTaskManager");
        let am = service(c"activity", c"android.app.IActivityManager");
        loop {
            thread::sleep(std::time::Duration::from_secs(2));
            state::cleanup_stale();
            let known = state::known_apps();
            let list = if !task.is_null() && codes().tasks != 0 {
                recent::task_packages(task, codes().tasks, &known)
            } else {
                None
            };
            let list = list.or_else(|| {
                if am.is_null() || codes().recent_tasks == 0 {
                    return None;
                }
                recent::recent_packages(am, codes().recent_tasks, &known)
            });
            if let Some(list) = list {
                state::set_recent(list);
            }
            // Run after set_recent so a refresh cannot re-add an expired app before archdaemon reads it.
            state::process_pending_closes();
        }
    });

    let obs = unsafe { (n.AIBinder_new)(class(c"android.app.IProcessObserver", on_observer), null_mut()) };
    if obs.is_null() {
        error!("failed to create the observer binder");
        std::process::exit(1);
    }
    let Some(reply) = call(am, codes().reg, |i| unsafe { (n.AParcel_writeStrongBinder)(i, obs); }) else {
        error!("registerProcessObserver denied/failed (wrong code for this ROM?)");
        std::process::exit(1);
    };
    unsafe { (n.AParcel_delete)(reply); }
    info!("IProcessObserver registered with ActivityManager");

    thread::spawn(|| {
        let Ok(mut signals) = signal_hook::iterator::Signals::new([libc::SIGTERM, libc::SIGINT]) else {
            warn!("cannot install the signal handlers");
            return;
        };
        let Some(sig) = signals.forever().next() else { return };
        info!("received signal {sig}, shutting down");
        std::process::exit(0);
    });

    unsafe { (n.ABinderProcess_startThreadPool)(); }
    init_status();
    seed();
    focused::start();
    info!("ready, waiting for callbacks from AMS");
    unsafe { (n.ABinderProcess_joinThreadPool)(); }
}

/// Ensures `API/current_modes` exists from `config.json`'s `auto_mode` for the manager app.
fn ensure_current_modes() {
    let dir = format!("{CFG_DIR}/API");
    let path = format!("{dir}/current_modes");
    if let Ok(existing) = fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            state::mirror_to_app_api("current_modes", &format!("{trimmed}\n"));
            return;
        }
    }
    let _ = fs::create_dir_all(&dir);
    let state = if archconfig::load().auto_mode { "1" } else { "0" };
    let line = format!("{state}\n");
    if state::write_atomic(&path, &line) {
        state::mirror_to_app_api("current_modes", &line);
        info!("created API/current_modes = {state}");
    } else {
        warn!("failed to create API/current_modes");
    }
}
