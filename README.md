<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="88" height="88" alt="Stay Awake logo" />

# Stay Awake

**Your computer should stay ready when your work needs it.**

A lightweight, local-only desktop utility for **Linux (Ubuntu)** and **Windows (10/11)** built with **Tauri 2**, **React**, **TypeScript**, and **Rust**.

[![Build Desktop Releases](https://github.com/Rishiworks07/stay-awake/actions/workflows/build.yml/badge.svg)](https://github.com/Rishiworks07/stay-awake/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-2ed18b.svg)](LICENSE)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-1f2937)
![Tauri 2](https://img.shields.io/badge/Tauri-2.0-24c8db)

</div>

---

## Overview

**Stay Awake** helps developers, designers, IT engineers, and office professionals prevent unwanted idle sleep during long builds, downloads, presentations, remote sessions, and documentation reading — without modifying global OS power settings.

It runs quietly in the system tray, stores everything locally in SQLite, requires **zero backend or cloud account**, and reports honest OS compatibility status at all times.

## Features

- **Keep Awake Mode** — Independently toggle **System Awake** and **Display Awake** without moving the mouse. Uses RAII guards so OS inhibitions release immediately on pause, stop, completion, or exit.
- **Mouse Jiggler Mode** — Four bounded movement patterns (**Micro**, **Horizontal**, **Vertical**, **Randomized**), configurable interval (`5s`–`300s`) and distance (`1px`–`40px`), optional cursor restoration, **zero mouse clicks**, and **zero keyboard events**.
- **Combined Mode** — Runs power inhibition and mouse movement together with atomic rollback if either capability cannot activate.
- **Session Timer & Controls** — Quick presets (`15m`, `30m`, `45m`, `1h`, `2h`, `4h`, `Custom`, `∞ Unlimited`) with monotonic countdown, pause/resume, stop, restart, auto-expiry, and desktop notifications.
- **System Tray Integration** — Dynamic state-aware tray icon (`Idle`, `Active`, `Paused`, `Error`) and quick actions directly from the menu bar / notification area.
- **Global Shortcuts** — Configurable activation (`Ctrl+Shift+A`), pause/resume (`Ctrl+Shift+P`), and stop (`Ctrl+Shift+S`) hotkeys.
- **Battery Awareness** — Live charging/AC state and remaining time estimates, low-battery indicator threshold, and optional prompt before starting long unplugged sessions.
- **Local-Only Statistics** — Session count, total keep-awake time, mouse sessions, average duration, recent history, and a 7-day local bar chart.
- **Dark-First UI** — Clean dark, light, and system themes with zero clutter.

---

## Download & Install

Prebuilt installers for **Ubuntu (`.deb`)** and **Windows (`.exe` NSIS / `.msi`)** are generated automatically by GitHub Actions:

1. Open the [**Releases**](https://github.com/Rishiworks07/stay-awake/releases) page (or grab the latest artifacts from the [**Actions**](https://github.com/Rishiworks07/stay-awake/actions/workflows/build.yml) tab).
2. Download the installer for your OS:
   - **Ubuntu / Debian:** `Stay Awake_1.0.0_amd64.deb`
     ```bash
     sudo dpkg -i "Stay Awake_1.0.0_amd64.deb"
     ```
   - **Windows 10 / 11:** `Stay Awake_1.0.0_x64-setup.exe` (NSIS) or `Stay Awake_1.0.0_x64_en-US.msi`
     > **Note:** Unsigned Windows installers may show a Microsoft Defender SmartScreen prompt (*More info → Run anyway*) until code-signed. Windows 11 includes WebView2; older Windows 10 systems automatically bootstrap it during install.

---

## Platform Integration

Power inhibition and mouse movement are independent capabilities. If one is unavailable or awaiting permission, the app reports it clearly rather than failing silently.

| Capability | Linux — X11 | Linux — Wayland | Windows 10 / 11 |
| --- | --- | --- | --- |
| **System Awake** | `systemd-logind` (`idle`) + GNOME `SessionManager` (`4`) | `systemd-logind` (`idle`) + GNOME `SessionManager` (`4`) | `SetThreadExecutionState` (`ES_SYSTEM_REQUIRED` on dedicated RAII thread) |
| **Display Awake** | GNOME `SessionManager` (`8`) / `ScreenSaver` / Portal | GNOME `SessionManager` (`8`) / `ScreenSaver` / Portal | `SetThreadExecutionState` (`ES_DISPLAY_REQUIRED` on dedicated RAII thread) |
| **Mouse Movement** | `libX11` + `libXtst` (`XTestFakeMotionEvent`, screen-clamped) | XDG `RemoteDesktop` Portal (**pointer-only**, user consent) | Win32 `SendInput` (`MOUSEEVENTF_MOVE \| ABSOLUTE \| VIRTUALDESK`) |
| **Global Shortcuts** | `tauri-plugin-global-shortcut` | XDG `GlobalShortcuts` Portal (opt-in) | `tauri-plugin-global-shortcut` (`RegisterHotKey`) |
| **Battery Status** | `/sys/class/power_supply` | `/sys/class/power_supply` | `GetSystemPowerStatus` |
| **Tray & Autostart** | `libayatana-appindicator3` + XDG Autostart | `libayatana-appindicator3` + XDG Autostart | `Shell_NotifyIcon` + `HKCU\...\Run` |

> **Wayland note:** Stay Awake requests **pointer access only** (never keyboard or touchscreen) through the official `org.freedesktop.portal.RemoteDesktop` dialog. An optional `restore_token` can be stored locally in SQLite to avoid repeated prompts, and you can revoke access anytime in **Settings → Mouse**.

macOS support (`IOPMAssertionCreateWithName` + Accessibility-gated `CGEvent`) is planned behind the existing trait abstraction in `src-tauri/src/platform/stubs.rs`.

---

## Architecture

```text
React + TypeScript + Tailwind v4 + Zustand (UI)
        │  Tauri IPC / Events
        ▼
Rust Application Core
  ├── SessionManager   (monotonic timer, state machine, lifecycle)
  ├── PowerManager     (RAII inhibition guard lifecycle)
  ├── MouseManager     (pattern stepper, bounded relative motion worker)
  ├── TrayController   (dynamic icon & menu synchronization)
  ├── Storage          (local SQLite via rusqlite, WAL mode)
  └── Platform Layer   (PlatformPower / PlatformMouse / BatteryProvider traits)
        ├── linux/     (logind, GNOME SessionManager, ScreenSaver, XDG Portals, X11, sysfs)
        ├── windows/   (SetThreadExecutionState, SendInput, GetSystemPowerStatus, RegisterHotKey)
        └── stubs.rs   (placeholder architecture for future macOS port)
```

---

## Building from Source

### Common Requirements
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) (stable)

### Linux (Ubuntu / Debian)
```bash
sudo apt install \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libx11-dev \
  libxtst-dev \
  libsqlite3-dev \
  build-essential
```

### Windows (10 / 11)
- [Microsoft Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (*Desktop development with C++*)
- [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (preinstalled on Windows 11)

### Commands
```bash
# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Typecheck and build frontend
npm run build

# Run Rust unit tests
cd src-tauri && cargo test

# Build Linux .deb package
npx tauri build --bundles deb

# Build Windows .exe (NSIS) and .msi installers (on Windows)
npx tauri build --bundles nsis,msi

# Regenerate app and tray icons (PNG + Windows .ico)
npm run icons
```

---

## Privacy & Transparency

- **No backend required** — 100% local execution.
- **No accounts, cloud sync, analytics, or telemetry.**
- **No keystroke logging, mouse coordinate tracking, or screenshots.**
- **Transparent operation** — active locks, OS backends, and pointer permissions are always visible in the UI and system tray.
- **No stealth or policy bypass** — does not conceal operation or override critical thermal, battery, lid-close, or administrative policies.

---

## Contributing & Security

- Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).
- To report a security issue privately, see [SECURITY.md](SECURITY.md).

## License

Licensed under the [MIT License](LICENSE). Copyright © 2026 [Rishiworks07](https://github.com/Rishiworks07).
