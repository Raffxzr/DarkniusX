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

# Used by Magisk/KSU module installer
# shellcheck disable=SC2034
SKIPUNZIP=1

MODULE_CONFIG="/data/adb/.config/DarkniusX"
API_LEVEL=$(getprop ro.build.version.sdk)
# shellcheck disable=SC2154
readonly APK_COMP="$MODPATH/DarkniusX.apk"
readonly TMP_DIR="/data/local/tmp"
readonly TMP_APK="$TMP_DIR/DarkniusX_install.apk"
readonly APP_PKG="zr.darkniusx"

make_node() {
	[ ! -f "$2" ] && echo "$1" >"$2"
}

_prepare_apk() {
    if [ ! -f "$APK_COMP" ]; then
        echo "[!] APK not found at $APK_COMP" >&2
        return 1
    fi    
    echo "- Preparing APK for installation..."
    cp "$APK_COMP" "$TMP_APK" || return 1
    chmod 644 "$TMP_APK" || return 1  
    return 0
}

_cleanup_apk() {
    [ -f "$TMP_APK" ] && rm -f "$TMP_APK"
}

install_manager() {
    local apk_path="$1"
    local app_name="$2"
    local tmp_log="$TMP_DIR/install_log.txt"

    local MAX_TIMEOUT=300

    (
        install_output=$(pm install -r -d --user 0 "$apk_path" 2>&1)
        if ! echo "$install_output" | grep -iq "Success"; then
            install_output=$(cmd package install -r -d --user 0 "$apk_path" 2>&1)
        fi
        
        if echo "$install_output" | grep -iqE "UPDATE_INCOMPATIBLE|INCONSISTENT_CERTIFICATES|signatures do not match"; then
            pm uninstall --user 0 "$APP_PKG" >/dev/null 2>&1 \
                || cmd package uninstall --user 0 "$APP_PKG" >/dev/null 2>&1
            install_output=$(pm install -r -d --user 0 "$apk_path" 2>&1)
            if ! echo "$install_output" | grep -iq "Success"; then
                install_output=$(cmd package install -r -d --user 0 "$apk_path" 2>&1)
            fi
            if echo "$install_output" | grep -iq "Success"; then
                install_output="Success (reinstalled, signature changed)"
            fi
        fi
        echo "$install_output" > "$tmp_log"
    ) &
    local pid=$!

    local i=0
    while kill -0 "$pid" 2>/dev/null; do
        clear
        case $((i % 4)) in
            0) echo "[-] Installing $app_name..." ;;
            1) echo "[/] Installing $app_name..." ;;
            2) echo "[|] Installing $app_name..." ;;
            3) echo "[\] Installing $app_name..." ;;
            *) echo "[-] Installing $app_name..." ;;
        esac
        sleep 0.1
        i=$((i + 1))

        if [ "$i" -ge "$MAX_TIMEOUT" ]; then
            echo "[!] Installation took too long. Stopping..."
            kill -9 "$pid" 2>/dev/null
            echo "Timeout: Installation exceeded 10 seconds" > "$tmp_log"
            break
        fi
    done

    wait "$pid" 2>/dev/null
    clear

    local result
    [ -f "$tmp_log" ] && result=$(cat "$tmp_log")
    rm -f "$tmp_log"

    if echo "$result" | grep -iq "Success"; then
        echo "[✓] $app_name installed successfully"
		echo ""
        return 0
    else
        echo "[!] Failed to install $app_name"
        if echo "$result" | grep -iq "Timeout"; then
            echo "  Error: Installation failed due to Timeout"
            echo "  Possible reason: Your Rom blocking background install."
        else
            echo "  Error log: $(echo "$result" | head -n 2)"
        fi
        echo "! Run module Action"
        echo "! Or unzip the module file, and"
        echo "! Install it manually"
        echo "- Continuing module installation..."
        sleep 3
        return 1
    fi
}


abort_api() {
  echo ""
  echo "! Installation Aborted"
  echo "! Unsupported Android Version Detected"
  echo "! DarkniusX requires Android 10 (API 29) or newer."
  abort "! Your device is currently running API $API_LEVEL."
}

