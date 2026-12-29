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
readonly BIN_MON="$MODDIR/system/bin/darkniusx-appmonitoring"
readonly BIN_SVC="$MODDIR/system/bin/darkniusx-service"

until [ "$(getprop sys.boot_completed)" = "1" ]; do 
    sleep 1
done

# Reset the anti-bootloop counter checked by post-fs-data.sh.
echo "BOOTCOUNT=0" > "$MODDIR/count.sh"

# Preserve crash logs and reboot marker when restarted via --rerun.
if [ "${DARKNIUSX_KEEP_LOGS:-0}" != "1" ]; then
    "$BIN_SVC" --clearlogs
    rm -f "$MODDIR/reboot"
fi

CLEANUP_DEST="/data/adb/service.d/.darkniusx_cleanup.sh"
if [ -f "$MODDIR/cleanup.sh" ]; then
    if [ ! -f "$CLEANUP_DEST" ] || ! cmp -s "$MODDIR/cleanup.sh" "$CLEANUP_DEST" 2>/dev/null; then
        mkdir -p /data/adb/service.d
        cp -f "$MODDIR/cleanup.sh" "$CLEANUP_DEST.tmp" && \
            chmod +x "$CLEANUP_DEST.tmp" && \
            mv -f "$CLEANUP_DEST.tmp" "$CLEANUP_DEST"
    fi
fi

STATE=$(getprop sys.darkniusx.state)
{ [ -z "$STATE" ] || { [ "$STATE" = "running" ] && [ -z "$(/system/bin/toybox pidof darkniusx-service)" ]; }; } && {
    setprop sys.darkniusx.state stopped
    setprop sys.darkniusx.service ""
}

# Expose read access on CPU/GPU telemetry sysfs nodes and API mirror so the app avoids shell polling.
"$BIN_SVC" --setup-access

"$BIN_MON"

sleep 1 && exec "$BIN_SVC" --run
