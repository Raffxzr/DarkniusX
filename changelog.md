## DarkniusX 1.2 (Void)

### • Changelog

- Added native **Focus Mode** (`dx tool focus`, `FocusScreen`, and Sidepanel quick toggle) supporting `Off`, `Auto`, and `Manual` modes with strict background blocking (`AppOps`, standby bucket, and force-stop), exact snapshot restoration on game exit/boot/shutdown, and a whitelist picker UI
- Added **GPU, PMIC, and Skin thermal sensors** to the `zrdaemon` FPS telemetry recorder (CSV/JSON), a multi-line Temperature timeline chart, Thermal & Power readouts, and a 1080p full-page **PNG telemetry report exporter** (Save to `Pictures/DarkniusX` and Share)
- Reorganized **Tweaks** (`TweakScreen`) into clearer sections (`General`, `Performance & Governor`, `Gaming & Focus`, `Display & Graphics`, `Power & Thermal`, `Memory & Maintenance`, `Apps & Advanced`) and unified **Governor** ordering to `Performance -> Balanced -> Powersave` across Manager and Game Space
- Adopted the **Eclipse Core** brand redesign across `logo.jpg`, `mainfiles/module.banner.jpg` (1080p Obsidian banner), Manager in-app logo, notification icon, adaptive/legacy Android launcher icons, and the **Monochrome Obsidian Eclipse** Game Space icon (bumping `KEY_DEFAULT_BANNER_SEED` to `v2`)
- Dropped the all-thread game priority engine and CPU contention guard in `zrdaemon`, restoring lightweight single-PID priority handling and balanced cgroup/uclamp defaults
- Fixed GPU frequency limiting to lower min floor and fixed OPP before capping while preserving screen-off reset state, hardened `FreqInfoParser` fallback, gated `ScreenWrapper` dim on reduced motion, and enforced Sidepanel root guard, batch reset, slider sync, and thermal tile sync
- Fixed the Settings header Author label to display **Raffxzr** instead of upstream `ArchHaven Devs` across all 85 locale files
- Upgraded menu and subscreen opening transitions across Manager, Sidepanel, and Game Space to **Depth Zoom + Container Morph** by default (Z-axis scale, subtle vertical lift, animated 28dp rounded-corner morph, and reduced-motion safety), with a **Menu Transition Style** picker (`Depth Zoom`, `Vertical Sheet`, `Classic Slide`) in Personalization and Search
- Extended CPU & GPU **Limit Freq** (`freq_offset`, `gpu_freq_offset`) in `zrdaemon` to apply live across **Performance**, **Balanced**, and **Eco** profiles (clamping `min <= max` safely on all policies) and added a **Limit Freq** widget and subscreen to the in-game Sidepanel with live temperature and per-cluster MHz previews
- Expanded in-game Sidepanel **RAM Flush** to support all 3 native modes (**Safe**, **Aggressive**, and **Extreme**) in a dedicated subscreen with live memory usage bar, last-flush reclaimed MB summary, and 1-tap inline confirmation for Extreme, alongside a 3-mode flush bar in the Quick Tools widget
- Added a quick **Thermal Killer** subscreen to Sidepanel Quick Settings displaying live Battery and SoC temperatures, safety cutoff state, quick `Off / Auto / Static` switching (with inline Static confirmation), active-game Auto toggle, and emergency thermal restore
- Merged the standalone **Tools** tab into **Tweaks** (restoring the 4-tab navigation shell: `Home`, `AppList`, `Tweaks`, `Settings`), combining Pixel LOD Scaler, RAM Flush, Cache Cleaner, Manual Storage Fstrim, GMS Doze, App Freezer & Debloater, Game Spoofer, and Thermal Killer cleanly into `TweakScreen` and unifying Tweaks + Tools search
- Moved **Game Spoofer** and **Thermal Killer** out of Experimental Labs into main features across `zrconfig`, `zygisk_spoof`, `zrdaemon`, Manager, and Game Space (removing experimental opt-in gates, `EXP` badges, and leftover `Experimental` labels in EN/ID strings, preserving backward compatibility with legacy configs and `.zx` backups, and adding a one-time fail-closed Thermal Killer upgrade/restore safety migration)
- Overhauled Game Booster **Crosshair** to a ROG Game Genie-inspired tactical editor across in-game Sidepanel, Manager, and Game Space with 5 ROG vector reticle presets (`ROG Tactical`, `Precision Cross`, `Holo Ring`, `Sniper Bracket`, `Tri-Diamond`) plus `Custom`, 7 high-visibility gaming colors, persisted opacity, and live D-pad X/Y overlay position calibration
- Upgraded **Support Us** on Home to open a 2-option bottom sheet linking directly to the `@ZrPrjkt` Telegram group (`https://t.me/ZrPrjkt`) and DarkniusX GitHub repository (`https://github.com/Raffxzr/DarkniusX`), and replaced lingering upstream links in Game Space
- Added universal **GPU Frequency Limiter** (`gpu_freq_offset`) supporting Snapdragon KGSL, Mali devfreq, MediaTek GED/gpufreq v1/v2, Exynos, Tensor, and Unisoc GPUs, exposed via `darkniusx-service --freq-info` alongside an upgraded **CPU & GPU Frequency Limiter UI** in Manager (`GovSettingsScreen`), Game Space, and Search displaying real-time snapped target MHz vs stock max MHz per CPU cluster and GPU while sliding
- Upgraded CI Telegram notifications in `build.yml` and `telebot.sh` to resolve the last successful CI build base SHA, render detailed categorized changelogs with commit body bullets and changed-area summaries, and post a threaded reply message (up to 4096 chars) whenever long changelogs exceed Telegram's 1024-char caption limit
- Removed the `(Telegram)` suffix beside the maintainer credit in `README.md`
- Synced core daemons, Manager UI, Game Space, Sidepanel, and 84 locales with upstream **AZenith 5.6.0+ (MoonShot)**, consolidating profile settings and ThermalCore into `darkniusx-service`, adding direct Rust Binder IPC (`rsbinder`), Standby Charge, built-in Sidepanel Screen Recorder, Now Playing media controls, Touch Macros, and expanded Sidepanel widgets while preserving all DarkniusX branding and features
- Renamed Rust crates and directories from `archconfig` to `zrconfig` and `archdaemon` to `zrdaemon` across Cargo manifests, lockfiles, source code, CI workflows, and scripts
- Added **Diagnostics & Self-Check** (`dx tool diagnostics` and `DiagnosticsScreen` accessible from Tools, Settings, and Search) to inspect active daemons, Binder IPC services, AZenith module conflicts, DarkniusXOptimizer coexistence, Zygisk readiness, protected battery/charger thermal zones, and JSON config integrity
- Expanded **Unified Backup & Restore** across Tools, Tweaks, and Game Space to export and restore Tweaks, Applist, and all 9 Tools configs (`lod.json`, `flush_whitelist.json`, `cleaner.json`, `doze.json`, `doze_overlays.json`, `debloat.json`, `experimental.json`, `spoof.json`, `thermal.json`) in one file, with backward compatibility for legacy AZenith backups
- Added **Experimental Labs** opt-in section under Settings (`dx tool experimental`, `/data/adb/.config/DarkniusX/tools/experimental.json`) for future experimental features (currently empty after moving Game Spoofer and Thermal Killer into main features)
- Added pure-Rust Zygisk API v4 **Game Spoofer** (`zygisk_spoof`, `dx tool spoof`) with **20 built-in device presets** (including Samsung Galaxy Z Fold 5, Samsung Galaxy Z Fold 6, Infinix GT 50 Pro, Infinix GT 30 Pro, POCO F7 Ultra, POCO F7 Pro, Realme GT 7 Pro, Vivo X200 Pro, Sony Xperia 1 VI, and Xiaomi 15 Pro), custom per-package profiles, JSON profile export/import (`dx tool spoof export/import`), Tools UI, App Settings, Game Space, App List badges, Search, and Backup & Restore integration
- Replaced legacy static `Disable Thermal` with a reversible native **Thermal Killer** engine (`dx tool thermal`, `ThermalKillerScreen`) supporting `Off`, `Auto` (per-app foreground), and `Static` modes, non-battery zone disabling or read-only bind-mount temperature spoofing (20-40 °C), vendor thermal service and `Thermalcore` coordination, reversible Qualcomm/MediaTek/Xiaomi limit unlocks, policy override, optional kernel panic suppression while engaged, a fail-closed Battery Overheat Cutoff (40-55 °C, default 46 °C, 3 °C cooldown hysteresis), and persistent **Overheat Cutoff History** (`thermal_cutoff_history.json`, `dx tool thermal clear-history`)
- Fixed MediaTek `/proc/mtk_batoc_throttling/battery_oc_protect_stop` restore failing with `EINVAL` on disengage by normalizing raw procfs status text to `stop 0` / `stop 1`, and reduced log noise for absent optional tool config files
- Protected battery/charger thermal zones across Thermal Killer and `profiles_bin`, moved kernel panic zeroing out of boot init, guarded MediaTek Performance thermal writes behind active/safety markers, cleared stale markers in `post-fs-data.sh`, and removed legacy `Disable Thermal` toggles from Manager and Game Space Preferenced Tweaks
- Synced `update.json` to v1.2 and automated `update.json` updates in `.github/workflows/auto-release.yml` on stable tagged releases
- Cleaned placeholder entries from `darkniusxApplist.json` with a curated list of 16 popular Android games, and populated 771 empty `CPU`, `MEMORY`, `BANDWIDTH`, `CHANNELS`, and `FAB` fields across 288 modern SoC entries in `socs.json` (including Dimensity 7300+, Dimensity 6300+, Dimensity 6xxx-9xxx, Helio G99/G100/G200, Snapdragon 4/6/7/8, Exynos, and Tensor)
- Expanded Rust host unit test coverage across `zrconfig`, `zrdaemon` (`spoof.rs`, `experimental.rs`, `thermal.rs`, `diagnostics.rs`), and `zygisk_spoof` (`hooks.rs`)
- Added `fuckyoustan/Licking-Thermal` reference credit (Thermal Killer) in About, `README.md`, and `NOTICE.md`, plus English and Bahasa Indonesia localization
- Fixed main pager tab transitions teleporting across 3 to 4 tabs by using continuous pixel-based horizontal scrolling
- Removed the blocking loading skeleton when opening the Tools tab by prefetching tool summaries in a shared `ToolsViewModel`
- Eliminated the screen blink when opening Tools and Device Maintenance subscreens (Pixel LOD Scaler, RAM Flush, Cache Cleaner, Storage Fstrim, GMS Doze, and App Freezer & Debloater) so transitions match Tweaks subscreens
- Updated the `@ZrPrjkt` Telegram release bot post to use a banner photo card with structured Download, Changelogs, Credits, Channel, Support, GitHub, and Source Code links while keeping `.zip` uploads on `@DarkniusX`

