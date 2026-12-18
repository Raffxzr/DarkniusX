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

// System status monitor via direct binder calls (screen, battery saver, zen, battery, refresh rate).
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use std::{thread, time::Duration};

use crate::codes::codes;
use crate::log::{error, info, warn};
use crate::ndk::{call, call_i32, class, dump_service, n, parcel_words, service, service_try, P};
use crate::state::{sys_update, write_atomic};

const RR_MODES_PATH: &str = "/data/adb/.config/DarkniusX/rr_modes.json";
const RR_MODES_MAX: usize = 32;

// Poll interval for power-save, zen, and battery (no push API available to native daemons).
const STATUS_POLL: Duration = Duration::from_millis(500);
const PROP_CAPACITY: i32 = 4; // BatteryManager.BATTERY_PROPERTY_CAPACITY
const PROP_STATUS: i32 = 6;   // BatteryManager.BATTERY_PROPERTY_STATUS

static SVC_POWER: OnceLock<usize> = OnceLock::new();
static SVC_NOTIFY: OnceLock<usize> = OnceLock::new();
static SVC_BATPROP: OnceLock<usize> = OnceLock::new();
static DISPLAY_CB: OnceLock<usize> = OnceLock::new();    // Kept alive so binder does not drop the callback.

fn refresh_screen(why: &str) {
    let Some(&p) = SVC_POWER.get() else { return };
    match call_i32(p as P, codes().is_interactive) {
        Some(v) => sys_update(why, |s| s.screen_awake = v != 0),
        None => warn!("isInteractive failed ({why})"),
    }
}

fn refresh_saver(why: &str) {
    let Some(&p) = SVC_POWER.get() else { return };
    match call_i32(p as P, codes().is_saver) {
        Some(v) => sys_update(why, |s| s.battery_saver = v != 0),
        None => warn!("isPowerSaveMode failed ({why})"),
    }
}

fn refresh_zen(why: &str) {
    let Some(&p) = SVC_NOTIFY.get() else { return };
    match call_i32(p as P, codes().get_zen) {
        Some(v) => sys_update(why, |s| s.zen_mode = v),
        None => warn!("getZenMode failed ({why})"),
    }
}

// Reply layout: result(i32) + [presence(i32)] + value(i64) + string8.
// Newer AIDL includes the presence word before the out-parcelable; older AIDL omits it.
fn bat_prop(id: i32) -> Option<i32> {
    let b = *SVC_BATPROP.get()? as P;
    let o = call(b, codes().bat_prop, |i| unsafe {
        (n().AParcel_writeInt32)(i, id);
    })?;
    let nd = n();
    let mut w = [0i32; 5];
    let ok = unsafe { (0..5).all(|k| (nd.AParcel_readInt32)(o, &mut w[k]) == 0) };
    unsafe { (nd.AParcel_delete)(o); }
    if !ok || w[0] != 0 { return None; } // w[0] = getProperty result, 0 = OK
    // [1]=presence [2]=lo [3]=hi [4]=string8 length (-1 = null)
    if w[1] == 1 && w[3] == 0 { return Some(w[2]); }
    // Legacy layout without presence: [1]=lo [2]=hi [3]=string8 length.
    if w[2] == 0 { return Some(w[1]); }
    None
}

fn battery_level() -> Option<i32> {
    bat_prop(PROP_CAPACITY).filter(|v| (0..=100).contains(v))
}

// BATTERY_STATUS_*: 2=CHARGING, 5=FULL, 3=DISCHARGING, 4=NOT_CHARGING.
// Do not use IBatteryStats.isCharging(): it reflects a level-rise/>=90% heuristic, not plug state.
fn battery_charging() -> Option<bool> {
    match bat_prop(PROP_STATUS)? {
        2 | 5 => Some(true),
        3 | 4 => Some(false),
        _ => None, // 0/1 = unknown, keep the old value
    }
}

