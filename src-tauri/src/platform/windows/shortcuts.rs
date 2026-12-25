use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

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
    active: bool,
    message: String,
}

impl GlobalShortcutManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(ShortcutInner {
                active: false,
                message: "Global shortcuts are supported via Windows RegisterHotKey.".into(),
            }),
        }
    }

    pub fn status(&self) -> ShortcutStatus {
        let s = self.state.lock().unwrap();
        ShortcutStatus {
            backend: "Windows Global Hotkey".to_string(),
            supported: true,
            active: s.active,
            message: s.message.clone(),
        }
    }

    pub fn clear(&self, app: &AppHandle) {
        let _ = app.global_shortcut().unregister_all();
        let mut s = self.state.lock().unwrap();
        s.active = false;
        s.message = "Global shortcuts are disabled.".to_string();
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
            backend: "Windows Global Hotkey".to_string(),
            supported: true,
            active: s.active,
            message: s.message.clone(),
        })
    }
}

pub fn init_shortcut_plugin(app: &mut tauri::App) {
    let _ = app
        .app_handle()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());
}
