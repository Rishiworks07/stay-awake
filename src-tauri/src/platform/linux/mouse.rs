use std::collections::HashMap;
use std::ffi::c_int;
use std::ptr;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use x11_dl::xlib::{self, Xlib};
use x11_dl::xtest::Xf86vmode as XTestLib;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::{is_wayland_session, is_x11_session};
use crate::platform::PlatformMouse;
use crate::types::{AppError, MouseSupportStatus};

// XDG RemoteDesktop device type bitmask (1=Keyboard, 2=Pointer, 4=Touchscreen).
// Stay Awake strictly requests POINTER ONLY.
const DEVICE_TYPE_POINTER: u32 = 2;
const PERSIST_MODE_PERSISTENT: u32 = 2;

pub struct LinuxMouseManager {
    backend: MouseBackendKind,
    wayland_state: Mutex<WaylandPortalState>,
    x11_state: Mutex<Option<X11Handles>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MouseBackendKind {
    X11XTest,
    WaylandPortal,
    Unsupported,
}

#[derive(Default)]
struct WaylandPortalState {
    conn: Option<Connection>,
    rd_proxy: Option<Proxy<'static>>,
    session_handle: Option<OwnedObjectPath>,
    denied: bool,
    last_message: Option<String>,
}

struct X11Handles {
    xlib: Xlib,
    xtst: XTestLib,
    display: *mut xlib::Display,
}

// Xlib Display handle is protected exclusively by a Mutex and only accessed under lock.
unsafe impl Send for X11Handles {}

impl Drop for X11Handles {
    fn drop(&mut self) {
        if !self.display.is_null() {
            unsafe {
                (self.xlib.XCloseDisplay)(self.display);
            }
            self.display = ptr::null_mut();
        }
    }
}

impl X11Handles {
    fn open() -> Result<Self, AppError> {
        let xlib = Xlib::open().map_err(|e| {
            AppError::Unsupported(format!("libX11 is not available on this system: {e}"))
        })?;
        let xtst = XTestLib::open().map_err(|e| {
            AppError::Unsupported(format!("libXtst is not available on this system: {e}"))
        })?;
        let display = unsafe { (xlib.XOpenDisplay)(ptr::null()) };
        if display.is_null() {
            return Err(AppError::MouseError(
                "Unable to open X11 display connection.".into(),
            ));
        }

        let mut ev_base: c_int = 0;
        let mut err_base: c_int = 0;
        let mut major: c_int = 0;
        let mut minor: c_int = 0;
        let has_xtest = unsafe {
            (xtst.XTestQueryExtension)(display, &mut ev_base, &mut err_base, &mut major, &mut minor)
        };
        if has_xtest == 0 {
            unsafe {
                (xlib.XCloseDisplay)(display);
            }
            return Err(AppError::Unsupported(
                "XTest extension is unavailable on this X11 display.".into(),
            ));
        }

        Ok(Self {
            xlib,
            xtst,
            display,
        })
    }

    fn cursor_and_bounds(&self) -> Option<(i32, i32, i32, i32)> {
        unsafe {
            let screen = (self.xlib.XDefaultScreen)(self.display);
            let root = (self.xlib.XRootWindow)(self.display, screen);
            let width = (self.xlib.XDisplayWidth)(self.display, screen);
            let height = (self.xlib.XDisplayHeight)(self.display, screen);
            let mut root_ret = 0;
            let mut child_ret = 0;
            let mut root_x = 0;
            let mut root_y = 0;
            let mut win_x = 0;
            let mut win_y = 0;
            let mut mask = 0;
            let ok = (self.xlib.XQueryPointer)(
                self.display,
                root,
                &mut root_ret,
                &mut child_ret,
                &mut root_x,
                &mut root_y,
                &mut win_x,
                &mut win_y,
                &mut mask,
            );
            if ok != 0 && width > 0 && height > 0 {
                Some((root_x, root_y, width, height))
            } else {
                None
            }
        }
    }

    fn move_relative(&self, dx: i32, dy: i32) -> Result<(), AppError> {
        let Some((x, y, w, h)) = self.cursor_and_bounds() else {
            return Err(AppError::MouseError(
                "Unable to query current X11 pointer coordinates.".into(),
            ));
        };
        let target_x = (x + dx).clamp(0, w - 1);
        let target_y = (y + dy).clamp(0, h - 1);
        if target_x == x && target_y == y {
            return Ok(());
        }

        // Use XTestFakeMotionEvent (5 args matching XTest.h exactly) with clamped bounds.
        unsafe {
            (self.xtst.XTestFakeMotionEvent)(self.display, -1, target_x, target_y, 0);
            (self.xlib.XFlush)(self.display);
        }
        Ok(())
    }
}

impl LinuxMouseManager {
    pub fn new() -> Self {
        let backend = if is_x11_session() {
            match X11Handles::open() {
                Ok(_) => MouseBackendKind::X11XTest,
                Err(_) => MouseBackendKind::Unsupported,
            }
        } else if is_wayland_session() {
            if check_wayland_pointer_portal_available() {
                MouseBackendKind::WaylandPortal
            } else {
                MouseBackendKind::Unsupported
            }
        } else {
            MouseBackendKind::Unsupported
        };

        Self {
            backend,
            wayland_state: Mutex::new(WaylandPortalState::default()),
            x11_state: Mutex::new(None),
        }
    }