fn refresh_battery(why: &str) {
    let lvl = battery_level();
    let chg = battery_charging();
    if lvl.is_none() && chg.is_none() { return; } // service missing, do not overwrite with unknown
    sys_update(why, |s| {
        if let Some(l) = lvl { s.battery_level = l; }
        if let Some(c) = chg { s.is_charging = c; }
    });
}

// Oneway display-changed trigger; payload is ignored and state is re-queried directly.
unsafe extern "C" fn on_display(_b: P, _code: u32, _inp: P, _o: P) -> i32 {
    refresh_screen("display event");
    refresh_rates("display event");
    0
}

// Polls saver, zen, and battery via binder because native processes lack a ProcessRecord
// required by registerContentObserver, and IPowerManager/INotificationManager lack listeners.
fn watch_status() {
    thread::spawn(|| loop {
        refresh_saver("status cycle");
        refresh_zen("status cycle");
        refresh_battery("status cycle");
        static RATE_TICKS: AtomicU32 = AtomicU32::new(0);
        let ticks = RATE_TICKS.fetch_add(1, Ordering::Relaxed);
        if ticks % 10 == 0 {
            refresh_rates("status cycle");
        }
        thread::sleep(STATUS_POLL);
    });
}

pub(crate) fn init_status() {
    let c = codes();

    let power = service(c"power", c"android.os.IPowerManager");
    if power.is_null() { warn!("power service missing, screen/battery saver not monitored"); }
    else { let _ = SVC_POWER.set(power as usize); }

    let notif = service(c"notification", c"android.app.INotificationManager");
    if notif.is_null() { warn!("notification service missing, zen_mode not monitored"); }
    else { let _ = SVC_NOTIFY.set(notif as usize); }

    let batp = service_try(c"batteryproperties", c"android.os.IBatteryPropertiesRegistrar", 10);
    if batp.is_null() { warn!("batteryproperties missing, battery level & charging not monitored"); }
    else { let _ = SVC_BATPROP.set(batp as usize); }

    let disp = service(c"display", c"android.hardware.display.IDisplayManager");
    if disp.is_null() { warn!("display service missing, screen not monitored"); }
    else {
        let cb = unsafe { (n().AIBinder_new)(class(c"android.hardware.display.IDisplayManagerCallback", on_display), null_mut()) };
        if cb.is_null() { error!("failed to create IDisplayManagerCallback"); }
        else if let Some(r) = call(disp, c.disp_reg, |i| unsafe { (n().AParcel_writeStrongBinder)(i, cb); }) {
            unsafe { (n().AParcel_delete)(r); }
            let _ = DISPLAY_CB.set(cb as usize);
            info!("IDisplayManagerCallback registered with display");
        } else {
            error!("display registerCallback denied, screen not monitored");
        }
    }

    refresh_screen("startup");
    refresh_saver("startup");
    refresh_zen("startup");
    refresh_battery("startup");
    refresh_rates("startup");
    dump_refresh_rate_modes();
    watch_status();
}

// Scans DisplayInfo parcel words as f32 for a 20-300 Hz value instead of hardcoding its
// version-fragile layout; int fields (size, density, id) do not reinterpret into that range.
fn display_info_refresh_rate() -> Option<i32> {
    let disp = service(c"display", c"android.hardware.display.IDisplayManager");
    if disp.is_null() { return None; }
    let code = codes().get_display_info;
    if code == 0 { return None; }

    let o = call(disp, code, |i| unsafe {
        (n().AParcel_writeInt32)(i, 0); // displayId = 0 (default)
    })?;

    let bytes = parcel_words(o);
    unsafe { (n().AParcel_delete)(o); };
    let bytes = bytes?;

    for chunk in bytes.chunks_exact(4) {
        let bits = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let f = f32::from_bits(bits);
        if f.is_finite() && f >= 20.0 && f <= 300.0 {
            return Some(f.round() as i32);
        }
    }
    None
}

fn refresh_rates(why: &str) {
    let prev_cur = crate::state::previous_refresh();

    let cur = display_info_refresh_rate().unwrap_or(prev_cur);

    // Skip update and log when unchanged to avoid noise on every 5 s poll.
    if cur != prev_cur {
        sys_update(why, |s| {
            s.refresh_rate = cur;
        });
        info!("refresh rate: current {cur}Hz");
    }
}