abort_corrupted() {
  clear
  echo ""
  echo "! Installation Aborted"
  echo "! The DarkniusX package appears to be corrupted or incomplete."
  echo "! Required installation files were not found."
  echo ""
  abort "! Please re-download the module and try again."
}

abort_arch() {
  clear
  echo "! Installation Aborted"
  echo "! Unsupported CPU Architecture Detected"
  echo "! Your device architecture is not compatible with this build of DarkniusX."
  echo "! Supported architectures:"
  echo "  • arm64-v8a"
  abort "  • armeabi-v7a"
}

installation_complete() {
  echo "- DarkniusX has been successfully installed"
  echo "- Thank you for choosing DarkniusX!"
  echo "- Please reboot your device."
  echo "- Open Manager from Action"
  echo "- Don't forget to grant root access."
}

echo ""
echo "              DarkniusX              "
echo ""
echo "- Installing DarkniusX..."

if [ -d /data/adb/modules/AZenith ] && [ ! -f /data/adb/modules/AZenith/disable ]; then
  echo "! Warning: Active AZenith module detected at /data/adb/modules/AZenith."
  echo "! Disable or remove AZenith to avoid dual performance daemons conflicting."
fi

[ "$API_LEVEL" -lt 29 ] && abort_api
if [ "$API_LEVEL" -lt 31 ]; then
  echo "! Warning: Android 10-11 (API $API_LEVEL) support is deprecated."
  echo "! Android 12+ (API 31+) is recommended for full features and future updates."
fi

mkdir -p "$MODULE_CONFIG"
mkdir -p "$MODULE_CONFIG/debug"
mkdir -p "$MODULE_CONFIG/API"
mkdir -p "$MODULE_CONFIG/tools"
mkdir -p "$MODULE_CONFIG/preload"
mkdir -p "$MODULE_CONFIG/gamelist"
mkdir -p "$MODULE_CONFIG/frameratedata"
mkdir -p "$MODPATH/system/bin"
[ -f "$MODULE_CONFIG/debug/fps_counter_alwayson" ] || echo false > "$MODULE_CONFIG/debug/fps_counter_alwayson"
[ -f "$MODULE_CONFIG/debug/explicit_fps_mthd" ] || echo use_default > "$MODULE_CONFIG/debug/explicit_fps_mthd"
echo "- Create module config"

echo "- Extracting verify.sh"
# shellcheck disable=SC2154
unzip -o "$ZIPFILE" 'verify.sh' -d "$TMPDIR" >&2
[ ! -f "$TMPDIR/verify.sh" ] && abort_corrupted
# shellcheck source=verify.sh
. "$TMPDIR/verify.sh"

# shellcheck disable=SC2154
case $ARCH in
"arm64") ARCH_TMP="arm64-v8a" ;;
"arm") ARCH_TMP="armeabi-v7a" ;;
*) abort_arch ;;
esac

echo "- Extracting binaries for $ARCH_TMP..."
extract "$ZIPFILE" "libs/$ARCH_TMP/darkniusx-service" "$TMPDIR"
extract "$ZIPFILE" "libs/$ARCH_TMP/darkniusx-appmonitoring" "$TMPDIR"
cp "$TMPDIR/libs/$ARCH_TMP/"* "$MODPATH/system/bin/"
rm -rf "$TMPDIR/libs"
echo "- All binaries installed successfully"

mkdir -p "$MODPATH/zygisk"
echo "- Extracting Zygisk Game Spoofer library..."
if [ "$ARCH" = "arm64" ]; then
    extract "$ZIPFILE" "zygisk/arm64-v8a.so" "$MODPATH"
    extract "$ZIPFILE" "zygisk/armeabi-v7a.so" "$MODPATH"
else
    extract "$ZIPFILE" "zygisk/armeabi-v7a.so" "$MODPATH"
fi