## DarkniusX 1.1.0 (Void)

### • Changelog

- Aligned the Home banner status pill (`Running`) inline with the PID badge and Game Space button
- Added per-app Pixel LOD level submenu (`Default`, `Off`, `+1` to `+4`) in Manager App Settings and Game Space App Settings, with daemon-side temporary override apply, restart, and restore on exit
- Added smooth item reordering animations across Tools app lists (Pixel LOD Scaler, RAM Flush whitelist, Cache Cleaner exclusions, and App Freezer & Debloater)
- Replaced Raffxzr's About icon with the bundled GitHub avatar and added maintainer Telegram link
- Updated Tools reference credits (`WeAreRavenS` for Flush RAM, `taamarin` for Cache Cleaner, `Skyghost090` and `gloeyisk` for GMS Doze) with direct Telegram/GitHub links and synced `README.md` and `NOTICE.md`

## DarkniusX 1.0.0 (Void)

### • Changelog

- Initial DarkniusX release forked from Liliya2727/AZenith under Apache License 2.0
- Rebranded module ID (`DarkniusX`), Manager APK (`zr.darkniusx`), daemons (`darkniusx-service`, `darkniusx-appmonitoring`, `darkniusx-profilesettings`, `darkniusx-thermalcore`), config root (`/data/adb/.config/DarkniusX/`), banner, and logo assets
- Added native Rust Tools framework in `darkniusx-service` (`dx tool <subcmd>`) with atomic JSON config I/O and `inotify` live reload
- Added native Pixel LOD Scaler (`Off`, `+1` to `+4`, global or selected packages, boot restore)
- Added native RAM Flush (`safe`, `aggressive`, `extreme`) with `/proc` scanning, automatic protection for system UIDs, `zr.darkniusx`, foreground app, launcher, and IME, plus user whitelist
- Added native Cache Cleaner with `dirfd`-anchored `O_NOFOLLOW` symlink-safe traversal and built-in Rust interval scheduler (no `crond`)
- Added native Storage Fstrim (`FITRIM` ioctl with `fstrim` and `sm fstrim` fallback)
- Added native GMS Doze sysconfig XML patcher, immediate `deviceidle`/`appops` control, upgrade replay in `customize.sh`, and screen-off Deep Sleep monitor
- Added multi-user App Freezer (`pm suspend`) and root-aware Systemless Debloater (OverlayFS char `0:0` whiteout on KernelSU/APatch, `.replace` on Magisk, Play-updated system app detection, and upgrade replay)
- Added native Kotlin Material 3 Expressive **Tools** tab and sub-screens inside `zr.darkniusx` Manager APK
- Added AZenith coexistence warning in `customize.sh`

