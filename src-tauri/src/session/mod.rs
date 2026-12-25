use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;

use crate::mouse::MouseManager;
use crate::power::PowerManager;
use crate::storage::Storage;
use crate::types::{AppError, AppSettings, SessionMode, SessionSnapshot, SessionState, StartSessionRequest};

#[derive(Clone)]
pub struct SessionCallbacks {
    pub on_snapshot: Arc<dyn Fn(SessionSnapshot) + Send + Sync>,
    pub on_completed: Arc<dyn Fn(SessionMode, u64) + Send + Sync>,
    pub on_error: Arc<dyn Fn(AppError) + Send + Sync>,
}

struct RuntimeSession {
    state: SessionState,
    mode: SessionMode,
    prevent_system_sleep: bool,
    prevent_display_sleep: bool,
    system_awake_active: bool,
    display_awake_active: bool,
    mouse_active: bool,
    active_power_backends: Vec<String>,
    started_at_iso: Option<String>,
    total_duration_seconds: Option<u64>,
    accumulated_active: Duration,
    active_since: Option<Instant>,
    last_request: Option<StartSessionRequest>,
    status_message: Option<String>,
    last_error: Option<String>,
    timer_stop: Option<tokio::sync::watch::Sender<bool>>,
    recorded_current: bool,
}

impl Default for RuntimeSession {
    fn default() -> Self {
        Self {
            state: SessionState::Idle,
            mode: SessionMode::KeepAwake,
            prevent_system_sleep: true,
            prevent_display_sleep: true,
            system_awake_active: false,
            display_awake_active: false,
            mouse_active: false,
            active_power_backends: Vec::new(),
            started_at_iso: None,
            total_duration_seconds: Some(3600),
            accumulated_active: Duration::ZERO,
            active_since: None,
            last_request: None,
            status_message: None,
            last_error: None,
            timer_stop: None,
            recorded_current: false,
        }
    }
}

impl RuntimeSession {
    fn elapsed_duration(&self) -> Duration {
        let current = self
            .active_since
            .map(|start| start.elapsed())
            .unwrap_or(Duration::ZERO);
        self.accumulated_active + current
    }

    fn snapshot(&self, mouse: &MouseManager) -> SessionSnapshot {
        let elapsed_secs = self.elapsed_duration().as_secs();
        let remaining_seconds = self
            .total_duration_seconds
            .map(|total| total.saturating_sub(elapsed_secs));

        SessionSnapshot {
            state: self.state,
            mode: self.mode,
            system_awake_active: self.system_awake_active,
            display_awake_active: self.display_awake_active,
            mouse_active: self.mouse_active,
            mouse_moves_count: mouse.moves_count(),
            last_mouse_move_at: mouse.last_move_at(),
            started_at: self.started_at_iso.clone(),
            total_duration_seconds: self.total_duration_seconds,
            elapsed_seconds: elapsed_secs,
            remaining_seconds,
            active_power_backends: self.active_power_backends.clone(),
            status_message: self.status_message.clone(),
            last_error: self.last_error.clone(),
        }
    }
}

pub struct SessionManager {
    power: Arc<PowerManager>,
    mouse: Arc<MouseManager>,
    storage: Arc<Storage>,
    callbacks: SessionCallbacks,
    inner: Arc<Mutex<RuntimeSession>>,
}

impl SessionManager {
    pub fn new(
        power: Arc<PowerManager>,
        mouse: Arc<MouseManager>,
        storage: Arc<Storage>,
        callbacks: SessionCallbacks,
    ) -> Self {
        Self {
            power,
            mouse,
            storage,
            callbacks,
            inner: Arc::new(Mutex::new(RuntimeSession::default())),
        }
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let guard = self.inner.lock().unwrap();
        guard.snapshot(&self.mouse)
    }

