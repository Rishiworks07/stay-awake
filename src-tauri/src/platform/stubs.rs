//! Fallback platform stubs for operating systems without a native backend yet (e.g., macOS).
//! - macOS: `IOPMAssertionCreateWithName` (`kIOPMAssertionTypePreventUserIdleSystemSleep` /
//!   `kIOPMAssertionTypePreventUserIdleDisplaySleep`) and `CGEventCreateMouseEvent` with
//!   Accessibility permission check (`AXIsProcessTrusted`).

use super::{BatteryProvider, PlatformMouse, PlatformPower, PlatformServices, PowerGuard};
use crate::types::{AppError, BatteryStatus, MouseSupportStatus};

pub struct StubPower;
struct StubGuard;

impl PowerGuard for StubGuard {
    fn active_backends(&self) -> &[String] {
        &[]
    }
    fn system_awake_active(&self) -> bool {
        false
    }
    fn display_awake_active(&self) -> bool {
        false
    }
    fn release(&mut self) -> Result<(), AppError> {
        Ok(())
    }
}

impl PlatformPower for StubPower {
    fn acquire_inhibition(
        &self,
        _prevent_system_sleep: bool,
        _prevent_display_sleep: bool,
        _reason: &str,
    ) -> Result<Box<dyn PowerGuard>, AppError> {
        Err(AppError::Unsupported(
            "Power inhibition is currently implemented for Linux and Windows.".into(),
        ))
    }

    fn detect_backends(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct StubMouse;

impl PlatformMouse for StubMouse {
    fn backend_name(&self) -> &str {
        "unsupported"
    }

    fn support_status(&self) -> (MouseSupportStatus, String) {
        (
            MouseSupportStatus::Unsupported,
            "Mouse movement is currently implemented for Linux and Windows.".into(),
        )
    }

    fn is_supported(&self) -> bool {
        false
    }

    fn is_ready(&self) -> bool {
        false
    }

    fn prepare(&self, _restore_token: Option<String>) -> Result<Option<String>, AppError> {
        Err(AppError::Unsupported(
            "Mouse movement is not yet supported on this operating system.".into(),
        ))
    }

    fn move_relative(&self, _dx: i32, _dy: i32) -> Result<(), AppError> {
        Err(AppError::Unsupported(
            "Mouse movement is not yet supported on this operating system.".into(),
        ))
    }

    fn release(&self) {}
}

pub struct StubBattery;

impl BatteryProvider for StubBattery {
    fn read_status(&self) -> BatteryStatus {
        BatteryStatus::default()
    }
}

pub fn create_services() -> PlatformServices {
    PlatformServices {
        power: Box::new(StubPower),
        mouse: Box::new(StubMouse),
        battery: Box::new(StubBattery),
    }
}