## AZenith 5.3

### • Changelog

- Fixed an issue where daemon use 100% of cpu usage
- Fixed an issue where Profile failed to rotate in many A16 Roms
- Rewrite Preferenced settings to rust
- Added new Bypass charging path
- Small Optimization in backend flow

## AZenith 5.2

### • Changelog

- Minor UI Improvement: Implemented a scrollable page and simplified design
- Fixed a blank icons on notifications
- Fixed an issue where profiler failed to apply in some devices
- Fixed a false positive issue in bypass charge diagnostic
- Added Presets on Color Scheme settings
- Added options to disable the persistence profile notifications
- Added options to disable all tweaks
- Added options to enable profile timeout
- Added Per-App resolution Downscale for game apps
- Added global renderer options
- Added support for KSU Emulated soft reboot
- Removed many outdated and unused tweak settings
- Removed Refreshrate settings in both per-app and global settings
- Tweaks Optimization: Removed some related pbm tweaks and cpu/perf tweak with some adjustments
- Optimized Daemon Flow...

## AZenith 5.1

### • Changelog

- Fixed an issue where app Force Closed issue in Miui and HyperOS Roms
- Fixed an issue where MediaTek Settings / Snapdragon Settings Labeled as unavailable in some Roms
- Fixed an issue where profile got stuck between powersave and balanced profiles
- Fixed an issue where module installation got stuck while installing manager apps
- Update the FSTrim script
- Optimizing Daemon Flows
- feat(i18n): expand localization from 17 to 84 languages with revised translations
- Add 67 new language localizations (af, am, as, az, be, bg, bn, bs,
  ca, cs, da, el, en-rAU, en-rCA, en-rGB, en-rIN, es-rUS, et, eu, fa,
  fi, fr-rCA, gl, gu, hr, hu, hy, iw, ka, kk, km, kn, ko, ky, lo, lt,
  lv, mk, ml, mn, mr, ms, my, nb, ne, nl, or, pa, pt-rBR, pt-rPT, ro,
  si, sk, sl, sq, sr, b+sr+Latn, sv, sw, ta, te, th, uk, ur, uz, zh-rHK,
  zh-rTW, zu) by @YIDYIF
