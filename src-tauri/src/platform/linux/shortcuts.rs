use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::{is_wayland_session, is_x11_session};
use crate::types::AppError;

#[derive(Debug, Clone)]
pub enum ShortcutAction {
    Toggle,
    PauseResume,
    Stop,
}

#[derive(Debug, Clone)]
pub struct ShortcutStatus {
    pub backend: String,
    pub supported: bool,
    pub active: bool,
    pub message: String,
}

pub struct GlobalShortcutManager {
    state: Mutex<ShortcutInner>,
}

struct ShortcutInner {
    backend: String,
    supported: bool,
    active: bool,
    message: String,
    stop_flag: Option<Arc<AtomicBool>>,
    portal_handle: Option<(Connection, OwnedObjectPath)>,
}

impl GlobalShortcutManager {
    pub fn new() -> Self {
        let (backend, supported, message) = if is_x11_session() {
            (
                "X11 Global Shortcut".to_string(),
                true,
                "Global shortcuts are supported on X11.".to_string(),
            )
        } else if is_wayland_session() && wayland_global_shortcuts_available() {
            (
                "Wayland GlobalShortcuts Portal".to_string(),
                true,
                "Enable to register shortcuts with your Wayland desktop portal.".to_string(),
            )
        } else {
            (
                "Unavailable".to_string(),
                false,
                "Global shortcuts are not supported by this desktop session.".to_string(),
            )
        };

        Self {
            state: Mutex::new(ShortcutInner {
                backend,
                supported,
                active: false,
                message,
                stop_flag: None,
                portal_handle: None,
            }),
        }
    }

    pub fn status(&self) -> ShortcutStatus {
        let s = self.state.lock().unwrap();
        ShortcutStatus {
            backend: s.backend.clone(),
            supported: s.supported,
            active: s.active,
            message: s.message.clone(),
        }
    }

    pub fn clear(&self, app: &AppHandle) {
        if is_x11_session() {
            let _ = app.global_shortcut().unregister_all();
        }
        let (stop_flag, portal_handle) = {
            let mut s = self.state.lock().unwrap();
            s.active = false;
            if s.supported {
                s.message = "Global shortcuts are disabled.".to_string();
            }
            (s.stop_flag.take(), s.portal_handle.take())
        };
        if let Some(flag) = stop_flag {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some((conn, handle)) = portal_handle {
            if let Ok(proxy) = Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                handle.as_str(),
                "org.freedesktop.portal.Session",
            ) {
                let _: Result<(), _> = proxy.call("Close", &());
            }
        }
    }

    pub fn apply(
        &self,
        app: &AppHandle,
        enabled: bool,
        toggle_binding: &str,
        pause_binding: &str,
        stop_binding: &str,
        on_action: impl Fn(ShortcutAction) + Send + Sync + 'static,
    ) -> Result<ShortcutStatus, AppError> {
        self.clear(app);
        if !enabled {
            return Ok(self.status());
        }

        if is_x11_session() {
            return self.apply_x11(app, toggle_binding, pause_binding, stop_binding, on_action);
        }

        if is_wayland_session() && wayland_global_shortcuts_available() {
            return self.apply_wayland_portal(
                toggle_binding,
                pause_binding,
                stop_binding,
                on_action,
            );
        }

        Err(AppError::Unsupported(
            "Global shortcuts are unavailable in this desktop session.".into(),
        ))
    }