    /// Runs the full XDG RemoteDesktop portal handshake using `zbus::blocking` so it never
    /// nests inside or depends on a Tokio runtime thread.
    fn wayland_prepare_blocking(
        restore_token: Option<String>,
    ) -> Result<(Connection, Proxy<'static>, OwnedObjectPath, Option<String>), AppError> {
        let conn = Connection::session()
            .map_err(|e| AppError::MouseError(format!("Session D-Bus unavailable: {e}")))?;

        let sender_unique = conn
            .unique_name()
            .ok_or_else(|| AppError::MouseError("Missing D-Bus unique name.".into()))?
            .as_str()
            .trim_start_matches(':')
            .replace('.', "_");

        let rd_proxy = Proxy::new(
            &conn,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.RemoteDesktop",
        )
        .map_err(|e| AppError::Unsupported(format!("RemoteDesktop portal unavailable: {e}")))?;

        // 1. CreateSession
        let create_token = make_portal_token("sa_create");
        let session_token = make_portal_token("sa_sess");
        let create_req_path = format!(
            "/org/freedesktop/portal/desktop/request/{sender_unique}/{create_token}"
        );
        let create_iter = subscribe_portal_response(&conn, &create_req_path)?;

        let mut create_opts: HashMap<&str, Value<'_>> = HashMap::new();
        create_opts.insert("handle_token", Value::from(create_token.as_str()));
        create_opts.insert("session_handle_token", Value::from(session_token.as_str()));
        let _: OwnedObjectPath = rd_proxy
            .call("CreateSession", &(create_opts,))
            .map_err(|e| AppError::MouseError(format!("Portal CreateSession failed: {e}")))?;

        let (code, results) = await_portal_response(create_iter, Duration::from_secs(90))?;
        if code != 0 {
            return Err(AppError::PermissionRequired(
                "Pointer permission request was cancelled. Keep Awake mode is still available."
                    .into(),
            ));
        }
        let session_handle_str = extract_string_result(&results, "session_handle")
            .ok_or_else(|| AppError::MouseError("Portal did not return a session handle.".into()))?;
        let session_handle = OwnedObjectPath::try_from(session_handle_str.as_str())
            .map_err(|e| AppError::MouseError(format!("Invalid session handle: {e}")))?;

        // 2. SelectDevices (POINTER ONLY — never keyboard or touchscreen)
        let select_token = make_portal_token("sa_select");
        let select_req_path = format!(
            "/org/freedesktop/portal/desktop/request/{sender_unique}/{select_token}"
        );
        let select_iter = subscribe_portal_response(&conn, &select_req_path)?;

        let mut select_opts: HashMap<&str, Value<'_>> = HashMap::new();
        select_opts.insert("handle_token", Value::from(select_token.as_str()));
        select_opts.insert("types", Value::from(DEVICE_TYPE_POINTER));
        select_opts.insert("persist_mode", Value::from(PERSIST_MODE_PERSISTENT));
        if let Some(tok) = restore_token.as_deref().filter(|s| !s.is_empty()) {
            select_opts.insert("restore_token", Value::from(tok));
        }
        let _: OwnedObjectPath = rd_proxy
            .call("SelectDevices", &(&session_handle, select_opts))
            .map_err(|e| {
                close_portal_session_best_effort(&conn, &session_handle);
                AppError::MouseError(format!("Portal SelectDevices failed: {e}"))
            })?;

        let (code, _) = await_portal_response(select_iter, Duration::from_secs(90))?;
        if code != 0 {
            close_portal_session_best_effort(&conn, &session_handle);
            return Err(AppError::PermissionRequired(
                "Pointer device selection was declined. Keep Awake mode is still available."
                    .into(),
            ));
        }

        // 3. Start (triggers explicit GNOME system consent dialog unless restore_token succeeds)
        let start_token = make_portal_token("sa_start");
        let start_req_path = format!(
            "/org/freedesktop/portal/desktop/request/{sender_unique}/{start_token}"
        );
        let start_iter = subscribe_portal_response(&conn, &start_req_path)?;

        let mut start_opts: HashMap<&str, Value<'_>> = HashMap::new();
        start_opts.insert("handle_token", Value::from(start_token.as_str()));
        let _: OwnedObjectPath = rd_proxy
            .call("Start", &(&session_handle, "", start_opts))
            .map_err(|e| {
                close_portal_session_best_effort(&conn, &session_handle);
                AppError::MouseError(format!("Portal Start failed: {e}"))
            })?;

        let (code, start_results) = await_portal_response(start_iter, Duration::from_secs(90))?;
        if code != 0 {
            close_portal_session_best_effort(&conn, &session_handle);
            return Err(AppError::PermissionRequired(
                "Pointer movement permission was declined in your Wayland desktop dialog. Keep Awake mode is still available."
                    .into(),
            ));
        }

        let new_restore_token = extract_string_result(&start_results, "restore_token");
        Ok((conn, rd_proxy, session_handle, new_restore_token))
    }
}

impl PlatformMouse for LinuxMouseManager {
    fn backend_name(&self) -> &str {
        match self.backend {
            MouseBackendKind::X11XTest => "X11 (XTest)",
            MouseBackendKind::WaylandPortal => "Wayland RemoteDesktop Portal",
            MouseBackendKind::Unsupported => "Unavailable",
        }
    }