- Revise all existing translations (ar, de, es, fr, hi, in, it, ja, ko,
  pl, pt, ru, tl, tr, vi, zh-rCN) by @YIDYIF

## AZenith 5.0.4

### • Changelog

- Fixed an Anti-Bootloop issue on KSU Metamodule mode
- Refactored AZenith Service to a **Fully Event-Driven**
- Removed the refresh rates mapping data (everything related to refresh rates are maintained by manager now)
- Try Fix an issue where Java Daemon always crashed in Miui Roms
- Lower the minimum supported Android to **Android 10 (SDK 29)**

## AZenith 5.0

### • Changelog

- **Major UI Overhaul**: Implemented a significant redesign of the user interface for a cleaner and more modern experience.
- Added a new Setup Screen/Onboarding wizard for first-time installations.
- Added a shortcut button in the top-right corner to quickly access Reboot options.
- Added options to Backup and Export configurations.
- Enhanced the "Save Log" feature with options to either share/send or save the log files directly.
- Added a feature to explicitly select available Bypass Charging paths on the user's device.
- Added a **Quick Settings (QS) Tile** shortcut to easily switch profiles while in Manual Mode.
- Added a new toggle option to enable or disable **FPSGO** in the Performance Profile.
- Added an option to change the **Custom Governor** specifically for the Performance Profile.
- Added an option to change the **Mali GPU Governor** (for MediaTek devices).
- Added a new toggle option allowing users to enable or disable the homescreen banner.
- Added a new "ExpressiveBlur" option.
- Added a new "Spec2025" option.
- Removed the option to manually select renderers directly from the Tweak Page.
- Added translations for Arabic, German, Spanish, French, Hindi, Indonesian, Italian, Japanese, Korean, Polish, Portuguese, Russian, Tagalog, Turkish, Vietnamese, and Chinese.

