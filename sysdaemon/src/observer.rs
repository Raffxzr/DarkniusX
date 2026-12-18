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

// Oneway IProcessObserver callbacks only enqueue events so system_server is never blocked.
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::thread;

use crate::codes::codes;
use crate::log::{debug, error, info, warn};
use crate::ndk::{n, str_alloc, P, UNKNOWN};
use crate::pkg::pkg_of_uid;
use crate::state;

pub(crate) enum Event {
    Foreground { pid: i32, uid: i32 },
    Started { pid: i32, uid: i32, pkg: String, main: bool },
    Died { pid: i32, uid: i32 },
}

static TX: OnceLock<Sender<Event>> = OnceLock::new();

fn send(ev: Event) {
    if let Some(tx) = TX.get()
        && tx.send(ev).is_err()
    {
        error!("event channel closed, event dropped");
    }
}

pub(crate) fn start() {
    let (tx, rx) = mpsc::channel::<Event>();
    if TX.set(tx).is_err() { return; }
    thread::spawn(move || {
        while let Ok(ev) = rx.recv() {
            match ev {
                Event::Foreground { pid, uid } => {
                    if !state::is_app(uid) { continue; }
                    // Fallback order: cached table, /proc for pre-observer pids, then uid lookup.
                    let pkg = state::pkg_of_pid(pid)
                        .or_else(|| crate::procs::pkg_of(pid))
                        .or_else(|| pkg_of_uid(uid));
                    match pkg {
                        Some(pkg) => state::set_focused(&pkg, pid, uid, "foreground"),
                        None => debug!("foreground: pid={pid} uid={uid}: package name not found"),
                    }
                }
                Event::Started { pid, uid, pkg, main } => {
                    if !state::is_app(uid) { continue; }
                    let pkg = if pkg.is_empty() {
                        match pkg_of_uid(uid) {
                            Some(p) => p,
                            None => continue,
                        }
                    } else {
                        pkg
                    };
                    // Fall back to /proc cmdline to distinguish main from ":service" processes.
                    let main = main || crate::procs::is_main_process(pid, &pkg);
                    debug!("process started: pid={pid} uid={uid} pkg={pkg} main={main}");
                    state::add_proc(pid, &pkg, uid, main);
                }
                Event::Died { pid, uid } => {
                    debug!("onProcessDied: pid={pid} uid={uid}");
                    state::remove_proc(pid, "process died");
                }
            }
        }
        info!("event worker stopped");
    });
}

fn parcel_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

pub(crate) unsafe extern "C" fn on_observer(_b: P, code: u32, inp: P, _o: P) -> i32 {
    let (n, c) = (n(), codes());
    let (mut pid, mut uid) = (-1i32, -1i32);
    unsafe {
        if code == c.fg_act {
            let mut fg = false;
            (n.AParcel_readInt32)(inp, &mut pid);
            (n.AParcel_readInt32)(inp, &mut uid);
            (n.AParcel_readBool)(inp, &mut fg);
            if fg {
                send(Event::Foreground { pid, uid });
            }
            return 0;
        }
        if code == c.proc_started {
            // Android 14+ layout: (pid, processUid, packageUid, packageName, processName).
            // processName carries any ":suffix", distinguishing main from auxiliary processes.
            let mut process_uid = -1i32;
            let mut package_uid = -1i32;
            (n.AParcel_readInt32)(inp, &mut pid);
            (n.AParcel_readInt32)(inp, &mut process_uid);
            (n.AParcel_readInt32)(inp, &mut package_uid);
            let mut pkg_buf: Vec<u8> = Vec::new();
            let mut name_buf: Vec<u8> = Vec::new();
            let pkg_ok = (n.AParcel_readString)(inp, &mut pkg_buf as *mut Vec<u8> as P, str_alloc);
            let name_ok = (n.AParcel_readString)(inp, &mut name_buf as *mut Vec<u8> as P, str_alloc);
            let (pkg, main) = if pkg_ok == 0 && name_ok == 0 {
                let name = parcel_string(&name_buf);
                let name = name.trim();
                let pkg = crate::procs::base_pkg(name).unwrap_or_default();
                let main = !pkg.is_empty() && name == pkg;
                (pkg, main)
            } else {
                warn!("readString onProcessStarted failed, status={pkg_ok}/{name_ok}");
                // Worker resolves missing package and main-process status via uid and /proc.
                (String::new(), false)
            };
            let uid = if process_uid > 0 { process_uid } else { package_uid };
            debug!("onProcessStarted: pid={pid} uid={uid} pkg=[{pkg}] main={main}");
            if !pkg.is_empty() || crate::state::is_app(uid) { send(Event::Started { pid, uid, pkg, main }); }
            return 0;
        }
        if code == c.died {
            (n.AParcel_readInt32)(inp, &mut pid);
            (n.AParcel_readInt32)(inp, &mut uid);
            send(Event::Died { pid, uid });
            return 0;
        }
        if code == c.fg_svc { return 0; }
        warn!("unknown transaction from the observer: code={code}");
    }
    UNKNOWN
}

pub(crate) unsafe extern "C" fn on_am_died(_: P) {
    error!("ActivityManager died (system_server restart), exiting so we get restarted");
    std::process::exit(1);
}
