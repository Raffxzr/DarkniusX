# DarkniusX

<p align="center">
  <img src="mainfiles/module.banner.jpg" alt="DarkniusX Banner" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Raffxzr/DarkniusX/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/Raffxzr/DarkniusX/build.yml?branch=main&label=CI%20Build&style=for-the-badge&color=1f1f1f&labelColor=0d0d0d" alt="CI Build"></a>
  <img src="https://img.shields.io/badge/Android-10%2B-1f1f1f?style=for-the-badge&labelColor=0d0d0d&logo=android&logoColor=white" alt="Android 10+">
  <img src="https://img.shields.io/badge/Root-KSU%20Next%20%7C%20Magisk%20%7C%20APatch-1f1f1f?style=for-the-badge&labelColor=0d0d0d" alt="Root Managers">
  <img src="https://img.shields.io/badge/License-Apache%202.0-1f1f1f?style=for-the-badge&labelColor=0d0d0d" alt="Apache 2.0 License">
</p>

All-in-one Android performance and device maintenance module for KernelSU Next, KernelSU, Magisk, and APatch, forked from [Liliya2727/AZenith](https://github.com/Liliya2727/AZenith). DarkniusX runs consolidated native Rust daemons (`darkniusx-service` with integrated profile tuning, ThermalCore, screen recorder, and game list helper, plus `darkniusx-appmonitoring` over direct Binder IPC) and a pure-Rust Zygisk module (`zygisk_spoof`) alongside the Material 3 Expressive Manager app (`zr.darkniusx`), storing all module configuration under `/data/adb/.config/DarkniusX/`.

## DarkniusX Ecosystem

| Repository | Scope |
| :--- | :--- |
| [Raffxzr/DarkniusX](https://github.com/Raffxzr/DarkniusX) (this repo) | All-in-one performance engine and native maintenance tools (Rust daemons + Kotlin Manager APK) |
| [Raffxzr/DarkniusXOptimizer](https://github.com/Raffxzr/DarkniusXOptimizer) | Lightweight standalone utility and maintenance module (shell + KernelSU WebUI, no performance daemon) |

## Features

### Native DarkniusX Tools

All six maintenance and utility features run natively in `darkniusx-service` (`zrdaemon/src/tools/`) with JSON CLI output and dedicated screens under the Manager app's **Tools** tab. Additional opt-in tools live under **Experimental Labs** below.

- **Pixel LOD Scaler**: Applies a single active ANGLE texture LOD offset (`Off`, `+1` to `+4` via `ForceTextureLodOffset1..4`) either globally or to selected packages, and restores saved settings on boot.
- **RAM Flush & Whitelist**: Clears caches and background processes across three modes (`safe`, `aggressive`, `extreme`) using native `/proc` inspection. System UIDs (`< 10000`), `zr.darkniusx`, the active foreground app, the default launcher, the active IME, and user-whitelisted packages stay protected.
- **Cache Cleaner & Scheduler**: Walks app `cache` and `code_cache` directories via `dirfd`-anchored `O_NOFOLLOW` syscalls so symlinks are never followed into app data. Includes a built-in Rust interval scheduler without `crond`, with plain schedule intervals from hourly to daily.
- **Storage Fstrim**: Trims writable partitions (`/data`, `/cache`, `/system`, `/vendor`) using `FITRIM` ioctl with `fstrim` and `sm fstrim` fallback, saving per-partition results in `API/fstrim_last.json`.
- **GMS Doze & Deep Sleep**: Patches Google Play Services power-save whitelist entries systemlessly across `/system`, `/product`, `/system_ext`, and `/vendor` sysconfig XMLs, applies immediate `deviceidle` and `appops` changes, replays overlays during module upgrades, and runs a native screen-off deep sleep monitor thread.
- **Multi-User App Freezer & Systemless Debloater**: Suspends or unsuspends apps per Android user profile (`pm suspend`), and masks system apps using OverlayFS char `0:0` whiteouts on KernelSU Next, KernelSU, and APatch or `.replace` markers on Magisk. Resolves underlying system directories for Play-Store-updated system apps and replays masks on module upgrade.
- **Diagnostics & Self-Check**: Checks live status and PIDs for `darkniusx-service`, `darkniusx-appmonitoring`, ThermalCore, and Binder IPC services, detects active AZenith module conflicts and DarkniusXOptimizer coexistence, checks Zygisk readiness for Game Spoofer, lists protected battery/charger thermal zones, and validates JSON config integrity.
- **Unified Backup & Restore**: Exports and restores Tweaks, Applist, and all 9 Tools JSON configuration files (`lod.json`, `flush_whitelist.json`, `cleaner.json`, `doze.json`, `doze_overlays.json`, `debloat.json`, `experimental.json`, `spoof.json`, `thermal.json`) in a single portable backup file from Tools, Tweaks, or Game Space.

### Experimental Labs

Opt-in tools gated behind **Settings → Experimental Labs** (off by default; hidden from the **Tools** tab and per-app menus until enabled). Flags are stored in `/data/adb/.config/DarkniusX/tools/experimental.json`.

- **Game Spoofer (`zygisk_spoof`)**: Pure-Rust Zygisk API v4 per-app device profile spoofer (`game_spoofer`). Ships 20 curated device presets (including ROG Phone 8/9 Pro, RedMagic 9/10 Pro, Galaxy S24/S25 Ultra, Galaxy Z Fold 5/6, Infinix GT 30/50 Pro, POCO F6/F7 Pro/F7 Ultra, Realme GT 7 Pro, Vivo X200 Pro, Sony Xperia 1 VI, Xiaomi 15 Pro/Ultra, OnePlus 13, and iQOO 13) plus custom JSON profile import/export per game while excluding system and protected packages.
- **Thermal Killer**: Reversible native thermal engine in `darkniusx-service` (`thermal_killer`) replacing AZenith's legacy static `Disable Thermal` toggle. Supports `Off`, `Auto` (per-app foreground with grace timer), and `Static` modes; non-battery thermal zone disabling or read-only bind-mount temperature spoofing (20-40 °C, default 32 °C); vendor thermal service and `Thermalcore` coordination; reversible Qualcomm, MediaTek, and Xiaomi limit unlocks; policy override; optional kernel panic suppression while engaged; and a fail-closed Battery Overheat Cutoff (40-55 °C, default 46 °C, 3 °C cooldown hysteresis) with persistent cutoff event history. Battery and charger thermal zones (`batt`, `bms`, `chg`, `charger`, `usb`, `fuel`, `fg_`, `wireless`, `wls`, `dc_in`) are never modified.

### Performance Engine & Gaming Suite

Inherited from AZenith and kept isolated under `/data/adb/.config/DarkniusX/`:

- **Auto Mode & Profiles**: Switches between Performance (game in focus), ECO (battery saver), and Balanced automatically, or manually when Auto Mode is off, with custom CPU governors, I/O schedulers, Mali GPU governors, and CPU/GPU frequency limiters with live MHz target readouts.
- **Game CPU Priority & Contention Guard**: Classifies and boosts all game threads (`/proc/<pid>/task/*`) periodically during gameplay (critical render/main/audio threads at highest CFS/RT-I/O priority, workers boosted, ART GC/JIT skipped), keeps `surfaceflinger` responsive, and applies reversible cgroup CFS `cpu.shares`/`cpu.weight`, `uclamp`, and 2-core LITTLE background cpuset isolation under Performance to prevent frame drops at 100% CPU usage.
- **Game Space**: Landscape, gamepad-ready overlay (`A` select, `B` back, `L1`/`R1` switch tab) with library tiles, BGM playlists, custom wallpapers, floating app windows, and crosshair reticle.
- **Sidepanel & FPS Recorder**: Edge handle bar showing live FPS, frame time, 1% low, battery, temperatures, brightness/volume sliders, and CSV/JSON frametime logging under `/data/adb/.config/DarkniusX/frameratedata/`.
- **Per-App Tuning**: Overrides Lite Mode CPU caps, graphics renderer, refresh rate, resolution downscale, Do Not Disturb, app priority, and game preload per package.
- **Thermalcore & Bypass Charging**: Adapts thermal limits under sustained load and supports hardware-probed standby charging while gaming.

## CLI Commands (`su`)

`customize.sh` symlinks `darkniusx-service` and the shorthand `dx` into `/data/adb/ksu/bin` and `/data/adb/ap/bin` (and `/system/bin/`). Every `tool` subcommand prints single-line JSON (`{"ok": bool, "data": ..., "error": ...}`).

| Tool | Command | Subcommands & Arguments |
| :--- | :--- | :--- |
| Pixel LOD | `su -c "dx tool lod status"` | `status`, `set-level <0-4>`, `set-scope <global\|selected>`, `toggle-pkg <pkg>`, `apply` |
| RAM Flush | `su -c "dx tool flush run safe"` | `status`, `run <safe\|aggressive\|extreme>`, `whitelist-list`, `whitelist-toggle <pkg>` |
| Cache Cleaner | `su -c "dx tool cleaner run"` | `status`, `run`, `set-schedule <minutes>`, `exclude-toggle <pkg>` |
| Storage Fstrim | `su -c "dx tool fstrim run"` | `status`, `run` |
| GMS Doze & Deep Sleep | `su -c "dx tool doze status"` | `status`, `set-gms <true\|false>`, `set-deep-sleep <true\|false> [delay_secs]`, `replay-overlay` |
| App Freezer & Debloater | `su -c "dx tool apps users"` | `users`, `list <uid>`, `freeze <uid> <pkg>`, `unfreeze <uid> <pkg>`, `debloat <uid> <pkg>`, `restore <uid> <pkg>`, `replay-overlay` |
| Experimental Labs | `su -c "dx tool experimental status"` | `status`, `set <game_spoofer\|thermal_killer> <true\|false>` |
| Game Spoofer | `su -c "dx tool spoof status"` | `status`, `presets`, `set-pkg <pkg> <preset_id>`, `set-custom <pkg> <json>`, `clear-pkg <pkg>`, `force-stop <pkg>`, `export [pkg]`, `import <json>` |
| Thermal Killer | `su -c "dx tool thermal status"` | `status`, `set-mode <off\|auto\|static>`, `set-zone-action <off\|disable\|spoof> [spoof_temp_c]`, `set-stop-services <true\|false>`, `set-soc-unlock <true\|false>`, `set-policy <policy\|default>`, `set-kernel-panic <true\|false>`, `set-safety <true\|false> [temp_c]`, `toggle-pkg <pkg>`, `set-pkg <pkg> <true\|false>`, `restore`, `clear-history` |
| Diagnostics | `su -c "dx tool diagnostics status"` | `status`, `run` |

## Installation

> **Requirements:** Android 10 (API 29) or newer, rooted with KernelSU Next (recommended), KernelSU, Magisk, or APatch. Android 12+ is recommended for dynamic theming and blur.
> **Coexistence:** Disable or remove `AZenith` before enabling DarkniusX so two performance daemons do not compete. `DarkniusXOptimizer` uses a separate config directory (`/data/adb/darkniusx/`) and does not collide with `/data/adb/.config/DarkniusX/`.

1. Download `DarkniusX-*.zip` from [GitHub Actions](https://github.com/Raffxzr/DarkniusX/actions) or [Releases](https://github.com/Raffxzr/DarkniusX/releases).
2. Flash the zip in your root manager.
3. Reboot your device.
4. Open the **DarkniusX** Manager app (`zr.darkniusx`) and grant root permission.

## Building & Testing

GitHub Actions (`.github/workflows/build.yml`) runs ShellCheck, host Rust unit tests, Android NDK (`arm64-v8a` and `armeabi-v7a`) builds for `zrdaemon` (with embedded `screenrec` and `gamelist` helpers), `sysdaemon`, and `zygisk_spoof`, Manager APK compilation, and flashable zip packaging.

To run the Rust host test suite locally:

```bash
cd zrconfig && cargo test
cd ../zrdaemon && cargo test
cd ../zygisk_spoof && cargo test
```

## Credits & License

Licensed under the **Apache License, Version 2.0**. Full terms are in [LICENSE](LICENSE), and detailed attributions are in [NOTICE.md](NOTICE.md).

| Role | Developer |
| :--- | :--- |
| DarkniusX Maintainer | [Raffxzr](https://github.com/Raffxzr) |
| AZenith Author | [@Zexshia (Liliya)](https://github.com/Liliya2727) |
| AZenith Collaborators | [@rianixia](https://github.com/ryanistr), [@kanaochar](https://github.com/kanaodnd) |

Additional references and community credits:

- DarkniusX tools references: [WeAreRavenS](https://t.me/WeAreRavenS) (Flush RAM), [taamarin](https://github.com/taamarin/cleaner) (Cache Cleaner), [Skyghost090](https://github.com/Skyghost090/Extreme-Gms-Doze) and [gloeyisk](https://github.com/gloeyisk/universal-gms-doze) (GMS Doze), [fuckyoustan](https://github.com/fuckyoustan/Licking-Thermal) (Thermal Killer)
- Translations & tweaks (via AZenith): @YIDYIF, @Rem01Gaming, @MiAzami, @KanagawaYamadaVTeacher, @ShiraXblood, @Laynsb, @Koneko_dev, @HoyoSlave, @KutuMoba, @Feravolt, @iamlooper