**Backend & Performance:**

- **Compatibility Update**: Raised the minimum supported Android version to **Android 11 (SDK 30)**.
- Fully migrated the **Tweak script** and **Utility script** to **Rust** for maximum execution speed and safety.
- Integrated a new **Java Companion (System Monitor)** directly into the AZenith App.
- Refactored AZenith Service to a **semi Event-Driven** architecture for faster response times and improved efficiency.
- Added a simple **Antibootloop** protection mechanism to prevent system hangs on startup.
- Added file-based configuration saving for **Refresh Rate mapping**, fixing a widespread bug where devices incorrectly applied refresh rate values.
- Added new system optimizations including **TCP tweaks, Schedstat, IO tweaks, and Virtual Memory (VM) tuning**.
- Fixed an issue where **DND (Do Not Disturb) Mode** would automatically turn off upon exiting a game, even if it was manually enabled beforehand.
- Fixed erratic behavior in the **Renderer engine** where it occasionally failed to apply selected renderers or fallback to correct default values.
- Fixed an issue where some devices unexpectedly locked to the lowest frequency continuously.
- Fixed a bug where **MediaTek** devices failed to lock to maximum frequencies in Performance Mode.

## AZenith 4.5

### • Changelog - CI 1213-57ff2ab

- Fix initiate logic on Limit Freq slider
- Added flag to restore normal frequencies when limit freq is Disabled

### • Changelog - CI 1210-b24daOd

