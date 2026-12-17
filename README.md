<p align="center">
  <img src="mainfiles/module.banner.jpg" alt="DarkniusX Banner" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/License-Apache%202.0-blue?style=for-the-badge" alt="License">
  <img src="https://img.shields.io/badge/Android-10+-blue?style=for-the-badge&logo=android" alt="Android Version">
  <img src="https://img.shields.io/github/downloads/Raffxzr/DarkniusX/total?style=for-the-badge" alt="Downloads">
</p>

---

## Overview

**DarkniusX** is an All-In-One performance and device maintenance module for rooted Android devices, forked from [Liliya2727/AZenith](https://github.com/Liliya2727/AZenith). Tweaks are opt-in and controlled through the Manager app (`zr.darkniusx`) and JSON configuration under `/data/adb/.config/DarkniusX/`.

It pairs native Rust daemons with a Material 3 Expressive Manager app:
**archdaemon** (`darkniusx-service`, handling profiles, bypass charging, and the FPS recorder), **sysdaemon** (`darkniusx-appmonitoring`, a pure-binder app monitor and FPS client), **binprofiles** (`darkniusx-profilesettings`), and **thermalcore** (`darkniusx-thermalcore`). Together they switch performance profiles when a game starts, apply per-app overrides, record frametime stats, and render an in-game Game Space overlay without shell-forking in the monitoring loop.

---

## Features

### Game Space

A landscape, gamepad-first shell built on Material 3 Expressive with spring animations, dynamic colors, and card-based navigation. It launches from the Manager app and hands off to the overlay service for the game session, supporting D-Pad and joystick controls (`A` select, `B` back, `L1`/`R1` switch tab).

- Game library tiles, app tiles, spotlight, customizable BGM playlist (shuffle, repeat, sequential), wallpapers, status metrics, battery, service PID, games tracked, FPS, and CPU/GPU load and temperatures.
- Appearance, audio, general, and per-game settings covering boost on launch, renderer, refresh rate, frame-rate target, resolution downscale, FPSGO, GED, WALT, SFL, thermal, and scheduler options.
- Floating app windows on top of games and a crosshair reticle overlay.

### Sidepanel and FPS Monitor

An edge-bar and expandable Material 3 Expressive dock that exposes profile switching, battery status, temperatures, and live framerate inside a game.

- Configurable handle bar (length, thickness, left or right edge, swipe sensitivity) shown for apps in `darkniusxApplist.json`, launched from Game Space, or when force-sidepanel is enabled.
- Live FPS readout, frame time (`1000 / fps` ms), and estimated 1% low.
- One-tap FPS Recorder writing per-second CSV logs and JSON summaries (`ft_avg`, `ft_max`, `low1`, `low01`, `jank`) under `/data/adb/.config/DarkniusX/frameratedata/`.
- Customizable widget layouts, quick apps row, brightness and volume sliders, and auto-mode toggle.

### Per-App Tuning

Per-app settings override global defaults whenever a configured game enters the foreground:

- Per-app Lite Mode (CPU max frequency cap)
- Per-app renderer (`default`, `SkiaVulkan`, `SkiaGLES`, `software`)
- Per-app refresh rate from the device mode list
- Per-app resolution downscaler (`0-100%` and target FPS)
- Per-app Do Not Disturb during gaming
- App priority boost and game preloading (with preload budget)

### Profiles and Custom Governors

DarkniusX switches profiles automatically in Auto Mode (Performance while a game is focused, ECO when battery saver is active, Balanced otherwise, with a 10 s screen-off grace window and 30 s foreground-away grace). Disabling Auto Mode lets you pick Performance, Balanced, or ECO manually.

You can override CPU governors (`custom_*_cpu_gov`), I/O schedulers (`custom_*_IO`), and Mali GPU governors (`custom_*_maligpu_gov`) per profile, or turn off all tuning via the `disable_tweak` switch.

### Thermalcore and Bypass Charging

- **Thermalcore:** Watches CPU and GPU temperatures and adapts limits to stabilize framerates under load.
- **Bypass Charging (Standby Charge):** Includes a hardware compatibility probe, configurable charge threshold, and dynamic bypass while gaming on supported devices.

### Preference Tweaks

Optional add-on toggles applied on boot or immediately from the Manager app: `schedtunes`, `walttunes`, MediaTek FPSGO and GED parameters, Mali scheduler, SurfaceFlinger latency, and display color presets.

---

## Installation

> **Requirements:** Android 10 (API 29) or newer, rooted with KernelSU Next, KernelSU, Magisk, or APatch. Android 12+ (API 31+) is recommended for dynamic theming and blur support.
> **Coexistence Note:** If upstream `AZenith` is installed and enabled, disable or uninstall it before running DarkniusX so two performance daemons do not conflict.

1. Flash the `DarkniusX-*.zip` package in your root manager.
2. Reboot your device.
3. Open the DarkniusX Manager app and grant root access when prompted.

---

## Contributing and Bug Reports

- **Report Bugs:** Open an issue on [GitHub](https://github.com/Raffxzr/DarkniusX/issues) with exported diagnostic logs.
- **Feature Requests & Pull Requests:** Open an issue or submit a pull request against `Raffxzr/DarkniusX`.

---

## Credits and Acknowledgements

| Role | Developer |
| :--- | :--- |
| **DarkniusX Maintainer** | [@Raffxzr](https://github.com/Raffxzr) |
| **Upstream AZenith Author** | [@Zexshia (Liliya)](https://github.com/Liliya2727) |
| **Upstream AZenith Collaborators** | [@rianixia](https://github.com/ryanistr), [@kanaochar](https://github.com/kanaodnd) |

| Area | Credits |
| :--- | :--- |
| DarkniusX Community References | @WeAreRavenS, taamarin/cleaner, @Skyghost090, @gloeyisk |
| App Translation & Internationalization | @YIDYIF |
| Tweak Sources | @Rem01Gaming, @MiAzami, @KanagawaYamadaVTeacher, @ShiraXblood, @Laynsb, @Koneko_dev |
| Game Preload | @HoyoSlave, @KutuMoba, @Feravolt, @iamlooper |

---

## License

This project is licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for the full license text and [NOTICE.md](NOTICE.md) for upstream and third-party attributions.