    fn apply_x11(
        &self,
        app: &AppHandle,
        toggle_binding: &str,
        pause_binding: &str,
        stop_binding: &str,
        on_action: impl Fn(ShortcutAction) + Send + Sync + 'static,
    ) -> Result<ShortcutStatus, AppError> {
        let on_action = Arc::new(on_action);
        let mgr = app.global_shortcut();

        let entries: Vec<(&str, ShortcutAction)> = vec![
            (toggle_binding, ShortcutAction::Toggle),
            (pause_binding, ShortcutAction::PauseResume),
            (stop_binding, ShortcutAction::Stop),
        ];

        let mut registered = Vec::new();
        for (raw, action) in entries {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parsed: Shortcut = trimmed.parse().map_err(|e| {
                AppError::ShortcutError(format!("Invalid shortcut \"{trimmed}\": {e}"))
            })?;
            let cb = on_action.clone();
            mgr.on_shortcut(parsed, move |_app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    cb(action.clone());
                }
            })
            .map_err(|e| {
                let _ = mgr.unregister_all();
                AppError::ShortcutError(format!(
                    "Could not register shortcut \"{trimmed}\" (it may conflict with another app): {e}"
                ))
            })?;
            registered.push(trimmed.to_string());
        }

        let mut s = self.state.lock().unwrap();
        s.active = !registered.is_empty();
        s.message = if s.active {
            format!("Active: {}", registered.join(", "))
        } else {
            "No shortcuts configured.".into()
        };
        Ok(ShortcutStatus {
            backend: s.backend.clone(),
            supported: s.supported,
            active: s.active,
            message: s.message.clone(),
        })
    }

    fn apply_wayland_portal(
        &self,
        toggle_binding: &str,
        pause_binding: &str,
        stop_binding: &str,
        on_action: impl Fn(ShortcutAction) + Send + Sync + 'static,
    ) -> Result<ShortcutStatus, AppError> {
        let to_trigger = |s: &str| {
            s.replace("Ctrl", "CTRL")
                .replace("Shift", "SHIFT")
                .replace("Alt", "ALT")
                .replace(' ', "")
        };
        let toggle_trigger = to_trigger(toggle_binding);
        let pause_trigger = to_trigger(pause_binding);
        let stop_trigger = to_trigger(stop_binding);

        let conn = Connection::session()
            .map_err(|e| AppError::ShortcutError(format!("Session D-Bus unavailable: {e}")))?;

        let sender_unique = conn
            .unique_name()
            .ok_or_else(|| AppError::ShortcutError("Missing D-Bus unique name.".into()))?
            .as_str()
            .trim_start_matches(':')
            .replace('.', "_");

        let gs_proxy = Proxy::new(
            &conn,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.GlobalShortcuts",
        )
        .map_err(|e| {
            AppError::Unsupported(format!("GlobalShortcuts portal unavailable: {e}"))
        })?;

        // 1. CreateSession
        let create_tok = format!("sa_gs_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let sess_tok = format!("sa_gss_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let req_path = format!(
            "/org/freedesktop/portal/desktop/request/{sender_unique}/{create_tok}"
        );
        let req_proxy = Proxy::new(
            &conn,
            "org.freedesktop.portal.Desktop",
            req_path,
            "org.freedesktop.portal.Request",
        )
        .map_err(|e| AppError::ShortcutError(format!("Portal request error: {e}")))?;
        let create_iter = req_proxy
            .receive_signal("Response")
            .map_err(|e| AppError::ShortcutError(format!("Portal signal error: {e}")))?;

        let mut create_opts: HashMap<&str, Value<'_>> = HashMap::new();
        create_opts.insert("handle_token", Value::from(create_tok.as_str()));
        create_opts.insert("session_handle_token", Value::from(sess_tok.as_str()));
        let _: OwnedObjectPath = gs_proxy
            .call("CreateSession", &(create_opts,))
            .map_err(|e| AppError::ShortcutError(format!("CreateSession failed: {e}")))?;

        let (code, results) = recv_portal_response(create_iter, Duration::from_secs(30))?;
        if code != 0 {
            return Err(AppError::ShortcutError(
                "Global shortcuts session was declined.".into(),
            ));
        }
        let session_str = results
            .get("session_handle")
            .and_then(|v| {
                <&str>::try_from(v)
                    .ok()
                    .map(String::from)
                    .or_else(|| String::try_from(v.clone()).ok())
            })
            .ok_or_else(|| AppError::ShortcutError("Missing shortcut session handle.".into()))?;
        let session_handle = OwnedObjectPath::try_from(session_str.as_str())
            .map_err(|e| AppError::ShortcutError(format!("Invalid session handle: {e}")))?;

        // 2. BindShortcuts
        let bind_tok = format!("sa_gsb_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let bind_req_path = format!(
            "/org/freedesktop/portal/desktop/request/{sender_unique}/{bind_tok}"
        );
        let bind_req_proxy = Proxy::new(
            &conn,
            "org.freedesktop.portal.Desktop",
            bind_req_path,
            "org.freedesktop.portal.Request",
        )
        .map_err(|e| AppError::ShortcutError(format!("Bind request error: {e}")))?;
        let bind_iter = bind_req_proxy
            .receive_signal("Response")
            .map_err(|e| AppError::ShortcutError(format!("Bind signal error: {e}")))?;

        let mut shortcuts: Vec<(&str, HashMap<&str, Value<'_>>)> = Vec::new();
        let mut m1 = HashMap::new();
        m1.insert("description", Value::from("Toggle Stay Awake session"));
        m1.insert("preferred_trigger", Value::from(toggle_trigger.as_str()));
        shortcuts.push(("toggle_stay_awake", m1));

        let mut m2 = HashMap::new();
        m2.insert("description", Value::from("Pause or resume Stay Awake session"));
        m2.insert("preferred_trigger", Value::from(pause_trigger.as_str()));
        shortcuts.push(("pause_resume_stay_awake", m2));

        let mut m3 = HashMap::new();
        m3.insert("description", Value::from("Stop Stay Awake session"));
        m3.insert("preferred_trigger", Value::from(stop_trigger.as_str()));
        shortcuts.push(("stop_stay_awake", m3));

        let mut bind_opts: HashMap<&str, Value<'_>> = HashMap::new();
        bind_opts.insert("handle_token", Value::from(bind_tok.as_str()));
        let _: OwnedObjectPath = gs_proxy
            .call("BindShortcuts", &(&session_handle, shortcuts, "", bind_opts))
            .map_err(|e| AppError::ShortcutError(format!("BindShortcuts failed: {e}")))?;

        let (bind_code, _) = recv_portal_response(bind_iter, Duration::from_secs(60))?;
        if bind_code != 0 {
            if let Ok(p) = Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                session_handle.as_str(),
                "org.freedesktop.portal.Session",
            ) {
                let _: Result<(), _> = p.call("Close", &());
            }
            return Err(AppError::ShortcutError(
                "Global shortcuts registration was cancelled in the desktop dialog.".into(),
            ));
        }

        let activated = gs_proxy
            .receive_signal("Activated")
            .map_err(|e| AppError::ShortcutError(format!("Failed to watch Activated signal: {e}")))?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_for_thread = stop_flag.clone();
        let cb = Arc::new(on_action);

        std::thread::Builder::new()
            .name("stay-awake-wayland-shortcuts".into())
            .spawn(move || {
                for msg in activated {
                    if stop_for_thread.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok((_session, shortcut_id, _ts, _opts)) = msg
                        .body()
                        .deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>()
                    {
                        match shortcut_id.as_str() {
                            "toggle_stay_awake" => cb(ShortcutAction::Toggle),
                            "pause_resume_stay_awake" => cb(ShortcutAction::PauseResume),
                            "stop_stay_awake" => cb(ShortcutAction::Stop),
                            _ => {}
                        }
                    }
                }
            })
            .map_err(|e| AppError::ShortcutError(format!("Failed to spawn shortcut listener: {e}")))?;

        let mut s = self.state.lock().unwrap();
        s.active = true;
        s.stop_flag = Some(stop_flag);
        s.portal_handle = Some((conn, session_handle));
        s.message = "Registered with Wayland GlobalShortcuts Portal.".into();

        Ok(ShortcutStatus {
            backend: s.backend.clone(),
            supported: s.supported,
            active: s.active,
            message: s.message.clone(),
        })
    }
}

fn recv_portal_response(
    mut iter: zbus::blocking::proxy::SignalIterator<'static>,
    timeout: Duration,
) -> Result<(u32, HashMap<String, OwnedValue>), AppError> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(iter.next());
    });
    let msg = rx
        .recv_timeout(timeout)
        .map_err(|_| AppError::ShortcutError("Timed out waiting for portal shortcut dialog.".into()))?
        .ok_or_else(|| AppError::ShortcutError("Shortcut portal dialog closed unexpectedly.".into()))?;
    msg.body()
        .deserialize::<(u32, HashMap<String, OwnedValue>)>()
        .map_err(|e| AppError::ShortcutError(format!("Invalid portal response: {e}")))
}

fn wayland_global_shortcuts_available() -> bool {
    let conn = match Connection::session() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let proxy = match Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.GlobalShortcuts",
    ) {
        Ok(p) => p,
        Err(_) => return false,
    };
    proxy.get_property::<u32>("version").is_ok()
}

pub fn init_shortcut_plugin(app: &mut tauri::App) {
    if is_x11_session() {
        let _ = app
            .app_handle()
            .plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }
}