    pub fn start(
        self: &Arc<Self>,
        req: StartSessionRequest,
        settings: &AppSettings,
    ) -> Result<SessionSnapshot, AppError> {
        {
            let guard = self.inner.lock().unwrap();
            if matches!(guard.state, SessionState::Active | SessionState::Paused) {
                return Err(AppError::DuplicateSession(
                    "A session is already active. Stop it before starting a new one.".into(),
                ));
            }
        }

        if let Some(secs) = req.duration_seconds {
            if secs < 60 {
                return Err(AppError::InvalidConfig(
                    "Session duration must be at least 1 minute.".into(),
                ));
            }
        }
        if req.mode.uses_power() && !req.prevent_system_sleep && !req.prevent_display_sleep {
            return Err(AppError::InvalidConfig(
                "Enable System Awake or Display Awake to start Keep Awake mode.".into(),
            ));
        }

        // 1. Activate power inhibition if requested by mode.
        let (mut sys_active, mut disp_active, mut backends) = (false, false, Vec::new());
        if req.mode.uses_power() {
            match self
                .power
                .activate(req.prevent_system_sleep, req.prevent_display_sleep)
            {
                Ok((s, d, b)) => {
                    sys_active = s;
                    disp_active = d;
                    backends = b;
                }
                Err(err) => {
                    self.transition_to_error(
                        req.mode,
                        error_state_for(&err),
                        err.to_string(),
                    );
                    return Err(err);
                }
            }
        }

        // 2. Start mouse movement worker if requested by mode.
        let mut mouse_active = false;
        if req.mode.uses_mouse() {
            let mgr_weak = Arc::downgrade(self);
            let res = self.mouse.start(
                settings.movement_pattern,
                settings.movement_interval_seconds,
                settings.movement_distance_px,
                settings.restore_cursor,
                move |err| {
                    if let Some(mgr) = mgr_weak.upgrade() {
                        mgr.handle_runtime_mouse_error(err);
                    }
                },
            );
            match res {
                Ok(()) => mouse_active = true,
                Err(err) => {
                    // Roll back power inhibition so we never leave partial resources running.
                    self.power.release();
                    self.transition_to_error(
                        req.mode,
                        error_state_for(&err),
                        err.to_string(),
                    );
                    return Err(err);
                }
            }
        }

        // 3. Spawn accurate monotonic countdown ticker.
        let (stop_tx, mut stop_rx) = tokio::sync::watch::channel(false);
        let snap = {
            let mut guard = self.inner.lock().unwrap();
            if let Some(old_tx) = guard.timer_stop.take() {
                let _ = old_tx.send(true);
            }
            guard.state = SessionState::Active;
            guard.mode = req.mode;
            guard.prevent_system_sleep = req.prevent_system_sleep;
            guard.prevent_display_sleep = req.prevent_display_sleep;
            guard.system_awake_active = sys_active;
            guard.display_awake_active = disp_active;
            guard.mouse_active = mouse_active;
            guard.active_power_backends = backends;
            guard.started_at_iso = Some(Utc::now().to_rfc3339());
            guard.total_duration_seconds = req.duration_seconds;
            guard.accumulated_active = Duration::ZERO;
            guard.active_since = Some(Instant::now());
            guard.last_request = Some(req);
            guard.status_message = Some("Session active".into());
            guard.last_error = None;
            guard.timer_stop = Some(stop_tx);
            guard.recorded_current = false;
            guard.snapshot(&self.mouse)
        };

        (self.callbacks.on_snapshot)(snap.clone());

        let mgr_weak = Arc::downgrade(self);
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            // Skip immediate first tick since we already emitted the start snapshot.
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                    _ = interval.tick() => {
                        let Some(mgr) = mgr_weak.upgrade() else { break };
                        if mgr.tick() {
                            break;
                        }
                    }
                }
            }
        });

        Ok(snap)
    }

    fn tick(&self) -> bool {
        let (expired, snap) = {
            let guard = self.inner.lock().unwrap();
            if guard.state != SessionState::Active {
                return guard.state != SessionState::Paused;
            }
            let elapsed = guard.elapsed_duration().as_secs();
            let expired = guard
                .total_duration_seconds
                .map(|total| elapsed >= total)
                .unwrap_or(false);
            (expired, guard.snapshot(&self.mouse))
        };

        if expired {
            self.finish(SessionState::Completed, true, Some("Session completed".into()));
            true
        } else {
            (self.callbacks.on_snapshot)(snap);
            false
        }
    }

    pub fn pause(&self) -> Result<SessionSnapshot, AppError> {
        let snap = {
            let mut guard = self.inner.lock().unwrap();
            if guard.state != SessionState::Active {
                return Err(AppError::InvalidConfig("No active session to pause.".into()));
            }
            if let Some(start) = guard.active_since.take() {
                guard.accumulated_active += start.elapsed();
            }
            guard.state = SessionState::Paused;
            guard.status_message = Some("Session paused — system sleep is temporarily allowed".into());
            // Pause releases power lock and pauses mouse worker immediately.
            self.power.release();
            self.mouse.set_paused(true);
            guard.system_awake_active = false;
            guard.display_awake_active = false;
            guard.mouse_active = false;
            guard.active_power_backends.clear();
            guard.snapshot(&self.mouse)
        };
        (self.callbacks.on_snapshot)(snap.clone());
        Ok(snap)
    }

    pub fn resume(&self) -> Result<SessionSnapshot, AppError> {
        let (mode, prevent_sys, prevent_disp) = {
            let guard = self.inner.lock().unwrap();
            if guard.state != SessionState::Paused {
                return Err(AppError::InvalidConfig("No paused session to resume.".into()));
            }
            (guard.mode, guard.prevent_system_sleep, guard.prevent_display_sleep)
        };

        let (mut sys_active, mut disp_active, mut backends) = (false, false, Vec::new());
        if mode.uses_power() {
            match self.power.activate(prevent_sys, prevent_disp) {
                Ok((s, d, b)) => {
                    sys_active = s;
                    disp_active = d;
                    backends = b;
                }
                Err(err) => {
                    self.finish(error_state_for(&err), false, Some(err.to_string()));
                    return Err(err);
                }
            }
        }

        let snap = {
            let mut guard = self.inner.lock().unwrap();
            if mode.uses_mouse() {
                self.mouse.set_paused(false);
            }
            guard.system_awake_active = sys_active;
            guard.display_awake_active = disp_active;
            guard.mouse_active = mode.uses_mouse() && self.mouse.is_running();
            guard.active_power_backends = backends;
            guard.active_since = Some(Instant::now());
            guard.state = SessionState::Active;
            guard.status_message = Some("Session resumed".into());
            guard.last_error = None;
            guard.snapshot(&self.mouse)
        };
        (self.callbacks.on_snapshot)(snap.clone());
        Ok(snap)
    }

    pub fn stop(&self) -> SessionSnapshot {
        self.finish(SessionState::Idle, false, None)
    }

    pub fn restart(self: &Arc<Self>, settings: &AppSettings) -> Result<SessionSnapshot, AppError> {
        let last_req = {
            let guard = self.inner.lock().unwrap();
            guard.last_request.clone().unwrap_or(StartSessionRequest {
                mode: guard.mode,
                duration_seconds: settings.default_duration_seconds,
                prevent_system_sleep: settings.prevent_system_sleep,
                prevent_display_sleep: settings.prevent_display_sleep,
            })
        };
        let _ = self.stop();
        self.start(last_req, settings)
    }

    pub fn shutdown(&self) {
        let _ = self.finish(SessionState::Idle, false, None);
    }

    fn handle_runtime_mouse_error(&self, err: AppError) {
        let message = err.to_string();
        let state = error_state_for(&err);
        self.finish(state, false, Some(message));
        (self.callbacks.on_error)(err);
    }

    fn transition_to_error(&self, mode: SessionMode, state: SessionState, message: String) {
        let snap = {
            let mut guard = self.inner.lock().unwrap();
            guard.mode = mode;
            guard.state = state;
            guard.system_awake_active = false;
            guard.display_awake_active = false;
            guard.mouse_active = false;
            guard.active_power_backends.clear();
            guard.active_since = None;
            guard.status_message = None;
            guard.last_error = Some(message);
            guard.snapshot(&self.mouse)
        };
        (self.callbacks.on_snapshot)(snap);
    }

    fn finish(
        &self,
        next_state: SessionState,
        completed: bool,
        message: Option<String>,
    ) -> SessionSnapshot {
        self.power.release();
        self.mouse.stop();

        let (record_info, snap) = {
            let mut guard = self.inner.lock().unwrap();
            if let Some(tx) = guard.timer_stop.take() {
                let _ = tx.send(true);
            }
            if let Some(start) = guard.active_since.take() {
                guard.accumulated_active += start.elapsed();
            }

            let elapsed_secs = guard.accumulated_active.as_secs();
            let rec = if !guard.recorded_current && guard.started_at_iso.is_some() && elapsed_secs > 0 {
                guard.recorded_current = true;
                Some((
                    guard.started_at_iso.clone().unwrap(),
                    Utc::now().to_rfc3339(),
                    elapsed_secs,
                    guard.mode,
                ))
            } else {
                None
            };

            guard.state = next_state;
            guard.system_awake_active = false;
            guard.display_awake_active = false;
            guard.mouse_active = false;
            guard.active_power_backends.clear();

            if matches!(next_state, SessionState::Error | SessionState::PermissionRequired | SessionState::Unsupported) {
                guard.last_error = message.clone();
                guard.status_message = None;
            } else {
                guard.status_message = message;
                guard.last_error = None;
            }

            if next_state == SessionState::Idle {
                guard.accumulated_active = Duration::ZERO;
                guard.started_at_iso = None;
            }

            (rec, guard.snapshot(&self.mouse))
        };

        if let Some((started_at, ended_at, dur, mode)) = record_info {
            let _ = self.storage.record_session(&started_at, &ended_at, dur, mode, completed);
            if completed {
                (self.callbacks.on_completed)(mode, dur);
            }
        }

        (self.callbacks.on_snapshot)(snap.clone());
        snap
    }
}

