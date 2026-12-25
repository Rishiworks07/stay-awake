use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    KeepAwake,
    MouseJiggler,
    Combined,
}

impl SessionMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::KeepAwake => "keep_awake",
            Self::MouseJiggler => "mouse_jiggler",
            Self::Combined => "combined",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "mouse_jiggler" => Self::MouseJiggler,
            "combined" => Self::Combined,
            _ => Self::KeepAwake,
        }
    }

    pub fn uses_power(&self) -> bool {
        matches!(self, Self::KeepAwake | Self::Combined)
    }

    pub fn uses_mouse(&self) -> bool {
        matches!(self, Self::MouseJiggler | Self::Combined)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Idle,
    Active,
    Paused,
    Completed,
    Unsupported,
    PermissionRequired,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementPattern {
    Micro,
    Horizontal,
    Vertical,
    Randomized,
}

impl MovementPattern {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Micro => "micro",
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Randomized => "randomized",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "horizontal" => Self::Horizontal,
            "vertical" => Self::Vertical,
            "randomized" => Self::Randomized,
            _ => Self::Micro,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::System => "system",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            "system" => Self::System,
            _ => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseSupportStatus {
    Ready,
    PermissionRequired,
    PermissionDenied,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub launch_at_startup: bool,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
    pub notifications_enabled: bool,
    pub theme: ThemeMode,
    pub prevent_system_sleep: bool,
    pub prevent_display_sleep: bool,
    /// `None` means indefinite / unlimited duration.
    pub default_duration_seconds: Option<u64>,
    pub movement_interval_seconds: u64,
    pub movement_distance_px: i32,
    pub movement_pattern: MovementPattern,
    pub restore_cursor: bool,
    pub global_shortcut_enabled: bool,
    pub global_shortcut: String,
    pub pause_shortcut: String,
    pub stop_shortcut: String,
    pub low_battery_warning_enabled: bool,
    pub low_battery_threshold: u8,
    pub warn_long_battery_session: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wayland_restore_token: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            launch_at_startup: false,
            minimize_to_tray: true,
            start_minimized: false,
            notifications_enabled: true,
            theme: ThemeMode::Dark,
            prevent_system_sleep: true,
            prevent_display_sleep: true,
            default_duration_seconds: Some(3600),
            movement_interval_seconds: 30,
            movement_distance_px: 4,
            movement_pattern: MovementPattern::Micro,
            restore_cursor: true,
            global_shortcut_enabled: false,
            global_shortcut: "Ctrl+Shift+A".to_string(),
            pause_shortcut: "Ctrl+Shift+P".to_string(),
            stop_shortcut: "Ctrl+Shift+S".to_string(),
            low_battery_warning_enabled: true,
            low_battery_threshold: 20,
            warn_long_battery_session: true,
            wayland_restore_token: None,
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), AppError> {
        if let Some(secs) = self.default_duration_seconds {
            if secs < 60 || secs > 86_400 * 7 {
                return Err(AppError::InvalidConfig(
                    "Session duration must be between 1 minute and 7 days.".into(),
                ));
            }
        }
        if self.movement_interval_seconds < 1 || self.movement_interval_seconds > 3600 {
            return Err(AppError::InvalidConfig(
                "Movement interval must be between 1 and 3600 seconds.".into(),
            ));
        }
        if self.movement_distance_px < 1 || self.movement_distance_px > 60 {
            return Err(AppError::InvalidConfig(
                "Movement distance must be between 1 and 60 pixels.".into(),
            ));
        }
        if self.low_battery_threshold < 5 || self.low_battery_threshold > 50 {
            return Err(AppError::InvalidConfig(
                "Low battery warning threshold must be between 5% and 50%.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub os: String,
    pub display_server: String,
    pub desktop_environment: String,
    pub power_supported: bool,
    pub power_backends: Vec<String>,
    pub display_sleep_supported: bool,
    pub mouse_backend: String,
    pub mouse_status: MouseSupportStatus,
    pub mouse_message: String,
    pub shortcut_backend: String,
    pub shortcut_supported: bool,
    pub shortcut_active: bool,
    pub shortcut_message: String,
    pub tray_supported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    pub has_battery: bool,
    pub percentage: Option<u8>,
    pub charging: bool,
    pub ac_connected: bool,
    pub state_label: String,
    pub time_remaining_minutes: Option<u32>,
}

impl Default for BatteryStatus {
    fn default() -> Self {
        Self {
            has_battery: false,
            percentage: None,
            charging: false,
            ac_connected: true,
            state_label: "AC Power".into(),
            time_remaining_minutes: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub state: SessionState,
    pub mode: SessionMode,
    pub system_awake_active: bool,
    pub display_awake_active: bool,
    pub mouse_active: bool,
    pub mouse_moves_count: u64,
    pub last_mouse_move_at: Option<String>,
    pub started_at: Option<String>,
    pub total_duration_seconds: Option<u64>,
    pub elapsed_seconds: u64,
    pub remaining_seconds: Option<u64>,
    pub active_power_backends: Vec<String>,
    pub status_message: Option<String>,
    pub last_error: Option<String>,
}

impl Default for SessionSnapshot {
    fn default() -> Self {
        Self {
            state: SessionState::Idle,
            mode: SessionMode::KeepAwake,
            system_awake_active: false,
            display_awake_active: false,
            mouse_active: false,
            mouse_moves_count: 0,
            last_mouse_move_at: None,
            started_at: None,
            total_duration_seconds: Some(3600),
            elapsed_seconds: 0,
            remaining_seconds: Some(3600),
            active_power_backends: Vec::new(),
            status_message: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub id: i64,
    pub started_at: String,
    pub ended_at: String,
    pub duration_seconds: u64,
    pub mode: SessionMode,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsage {
    pub date: String,
    pub total_seconds: u64,
    pub session_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub total_sessions: u64,
    pub total_keep_awake_seconds: u64,
    pub total_mouse_sessions: u64,
    pub total_combined_sessions: u64,
    pub average_duration_seconds: u64,
    pub last_session: Option<SessionRecord>,
    pub recent_sessions: Vec<SessionRecord>,
    pub daily_usage: Vec<DailyUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartSessionRequest {
    pub mode: SessionMode,
    pub duration_seconds: Option<u64>,
    pub prevent_system_sleep: bool,
    pub prevent_display_sleep: bool,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    InvalidConfig(String),
    #[error("{0}")]
    DuplicateSession(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("{0}")]
    PermissionRequired(String),
    #[error("{0}")]
    PowerError(String),
    #[error("{0}")]
    MouseError(String),
    #[error("{0}")]
    ShortcutError(String),
    #[error("Storage error: {0}")]
    StorageError(String),
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidConfig(_) => "invalid_config",
            Self::DuplicateSession(_) => "duplicate_session",
            Self::Unsupported(_) => "unsupported",
            Self::PermissionRequired(_) => "permission_required",
            Self::PowerError(_) => "power_error",
            Self::MouseError(_) => "mouse_error",
            Self::ShortcutError(_) => "shortcut_error",
            Self::StorageError(_) => "storage_error",
            Self::Internal(_) => "internal",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(err: AppError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
        }
    }
}
