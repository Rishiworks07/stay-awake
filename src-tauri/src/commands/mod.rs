use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

use crate::platform::{build_capabilities, PlatformServices};
use crate::session::SessionManager;
use crate::storage::Storage;
use crate::types::{
    AppError, AppSettings, BatteryStatus, CommandError, PlatformCapabilities, SessionSnapshot,
    SessionStats, StartSessionRequest,
};

#[cfg(target_os = "linux")]
use crate::platform::linux::shortcuts::{GlobalShortcutManager, ShortcutAction};
#[cfg(target_os = "windows")]
use crate::platform::windows::shortcuts::{GlobalShortcutManager, ShortcutAction};

pub struct AppState {
    pub services: Arc<PlatformServices>,
    pub storage: Arc<Storage>,
    pub session: Arc<SessionManager>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub shortcuts: Arc<GlobalShortcutManager>,
}

impl AppState {
    pub fn capabilities(&self) -> PlatformCapabilities {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let sc = self.shortcuts.status();
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        return build_capabilities(
            &self.services,
            sc.backend,
            sc.supported,
            sc.active,
            sc.message,
        );

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        build_capabilities(
            &self.services,
            "Unavailable".into(),
            false,
            false,
            "Global shortcuts are not implemented on this platform yet.".into(),
        )
    }

    pub fn emit_capabilities(&self, app: &AppHandle) {
        let caps = self.capabilities();
        let _ = app.emit("capabilities-changed", &caps);
    }