    fn support_status(&self) -> (MouseSupportStatus, String) {
        match self.backend {
            MouseBackendKind::X11XTest => (
                MouseSupportStatus::Ready,
                "X11 XTest relative pointer movement is available (no clicks or key events)."
                    .into(),
            ),
            MouseBackendKind::WaylandPortal => {
                let state = self.wayland_state.lock().unwrap();
                if state.session_handle.is_some() {
                    (
                        MouseSupportStatus::Ready,
                        "Wayland RemoteDesktop pointer access is granted for Stay Awake.".into(),
                    )
                } else if state.denied {
                    (
                        MouseSupportStatus::PermissionDenied,
                        state.last_message.clone().unwrap_or_else(|| {
                            "Pointer permission was declined. Keep Awake mode is still available."
                                .into()
                        }),
                    )
                } else {
                    (
                        MouseSupportStatus::PermissionRequired,
                        "Wayland requires explicit desktop permission for mouse movement. Click Grant Access to enable it via XDG RemoteDesktop Portal."
                            .into(),
                    )
                }
            }
            MouseBackendKind::Unsupported => (
                MouseSupportStatus::Unsupported,
                "Mouse movement is unavailable in your current Linux desktop session. Keep Awake mode is still available."
                    .into(),
            ),
        }
    }

    fn is_supported(&self) -> bool {
        self.backend != MouseBackendKind::Unsupported
    }

    fn is_ready(&self) -> bool {
        match self.backend {
            MouseBackendKind::X11XTest => true,
            MouseBackendKind::WaylandPortal => {
                self.wayland_state.lock().unwrap().session_handle.is_some()
            }
            MouseBackendKind::Unsupported => false,
        }
    }

    fn prepare(&self, restore_token: Option<String>) -> Result<Option<String>, AppError> {
        match self.backend {
            MouseBackendKind::X11XTest => {
                let mut slot = self.x11_state.lock().unwrap();
                if slot.is_none() {
                    *slot = Some(X11Handles::open()?);
                }
                Ok(None)
            }
            MouseBackendKind::WaylandPortal => {
                if self.wayland_state.lock().unwrap().session_handle.is_some() {
                    return Ok(None);
                }
                match Self::wayland_prepare_blocking(restore_token) {
                    Ok((conn, rd_proxy, handle, new_token)) => {
                        let mut state = self.wayland_state.lock().unwrap();
                        state.conn = Some(conn);
                        state.rd_proxy = Some(rd_proxy);
                        state.session_handle = Some(handle);
                        state.denied = false;
                        state.last_message = None;
                        Ok(new_token)
                    }
                    Err(e) => {
                        let mut state = self.wayland_state.lock().unwrap();
                        state.conn = None;
                        state.rd_proxy = None;
                        state.session_handle = None;
                        if matches!(e, AppError::PermissionRequired(_)) {
                            state.denied = true;
                            state.last_message = Some(e.to_string());
                        }
                        Err(e)
                    }
                }
            }
            MouseBackendKind::Unsupported => Err(AppError::Unsupported(
                "Mouse movement is unavailable in your current Linux desktop session. Keep Awake mode is still available."
                    .into(),
            )),
        }
    }

