use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;

mod commands;
mod mouse;
mod platform;
mod power;
mod session;
mod storage;
mod tray;
mod types;

use commands::AppState;
use mouse::MouseManager;
use platform::create_platform_services;
use power::PowerManager;
use session::{SessionCallbacks, SessionManager};
use storage::Storage;
use tray::{show_main_window, TrayController};
use types::{CommandError, SessionMode, SessionState, StartSessionRequest};

pub fn send_desktop_notification(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn run() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init();

    let tray_controller = Arc::new(TrayController::new());

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup({
            let tray_controller = tray_controller.clone();
            move |app| {
                #[cfg(target_os = "linux")]
                platform::linux::shortcuts::init_shortcut_plugin(app);
                #[cfg(target_os = "windows")]
                platform::windows::shortcuts::init_shortcut_plugin(app);

                let data_dir = app
                    .path()
                    .app_data_dir()
                    .unwrap_or_else(|_| std::env::temp_dir().join("stay-awake"));
                let db_path = data_dir.join("stay-awake.db");
                let storage = Arc::new(
                    Storage::open(&db_path)
                        .expect("Failed to initialize local SQLite database"),
                );
                let initial_settings = storage.load_settings().unwrap_or_default();

                let services = Arc::new(create_platform_services());
                let power_mgr = Arc::new(PowerManager::new(Arc::new(PowerAdapter(services.clone()))));
                let mouse_mgr = Arc::new(MouseManager::new(Arc::new(MouseAdapter(services.clone()))));

                let app_handle = app.handle().clone();
                let tray_for_cb = tray_controller.clone();
                let storage_for_cb = storage.clone();

                let callbacks = SessionCallbacks {
                    on_snapshot: Arc::new({
                        let app_h = app_handle.clone();
                        let tray_c = tray_for_cb.clone();
                        move |snap| {
                            tray_c.sync_snapshot(&snap);
                            let _ = app_h.emit("session-changed", &snap);
                        }
                    }),
                    on_completed: Arc::new({
                        let app_h = app_handle.clone();
                        let st = storage_for_cb.clone();
                        move |mode, dur_secs| {
                            if let Ok(settings) = st.load_settings() {
                                if settings.notifications_enabled {
                                    let label = match mode {
                                        SessionMode::KeepAwake => "Keep Awake",
                                        SessionMode::MouseJiggler => "Mouse Jiggler",
                                        SessionMode::Combined => "Combined",
                                    };
                                    let mins = (dur_secs + 59) / 60;
                                    send_desktop_notification(
                                        &app_h,
                                        "Stay Awake — Session Completed",
                                        &format!(
                                            "{label} ran for {mins} min. Normal sleep behavior has been restored."
                                        ),
                                    );
                                }
                            }
                        }
                    }),
                    on_error: Arc::new({
                        let app_h = app_handle.clone();
                        move |err| {
                            let _ = app_h.emit("app-error", CommandError::from(err));
                        }
                    }),
                };

                let session_mgr = Arc::new(SessionManager::new(
                    power_mgr,
                    mouse_mgr,
                    storage.clone(),
                    callbacks,
                ));

                #[cfg(target_os = "linux")]
                let shortcuts = Arc::new(platform::linux::shortcuts::GlobalShortcutManager::new());
                #[cfg(target_os = "windows")]
                let shortcuts = Arc::new(platform::windows::shortcuts::GlobalShortcutManager::new());

                let app_state = Arc::new(AppState {
                    services: services.clone(),
                    storage: storage.clone(),
                    session: session_mgr.clone(),
                    #[cfg(any(target_os = "linux", target_os = "windows"))]
                    shortcuts,
                });

                app.manage(app_state.clone());

                // Build system tray with live menu wired to SessionManager.
                let tray_app = app.handle().clone();
                let tray_state = app_state.clone();
                if let Err(err) = tray_controller.init(app.handle(), move |id| {
                    handle_tray_action(&tray_app, &tray_state, id);
                }) {
                    log::warn!("System tray unavailable: {err}");
                } else {
                    tray_controller.sync_snapshot(&session_mgr.snapshot());
                }

                // Honor start_minimized setting or --minimized autostart arg.
                let launched_minimized = std::env::args().any(|a| a == "--minimized");
                if (initial_settings.start_minimized || launched_minimized)
                    && initial_settings.minimize_to_tray
                {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.hide();
                    }
                }

                // Periodic lightweight battery monitor (every 15 seconds, near-zero CPU).
                let bat_app = app.handle().clone();
                let bat_services = services.clone();
                tauri::async_runtime::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_secs(15));
                    loop {
                        interval.tick().await;
                        let status = bat_services.battery.read_status();
                        let _ = bat_app.emit("battery-changed", &status);
                    }
                });

                // Only auto-activate global shortcuts on X11 and Windows (never pop unsolicited portal dialogs on Wayland startup).
                #[cfg(target_os = "linux")]
                if initial_settings.global_shortcut_enabled
                    && platform::linux::is_x11_session()
                {
                    let weak = Arc::downgrade(&app_state);
                    let sc_app = app.handle().clone();
                    let _ = app_state.shortcuts.apply(
                        app.handle(),
                        true,
                        &initial_settings.global_shortcut,
                        &initial_settings.pause_shortcut,
                        &initial_settings.stop_shortcut,
                        move |action| {
                            if let Some(st) = weak.upgrade() {
                                let kind = match action {
                                    platform::linux::shortcuts::ShortcutAction::Toggle => {
                                        commands::ShortcutActionKind::Toggle
                                    }
                                    platform::linux::shortcuts::ShortcutAction::PauseResume => {
                                        commands::ShortcutActionKind::PauseResume
                                    }
                                    platform::linux::shortcuts::ShortcutAction::Stop => {
                                        commands::ShortcutActionKind::Stop
                                    }
                                };
                                st.handle_shortcut_action(&sc_app, kind);
                            }
                        },
                    );
                }

                #[cfg(target_os = "windows")]
                if initial_settings.global_shortcut_enabled {
                    let weak = Arc::downgrade(&app_state);
                    let sc_app = app.handle().clone();
                    let _ = app_state.shortcuts.apply(
                        app.handle(),
                        true,
                        &initial_settings.global_shortcut,
                        &initial_settings.pause_shortcut,
                        &initial_settings.stop_shortcut,
                        move |action| {
                            if let Some(st) = weak.upgrade() {
                                let kind = match action {
                                    platform::windows::shortcuts::ShortcutAction::Toggle => {
                                        commands::ShortcutActionKind::Toggle
                                    }
                                    platform::windows::shortcuts::ShortcutAction::PauseResume => {
                                        commands::ShortcutActionKind::PauseResume
                                    }
                                    platform::windows::shortcuts::ShortcutAction::Stop => {
                                        commands::ShortcutActionKind::Stop
                                    }
                                };
                                st.handle_shortcut_action(&sc_app, kind);
                            }
                        },
                    );
                }

                Ok(())
            }
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<Arc<AppState>>();
                let minimize_to_tray = state
                    .storage
                    .load_settings()
                    .map(|s| s.minimize_to_tray)
                    .unwrap_or(true);

                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    clean_shutdown(&window.app_handle(), &state);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_capabilities,
            commands::get_battery,
            commands::get_settings,
            commands::update_settings,
            commands::get_stats,
            commands::clear_stats,
            commands::start_session,
            commands::pause_session,
            commands::resume_session,
            commands::stop_session,
            commands::restart_session,
            commands::request_mouse_permission,
            commands::revoke_mouse_permission,
            commands::apply_global_shortcuts,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Stay Awake")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }) {
                if let Some(state) = app_handle.try_state::<Arc<AppState>>() {
                    clean_shutdown(app_handle, &state);
                }
            }
        });
}

