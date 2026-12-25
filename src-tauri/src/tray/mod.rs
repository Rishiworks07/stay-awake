use std::sync::Mutex;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::types::{SessionMode, SessionSnapshot, SessionState};

const ICON_IDLE: &[u8] = include_bytes!("../../icons/tray-idle.png");
const ICON_ACTIVE: &[u8] = include_bytes!("../../icons/tray-active.png");
const ICON_PAUSED: &[u8] = include_bytes!("../../icons/tray-paused.png");
const ICON_ERROR: &[u8] = include_bytes!("../../icons/tray-error.png");

pub struct TrayController {
    tray: Mutex<Option<TrayIcon>>,
    keep_awake_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    mouse_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    pause_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    stop_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    last_visual_key: Mutex<Option<String>>,
}

impl TrayController {
    pub fn new() -> Self {
        Self {
            tray: Mutex::new(None),
            keep_awake_item: Mutex::new(None),
            mouse_item: Mutex::new(None),
            pause_item: Mutex::new(None),
            stop_item: Mutex::new(None),
            last_visual_key: Mutex::new(None),
        }
    }

    pub fn init(
        &self,
        app: &AppHandle,
        on_menu_action: impl Fn(&str) + Send + Sync + 'static,
    ) -> tauri::Result<()> {
        let open_item = MenuItem::with_id(app, "open", "Open Stay Awake", true, None::<&str>)?;
        let sep1 = PredefinedMenuItem::separator(app)?;
        let keep_awake_item =
            MenuItem::with_id(app, "toggle_keep_awake", "Enable Keep Awake", true, None::<&str>)?;
        let mouse_item =
            MenuItem::with_id(app, "toggle_mouse", "Enable Mouse Movement", true, None::<&str>)?;
        let sep2 = PredefinedMenuItem::separator(app)?;
        let pause_item = MenuItem::with_id(app, "pause_resume", "Pause Session", false, None::<&str>)?;
        let stop_item = MenuItem::with_id(app, "stop", "Stop Session", false, None::<&str>)?;
        let sep3 = PredefinedMenuItem::separator(app)?;
        let quit_item = MenuItem::with_id(app, "quit", "Quit Stay Awake", true, None::<&str>)?;

        let menu = Menu::with_items(
            app,
            &[
                &open_item,
                &sep1,
                &keep_awake_item,
                &mouse_item,
                &sep2,
                &pause_item,
                &stop_item,
                &sep3,
                &quit_item,
            ],
        )?;

        let icon = Image::from_bytes(ICON_IDLE)?;
        let on_menu_action = std::sync::Arc::new(on_menu_action);

        let tray = TrayIconBuilder::with_id("stay-awake-tray")
            .icon(icon)
            .tooltip("Stay Awake — Idle")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event({
                let cb = on_menu_action.clone();
                move |_app, event| {
                    cb(event.id().as_ref());
                }
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main_window(tray.app_handle());
                }
            })
            .build(app)?;

        *self.tray.lock().unwrap() = Some(tray);
        *self.keep_awake_item.lock().unwrap() = Some(keep_awake_item);
        *self.mouse_item.lock().unwrap() = Some(mouse_item);
        *self.pause_item.lock().unwrap() = Some(pause_item);
        *self.stop_item.lock().unwrap() = Some(stop_item);
        Ok(())
    }

    pub fn sync_snapshot(&self, snap: &SessionSnapshot) {
        let visual_key = format!(
            "{:?}:{:?}:{}:{}",
            snap.state,
            snap.mode,
            snap.system_awake_active || snap.display_awake_active,
            snap.mouse_active
        );

        let active_or_paused = matches!(snap.state, SessionState::Active | SessionState::Paused);
        let power_on = active_or_paused && snap.mode.uses_power();
        let mouse_on = active_or_paused && snap.mode.uses_mouse();

        // Always keep tooltip concise and accurate.
        if let Ok(tray_guard) = self.tray.lock() {
            if let Some(tray) = tray_guard.as_ref() {
                let tooltip = format_tooltip(snap);
                let _ = tray.set_tooltip(Some(tooltip));
            }
        }

        // Only swap icon bytes & menu labels when state/mode actually changes.
        let mut last = self.last_visual_key.lock().unwrap();
        if last.as_deref() == Some(visual_key.as_str()) {
            return;
        }
        *last = Some(visual_key);
        drop(last);

        let icon_bytes = match snap.state {
            SessionState::Active => ICON_ACTIVE,
            SessionState::Paused => ICON_PAUSED,
            SessionState::Error | SessionState::PermissionRequired | SessionState::Unsupported => {
                ICON_ERROR
            }
            SessionState::Idle | SessionState::Completed => ICON_IDLE,
        };

        if let Ok(tray_guard) = self.tray.lock() {
            if let Some(tray) = tray_guard.as_ref() {
                if let Ok(img) = Image::from_bytes(icon_bytes) {
                    let _ = tray.set_icon(Some(img));
                }
            }
        }

        if let Some(item) = self.keep_awake_item.lock().unwrap().as_ref() {
            let label = if power_on {
                "Disable Keep Awake"
            } else {
                "Enable Keep Awake"
            };
            let _ = item.set_text(label);
        }

        if let Some(item) = self.mouse_item.lock().unwrap().as_ref() {
            let label = if mouse_on {
                "Disable Mouse Movement"
            } else {
                "Enable Mouse Movement"
            };
            let _ = item.set_text(label);
        }

        if let Some(item) = self.pause_item.lock().unwrap().as_ref() {
            let label = if snap.state == SessionState::Paused {
                "Resume Session"
            } else {
                "Pause Session"
            };
            let _ = item.set_text(label);
            let _ = item.set_enabled(active_or_paused);
        }

        if let Some(item) = self.stop_item.lock().unwrap().as_ref() {
            let _ = item.set_enabled(active_or_paused);
        }
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn format_tooltip(snap: &SessionSnapshot) -> String {
    let mode_label = match snap.mode {
        SessionMode::KeepAwake => "Keep Awake",
        SessionMode::MouseJiggler => "Mouse Jiggler",
        SessionMode::Combined => "Combined",
    };

    match snap.state {
        SessionState::Idle => "Stay Awake — Idle".to_string(),
        SessionState::Completed => "Stay Awake — Session completed".to_string(),
        SessionState::Paused => format!("Stay Awake — Paused ({mode_label})"),
        SessionState::PermissionRequired => "Stay Awake — Permission required".to_string(),
        SessionState::Unsupported => "Stay Awake — Unsupported feature".to_string(),
        SessionState::Error => "Stay Awake — Attention needed".to_string(),
        SessionState::Active => match snap.remaining_seconds {
            Some(rem) => {
                let mins = (rem + 59) / 60;
                if mins >= 60 {
                    format!("Stay Awake — Active · {mode_label} ({}h {}m left)", mins / 60, mins % 60)
                } else {
                    format!("Stay Awake — Active · {mode_label} ({mins}m left)")
                }
            }
            None => format!("Stay Awake — Active · {mode_label} (Unlimited)"),
        },
    }
}