    fn move_relative(&self, dx: i32, dy: i32) -> Result<(), AppError> {
        match self.backend {
            MouseBackendKind::X11XTest => {
                let mut slot = self.x11_state.lock().unwrap();
                if slot.is_none() {
                    *slot = Some(X11Handles::open()?);
                }
                slot.as_ref().unwrap().move_relative(dx, dy)
            }
            MouseBackendKind::WaylandPortal => {
                let (rd_proxy, handle) = {
                    let state = self.wayland_state.lock().unwrap();
                    match (state.rd_proxy.clone(), state.session_handle.clone()) {
                        (Some(p), Some(h)) => (p, h),
                        _ => {
                            return Err(AppError::PermissionRequired(
                                "Pointer access is not active. Grant permission to use mouse movement on Wayland."
                                    .into(),
                            ));
                        }
                    }
                };

                let opts: HashMap<&str, Value<'_>> = HashMap::new();
                let res = rd_proxy
                    .call::<_, _, ()>(
                        "NotifyPointerMotion",
                        &(&handle, opts, dx as f64, dy as f64),
                    )
                    .map_err(|e| {
                        AppError::MouseError(format!("Wayland pointer motion failed: {e}"))
                    });

                if res.is_err() {
                    // Compositor may have closed the portal session. Clear handle so UI prompts cleanly.
                    let mut state = self.wayland_state.lock().unwrap();
                    state.session_handle = None;
                    state.rd_proxy = None;
                    state.conn = None;
                }
                res
            }
            MouseBackendKind::Unsupported => Err(AppError::Unsupported(
                "Mouse movement is unavailable in this desktop session.".into(),
            )),
        }
    }

    fn release(&self) {
        match self.backend {
            MouseBackendKind::X11XTest => {
                let mut slot = self.x11_state.lock().unwrap();
                slot.take();
            }
            MouseBackendKind::WaylandPortal => {
                let (conn, handle) = {
                    let mut state = self.wayland_state.lock().unwrap();
                    state.denied = false;
                    state.rd_proxy = None;
                    (state.conn.take(), state.session_handle.take())
                };
                if let (Some(c), Some(h)) = (conn, handle) {
                    close_portal_session_best_effort(&c, &h);
                }
            }
            MouseBackendKind::Unsupported => {}
        }
    }
}

impl Drop for LinuxMouseManager {
    fn drop(&mut self) {
        self.release();
    }
}

fn check_wayland_pointer_portal_available() -> bool {
    let conn = match Connection::session() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let proxy = match Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.RemoteDesktop",
    ) {
        Ok(p) => p,
        Err(_) => return false,
    };
    proxy
        .get_property::<u32>("AvailableDeviceTypes")
        .map(|mask| (mask & DEVICE_TYPE_POINTER) != 0)
        .unwrap_or(false)
}

fn make_portal_token(prefix: &str) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}_{}", &id[..12])
}

fn subscribe_portal_response(
    conn: &Connection,
    req_path: &str,
) -> Result<zbus::blocking::proxy::SignalIterator<'static>, AppError> {
    let req_proxy = Proxy::new(
        conn,
        "org.freedesktop.portal.Desktop",
        req_path.to_string(),
        "org.freedesktop.portal.Request",
    )
    .map_err(|e| AppError::MouseError(format!("Portal request proxy failed: {e}")))?;

    req_proxy
        .receive_signal("Response")
        .map_err(|e| AppError::MouseError(format!("Failed to listen for portal response: {e}")))
}

fn await_portal_response(
    mut iter: zbus::blocking::proxy::SignalIterator<'static>,
    timeout: Duration,
) -> Result<(u32, HashMap<String, OwnedValue>), AppError> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(iter.next());
    });

    let msg = rx
        .recv_timeout(timeout)
        .map_err(|_| {
            AppError::PermissionRequired("Timed out waiting for portal permission dialog.".into())
        })?
        .ok_or_else(|| AppError::MouseError("Portal response channel closed unexpectedly.".into()))?;

    msg.body()
        .deserialize::<(u32, HashMap<String, OwnedValue>)>()
        .map_err(|e| AppError::MouseError(format!("Invalid portal response payload: {e}")))
}

fn extract_string_result(results: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = results.get(key)?;
    if let Ok(s) = <&str>::try_from(val) {
        return Some(s.to_string());
    }
    if let Ok(p) = <&zbus::zvariant::ObjectPath<'_>>::try_from(val) {
        return Some(p.as_str().to_string());
    }
    String::try_from(val.clone()).ok()
}

fn close_portal_session_best_effort(conn: &Connection, handle: &OwnedObjectPath) {
    if let Ok(proxy) = Proxy::new(
        conn,
        "org.freedesktop.portal.Desktop",
        handle.as_str(),
        "org.freedesktop.portal.Session",
    ) {
        let _: Result<(), _> = proxy.call("Close", &());
    }
}