- Migrate manager from WebUI to Manager APP
- Improved Bypass Charging logic, and added Compatibility Checks, Go to **Tweak Settings > Bypass Charging > Compatibility Check.**
- Added Per-Apps Tweak Settings
- Fix a bug where **JIT Compiler** causing screen freeze at Startup
- Refactoring Disable Thermal Script
- Added more nodes for Bypass Charge
- Improved Daemon flow and fixes some Bugs
- Added 10s wait after screen off in **Performance Profile**
- Adjusted Polling Interval to 1s
- Revert Daemon state use properties, and use .lock file instead

## AZenith 4.3

### • Changelog - CI 1070-b60aaa9

- Fix data in Device Recognition Files

### • Changelog - CI 1061-1cd43a4

- Implement native parsing for dumpsys and dropped grep and awk filter
- Improve App Process detection by switching from /proc/{}/cmdline to dumpsys activity activities for more accurate PID detections
- Reduced Daemon loops from 5s all condition to 2s and 700ms in-game
- Adjusted Performance Profiles in Lite mode to minimize lag in game scenario
- Fully rewrite the game preload logic... preloaded all apk files with budget 500MB
- Fixed an issue where the profiler settings did not trigger the Profile changes
- Update WebUI with a cleaner, and modern layout
- Added support for Monet(Material You) Dynamic Color via Webuix/KSU API
- Reworked Applist settings
- Added Save and Load Config/Presets, Supported in:
   • KernelSU 2.1.1
   • KernelSU Next CI/Upcoming Updates
   • KowSU
- Added Custom Banner (same compatibility as load config)
- Update Chipset Name recognition databases with 900+ Entries
- Added Device Name recognition databases with 3000+ Entries
- Saved applist now doesn't replace the old one after updating azenith
- Refactor uninstaller script

## AZenith 4.2

### • Changelog

- Added ID, KR, JA, JV, and ZN translation in the WebUI
- Added gpu mali 'power_policy' for MediaTek
- Fix an issue where I/O Scheduler setting didn't show up in some device
- Added AI ThermalCore Service by: @rianixia
- Improve I/O Sched Parser in Initialization
- Improve Game Preload Logic, fixed ram overload if user were in game for too long
- Fixed an issue where performance profile always reapplies if Game Preload is active
- Some refining in the WebUI, make the cleaner looks
- Fully fixed random reboot in WebUI
- Improving log message for better readability.
- Fix Game Preload toggle won't checked

## AZenith 4.0

### • Changelog

- Underscale settings now using option based on percentage
- Added light theme on webui(follow system)
- Readded Manual/Idle Mode with new logic
- Expose the Profiler Interface in the daemon | access by running "sys.azenith-profiler 1|2|3"
- Drop "dumpsys" detection to reduce overhead
- Fix CPUfreq limiter to correctly apply the selected frequency
- Reduce loop interval from 15sec to 5sec (45sec if Preload is active)
- Improve logging message for more detailed Information
- Fixed random reboot on WebUI
- Reduced load time when opening WebUI
- Some redesign in the WebUI with new banner, avatar, layout etc...
- Minor optimization in daemon flow...

## AZenith 3.8

### • Changelog

- Added I/O Scheduler settings
- Fix an issue where webui causing a random reboot
- Update sf settings based on carlotta render tweak
- Remove button to change profile in Idle mode
- Fix an issue where game preload keep reapplying performance profile while running
- Some optimization in background flow...

## AZenith 3.6

### • Changelog

- Re Added Lite mode
- Add Resolution Changer / Underscale
- Color Scheme a.k.a Color boost now applied on boot
- Migrate restover azenith config into persistence properties
- Remove force target opp index
- Remove custom game governor(performance by default)
- Limit cpu frequency now applied in both balanced and powersaves profiles
- Fixed an anomaly where GamePreload left zombie processes
- Frequency now applied periodically to keep its value
- Other improvements in backend services

## AZenith 3.4

### • Changelog