fn clean_shutdown(app: &AppHandle, state: &Arc<AppState>) {
    state.session.shutdown();
    state.services.mouse.release();
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    state.shortcuts.clear(app);
    let _ = app;
}

fn handle_tray_action(app: &AppHandle, state: &Arc<AppState>, id: &str) {
    match id {
        "open" => show_main_window(app),
        "toggle_keep_awake" => {
            let snap = state.session.snapshot();
            let active_or_paused =
                matches!(snap.state, SessionState::Active | SessionState::Paused);
            let power_on = active_or_paused && snap.mode.uses_power();
            let mouse_on = active_or_paused && snap.mode.uses_mouse();

            if power_on {
                if mouse_on {
                    // Switch down to mouse-only cleanly.
                    let st = state.clone();
                    let app_h = app.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let _ = st.session.stop();
                        if let Ok(settings) = st.storage.load_settings() {
                            let req = StartSessionRequest {
                                mode: SessionMode::MouseJiggler,
                                duration_seconds: settings.default_duration_seconds,
                                prevent_system_sleep: settings.prevent_system_sleep,
                                prevent_display_sleep: settings.prevent_display_sleep,
                            };
                            if let Err(err) = st.session.start(req, &settings) {
                                let _ = app_h.emit("app-error", CommandError::from(err));
                            }
                        }
                    });
                } else {
                    let _ = state.session.stop();
                }
            } else {
                let target_mode = if mouse_on {
                    SessionMode::Combined
                } else {
                    SessionMode::KeepAwake
                };
                let st = state.clone();
                let app_h = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if active_or_paused {
                        let _ = st.session.stop();
                    }
                    if let Ok(settings) = st.storage.load_settings() {
                        let req = StartSessionRequest {
                            mode: target_mode,
                            duration_seconds: settings.default_duration_seconds,
                            prevent_system_sleep: settings.prevent_system_sleep || !settings.prevent_display_sleep,
                            prevent_display_sleep: settings.prevent_display_sleep,
                        };
                        if let Err(err) = st.session.start(req, &settings) {
                            let _ = app_h.emit("app-error", CommandError::from(err));
                            show_main_window(&app_h);
                        }
                    }
                });
            }
        }
        "toggle_mouse" => {
            let snap = state.session.snapshot();
            let active_or_paused =
                matches!(snap.state, SessionState::Active | SessionState::Paused);
            let power_on = active_or_paused && snap.mode.uses_power();
            let mouse_on = active_or_paused && snap.mode.uses_mouse();

            if mouse_on {
                if power_on {
                    let st = state.clone();
                    let app_h = app.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let _ = st.session.stop();
                        if let Ok(settings) = st.storage.load_settings() {
                            let req = StartSessionRequest {
                                mode: SessionMode::KeepAwake,
                                duration_seconds: settings.default_duration_seconds,
                                prevent_system_sleep: settings.prevent_system_sleep,
                                prevent_display_sleep: settings.prevent_display_sleep,
                            };
                            if let Err(err) = st.session.start(req, &settings) {
                                let _ = app_h.emit("app-error", CommandError::from(err));
                            }
                        }
                    });
                } else {
                    let _ = state.session.stop();
                }
            } else {
                let target_mode = if power_on {
                    SessionMode::Combined
                } else {
                    SessionMode::MouseJiggler
                };
                let st = state.clone();
                let app_h = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Ok(settings) = st.storage.load_settings() {
                        if st.services.mouse.is_supported() && !st.services.mouse.is_ready() {
                            match st
                                .services
                                .mouse
                                .prepare(settings.wayland_restore_token.clone())
                            {
                                Ok(new_tok) => {
                                    if let Some(tok) = new_tok {
                                        let _ = st.storage.update_restore_token(Some(tok));
                                    }
                                    st.emit_capabilities(&app_h);
                                }
                                Err(err) => {
                                    st.emit_capabilities(&app_h);
                                    let _ = app_h.emit("app-error", CommandError::from(err));
                                    show_main_window(&app_h);
                                    return;
                                }
                            }
                        }
                        if active_or_paused {
                            let _ = st.session.stop();
                        }
                        let req = StartSessionRequest {
                            mode: target_mode,
                            duration_seconds: settings.default_duration_seconds,
                            prevent_system_sleep: settings.prevent_system_sleep,
                            prevent_display_sleep: settings.prevent_display_sleep,
                        };
                        if let Err(err) = st.session.start(req, &settings) {
                            let _ = app_h.emit("app-error", CommandError::from(err));
                            show_main_window(&app_h);
                        }
                    }
                });
            }
        }
        "pause_resume" => {
            let snap = state.session.snapshot();
            let res = if snap.state == SessionState::Active {
                state.session.pause()
            } else if snap.state == SessionState::Paused {
                state.session.resume()
            } else {
                return;
            };
            if let Err(err) = res {
                let _ = app.emit("app-error", CommandError::from(err));
            }
        }
        "stop" => {
            let _ = state.session.stop();
        }
        "quit" => {
            clean_shutdown(app, state);
            app.exit(0);
        }
        _ => {}
    }
}

