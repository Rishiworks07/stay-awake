use std::collections::HashMap;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedFd, OwnedObjectPath, Value};

use crate::platform::{PlatformPower, PowerGuard};
use crate::types::AppError;

const APP_ID: &str = "app.stayawake.desktop";
const APP_NAME: &str = "Stay Awake";

// GNOME SessionManager & XDG Portal Inhibit flags
const FLAG_SUSPEND: u32 = 4;
const FLAG_IDLE: u32 = 8;

pub struct LinuxPowerManager;

impl LinuxPowerManager {
    pub fn new() -> Self {
        Self
    }

    fn name_has_owner(conn: &Connection, name: &str) -> bool {
        Proxy::new(
            conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .and_then(|p| p.call::<_, _, bool>("NameHasOwner", &(name,)))
        .unwrap_or(false)
    }
}

pub struct LinuxPowerGuard {
    system_conn: Option<Connection>,
    session_conn: Option<Connection>,
    login1_fd: Option<OwnedFd>,
    gnome_cookie: Option<u32>,
    screensaver_cookie: Option<u32>,
    portal_handle: Option<OwnedObjectPath>,
    backends: Vec<String>,
    system_awake: bool,
    display_awake: bool,
    released: bool,
}

impl LinuxPowerGuard {
    fn release_inner(&mut self) {
        if self.released {
            return;
        }
        self.released = true;

        // Dropping OwnedFd immediately releases systemd-logind inhibition.
        self.login1_fd.take();

        if let Some(conn) = &self.session_conn {
            if let Some(cookie) = self.gnome_cookie.take() {
                if let Ok(proxy) = Proxy::new(
                    conn,
                    "org.gnome.SessionManager",
                    "/org/gnome/SessionManager",
                    "org.gnome.SessionManager",
                ) {
                    let _: Result<(), _> = proxy.call("Uninhibit", &(cookie,));
                }
            }
            if let Some(cookie) = self.screensaver_cookie.take() {
                if let Ok(proxy) = Proxy::new(
                    conn,
                    "org.freedesktop.ScreenSaver",
                    "/org/freedesktop/ScreenSaver",
                    "org.freedesktop.ScreenSaver",
                ) {
                    let _: Result<(), _> = proxy.call("UnInhibit", &(cookie,));
                }
            }
            if let Some(handle) = self.portal_handle.take() {
                if let Ok(proxy) = Proxy::new(
                    conn,
                    "org.freedesktop.portal.Desktop",
                    handle.as_str(),
                    "org.freedesktop.portal.Request",
                ) {
                    let _: Result<(), _> = proxy.call("Close", &());
                }
            }
        }

        self.session_conn.take();
        self.system_conn.take();
        self.backends.clear();
        self.system_awake = false;
        self.display_awake = false;
    }
}

impl PowerGuard for LinuxPowerGuard {
    fn active_backends(&self) -> &[String] {
        &self.backends
    }

    fn system_awake_active(&self) -> bool {
        self.system_awake
    }

    fn display_awake_active(&self) -> bool {
        self.display_awake
    }

    fn release(&mut self) -> Result<(), AppError> {
        self.release_inner();
        Ok(())
    }
}

impl Drop for LinuxPowerGuard {
    fn drop(&mut self) {
        self.release_inner();
    }
}

impl PlatformPower for LinuxPowerManager {
    fn detect_backends(&self) -> Vec<String> {
        let mut backends = Vec::new();
        if let Ok(sys_conn) = Connection::system() {
            if Self::name_has_owner(&sys_conn, "org.freedesktop.login1") {
                backends.push("systemd-logind".to_string());
            }
        }
        if let Ok(sess_conn) = Connection::session() {
            if Self::name_has_owner(&sess_conn, "org.gnome.SessionManager") {
                backends.push("GNOME SessionManager".to_string());
            }
            if Self::name_has_owner(&sess_conn, "org.freedesktop.ScreenSaver") {
                backends.push("Freedesktop ScreenSaver".to_string());
            }
            if Self::name_has_owner(&sess_conn, "org.freedesktop.portal.Desktop") {
                backends.push("XDG Inhibit Portal".to_string());
            }
        }
        backends
    }

