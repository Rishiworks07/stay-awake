# Contributing to Stay Awake

Thank you for helping make **Stay Awake** better!

## Ways to Contribute
- **Report bugs** with your OS version, desktop environment / display server (Linux X11 vs Wayland, or Windows 10/11), and reproduction steps.
- **Test platform backends** — especially X11, GNOME/KDE Wayland, and Windows 10/11 multi-monitor setups.
- **Submit pull requests** for bug fixes, accessibility improvements, documentation, or future macOS support (`src-tauri/src/platform/`).

## Local Development
1. Fork this repository and create a branch from `main`.
2. Install prerequisites listed in [README.md](README.md#building-from-source).
3. Run:
   ```bash
   npm install
   npm run tauri dev
   ```

## Checks Before Opening a PR
```bash
npm run build
cd src-tauri && cargo test
```
Please keep pull requests focused, avoid adding telemetry or hidden/stealth behavior, and make sure every OS capability reports honest status rather than failing silently.

## Pull Request Guidelines
- Target the `main` branch.
- Describe what changed and which OS/display server you tested on.
- Ensure CI builds pass on both Ubuntu and Windows.