    pub fn handle_shortcut_action(&self, app: &AppHandle, action: ShortcutActionKind) {
        match action {
            ShortcutActionKind::Toggle => {
                let snap = self.session.snapshot();
                if matches!(
                    snap.state,
                    crate::types::SessionState::Active | crate::types::SessionState::Paused
                ) {
                    let _ = self.session.stop();
                } else if let Ok(settings) = self.storage.load_settings() {
                    let req = StartSessionRequest {
                        mode: snap.mode,
                        duration_seconds: settings.default_duration_seconds,
                        prevent_system_sleep: settings.prevent_system_sleep,
                        prevent_display_sleep: settings.prevent_display_sleep,
                    };
                    if let Err(err) = self.session.start(req, &settings) {
                        let _ = app.emit("app-error", CommandError::from(err));
                    } else if settings.notifications_enabled {
                        crate::send_desktop_notification(
                            app,
                            "Stay Awake",
                            "Session started via global shortcut.",
                        );
                    }
                }
            }
            ShortcutActionKind::PauseResume => {
                let snap = self.session.snapshot();
                let res = if snap.state == crate::types::SessionState::Active {
                    self.session.pause()
                } else if snap.state == crate::types::SessionState::Paused {
                    self.session.resume()
                } else {
                    return;
                };
                if let Err(err) = res {
                    let _ = app.emit("app-error", CommandError::from(err));
                }
            }
            ShortcutActionKind::Stop => {
                let _ = self.session.stop();
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ShortcutActionKind {
    Toggle,
    PauseResume,
    Stop,
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, Arc<AppState>>) -> SessionSnapshot {
    state.session.snapshot()
}

#[tauri::command]
pub fn get_capabilities(state: State<'_, Arc<AppState>>) -> PlatformCapabilities {
    state.capabilities()
}

#[tauri::command]
pub fn get_battery(state: State<'_, Arc<AppState>>) -> BatteryStatus {
    state.services.battery.read_status()
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettings, CommandError> {
    state.storage.load_settings().map_err(Into::into)
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<AppSettings, CommandError> {
    // Preserve backend-managed restore token if the frontend omitted it.
    let existing = state.storage.load_settings().map_err(CommandError::from)?;
    let mut next = settings;
    if next.wayland_restore_token.is_none() {
        next.wayland_restore_token = existing.wayland_restore_token.clone();
    }

    state.storage.save_settings(&next).map_err(CommandError::from)?;

    // Sync OS launch-at-startup flag cleanly (best-effort).
    if next.launch_at_startup != existing.launch_at_startup {
        let autostart = app.autolaunch();
        if next.launch_at_startup {
            let _ = autostart.enable();
        } else {
            let _ = autostart.disable();
        }
    }

    // Apply shortcut changes only if toggled or bindings changed.
    let shortcuts_changed = next.global_shortcut_enabled != existing.global_shortcut_enabled
        || next.global_shortcut != existing.global_shortcut
        || next.pause_shortcut != existing.pause_shortcut
        || next.stop_shortcut != existing.stop_shortcut;

    if shortcuts_changed {
        let _ = apply_shortcuts_internal(&app, &state, &next);
        state.emit_capabilities(&app);
    }

    Ok(next)
}

#[tauri::command]
pub fn get_stats(state: State<'_, Arc<AppState>>) -> Result<SessionStats, CommandError> {
    state.storage.get_stats().map_err(Into::into)
}

#[tauri::command]
pub fn clear_stats(state: State<'_, Arc<AppState>>) -> Result<SessionStats, CommandError> {
    state.storage.clear_sessions().map_err(CommandError::from)?;
    state.storage.get_stats().map_err(Into::into)
}

#[tauri::command]
pub async fn start_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    request: StartSessionRequest,
) -> Result<SessionSnapshot, CommandError> {
    let state_arc = state.inner().clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = state_arc.storage.load_settings()?;

        // If mouse movement is needed and backend isn't ready yet, prompt via official OS dialog.
        if request.mode.uses_mouse()
            && state_arc.services.mouse.is_supported()
            && !state_arc.services.mouse.is_ready()
        {
            match state_arc
                .services
                .mouse
                .prepare(settings.wayland_restore_token.clone())
            {
                Ok(new_token) => {
                    if let Some(tok) = new_token {
                        let _ = state_arc.storage.update_restore_token(Some(tok));
                    }
                    state_arc.emit_capabilities(&app_clone);
                }
                Err(err) => {
                    state_arc.emit_capabilities(&app_clone);
                    return Err(err);
                }
            }
        }

        let snap = state_arc.session.start(request, &settings)?;
        if settings.notifications_enabled {
            crate::send_desktop_notification(
                &app_clone,
                "Stay Awake",
                "Session started. Your device will stay ready.",
            );
        }
        Ok::<SessionSnapshot, AppError>(snap)
    })
    .await
    .map_err(|e| CommandError::from(AppError::Internal(e.to_string())))?
    .map_err(Into::into)
}

#[tauri::command]
pub fn pause_session(state: State<'_, Arc<AppState>>) -> Result<SessionSnapshot, CommandError> {
    state.session.pause().map_err(Into::into)
}

#[tauri::command]
pub fn resume_session(state: State<'_, Arc<AppState>>) -> Result<SessionSnapshot, CommandError> {
    state.session.resume().map_err(Into::into)
}

#[tauri::command]
pub fn stop_session(state: State<'_, Arc<AppState>>) -> SessionSnapshot {
    state.session.stop()
}

#[tauri::command]
pub async fn restart_session(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<SessionSnapshot, CommandError> {
    let state_arc = state.inner().clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = state_arc.storage.load_settings()?;
        let snap = state_arc.session.restart(&settings)?;
        state_arc.emit_capabilities(&app_clone);
        Ok::<SessionSnapshot, AppError>(snap)
    })
    .await
    .map_err(|e| CommandError::from(AppError::Internal(e.to_string())))?
    .map_err(Into::into)
}

#[tauri::command]
pub async fn request_mouse_permission(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<PlatformCapabilities, CommandError> {
    let state_arc = state.inner().clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = state_arc.storage.load_settings()?;
        let new_token = state_arc
            .services
            .mouse
            .prepare(settings.wayland_restore_token.clone())?;
        if let Some(tok) = new_token {
            let _ = state_arc.storage.update_restore_token(Some(tok));
        }
        let caps = state_arc.capabilities();
        let _ = app_clone.emit("capabilities-changed", &caps);
        Ok::<PlatformCapabilities, AppError>(caps)
    })
    .await
    .map_err(|e| CommandError::from(AppError::Internal(e.to_string())))?
    .map_err(Into::into)
}

#[tauri::command]
pub fn revoke_mouse_permission(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<PlatformCapabilities, CommandError> {
    // Stop active session if it relies on mouse movement.
    if state.session.snapshot().mode.uses_mouse() {
        let _ = state.session.stop();
    }
    state.services.mouse.release();
    let _ = state.storage.update_restore_token(None);
    let caps = state.capabilities();
    let _ = app.emit("capabilities-changed", &caps);
    Ok(caps)
}

#[tauri::command]
pub async fn apply_global_shortcuts(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<PlatformCapabilities, CommandError> {
    let state_arc = state.inner().clone();
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = state_arc.storage.load_settings()?;
        apply_shortcuts_internal(&app_clone, &state_arc, &settings)?;
        let caps = state_arc.capabilities();
        let _ = app_clone.emit("capabilities-changed", &caps);
        Ok::<PlatformCapabilities, AppError>(caps)
    })
    .await
    .map_err(|e| CommandError::from(AppError::Internal(e.to_string())))?
    .map_err(Into::into)
}

fn apply_shortcuts_internal(
    app: &AppHandle,
    state: &Arc<AppState>,
    settings: &AppSettings,
) -> Result<(), AppError> {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let weak_state = Arc::downgrade(state);
        let app_handle = app.clone();
        state.shortcuts.apply(
            app,
            settings.global_shortcut_enabled,
            &settings.global_shortcut,
            &settings.pause_shortcut,
            &settings.stop_shortcut,
            move |action| {
                if let Some(st) = weak_state.upgrade() {
                    let kind = match action {
                        ShortcutAction::Toggle => ShortcutActionKind::Toggle,
                        ShortcutAction::PauseResume => ShortcutActionKind::PauseResume,
                        ShortcutAction::Stop => ShortcutActionKind::Stop,
                    };
                    st.handle_shortcut_action(&app_handle, kind);
                }
            },
        )?;
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (app, state, settings);
        Ok(())
    }
}
