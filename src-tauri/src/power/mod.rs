use std::sync::{Arc, Mutex};

use crate::platform::{PlatformPower, PowerGuard};
use crate::types::AppError;

pub struct PowerManager {
    platform: Arc<dyn PlatformPower>,
    guard: Mutex<Option<Box<dyn PowerGuard>>>,
}

impl PowerManager {
    pub fn new(platform: Arc<dyn PlatformPower>) -> Self {
        Self {
            platform,
            guard: Mutex::new(None),
        }
    }

    pub fn activate(
        &self,
        prevent_system_sleep: bool,
        prevent_display_sleep: bool,
    ) -> Result<(bool, bool, Vec<String>), AppError> {
        // Release any previous guard cleanly before acquiring a new one.
        self.release();

        let reason = "Stay Awake session active";
        let guard = self
            .platform
            .acquire_inhibition(prevent_system_sleep, prevent_display_sleep, reason)?;

        let sys = guard.system_awake_active();
        let disp = guard.display_awake_active();
        let backends = guard.active_backends().to_vec();

        *self.guard.lock().unwrap() = Some(guard);
        Ok((sys, disp, backends))
    }

    pub fn release(&self) {
        if let Ok(mut slot) = self.guard.lock() {
            if let Some(mut g) = slot.take() {
                let _ = g.release();
            }
        }
    }
}

impl Drop for PowerManager {
    fn drop(&mut self) {
        self.release();
    }
}
