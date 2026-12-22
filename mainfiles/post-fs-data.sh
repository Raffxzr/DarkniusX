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

# Prevent double execution; KernelSU in metamodule mode runs post-fs-data twice.
if [ -f "$LOCK_FILE" ]; then
    exit 1
fi
touch "$LOCK_FILE"

BOOTCOUNT=0
# shellcheck source=count.sh
[ -f "$MODDIR/count.sh" ] && . "$MODDIR/count.sh"

BOOTCOUNT=$(( BOOTCOUNT + 1))

if [ ! -f "/data/adb/modules/DarkniusX/explicit_I_want_a_bootloop" ] && [ "$BOOTCOUNT" -gt 1 ]; then
    touch "$MODDIR/disable"
    rm "$MODDIR/count.sh"
    rm /data/adb/service.d/.darkniusx_cleanup.sh
    string="description=anti-bootloop triggered. module disabled. enable to activate."
    sed -i "s/^description=.*/$string/g" "$MODDIR/module.prop"
    exit 1
else
    echo "BOOTCOUNT=1" > "$MODDIR/count.sh"

    if [ -f "$MODDIR/module.prop.orig" ]; then
        cp -f "$MODDIR/module.prop.orig" "$MODDIR/module.prop"
    fi
    
fi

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

rm -f "$MODULE_CONFIG/java.lock"
rm -f "$MODULE_CONFIG/API/.lock"
rm -f "$MODULE_CONFIG/API/spoof_zygisk_alive"
rm -f "$MODULE_CONFIG/API/thermal_killer_active"
rm -f "$MODULE_CONFIG/API/thermal_killer_safety_tripped"
rm -f "$MODULE_CONFIG/API/thermal_killer_state.json"

exit 0
