use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use rand::Rng;

use crate::platform::PlatformMouse;
use crate::types::{AppError, MovementPattern};

/// Pure state tracker for bounded relative cursor movement patterns.
/// Guarantees movements stay inside `[-distance, +distance]` around the origin
/// and zero click or keyboard events are ever emitted.
#[derive(Debug, Clone)]
pub struct PatternStepper {
    offset_x: i32,
    offset_y: i32,
    step_index: u64,
}

impl PatternStepper {
    pub fn new() -> Self {
        Self {
            offset_x: 0,
            offset_y: 0,
            step_index: 0,
        }
    }

    /// Computes `(move_out_dx, move_out_dy, restore_after_pause)` for the next tick.
    /// If `restore_after_pause` is `Some((rx, ry))`, the worker performs a tiny
    /// pause and returns the cursor cleanly to its origin position.
    pub fn next_move<R: Rng>(
        &mut self,
        pattern: MovementPattern,
        distance: i32,
        restore_cursor: bool,
        rng: &mut R,
    ) -> ((i32, i32), Option<(i32, i32)>) {
        let d = distance.clamp(1, 60);
        let idx = self.step_index;
        self.step_index = self.step_index.wrapping_add(1);

        match pattern {
            MovementPattern::Micro => {
                // Very small nudge (capped slightly for micro subtlety) and always restore.
                let micro = d.min(4).max(1);
                let dir = if idx % 2 == 0 { 1 } else { -1 };
                let out = (micro * dir, 0);
                (out, Some((-out.0, -out.1)))
            }
            MovementPattern::Horizontal => {
                let dir = if idx % 2 == 0 { 1 } else { -1 };
                if restore_cursor {
                    let out = (d * dir, 0);
                    (out, Some((-out.0, 0)))
                } else {
                    let target_x = d * dir;
                    let dx = target_x - self.offset_x;
                    self.offset_x = target_x;
                    ((dx, 0), None)
                }
            }
            MovementPattern::Vertical => {
                let dir = if idx % 2 == 0 { 1 } else { -1 };
                if restore_cursor {
                    let out = (0, d * dir);
                    (out, Some((0, -out.1)))
                } else {
                    let target_y = d * dir;
                    let dy = target_y - self.offset_y;
                    self.offset_y = target_y;
                    ((0, dy), None)
                }
            }
            MovementPattern::Randomized => {
                // Bounded random point inside [-d, +d]^2, avoiding (0, 0) no-op.
                let mut tx = rng.gen_range(-d..=d);
                let ty = rng.gen_range(-d..=d);
                if tx == self.offset_x && ty == self.offset_y {
                    tx = if tx >= 0 { -d.max(1) } else { d.max(1) };
                }
                if restore_cursor {
                    if tx == 0 && ty == 0 {
                        tx = 1;
                    }
                    ((tx, ty), Some((-tx, -ty)))
                } else {
                    let dx = tx - self.offset_x;
                    let dy = ty - self.offset_y;
                    self.offset_x = tx;
                    self.offset_y = ty;
                    ((dx, dy), None)
                }
            }
        }
    }

    pub fn return_to_origin(&mut self) -> Option<(i32, i32)> {
        if self.offset_x == 0 && self.offset_y == 0 {
            None
        } else {
            let back = (-self.offset_x, -self.offset_y);
            self.offset_x = 0;
            self.offset_y = 0;
            Some(back)
        }
    }
}

pub struct MouseManager {
    platform: Arc<dyn PlatformMouse>,
    running: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    moves_count: Arc<AtomicU64>,
    last_move_at: Arc<Mutex<Option<String>>>,
    stop_tx: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
}

