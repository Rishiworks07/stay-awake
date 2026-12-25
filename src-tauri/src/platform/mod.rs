use crate::types::{AppError, BatteryStatus, MouseSupportStatus, PlatformCapabilities};

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub mod stubs;

/// RAII handle representing an active OS sleep / display inhibition.
/// Dropping the handle must release all underlying OS resources immediately.
pub trait PowerGuard: Send {
    fn active_backends(&self) -> &[String];
    fn system_awake_active(&self) -> bool;
    fn display_awake_active(&self) -> bool;
    fn release(&mut self) -> Result<(), AppError>;
}

/// Platform abstraction for preventing system and display idle sleep.
pub trait PlatformPower: Send + Sync {
    fn acquire_inhibition(
        &self,
        prevent_system_sleep: bool,
        prevent_display_sleep: bool,
        reason: &str,
    ) -> Result<Box<dyn PowerGuard>, AppError>;

    fn detect_backends(&self) -> Vec<String>;
}

/// Platform abstraction for relative cursor motion injection (zero clicks, zero keys).
pub trait PlatformMouse: Send + Sync {
    fn backend_name(&self) -> &str;
    fn support_status(&self) -> (MouseSupportStatus, String);
    fn is_supported(&self) -> bool;
    fn is_ready(&self) -> bool;

    /// Ensures the mouse backend is ready for movement, requesting interactive user
    /// consent if required (e.g., Wayland RemoteDesktop portal).
    /// Returns an optional persistence token to store locally if supported.
    fn prepare(&self, restore_token: Option<String>) -> Result<Option<String>, AppError>;

    /// Moves the pointer relative to its current position by `(dx, dy)` pixels.
    fn move_relative(&self, dx: i32, dy: i32) -> Result<(), AppError>;

    /// Releases any active OS pointer session immediately.
    fn release(&self);
}

/// Platform abstraction for reading battery / AC charging state.
pub trait BatteryProvider: Send + Sync {
    fn read_status(&self) -> BatteryStatus;
}

pub struct PlatformServices {
    pub power: Box<dyn PlatformPower>,
    pub mouse: Box<dyn PlatformMouse>,
    pub battery: Box<dyn BatteryProvider>,
}

pub fn create_platform_services() -> PlatformServices {
    #[cfg(target_os = "linux")]
    {
        linux::create_services()
    }
    #[cfg(target_os = "windows")]
    {
        windows::create_services()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        stubs::create_services()
    }
}

pub fn build_capabilities(
    services: &PlatformServices,
    shortcut_backend: String,
    shortcut_supported: bool,
    shortcut_active: bool,
    shortcut_message: String,
) -> PlatformCapabilities {
    let power_backends = services.power.detect_backends();
    let power_supported = !power_backends.is_empty();
    let (mouse_status, mouse_message) = services.mouse.support_status();

    #[cfg(target_os = "linux")]
    let (os, display_server, desktop_environment) = linux::environment_info();
    #[cfg(target_os = "windows")]
    let (os, display_server, desktop_environment) = windows::environment_info();
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let (os, display_server, desktop_environment) = (
        std::env::consts::OS.to_string(),
        "native".to_string(),
        std::env::consts::OS.to_string(),
    );

    PlatformCapabilities {
        os,
        display_server,
        desktop_environment,
        power_supported,
        display_sleep_supported: power_supported,
        power_backends,
        mouse_backend: services.mouse.backend_name().to_string(),
        mouse_status,
        mouse_message,
        shortcut_backend,
        shortcut_supported,
        shortcut_active,
        shortcut_message,
        tray_supported: cfg!(target_os = "linux")
            || cfg!(target_os = "windows")
            || cfg!(target_os = "macos"),
    }
}