    fn acquire_inhibition(
        &self,
        prevent_system_sleep: bool,
        prevent_display_sleep: bool,
        reason: &str,
    ) -> Result<Box<dyn PowerGuard>, AppError> {
        if !prevent_system_sleep && !prevent_display_sleep {
            return Err(AppError::InvalidConfig(
                "Enable at least one of System Awake or Display Awake.".into(),
            ));
        }

        let mut guard = LinuxPowerGuard {
            system_conn: None,
            session_conn: None,
            login1_fd: None,
            gnome_cookie: None,
            screensaver_cookie: None,
            portal_handle: None,
            backends: Vec::new(),
            system_awake: false,
            display_awake: false,
            released: false,
        };

        let mut errors = Vec::new();

        // 1. systemd-logind idle block prevents system idle sleep independently of display blanking.
        if prevent_system_sleep {
            match Connection::system() {
                Ok(sys_conn) => {
                    match Proxy::new(
                        &sys_conn,
                        "org.freedesktop.login1",
                        "/org/freedesktop/login1",
                        "org.freedesktop.login1.Manager",
                    ) {
                        Ok(proxy) => {
                            match proxy.call::<_, _, OwnedFd>(
                                "Inhibit",
                                &("idle", APP_NAME, reason, "block"),
                            ) {
                                Ok(fd) => {
                                    guard.login1_fd = Some(fd);
                                    guard.system_conn = Some(sys_conn);
                                    guard.system_awake = true;
                                    guard.backends.push("systemd-logind (idle)".to_string());
                                }
                                Err(e) => errors.push(format!("systemd-logind: {e}")),
                            }
                        }
                        Err(e) => errors.push(format!("systemd-logind proxy: {e}")),
                    }
                }
                Err(e) => errors.push(format!("system bus: {e}")),
            }
        }

        // 2. Session bus inhibitors (GNOME SessionManager -> ScreenSaver -> XDG Inhibit Portal).
        let mut session_flags = 0u32;
        if prevent_system_sleep {
            session_flags |= FLAG_SUSPEND;
        }
        if prevent_display_sleep {
            session_flags |= FLAG_IDLE;
        }

        if let Ok(sess_conn) = Connection::session() {
            let mut session_ok = false;

            // Preferred on Ubuntu GNOME: explicit independent flags (4 = suspend, 8 = idle/display).
            if Self::name_has_owner(&sess_conn, "org.gnome.SessionManager") {
                if let Ok(proxy) = Proxy::new(
                    &sess_conn,
                    "org.gnome.SessionManager",
                    "/org/gnome/SessionManager",
                    "org.gnome.SessionManager",
                ) {
                    match proxy.call::<_, _, u32>("Inhibit", &(APP_ID, 0u32, reason, session_flags))
                    {
                        Ok(cookie) => {
                            guard.gnome_cookie = Some(cookie);
                            let mut labels = Vec::new();
                            if prevent_system_sleep {
                                guard.system_awake = true;
                                labels.push("suspend");
                            }
                            if prevent_display_sleep {
                                guard.display_awake = true;
                                labels.push("display");
                            }
                            guard
                                .backends
                                .push(format!("GNOME SessionManager ({})", labels.join(" + ")));
                            session_ok = true;
                        }
                        Err(e) => errors.push(format!("GNOME SessionManager: {e}")),
                    }
                }
            }

            // Fallback for display sleep prevention on KDE/XFCE/MATE/Cinnamon/other desktops.
            if !session_ok
                && prevent_display_sleep
                && Self::name_has_owner(&sess_conn, "org.freedesktop.ScreenSaver")
            {
                if let Ok(proxy) = Proxy::new(
                    &sess_conn,
                    "org.freedesktop.ScreenSaver",
                    "/org/freedesktop/ScreenSaver",
                    "org.freedesktop.ScreenSaver",
                ) {
                    match proxy.call::<_, _, u32>("Inhibit", &(APP_NAME, reason)) {
                        Ok(cookie) => {
                            guard.screensaver_cookie = Some(cookie);
                            guard.display_awake = true;
                            guard
                                .backends
                                .push("Freedesktop ScreenSaver (display)".to_string());
                            session_ok = true;
                        }
                        Err(e) => errors.push(format!("Freedesktop ScreenSaver: {e}")),
                    }
                }
            }

            // Fallback: XDG Desktop Portal Inhibit (handles sandboxed or non-GNOME sessions).
            if !session_ok && Self::name_has_owner(&sess_conn, "org.freedesktop.portal.Desktop") {
                if let Ok(proxy) = Proxy::new(
                    &sess_conn,
                    "org.freedesktop.portal.Desktop",
                    "/org/freedesktop/portal/desktop",
                    "org.freedesktop.portal.Inhibit",
                ) {
                    let mut opts: HashMap<&str, Value<'_>> = HashMap::new();
                    opts.insert("reason", Value::from(reason));
                    match proxy.call::<_, _, OwnedObjectPath>("Inhibit", &("", session_flags, opts))
                    {
                        Ok(handle) => {
                            guard.portal_handle = Some(handle);
                            if prevent_system_sleep {
                                guard.system_awake = true;
                            }
                            if prevent_display_sleep {
                                guard.display_awake = true;
                            }
                            guard.backends.push("XDG Inhibit Portal".to_string());
                            session_ok = true;
                        }
                        Err(e) => errors.push(format!("XDG Inhibit Portal: {e}")),
                    }
                }
            }

            if session_ok {
                guard.session_conn = Some(sess_conn);
            }
        } else {
            errors.push("Unable to connect to session D-Bus.".into());
        }

        let satisfied_system = !prevent_system_sleep || guard.system_awake;
        let satisfied_display = !prevent_display_sleep || guard.display_awake;

        if !satisfied_system && !satisfied_display {
            let detail = if errors.is_empty() {
                "No supported Linux power-inhibition service was found.".to_string()
            } else {
                errors.join("; ")
            };
            return Err(AppError::PowerError(format!(
                "Failed to enable Keep Awake: {detail}"
            )));
        }

        if prevent_display_sleep && !guard.display_awake {
            guard.release_inner();
            return Err(AppError::PowerError(format!(
                "Display Awake could not be enabled in this desktop session ({}).",
                errors.join("; ")
            )));
        }

        if prevent_system_sleep && !guard.system_awake {
            guard.release_inner();
            return Err(AppError::PowerError(format!(
                "System Awake could not be enabled in this desktop session ({}).",
                errors.join("; ")
            )));
        }

        Ok(Box::new(guard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires live Ubuntu/Linux desktop D-Bus session"]
    fn live_dbus_inhibition_acquire_and_release() {
        let mgr = LinuxPowerManager::new();
        let backends = mgr.detect_backends();
        println!("Detected power backends: {backends:?}");
        assert!(!backends.is_empty());

        // Test System Awake only (suspend/idle flag 4)
        {
            let guard = mgr
                .acquire_inhibition(true, false, "Stay Awake integration test")
                .expect("system awake failed");
            assert!(guard.system_awake_active());
            assert!(!guard.display_awake_active());
            println!("System-only backends: {:?}", guard.active_backends());

            if let Ok(conn) = Connection::session() {
                if let Ok(p) = Proxy::new(
                    &conn,
                    "org.gnome.SessionManager",
                    "/org/gnome/SessionManager",
                    "org.gnome.SessionManager",
                ) {
                    let suspend_inhibited: bool = p.call("IsInhibited", &(FLAG_SUSPEND,)).unwrap();
                    assert!(suspend_inhibited, "GNOME suspend should be inhibited");
                }
            }
        }

        // Test Display Awake only (idle flag 8)
        {
            let guard = mgr
                .acquire_inhibition(false, true, "Stay Awake display test")
                .expect("display awake failed");
            assert!(!guard.system_awake_active());
            assert!(guard.display_awake_active());
            println!("Display-only backends: {:?}", guard.active_backends());

            if let Ok(conn) = Connection::session() {
                if let Ok(p) = Proxy::new(
                    &conn,
                    "org.gnome.SessionManager",
                    "/org/gnome/SessionManager",
                    "org.gnome.SessionManager",
                ) {
                    let idle_inhibited: bool = p.call("IsInhibited", &(FLAG_IDLE,)).unwrap();
                    assert!(idle_inhibited, "GNOME idle/display should be inhibited");
                }
            }
        }
    }
}