impl MouseManager {
    pub fn new(platform: Arc<dyn PlatformMouse>) -> Self {
        Self {
            platform,
            running: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            moves_count: Arc::new(AtomicU64::new(0)),
            last_move_at: Arc::new(Mutex::new(None)),
            stop_tx: Mutex::new(None),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn moves_count(&self) -> u64 {
        self.moves_count.load(Ordering::SeqCst)
    }

    pub fn last_move_at(&self) -> Option<String> {
        self.last_move_at.lock().ok().and_then(|g| g.clone())
    }

    pub fn start(
        &self,
        pattern: MovementPattern,
        interval_seconds: u64,
        distance_px: i32,
        restore_cursor: bool,
        on_error: impl Fn(AppError) + Send + Sync + 'static,
    ) -> Result<(), AppError> {
        self.stop();

        if !self.platform.is_supported() {
            return Err(AppError::Unsupported(
                "Mouse movement is unavailable in your current Linux desktop session. Keep Awake mode is still available."
                    .into(),
            ));
        }

        if !self.platform.is_ready() {
            return Err(AppError::PermissionRequired(
                "Mouse movement requires desktop permission before starting.".into(),
            ));
        }

        let (stop_tx, mut stop_rx) = tokio::sync::watch::channel(false);
        self.running.store(true, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        self.moves_count.store(0, Ordering::SeqCst);
        *self.last_move_at.lock().unwrap() = None;
        *self.stop_tx.lock().unwrap() = Some(stop_tx);

        let platform = self.platform.clone();
        let running = self.running.clone();
        let paused = self.paused.clone();
        let moves_count = self.moves_count.clone();
        let last_move_at = self.last_move_at.clone();
        let interval = Duration::from_secs(interval_seconds.max(1));

        tauri::async_runtime::spawn(async move {
            let mut stepper = PatternStepper::new();
            let mut rng = rand::rngs::OsRng;
            let mut first_tick = true;

            loop {
                // Give immediate visual confirmation shortly after starting, then use the
                // full configured interval for all subsequent movements.
                let wait_dur = if first_tick {
                    first_tick = false;
                    interval.min(Duration::from_secs(1))
                } else {
                    interval
                };

                tokio::select! {
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                    _ = tokio::time::sleep(wait_dur) => {}
                }

                if *stop_rx.borrow() {
                    break;
                }
                if paused.load(Ordering::SeqCst) {
                    continue;
                }

                let (out_delta, restore_delta) =
                    stepper.next_move(pattern, distance_px, restore_cursor, &mut rng);

                let p_out = platform.clone();
                let move_res = tokio::task::spawn_blocking(move || {
                    p_out.move_relative(out_delta.0, out_delta.1)
                })
                .await
                .unwrap_or_else(|e| Err(AppError::MouseError(format!("Mouse task failed: {e}"))));

                if let Err(err) = move_res {
                    running.store(false, Ordering::SeqCst);
                    on_error(err);
                    break;
                }

                if let Some((rx, ry)) = restore_delta {
                    tokio::select! {
                        _ = stop_rx.changed() => {
                            let p_back = platform.clone();
                            let _ = tokio::task::spawn_blocking(move || {
                                p_back.move_relative(rx, ry)
                            }).await;
                            break;
                        }
                        _ = tokio::time::sleep(Duration::from_millis(120)) => {
                            let p_back = platform.clone();
                            let back_res = tokio::task::spawn_blocking(move || {
                                p_back.move_relative(rx, ry)
                            })
                            .await
                            .unwrap_or_else(|e| Err(AppError::MouseError(format!("Mouse task failed: {e}"))));
                            if let Err(err) = back_res {
                                running.store(false, Ordering::SeqCst);
                                on_error(err);
                                break;
                            }
                        }
                    }
                }

                moves_count.fetch_add(1, Ordering::SeqCst);
                if let Ok(mut ts) = last_move_at.lock() {
                    *ts = Some(Utc::now().to_rfc3339());
                }
            }

            if let Some((rx, ry)) = stepper.return_to_origin() {
                let p_back = platform.clone();
                let _ = tokio::task::spawn_blocking(move || p_back.move_relative(rx, ry)).await;
            }
            running.store(false, Ordering::SeqCst);
        });

        Ok(())
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        if let Ok(mut slot) = self.stop_tx.lock() {
            if let Some(tx) = slot.take() {
                let _ = tx.send(true);
            }
        }
        self.running.store(false, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
    }
}

impl Drop for MouseManager {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn micro_pattern_always_restores_to_origin() {
        let mut stepper = PatternStepper::new();
        let mut rng = StdRng::seed_from_u64(42);
        for _ in 0..10 {
            let (out, restore) = stepper.next_move(MovementPattern::Micro, 20, false, &mut rng);
            let restore = restore.expect("micro movement must always restore");
            assert!(out.0.abs() <= 4 && out.1 == 0);
            assert_eq!(out.0 + restore.0, 0);
            assert_eq!(out.1 + restore.1, 0);
        }
        assert!(stepper.return_to_origin().is_none());
    }

    #[test]
    fn horizontal_and_vertical_stay_bounded_and_return() {
        let mut stepper = PatternStepper::new();
        let mut rng = StdRng::seed_from_u64(7);
        let mut net_x = 0;
        let mut net_y = 0;
        for _ in 0..8 {
            let ((dx, dy), restore) =
                stepper.next_move(MovementPattern::Horizontal, 10, false, &mut rng);
            assert_eq!(dy, 0);
            assert!(restore.is_none());
            net_x += dx;
            net_y += dy;
            assert!(net_x.abs() <= 10 && net_y == 0);
        }
        if let Some((rx, ry)) = stepper.return_to_origin() {
            assert_eq!(net_x + rx, 0);
            assert_eq!(net_y + ry, 0);
        }

        let mut vstepper = PatternStepper::new();
        for _ in 0..5 {
            let ((dx, dy), restore) =
                vstepper.next_move(MovementPattern::Vertical, 6, true, &mut rng);
            assert_eq!(dx, 0);
            assert_eq!(dy.abs(), 6);
            assert_eq!(restore, Some((0, -dy)));
        }
    }

    #[test]
    fn randomized_pattern_remains_strictly_within_bounds() {
        let mut stepper = PatternStepper::new();
        let mut rng = StdRng::seed_from_u64(99);
        let mut net_x = 0;
        let mut net_y = 0;
        let dist = 8;
        for _ in 0..100 {
            let ((dx, dy), restore) =
                stepper.next_move(MovementPattern::Randomized, dist, false, &mut rng);
            assert!(restore.is_none());
            net_x += dx;
            net_y += dy;
            assert!(net_x.abs() <= dist && net_y.abs() <= dist);
        }
        let back = stepper.return_to_origin().unwrap_or((0, 0));
        assert_eq!(net_x + back.0, 0);
        assert_eq!(net_y + back.1, 0);
    }
}
