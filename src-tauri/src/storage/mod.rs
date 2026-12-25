use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};

use crate::types::{
    AppError, AppSettings, DailyUsage, MovementPattern, SessionMode, SessionRecord, SessionStats,
    ThemeMode,
};

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::StorageError(format!("Failed to create data dir: {e}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| AppError::StorageError(format!("Failed to open SQLite db: {e}")))?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.migrate()?;
        Ok(storage)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| AppError::StorageError(format!("Failed to open memory db: {e}")))?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.migrate()?;
        Ok(storage)
    }

    fn migrate(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS settings (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 launch_at_startup INTEGER NOT NULL,
                 minimize_to_tray INTEGER NOT NULL,
                 start_minimized INTEGER NOT NULL,
                 notifications_enabled INTEGER NOT NULL,
                 theme TEXT NOT NULL,
                 prevent_system_sleep INTEGER NOT NULL,
                 prevent_display_sleep INTEGER NOT NULL,
                 default_duration_seconds INTEGER,
                 movement_interval_seconds INTEGER NOT NULL,
                 movement_distance_px INTEGER NOT NULL,
                 movement_pattern TEXT NOT NULL,
                 restore_cursor INTEGER NOT NULL,
                 global_shortcut_enabled INTEGER NOT NULL,
                 global_shortcut TEXT NOT NULL,
                 pause_shortcut TEXT NOT NULL,
                 stop_shortcut TEXT NOT NULL,
                 low_battery_warning_enabled INTEGER NOT NULL,
                 low_battery_threshold INTEGER NOT NULL,
                 warn_long_battery_session INTEGER NOT NULL,
                 wayland_restore_token TEXT
             );
             CREATE TABLE IF NOT EXISTS sessions (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 ended_at TEXT NOT NULL,
                 duration_seconds INTEGER NOT NULL,
                 mode TEXT NOT NULL,
                 completed INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_sessions_started_at ON sessions(started_at DESC);",
        )
        .map_err(|e| AppError::StorageError(format!("Migration failed: {e}")))?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        let row = conn
            .query_row(
                "SELECT launch_at_startup, minimize_to_tray, start_minimized, notifications_enabled,
                        theme, prevent_system_sleep, prevent_display_sleep, default_duration_seconds,
                        movement_interval_seconds, movement_distance_px, movement_pattern, restore_cursor,
                        global_shortcut_enabled, global_shortcut, pause_shortcut, stop_shortcut,
                        low_battery_warning_enabled, low_battery_threshold, warn_long_battery_session,
                        wayland_restore_token
                 FROM settings WHERE id = 1",
                [],
                |r| {
                    let default_dur: Option<i64> = r.get(7)?;
                    let theme_str: String = r.get(4)?;
                    let pattern_str: String = r.get(10)?;
                    let threshold: i64 = r.get(17)?;
                    Ok(AppSettings {
                        launch_at_startup: r.get::<_, i64>(0)? != 0,
                        minimize_to_tray: r.get::<_, i64>(1)? != 0,
                        start_minimized: r.get::<_, i64>(2)? != 0,
                        notifications_enabled: r.get::<_, i64>(3)? != 0,
                        theme: ThemeMode::from_db(&theme_str),
                        prevent_system_sleep: r.get::<_, i64>(5)? != 0,
                        prevent_display_sleep: r.get::<_, i64>(6)? != 0,
                        default_duration_seconds: default_dur.map(|v| v.max(0) as u64),
                        movement_interval_seconds: r.get::<_, i64>(8)?.max(1) as u64,
                        movement_distance_px: r.get::<_, i64>(9)?.clamp(1, 60) as i32,
                        movement_pattern: MovementPattern::from_db(&pattern_str),
                        restore_cursor: r.get::<_, i64>(11)? != 0,
                        global_shortcut_enabled: r.get::<_, i64>(12)? != 0,
                        global_shortcut: r.get(13)?,
                        pause_shortcut: r.get(14)?,
                        stop_shortcut: r.get(15)?,
                        low_battery_warning_enabled: r.get::<_, i64>(16)? != 0,
                        low_battery_threshold: threshold.clamp(5, 50) as u8,
                        warn_long_battery_session: r.get::<_, i64>(18)? != 0,
                        wayland_restore_token: r.get(19)?,
                    })
                },
            )
            .optional()
            .map_err(|e| AppError::StorageError(format!("Failed to load settings: {e}")))?;

        match row {
            Some(settings) => Ok(settings),
            None => {
                let defaults = AppSettings::default();
                drop(conn);
                self.save_settings(&defaults)?;
                Ok(defaults)
            }
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AppError> {
        settings.validate()?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO settings (
                 id, launch_at_startup, minimize_to_tray, start_minimized, notifications_enabled,
                 theme, prevent_system_sleep, prevent_display_sleep, default_duration_seconds,
                 movement_interval_seconds, movement_distance_px, movement_pattern, restore_cursor,
                 global_shortcut_enabled, global_shortcut, pause_shortcut, stop_shortcut,
                 low_battery_warning_enabled, low_battery_threshold, warn_long_battery_session,
                 wayland_restore_token
             ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
             ON CONFLICT(id) DO UPDATE SET
                 launch_at_startup = excluded.launch_at_startup,
                 minimize_to_tray = excluded.minimize_to_tray,
                 start_minimized = excluded.start_minimized,
                 notifications_enabled = excluded.notifications_enabled,
                 theme = excluded.theme,
                 prevent_system_sleep = excluded.prevent_system_sleep,
                 prevent_display_sleep = excluded.prevent_display_sleep,
                 default_duration_seconds = excluded.default_duration_seconds,
                 movement_interval_seconds = excluded.movement_interval_seconds,
                 movement_distance_px = excluded.movement_distance_px,
                 movement_pattern = excluded.movement_pattern,
                 restore_cursor = excluded.restore_cursor,
                 global_shortcut_enabled = excluded.global_shortcut_enabled,
                 global_shortcut = excluded.global_shortcut,
                 pause_shortcut = excluded.pause_shortcut,
                 stop_shortcut = excluded.stop_shortcut,
                 low_battery_warning_enabled = excluded.low_battery_warning_enabled,
                 low_battery_threshold = excluded.low_battery_threshold,
                 warn_long_battery_session = excluded.warn_long_battery_session,
                 wayland_restore_token = excluded.wayland_restore_token",
            params![
                settings.launch_at_startup as i64,
                settings.minimize_to_tray as i64,
                settings.start_minimized as i64,
                settings.notifications_enabled as i64,
                settings.theme.as_str(),
                settings.prevent_system_sleep as i64,
                settings.prevent_display_sleep as i64,
                settings.default_duration_seconds.map(|v| v as i64),
                settings.movement_interval_seconds as i64,
                settings.movement_distance_px as i64,
                settings.movement_pattern.as_str(),
                settings.restore_cursor as i64,
                settings.global_shortcut_enabled as i64,
                settings.global_shortcut,
                settings.pause_shortcut,
                settings.stop_shortcut,
                settings.low_battery_warning_enabled as i64,
                settings.low_battery_threshold as i64,
                settings.warn_long_battery_session as i64,
                settings.wayland_restore_token,
            ],
        )
        .map_err(|e| AppError::StorageError(format!("Failed to save settings: {e}")))?;
        Ok(())
    }

    pub fn update_restore_token(&self, token: Option<String>) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        conn.execute(
            "UPDATE settings SET wayland_restore_token = ?1 WHERE id = 1",
            params![token],
        )
        .map_err(|e| AppError::StorageError(format!("Failed to update restore token: {e}")))?;
        Ok(())
    }

    pub fn record_session(
        &self,
        started_at: &str,
        ended_at: &str,
        duration_seconds: u64,
        mode: SessionMode,
        completed: bool,
    ) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO sessions (started_at, ended_at, duration_seconds, mode, completed)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                started_at,
                ended_at,
                duration_seconds as i64,
                mode.as_str(),
                completed as i64
            ],
        )
        .map_err(|e| AppError::StorageError(format!("Failed to record session: {e}")))?;
        Ok(())
    }

    pub fn get_stats(&self) -> Result<SessionStats, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;

        let (total_sessions, total_keep_awake_seconds, total_mouse_sessions, total_combined_sessions, avg_secs): (i64, i64, i64, i64, f64) =
            conn.query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN mode IN ('keep_awake', 'combined') THEN duration_seconds ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN mode IN ('mouse_jiggler', 'combined') THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN mode = 'combined' THEN 1 ELSE 0 END), 0),
                    COALESCE(AVG(duration_seconds), 0)
                 FROM sessions",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|e| AppError::StorageError(format!("Failed to query stats: {e}")))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, started_at, ended_at, duration_seconds, mode, completed
                 FROM sessions ORDER BY id DESC LIMIT 12",
            )
            .map_err(|e| AppError::StorageError(format!("Failed to prepare recent query: {e}")))?;
        let recent_sessions: Vec<SessionRecord> = stmt
            .query_map([], |r| {
                let mode_str: String = r.get(4)?;
                Ok(SessionRecord {
                    id: r.get(0)?,
                    started_at: r.get(1)?,
                    ended_at: r.get(2)?,
                    duration_seconds: r.get::<_, i64>(3)?.max(0) as u64,
                    mode: SessionMode::from_db(&mode_str),
                    completed: r.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(|e| AppError::StorageError(format!("Failed to read recent sessions: {e}")))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::StorageError(format!("Failed to collect sessions: {e}")))?;

        let last_session = recent_sessions.first().cloned();

        // Aggregate last 7 days locally
        let today = Utc::now().date_naive();
        let mut daily_usage = Vec::with_capacity(7);
        for offset in (0..7).rev() {
            let day = today - Duration::days(offset);
            let day_str = day.format("%Y-%m-%d").to_string();
            let prefix = format!("{day_str}%");
            let (secs, count): (i64, i64) = conn
                .query_row(
                    "SELECT COALESCE(SUM(duration_seconds), 0), COUNT(*)
                     FROM sessions WHERE started_at LIKE ?1",
                    params![prefix],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((0, 0));
            daily_usage.push(DailyUsage {
                date: day_str,
                total_seconds: secs.max(0) as u64,
                session_count: count.max(0) as u64,
            });
        }

        // Suppress unused import warning on some builds
        let _: fn() -> DateTime<Utc> = Utc::now;

        Ok(SessionStats {
            total_sessions: total_sessions.max(0) as u64,
            total_keep_awake_seconds: total_keep_awake_seconds.max(0) as u64,
            total_mouse_sessions: total_mouse_sessions.max(0) as u64,
            total_combined_sessions: total_combined_sessions.max(0) as u64,
            average_duration_seconds: avg_secs.max(0.0).round() as u64,
            last_session,
            recent_sessions,
            daily_usage,
        })
    }

    pub fn clear_sessions(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::StorageError("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM sessions", [])
            .map_err(|e| AppError::StorageError(format!("Failed to clear sessions: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_validation() {
        let store = Storage::open_in_memory().unwrap();
        let initial = store.load_settings().unwrap();
        assert_eq!(initial.movement_pattern, MovementPattern::Micro);
        assert!(initial.minimize_to_tray);

        let mut updated = initial.clone();
        updated.movement_pattern = MovementPattern::Randomized;
        updated.movement_distance_px = 12;
        updated.default_duration_seconds = None;
        updated.wayland_restore_token = Some("tok-123".into());
        store.save_settings(&updated).unwrap();

        let reloaded = store.load_settings().unwrap();
        assert_eq!(reloaded.movement_pattern, MovementPattern::Randomized);
        assert_eq!(reloaded.movement_distance_px, 12);
        assert_eq!(reloaded.default_duration_seconds, None);
        assert_eq!(reloaded.wayland_restore_token.as_deref(), Some("tok-123"));

        updated.movement_distance_px = 500;
        assert!(store.save_settings(&updated).is_err());
    }

    #[test]
    fn session_stats_aggregate_and_clear() {
        let store = Storage::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        store
            .record_session(&now, &now, 600, SessionMode::KeepAwake, true)
            .unwrap();
        store
            .record_session(&now, &now, 1200, SessionMode::Combined, true)
            .unwrap();
        store
            .record_session(&now, &now, 300, SessionMode::MouseJiggler, false)
            .unwrap();

        let stats = store.get_stats().unwrap();
        assert_eq!(stats.total_sessions, 3);
        assert_eq!(stats.total_keep_awake_seconds, 1800);
        assert_eq!(stats.total_mouse_sessions, 2);
        assert_eq!(stats.total_combined_sessions, 1);
        assert_eq!(stats.average_duration_seconds, 700);
        assert_eq!(stats.recent_sessions.len(), 3);
        assert_eq!(stats.daily_usage.len(), 7);

        store.clear_sessions().unwrap();
        let cleared = store.get_stats().unwrap();
        assert_eq!(cleared.total_sessions, 0);
        assert!(cleared.last_session.is_none());
    }
}