struct PowerAdapter(Arc<platform::PlatformServices>);

impl platform::PlatformPower for PowerAdapter {
    fn acquire_inhibition(
        &self,
        prevent_system_sleep: bool,
        prevent_display_sleep: bool,
        reason: &str,
    ) -> Result<Box<dyn platform::PowerGuard>, types::AppError> {
        self.0
            .power
            .acquire_inhibition(prevent_system_sleep, prevent_display_sleep, reason)
    }

    fn detect_backends(&self) -> Vec<String> {
        self.0.power.detect_backends()
    }
}

struct MouseAdapter(Arc<platform::PlatformServices>);

impl platform::PlatformMouse for MouseAdapter {
    fn backend_name(&self) -> &str {
        self.0.mouse.backend_name()
    }
    fn support_status(&self) -> (types::MouseSupportStatus, String) {
        self.0.mouse.support_status()
    }
    fn is_supported(&self) -> bool {
        self.0.mouse.is_supported()
    }
    fn is_ready(&self) -> bool {
        self.0.mouse.is_ready()
    }
    fn prepare(&self, restore_token: Option<String>) -> Result<Option<String>, types::AppError> {
        self.0.mouse.prepare(restore_token)
    }
    fn move_relative(&self, dx: i32, dy: i32) -> Result<(), types::AppError> {
        self.0.mouse.move_relative(dx, dy)
    }
    fn release(&self) {
        self.0.mouse.release()
    }
}
