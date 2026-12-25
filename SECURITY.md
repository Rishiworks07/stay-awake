# Security Policy

## Reporting a Vulnerability
If you discover a security vulnerability in **Stay Awake**, please do **not** open a public issue.

Instead, report it privately via GitHub's **Private Vulnerability Reporting** (under the repository's **Security** tab) or by emailing **rishiworks07@gmail.com** with:
- A clear description of the issue and potential impact.
- Affected OS / version / display server.
- Steps to reproduce or a proof of concept.

You should receive an acknowledgment within a few days, followed by a coordinated fix before public disclosure.

## Security & Privacy Commitments
- **100% local:** No user accounts, no cloud backend, no network calls at runtime, no analytics, and no telemetry.
- **Least privilege:** On Linux Wayland, the `RemoteDesktop` portal requests **pointer access only** (never keyboard or touchscreen), and global shortcuts are strictly opt-in.
- **Transparent operation:** Active locks, OS backends, and pointer consent status are always visible to the user.
- **Zero input logging:** Stay Awake never records keystrokes, mouse coordinates, or screenshots.
- **No stealth or policy bypass:** Stay Awake does not conceal its operation or attempt to bypass OS, thermal, battery, lid-close, or administrative policies.