fn error_state_for(err: &AppError) -> SessionState {
    match err {
        AppError::Unsupported(_) => SessionState::Unsupported,
        AppError::PermissionRequired(_) => SessionState::PermissionRequired,
        _ => SessionState::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{PlatformMouse, PlatformPower, PowerGuard};
    use crate::types::MouseSupportStatus;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct FakeGuard {
        released: Arc<AtomicBool>,
        sys: bool,
        disp: bool,
        backends: Vec<String>,
    }

    impl PowerGuard for FakeGuard {
        fn active_backends(&self) -> &[String] {
            &self.backends
        }
        fn system_awake_active(&self) -> bool {
            self.sys
        }
        fn display_awake_active(&self) -> bool {
            self.disp
        }
        fn release(&mut self) -> Result<(), AppError> {
            self.released.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    struct FakePower {
        acquire_count: Arc<AtomicUsize>,
        released: Arc<AtomicBool>,
    }

    impl PlatformPower for FakePower {
        fn acquire_inhibition(
            &self,
            sys: bool,
            disp: bool,
            _reason: &str,
        ) -> Result<Box<dyn PowerGuard>, AppError> {
            self.acquire_count.fetch_add(1, Ordering::SeqCst);
            self.released.store(false, Ordering::SeqCst);
            Ok(Box::new(FakeGuard {
                released: self.released.clone(),
                sys,
                disp,
                backends: vec!["fake-logind".into()],
            }))
        }

        fn detect_backends(&self) -> Vec<String> {
            vec!["fake-logind".into()]
        }
    }

    struct FakeMouse {
        supported: bool,
        ready: bool,
    }

    impl PlatformMouse for FakeMouse {
        fn backend_name(&self) -> &str {
            "fake-mouse"
        }
        fn support_status(&self) -> (MouseSupportStatus, String) {
            if self.supported {
                (MouseSupportStatus::Ready, "ok".into())
            } else {
                (MouseSupportStatus::Unsupported, "unsupported".into())
            }
        }
        fn is_supported(&self) -> bool {
            self.supported
        }
        fn is_ready(&self) -> bool {
            self.ready
        }
        fn prepare(&self, _tok: Option<String>) -> Result<Option<String>, AppError> {
            Ok(None)
        }
        fn move_relative(&self, _dx: i32, _dy: i32) -> Result<(), AppError> {
            Ok(())
        }
        fn release(&self) {}
    }

    fn make_session(mouse_supported: bool) -> (Arc<SessionManager>, Arc<AtomicBool>, Arc<AtomicUsize>) {
        let released = Arc::new(AtomicBool::new(false));
        let acquires = Arc::new(AtomicUsize::new(0));
        let power = Arc::new(PowerManager::new(Arc::new(FakePower {
            acquire_count: acquires.clone(),
            released: released.clone(),
        })));
        let mouse = Arc::new(MouseManager::new(Arc::new(FakeMouse {
            supported: mouse_supported,
            ready: mouse_supported,
        })));
        let storage = Arc::new(Storage::open_in_memory().unwrap());
        let callbacks = SessionCallbacks {
            on_snapshot: Arc::new(|_| {}),
            on_completed: Arc::new(|_, _| {}),
            on_error: Arc::new(|_| {}),
        };
        (
            Arc::new(SessionManager::new(power, mouse, storage, callbacks)),
            released,
            acquires,
        )
    }

    #[test]
    fn duplicate_start_rejected_and_stop_releases_guard() {
        let (mgr, released, acquires) = make_session(true);
        let settings = AppSettings::default();
        let req = StartSessionRequest {
            mode: SessionMode::KeepAwake,
            duration_seconds: Some(600),
            prevent_system_sleep: true,
            prevent_display_sleep: false,
        };

        let snap = mgr.start(req.clone(), &settings).unwrap();
        assert_eq!(snap.state, SessionState::Active);
        assert!(snap.system_awake_active);
        assert!(!snap.display_awake_active);
        assert_eq!(acquires.load(Ordering::SeqCst), 1);

        let dup = mgr.start(req, &settings);
        assert!(matches!(dup, Err(AppError::DuplicateSession(_))));

        let paused = mgr.pause().unwrap();
        assert_eq!(paused.state, SessionState::Paused);
        assert!(released.load(Ordering::SeqCst));

        let resumed = mgr.resume().unwrap();
        assert_eq!(resumed.state, SessionState::Active);
        assert_eq!(acquires.load(Ordering::SeqCst), 2);

        let stopped = mgr.stop();
        assert_eq!(stopped.state, SessionState::Idle);
        assert!(released.load(Ordering::SeqCst));
    }

    #[test]
    fn combined_mode_rolls_back_power_when_mouse_unsupported() {
        let (mgr, released, acquires) = make_session(false);
        let settings = AppSettings::default();
        let req = StartSessionRequest {
            mode: SessionMode::Combined,
            duration_seconds: Some(600),
            prevent_system_sleep: true,
            prevent_display_sleep: true,
        };

        let res = mgr.start(req, &settings);
        assert!(matches!(res, Err(AppError::Unsupported(_))));
        assert_eq!(acquires.load(Ordering::SeqCst), 1);
        assert!(released.load(Ordering::SeqCst));
        assert_eq!(mgr.snapshot().state, SessionState::Unsupported);
    }
}