- Major changes in backend flow
- Replace file-based saving value with persistence.prop.
- Add an option to enable or disable Toast notification(enabled by default).
- switch cat with getprop to increase efficiency.
- Resolved issue where cpufreq locked at max in Powersave mode.
- Implement android logcat (system logging) in daemon and sh script, check using "logcat | grep -i azenith"
- Add Disable tracing option.
- Add JIT(Just In Time) Option.
- Updated uninstaller.sh to correctly remove symlinks from /ksu/bin and /ap/bin.
- Daemon state is now stored in system prop, check using "getprop | grep azenith"
- Improving logging messages for better readability
- Restructuring codes...

## AZenith 3.3

### • Changelog

- Fix CPU Governor Permission and Cpu Frequency anomalies
- Fix Webui Governor Settings (missing permissions)
- Remove Scheduler settings
- Remove all vm settings
- Remove tcp settings
- Remove Swappines settings
- Improving flow mechanism
- Added tweak script for exynos, tensor, and unisoc
- Reducing module size
- Improving soc recognition logic
- Improve ksu exec logic

## AZenith 3.1

### • Changelog

- Add searchbar for gamelist edit in WebUi
- Update mediatek disable thermal
- Refactoring codes...

## AZenith 3.0

### • Changelog

- Compile with ndk-build to support MultiArch
- Rebrand to universal performance module
- Fix missing function call in script
- Add module banner for KernelSU Next
- Use symlink for ksu/apatch
- Fix cpu recognition not detecting some specific chipset
- Add verify sha256
- Fix missing custom governor file in installation

## AZenith 2.8

### • Changelog

- Update : Initial Support for Snapdragon
- Change : FSTrim is not set on boot now
- Update : Added an Option to Change Performance Governor
- Update : Added Lock Mode / Disable AI, Run Performance and Powersave Profile through the WebUI
- Change : Fix An issue where WebUI is lag on some devices
- Update : Disable Vsync now supports 60hz/90hz/120hz
- Change : Refactoring script and other improvement on flow and Logic

## AZenith 2.6

### • Changelog

- Change : Change the logic of the slider in webUi and optimize it for low end devices
- Change : Compress webui and convert it gif to Webp
- Change : Restructure the webui script to make it lighter
- Change : increase the interval for Real time monitoring

## AZenith 2.5

### • Changelog

- Update : Added color scheme settings based on Zirelia 1.0
- Change : Removed Lite Mode
- Change : Migrate to C Daemon based on Encore 4.5 (Thanks to Rem01Project for OpenSource EncoreDaemon)
- Fix : Fixed a condition where cpu frequency won't set to default after using ECO Mode
- Update : Added toggle to enable GPU Mali Scheduling
- Update : Added toggle to enable FPSGO and GED Parameters (it was applied by default before)
- Update : Added toggle to enable Scheduler Tunes (it was applied by default before)
- Change : Removed ML Prior and Replace it to App priority settings
- Update : Added Real time monitoring Ram Usage and Cpu Frequency on WebUI
- Change : Refine WebUI a little bit to improve UX
- Change : Change UP_RATE limit from 7000 => 7500
- Change : Change DOWN_RATE limit from 15000 => 14000
- Change : Increase Swappiness from 10 => 20
- Change : Increase nr_request from 64 => 128
- Change : Increase read_ahead_kb from 128 => 256
- Change : Decrease dirty_background_ratio from 35 => 10
- Change : Decrease dirty_ratio from 30 => 20
- Change : Decrease vfs_cache_pressure from 120 => 80
- Change : Decrease dirty_expire_centisecs from 400 => 300
- Change : Decrease dirty_writeback_centisecs from 6000 => 3000
- Change : Increase stat_interval from 10 => 20
- Change : Disable compaction_proactiveness from 1 => 0
- Change : Disable watermark_boost_factor from 1 => 0
- Change : Decrease watermark_scale_factor from 50 => 20
- Change : Decrease vfs_cache_pressure from 100 => 40
- Change : Decrease perf_cpu_time_max_percent from 3 => 1

