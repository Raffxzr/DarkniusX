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

"$BIN_SVC" --clearlogs

if [ -f "$MODDIR/reboot" ]; then
    rm -f "$MODDIR/reboot"
fi

if [ ! -f /data/adb/service.d/.darkniusx_cleanup.sh ]; then
  mkdir -p /data/adb/service.d
  cat "$MODDIR/cleanup.sh" > /data/adb/service.d/.darkniusx_cleanup.sh
  chmod +x /data/adb/service.d/.darkniusx_cleanup.sh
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