fn parse_sf_rr_modes(sf_out: &str) -> Vec<(i32, i32)> {
    let mut modes: Vec<(i32, i32)> = Vec::new();

    // Match "id=X, ... vsyncRate=Y" entries within the same "{...}" block.
    for line in sf_out.lines() {
        let mut search_from = line;
        while let Some(pos) = search_from.find("id=") {
            if pos > 0 && search_from.as_bytes()[pos - 1].is_ascii_alphanumeric() {
                search_from = &search_from[pos + 3..];
                continue;
            }
            let after_id = &search_from[pos + 3..];
            let Some(id_end) = after_id.find(',') else {
                search_from = &search_from[pos + 3..];
                continue;
            };
            let Ok(id) = after_id[..id_end].parse::<i32>() else {
                search_from = &after_id[id_end..];
                continue;
            };
            let span_end = after_id[id_end..]
                .find('}')
                .map(|e| id_end + e)
                .unwrap_or(after_id.len());
            let span = &after_id[id_end..span_end];

            let mut hz: Option<i32> = None;
            for pat in ["vsyncRate=", "refreshRate=", "Hz="] {
                if let Some(vp) = span.find(pat) {
                    if let Some(first) = span[vp + pat.len()..].split_whitespace().next() {
                        if let Ok(h) = first.parse::<f32>() {
                            if h > 0.0 {
                                hz = Some(h as i32);
                                break;
                            }
                        }
                    }
                }
            }
            if let Some(hz) = hz {
                if !modes.iter().any(|&(_, existing)| existing == hz) && modes.len() < RR_MODES_MAX {
                    modes.push((id, hz));
                }
            }
            search_from = &after_id[span_end..];
        }
    }

    // Fallback for dumps without "{id=..., vsyncRate=...}" blocks.
    if modes.is_empty() {
        for line in sf_out.lines() {
            for pat in ["vsyncRate=", "refreshRate="] {
                if let Some(pos) = line.find(pat) {
                    if let Some(first) = line[pos + pat.len()..].split_whitespace().next() {
                        if let Ok(hz_f) = first.parse::<f32>() {
                            let hz = hz_f as i32;
                            if hz > 0
                                && !modes.iter().any(|&(_, existing)| existing == hz)
                                && modes.len() < RR_MODES_MAX
                            {
                                modes.push((modes.len() as i32, hz));
                            }
                        }
                    }
                }
            }
        }
    }

    modes.sort_by_key(|&(_, hz)| hz);
    modes
}

fn dump_refresh_rate_modes() {
    let Some(sf_out) = dump_service(c"SurfaceFlinger", &[]) else {
        warn!("rr_modes: SurfaceFlinger AIBinder_dump failed");
        return;
    };
    let modes = parse_sf_rr_modes(&sf_out);
    if modes.is_empty() {
        warn!("rr_modes: no display modes found in SurfaceFlinger dump");
        return;
    }

    let mut json = String::from("[");
    for (i, &(id, hz)) in modes.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!("{{\"id\":{id},\"hz\":{hz}}}"));
    }
    json.push_str("]\n");

    if write_atomic(RR_MODES_PATH, &json) {
        crate::state::mirror_to_app_api("rr_modes.json", &json);
        info!("rr_modes written via binder count={}", modes.len());
    } else {
        warn!("rr_modes: failed to write {RR_MODES_PATH}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sf_display_modes_and_sorts_by_hz() {
        let sample = "\
            {id=0, hwcId=0, resolution=1080x2400, vsyncRate=120.00 Hz, dpi=400}\n\
            {id=1, hwcId=1, resolution=1080x2400, vsyncRate=60.00 Hz, dpi=400}\n\
            {id=2, hwcId=2, resolution=1080x2400, vsyncRate=90.00 Hz, dpi=400}\n";
        assert_eq!(parse_sf_rr_modes(sample), vec![(1, 60), (2, 90), (0, 120)]);
    }
}