echo "- Extracting service.sh..."
extract "$ZIPFILE" service.sh "$MODPATH"
echo "- Extracting post-fs-data.sh..."
extract "$ZIPFILE" post-fs-data.sh "$MODPATH"
echo "- Extracting action.sh..."
extract "$ZIPFILE" action.sh "$MODPATH"
echo "- Extracting cleanup.sh..."
extract "$ZIPFILE" cleanup.sh "$MODPATH"
echo "- Extracting module.prop..."
extract "$ZIPFILE" module.prop "$MODPATH"
cp "$MODPATH/module.prop" "$MODPATH/module.prop.orig"
echo "- Extracting uninstall.sh..."
extract "$ZIPFILE" uninstall.sh "$MODPATH"
echo "- Extracting sepolicy.rule..."
extract "$ZIPFILE" sepolicy.rule "$MODPATH"
if [ ! -f "$MODULE_CONFIG/gamelist/darkniusxApplist.json" ]; then
    echo "- Generating darkniusxApplist.json from installed games..."
    BIN_STAGE="$TMP_DIR/darkniusx-service"
    if [ -f "$MODPATH/system/bin/darkniusx-service" ]; then
        cp "$MODPATH/system/bin/darkniusx-service" "$BIN_STAGE" && {
            chmod 0755 "$BIN_STAGE"
            "$BIN_STAGE" --generate-game-list >/dev/null 2>&1 || true
            rm -f "$BIN_STAGE"
        }
    fi
    if [ ! -s "$MODULE_CONFIG/gamelist/darkniusxApplist.json" ]; then
        echo "- Falling back to bundled darkniusxApplist.json..."
        extract "$ZIPFILE" darkniusxApplist.json "$MODULE_CONFIG/gamelist"
    fi
fi
echo "- Extracting module banner..."
extract "$ZIPFILE" module.banner.jpg "$MODPATH"

# On KSU/APatch, skip system mount and expose binaries on PATH via manager bin dirs.
# shellcheck disable=SC2154
if [ "$KSU" = "true" ] || [ "$APATCH" = "true" ]; then
	touch "$MODPATH/skip_mount"
	echo "- KSU/AP Detected, skipping module mount (skip_mount)"
	manager_paths="/data/adb/ap/bin /data/adb/ksu/bin"
	BIN_PATH="/data/adb/modules/DarkniusX/system/bin"
	for dir in $manager_paths; do
		[ -d "$dir" ] && {
			echo "- Creating symlink in $dir"
			ln -sf "$BIN_PATH/darkniusx-service" "$dir/darkniusx-service"
			ln -sf "$BIN_PATH/darkniusx-service" "$dir/dx"
			ln -sf "$BIN_PATH/darkniusx-appmonitoring" "$dir/darkniusx-appmonitoring"
			rm -f "$dir/darkniusx-profilesettings" "$dir/darkniusx-thermalcore"
		}
	done
fi

echo "- Checking device soc"
chipset=$(grep -i 'hardware' /proc/cpuinfo | uniq | cut -d ':' -f2 | sed 's/^[ \t]*//')
[ -z "$chipset" ] && chipset="$(getprop ro.board.platform) $(getprop ro.hardware)"
case "$(echo "$chipset" | tr '[:upper:]' '[:lower:]')" in
*mt* | *MT*)
	soc="MediaTek"
	echo "- Applying Tweaks for $soc"
	soctype=1
	;;
*sm* | *qcom* | *SM* | *QCOM* | *Qualcomm* | *sdm* | *snapdragon*)
	soc="Snapdragon"
	echo "- Applying Tweaks for $soc"
	soctype=2
	;;
*exynos* | *Exynos* | *EXYNOS* | *universal* | *samsung* | *erd* | *s5e*)
	soc="Exynos"
	echo "- Applying Tweaks for $soc"
	soctype=3
	;;
*Unisoc* | *unisoc* | *ums*)
	soc="Unisoc"
	echo "- Applying Tweaks for $soc"
	soctype=4
	;;
*gs* | *Tensor* | *tensor*)
	soc="Tensor"
	echo "- Applying Tweaks for $soc"
	soctype=5
	;;
*)
	soc="Unknown"
	echo "- Applying Tweaks for $chipset"
	soctype=0
	;;
esac

