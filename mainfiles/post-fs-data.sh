#!/system/bin/sh

#
# Copyright (C) 2026-2027 Zexshia
# Modified by Raffxzr for DarkniusX
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#      http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#

readonly MODDIR="${0%/*}"
readonly MODULE_CONFIG="/data/adb/.config/DarkniusX"
LOCK_FILE="/dev/.darkniusxSingleInstance"

# Prevent double execution when KernelSU in metamodule mode runs post-fs-data twice.
# Expire stale locks (>= 30s) so an emulated soft reboot can recover cleanly.
now_ts=$(date +%s 2>/dev/null || echo 0)
if [ -f "$LOCK_FILE" ]; then
    prev_ts=$(cat "$LOCK_FILE" 2>/dev/null || echo 0)
    case "$prev_ts" in
        ''|*[!0-9]*) prev_ts=0 ;;
        *) ;;
    esac
    case "$now_ts" in
        ''|*[!0-9]*) now_ts=0 ;;
        *) ;;
    esac
    if [ "$now_ts" -eq 0 ] || [ "$prev_ts" -eq 0 ] || \
       { [ "$now_ts" -ge "$prev_ts" ] && [ $((now_ts - prev_ts)) -lt 30 ]; }; then
        exit 1
    fi
fi
echo "$now_ts" > "$LOCK_FILE"

# Kill detached daemons left running across a KernelSU emulated soft reboot.
for p in $(/system/bin/toybox pidof darkniusx-service); do
    kill -TERM "$p" 2>/dev/null
done
for p in $(/system/bin/toybox pidof darkniusx-appmonitoring); do
    kill -TERM "$p" 2>/dev/null
done
for p in $(/system/bin/toybox pidof darkniusx-thermalcore); do
    kill -TERM "$p" 2>/dev/null
done

wait_i=0
while [ "$wait_i" -lt 20 ]; do
    svc_pids=$(/system/bin/toybox pidof darkniusx-service 2>/dev/null)
    mon_pids=$(/system/bin/toybox pidof darkniusx-appmonitoring 2>/dev/null)
    th_pids=$(/system/bin/toybox pidof darkniusx-thermalcore 2>/dev/null)
    [ -z "$svc_pids" ] && [ -z "$mon_pids" ] && [ -z "$th_pids" ] && break
    sleep 0.1
    wait_i=$((wait_i + 1))
done
for p in $(/system/bin/toybox pidof darkniusx-service); do
    kill -KILL "$p" 2>/dev/null
done
for p in $(/system/bin/toybox pidof darkniusx-appmonitoring); do
    kill -KILL "$p" 2>/dev/null
done
for p in $(/system/bin/toybox pidof darkniusx-thermalcore); do
    kill -KILL "$p" 2>/dev/null
done

# Keep binder_companion.lock intact; unlinking it breaks fcntl single-instance locking.
rm -f "$MODULE_CONFIG/.lock"
rm -f "$MODULE_CONFIG/java.lock"
rm -f "$MODULE_CONFIG/API/.lock"
rm -f "$MODULE_CONFIG/API/spoof_zygisk_alive"
rm -f "$MODULE_CONFIG/API/thermal_killer_active"
rm -f "$MODULE_CONFIG/API/thermal_killer_safety_tripped"
rm -f "$MODULE_CONFIG/API/thermal_killer_state.json"

BOOTCOUNT=0
# shellcheck source=count.sh
[ -f "$MODDIR/count.sh" ] && . "$MODDIR/count.sh"

BOOTCOUNT=$(( BOOTCOUNT + 1 ))

if [ ! -f "/data/adb/modules/DarkniusX/explicit_I_want_a_bootloop" ] && [ "$BOOTCOUNT" -gt 2 ]; then
    touch "$MODDIR/disable"
    rm -f "$MODDIR/count.sh"
    rm -f /data/adb/service.d/.darkniusx_cleanup.sh
    string="description=anti-bootloop triggered. module disabled. enable to activate."
    sed -i "s/^description=.*/$string/g" "$MODDIR/module.prop"
    exit 1
else
    echo "BOOTCOUNT=$BOOTCOUNT" > "$MODDIR/count.sh"

    if [ -f "$MODDIR/module.prop.orig" ]; then
        cp -f "$MODDIR/module.prop.orig" "$MODDIR/module.prop"
    fi
fi

exit 0
