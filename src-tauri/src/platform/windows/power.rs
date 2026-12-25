use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

use crate::platform::{PlatformPower, PowerGuard};
use crate::types::AppError;

pub struct WindowsPowerManager;

impl WindowsPowerManager {
    pub fn new() -> Self {
        Self
    }
}

/// RAII guard owning a dedicated Win32 thread for `SetThreadExecutionState`.
/// Because execution state on Windows is per-thread, pinning acquisition and
/// cleanup to one dedicated thread guarantees deterministic release on pause,
/// stop, completion, crash-free unwind, or process exit.
pub struct WindowsPowerGuard {
    stop_tx: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
    backends: Vec<String>,
    system_awake: bool,
    display_awake: bool,
    released: bool,
}

impl WindowsPowerGuard {
    fn release_inner(&mut self) {
        if self.released {
            return;
        }
        self.released = true;

        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        self.backends.clear();
        self.system_awake = false;
        self.display_awake = false;
    }
}

impl PowerGuard for WindowsPowerGuard {
    fn active_backends(&self) -> &[String] {
        &self.backends
    }

    fn system_awake_active(&self) -> bool {
        self.system_awake
    }

    fn display_awake_active(&self) -> bool {
        self.display_awake
    }

    fn release(&mut self) -> Result<(), AppError> {
        self.release_inner();
        Ok(())
    }
}

impl Drop for WindowsPowerGuard {
    fn drop(&mut self) {
        self.release_inner();
    }
}

impl PlatformPower for WindowsPowerManager {
    fn detect_backends(&self) -> Vec<String> {
        vec!["SetThreadExecutionState (Win32)".to_string()]
    }

    fn acquire_inhibition(
        &self,
        prevent_system_sleep: bool,
        prevent_display_sleep: bool,
        _reason: &str,
    ) -> Result<Box<dyn PowerGuard>, AppError> {
        if !prevent_system_sleep && !prevent_display_sleep {
            return Err(AppError::InvalidConfig(
                "Enable at least one of System Awake or Display Awake.".into(),
            ));
        }

        let mut flags = ES_CONTINUOUS;
        let mut labels = Vec::new();
        if prevent_system_sleep {
            flags |= ES_SYSTEM_REQUIRED;
            labels.push("system");
        }
        if prevent_display_sleep {
            flags |= ES_DISPLAY_REQUIRED;
            labels.push("display");
        }

        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AppError>>();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let worker = thread::Builder::new()
            .name("stay-awake-win-power".into())
            .spawn(move || {
                let prev = unsafe { SetThreadExecutionState(flags) };
                if prev == 0 {
                    let _ = ready_tx.send(Err(AppError::PowerError(
                        "Windows SetThreadExecutionState failed to acquire power lock.".into(),
                    )));
                    return;
                }
                let _ = ready_tx.send(Ok(()));

                // Wait until released; reasserting ES_CONTINUOUS resets to normal sleep policy.
                let _ = stop_rx.recv();
                unsafe {
                    SetThreadExecutionState(ES_CONTINUOUS);
                }
            })
            .map_err(|e| {
                AppError::PowerError(format!("Failed to start Windows power thread: {e}"))
            })?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Box::new(WindowsPowerGuard {
                stop_tx: Some(stop_tx),
                worker: Some(worker),
                backends: vec![format!("SetThreadExecutionState ({})", labels.join(" + "))],
                system_awake: prevent_system_sleep,
                display_awake: prevent_display_sleep,
                released: false,
            })),
            Ok(Err(err)) => {
                let _ = worker.join();
                Err(err)
            }
            Err(_) => {
                let _ = worker.join();
                Err(AppError::PowerError(
                    "Windows power thread terminated unexpectedly.".into(),
                ))
            }
        }
    }
}