if [ ! -f "$MODULE_CONFIG/API/current_modes" ]; then
    echo "- Enabling Auto Mode"
    echo 1 > "$MODULE_CONFIG/API/current_modes"
fi

echo "- Setting up config.json..."
CONFIG_EXISTED=false
[ -f "$MODULE_CONFIG/config.json" ] && CONFIG_EXISTED=true
BIN_STAGE="$TMP_DIR/darkniusx-service"
if [ -f "$MODPATH/system/bin/darkniusx-service" ]; then
    cp "$MODPATH/system/bin/darkniusx-service" "$BIN_STAGE" && {
        chmod 0755 "$BIN_STAGE"
        "$BIN_STAGE" --config-set soc_type "$soctype"
        [ "$CONFIG_EXISTED" = "false" ] && "$BIN_STAGE" --config-set debug_mode false
        rm -f "$BIN_STAGE"
    }
fi

extract "$ZIPFILE" DarkniusX.apk "$MODPATH"

APP_INSTALLED=false

if ! _prepare_apk; then
    echo "[!] Failed to prepare APK. Continuing without installing manager..." >&2
else
    if install_manager "$TMP_APK" "DarkniusX Manager"; then
        APP_INSTALLED=true
    fi
    _cleanup_apk
fi

if [ "$APP_INSTALLED" = "true" ]; then
    echo "- Enabling Launcher..."
    pm enable --user 0 zr.darkniusx/.Launcher > /dev/null 2>&1

    # Stage to /data/local/tmp because the module is not mounted yet during install.
    # Grant SYSTEM_ALERT_WINDOW now so the Game Space overlay works before the first reboot.
    echo "- Setting Permissions..."
    BIN_STAGE="$TMP_DIR/darkniusx-service"
    if [ -f "$MODPATH/system/bin/darkniusx-service" ]; then
        cp "$MODPATH/system/bin/darkniusx-service" "$BIN_STAGE" && {
            chmod 0755 "$BIN_STAGE"
            "$BIN_STAGE" --setup-access
            rm -f "$BIN_STAGE"
        }
    else
        echo "[!] Permission setup skipped: service binary missing"
    fi

fi

echo "- Cleaning temporary files..."
[ -f "/data/local/tmp/module.avatar.webp" ] && rm -f "/data/local/tmp/module.avatar.webp"

set_perm_recursive "$MODPATH/system/bin" 0 0 0755 0755
set_perm_recursive "$MODPATH/zygisk" 0 0 0755 0644

# Replay GMS Doze overlays into the staged module root before reboot on upgrades.
# shellcheck disable=SC2154
if [ -f "$MODULE_CONFIG/tools/doze.json" ] && grep -Eq '"gms_doze_enabled"[[:space:]]*:[[:space:]]*true' "$MODULE_CONFIG/tools/doze.json"; then
    if "$MODPATH/system/bin/darkniusx-service" tool doze replay-overlay --module-root "$MODPATH" >/dev/null 2>&1; then
        for sys_sub in etc product/etc system_ext/etc vendor/etc; do
            if [ -d "$MODPATH/system/$sys_sub/sysconfig" ]; then
                rm -f "$MODPATH/skip_mount" "$MODPATH/skip_mountify"
                break
            fi
        done
    else
        ui_print "[!] Failed to replay GMS Doze overlay"
    fi
fi

# Replay systemless debloat masks into the staged module root before reboot on upgrades.
if [ -f "$MODULE_CONFIG/tools/debloat.json" ]; then
    if "$MODPATH/system/bin/darkniusx-service" tool apps replay-overlay --module-root "$MODPATH" >/dev/null 2>&1; then
        for app_sub in app priv-app product/app product/priv-app system_ext/app system_ext/priv-app vendor/app vendor/priv-app odm/app odm/priv-app; do
            if [ -d "$MODPATH/system/$app_sub" ]; then
                rm -f "$MODPATH/skip_mount" "$MODPATH/skip_mountify"
                break
            fi
        done
    else
        ui_print "[!] Failed to replay systemless debloat overlays"
    fi
fi

installation_complete