## AZenith 2.4

### • Changelog

- Changes : Redesign the WebUI a little bit to enhance stability and user experiences
- Updates : Add 2 new profiles, ECO Mode(Powersave) and Balanced Performance(Lite Mode)
- Updates : Remove toggle to force performance profile manually because it's buggy and unstable
- Fixes : Fix a problem where webui won't load after restarting Daemon
- Fixes : Restarting Daemon now doesn't take times and restart immediately (It took 45 Seconds in AZenith 2.0)
- Changes : Remove button to Kill the service since we don't really have to use it
- Changes : Move all startup process from service.sh to main AZenith Process for faster process and reduce child process
- Update : Add new logic to change from Balanced profile to ECO Mode and vice versa
- Change : New Logging method for better Readability, I also added Preload Log to check all game libraries that has been processed by VMT
- Update : New Logic to change profiler, using 2 different dumpsys in different flow but still in the same loop, this is prevent a bug where performance profile always run without opening any games.
- Changes : Daemon now run directly to improve responsiveness and faster process
- Changes : Move all AZenith file libraries from /AZenith/libs to /AZenith/system/bin
- Changes : Merge some small process to one single flow
- Updates : Add toggle to enable Lite Mode (balanced Performance)
- Changes : Limit Max Frequency now only work on ECO Mode and Lock High Frequency works only in High Performance Mode
- Updates : Add new path to bypass charging : /mt-battery/disable_charger

## AZenith 2.0

### • Changelog

- Increase Loop delay to 35 Seconds when Using GamePreload to reduce usage
- Fix bootloop issue on some devices
- Fix Bypass Charge Checking when Installing Module
- Adjust Surfaceflinger Value
- Removed System.prop
- Bypass charge now only supports Specific Devices!

## AZenith 1.9

### • Changelog

- Introducing Game Preload, Preload game libs to memory to reduce load time and minimize lag
- Ram Freed, Kill background apps when entering performance profiles to reduce ram usage
- WebUi: added loading screen on WebUI, let everything to load before accessing WebUI
- WebUi: Now chipset automatically detect name, it'll use it's marketing name instead using the codename
- Removed the script to kill mlbb when it's in the background for too long
- Adjust the monitoring loops to 15 S
- Drop PID detection and using dumpsys activity recents instead
- Refining Module Logging, now it has 2 logging files, /data/AZenith/AZenith.log && /data/AZenith/AZenithMon.log thanks to @kanaochar

## AZenith 1.8 R2

### • Changelog

- Fix Profiler, some settings wouldn't work without this one

## AZenith 1.8 R1

### • Changelog

- Optimizing Script
- Added a script to clear background apps on Performance Profiles

## AZenith 1.7

### • Changelog

- Optimize Performance Script and Tweak
- Added Feature to Underclock CPU Frequency
- Rebrand to Universal MediaTek Modules
- Optimize Monitoring Service
- Fix a bug where service won't start after being restarted
- Added KillLogger
- Fix a bug where ML High Prior always killed the Monitoring Service

## AZenith 1.2

### • Changelog

- Fix a bug where service won't start again after being disabled
- Fix Volt Opt wont save the Value before Disabling it
- Adjust monitoring loop to 10 Seconds
- Change some shell Notification
- Reworked Something in WebUI
- Droped Kill Logger
- Some rework on Monitoring Service (Background Service)

## AZenith 1.0

### • Changelog

- Initial Release on Github
- Sync with Encore 2.3 WebUi
- Added FSTrim (Adjustable in Webui)
- Fixed Bypass Charge won't active in Perf Mode
- Add Zenith Thermal (Adjustable in Webui)
- Add Disable Vsync (Can be Applied in Webui)
- Add Kill Logger
- Adjustable Performance mode (Automatically kill the Service)
- Fix a bug PID is running twice when restarting services
- Restarting Service now will took 15 Seconds until its start the service.
