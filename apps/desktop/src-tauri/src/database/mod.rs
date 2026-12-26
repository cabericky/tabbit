use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;

use chrono::{Duration, Utc};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use thiserror::Error;

use crate::activity_monitor::{ActivityLogEntry, ApplicationRecord, MonitoringSettings};
use crate::analytics::{
    compute_achievements, compute_streak_days, AnalyticsOverview, DailyTrendPoint,
    FocusStreakSummary, UsageBreakdownItem,
};
use crate::browser::WebsiteRecord;
use crate::character::{
    CharacterCustomization, CharacterSnapshot, CharacterState, CompanionSettings,
};
use crate::focus::{BreakSessionRecord, FocusHistory, FocusSessionRecord, FocusSettings};
use crate::interventions::{InterventionEventRecord, InterventionSettings};
use crate::DashboardSummary;

const SETTING_COMPANION_VISIBLE: &str = "companion.visible";
const SETTING_COMPANION_ALWAYS_ON_TOP: &str = "companion.always_on_top";
const SETTING_COMPANION_POS_X: &str = "companion.position_x";
const SETTING_COMPANION_POS_Y: &str = "companion.position_y";
const SETTING_COMPANION_ANIM_SPEED: &str = "companion.animation_speed";

const SETTING_MONITORING_ENABLED: &str = "monitoring.enabled";
const SETTING_MONITORING_IDLE_SECONDS: &str = "monitoring.idle_threshold_seconds";

const SETTING_FOCUS_DURATION_MIN: &str = "focus.duration_minutes";
const SETTING_SHORT_BREAK_MIN: &str = "focus.short_break_minutes";
const SETTING_LONG_BREAK_MIN: &str = "focus.long_break_minutes";
const SETTING_LONG_BREAK_INTERVAL: &str = "focus.long_break_interval";
const SETTING_AUTO_START_BREAKS: &str = "focus.auto_start_breaks";
const SETTING_MANDATORY_BREAKS: &str = "focus.mandatory_breaks";

const SETTING_INTERVENTION_APPROACHING_PCT: &str = "intervention.approaching_threshold_percent";
const SETTING_INTERVENTION_GRACE_SECONDS: &str = "intervention.grace_period_seconds";
const SETTING_INTERVENTION_CLOSE_TAB: &str = "intervention.close_tab_enabled";
const SETTING_INTERVENTION_REQUIRE_BREAK: &str = "intervention.require_break_to_restore";
const SETTING_INTERVENTION_OVERRIDE_MIN: &str = "intervention.override_duration_minutes";
const SETTING_INTERVENTION_NOTIFICATIONS: &str = "intervention.notifications_enabled";

#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("SQLx database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

/// Manages local SQLite persistence and migrations.
#[derive(Clone)]
pub struct DatabaseManager {
    pool: SqlitePool,
}

impl DatabaseManager {
    /// Connects to the SQLite file (creating it if absent), applies pragmas, and runs migrations.
    pub async fn connect(db_path: &Path) -> Result<Self, DatabaseError> {
        let db_url = format!("sqlite://{}", db_path.display());
        let options = SqliteConnectOptions::from_str(&db_url)?
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self { pool })
    }

    /// Verifies that SQLite responds to queries.
    pub async fn ping(&self) -> Result<(), DatabaseError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    async fn upsert_settings(&self, pairs: &[(&str, String)]) -> Result<(), DatabaseError> {
        let mut tx = self.pool.begin().await?;
        for (key, value) in pairs {
            sqlx::query(
                "INSERT INTO app_settings (setting_key, setting_value, updated_at)
                 VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
                 ON CONFLICT(setting_key) DO UPDATE SET
                    setting_value = excluded.setting_value,
                    updated_at = excluded.updated_at",
            )
            .bind(key)
            .bind(value)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn load_settings_prefix(&self, prefix: &str) -> Result<HashMap<String, String>, DatabaseError> {
        let rows = sqlx::query(
            "SELECT setting_key, setting_value
             FROM app_settings
             WHERE setting_key LIKE ?",
        )
        .bind(format!("{prefix}%"))
        .fetch_all(&self.pool)
        .await?;

        let mut map = HashMap::with_capacity(rows.len());
        for row in rows {
            map.insert(row.get("setting_key"), row.get("setting_value"));
        }
        Ok(map)
    }

    /// Loads the persisted character snapshot from SQLite.
    pub async fn load_character_snapshot(&self) -> Result<CharacterSnapshot, DatabaseError> {
        let char_row = sqlx::query(
            "SELECT character_name, character_type, character_state, character_experience, character_level, customization_data
             FROM character_data
             WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(match char_row {
            Some(row) => {
                let raw_state: String = row.get("character_state");
                let state = CharacterState::from_str(&raw_state).unwrap_or(CharacterState::Idle);
                let message = state
                    .default_message()
                    .map(str::to_string)
                    .or_else(|| Some("Ready to help you focus today!".to_string()));
                let raw_custom: String = row.get("customization_data");
                let customization =
                    serde_json::from_str::<CharacterCustomization>(&raw_custom).unwrap_or_default();
                let raw_type: String = row.get("character_type");
                let character_type = if raw_type == "default" || raw_type.trim().is_empty() {
                    "classic".to_string()
                } else {
                    raw_type
                };
                CharacterSnapshot {
                    name: row.get("character_name"),
                    character_type,
                    state,
                    experience: row.get("character_experience"),
                    level: row.get("character_level"),
                    message,
                    customization,
                }
            }
            None => CharacterSnapshot::default(),
        })
    }

    /// Persists character state, customization, XP, and name changes to SQLite.
    pub async fn save_character_snapshot(
        &self,
        snapshot: &CharacterSnapshot,
    ) -> Result<(), DatabaseError> {
        let customization_json = serde_json::to_string(&snapshot.customization)
            .unwrap_or_else(|_| "{}".to_string());
        sqlx::query(
            "UPDATE character_data
             SET character_name = ?,
                 character_type = ?,
                 character_state = ?,
                 character_experience = ?,
                 character_level = ?,
                 customization_data = ?,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = 1",
        )
        .bind(&snapshot.name)
        .bind(&snapshot.character_type)
        .bind(snapshot.state.as_str())
        .bind(snapshot.experience)
        .bind(snapshot.level)
        .bind(customization_json)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Loads companion window settings from `app_settings`.
    pub async fn load_companion_settings(&self) -> Result<CompanionSettings, DatabaseError> {
        let map = self.load_settings_prefix("companion.").await?;

        let mut settings = CompanionSettings::default();
        if let Some(val) = map.get(SETTING_COMPANION_VISIBLE) {
            settings.visible = val == "true";
        }
        if let Some(val) = map.get(SETTING_COMPANION_ALWAYS_ON_TOP) {
            settings.always_on_top = val == "true";
        }
        if let Some(val) = map.get(SETTING_COMPANION_POS_X) {
            settings.position_x = val.parse::<i32>().ok();
        }
        if let Some(val) = map.get(SETTING_COMPANION_POS_Y) {
            settings.position_y = val.parse::<i32>().ok();
        }
        if let Some(val) = map.get(SETTING_COMPANION_ANIM_SPEED) {
            if let Ok(parsed) = val.parse::<f64>() {
                settings.animation_speed = parsed;
            }
        }

        Ok(settings.sanitized())
    }

    /// Persists companion window settings inside a single SQLite transaction.
    pub async fn save_companion_settings(
        &self,
        settings: &CompanionSettings,
    ) -> Result<(), DatabaseError> {
        let pairs = [
            (SETTING_COMPANION_VISIBLE, settings.visible.to_string()),
            (
                SETTING_COMPANION_ALWAYS_ON_TOP,
                settings.always_on_top.to_string(),
            ),
            (
                SETTING_COMPANION_POS_X,
                settings
                    .position_x
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
            (
                SETTING_COMPANION_POS_Y,
                settings
                    .position_y
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
            (
                SETTING_COMPANION_ANIM_SPEED,
                format!("{:.2}", settings.animation_speed),
            ),
        ];
        self.upsert_settings(&pairs).await
    }

    /// Loads desktop monitoring settings from `app_settings`.
    pub async fn load_monitoring_settings(&self) -> Result<MonitoringSettings, DatabaseError> {
        let map = self.load_settings_prefix("monitoring.").await?;
        let mut settings = MonitoringSettings::default();
        if let Some(val) = map.get(SETTING_MONITORING_ENABLED) {
            settings.enabled = val == "true";
        }
        if let Some(val) = map.get(SETTING_MONITORING_IDLE_SECONDS) {
            if let Ok(parsed) = val.parse::<u64>() {
                settings.idle_threshold_seconds = parsed;
            }
        }
        Ok(settings.sanitized())
    }

    /// Persists desktop monitoring settings in `app_settings`.
    pub async fn save_monitoring_settings(
        &self,
        settings: &MonitoringSettings,
    ) -> Result<(), DatabaseError> {
        let clean = settings.clone().sanitized();
        let pairs = [
            (SETTING_MONITORING_ENABLED, clean.enabled.to_string()),
            (
                SETTING_MONITORING_IDLE_SECONDS,
                clean.idle_threshold_seconds.to_string(),
            ),
        ];
        self.upsert_settings(&pairs).await
    }

    /// Registers a foreground application if unseen and returns its record with today's seconds.
    pub async fn ensure_application(
        &self,
        app_name: &str,
        executable_identifier: &str,
    ) -> Result<ApplicationRecord, DatabaseError> {
        sqlx::query(
            "INSERT INTO applications (app_name, executable_identifier)
             VALUES (?, ?)
             ON CONFLICT(executable_identifier) DO NOTHING",
        )
        .bind(app_name)
        .bind(executable_identifier)
        .execute(&self.pool)
        .await?;

        let row = sqlx::query(
            "SELECT
                a.id,
                a.app_name,
                a.executable_identifier,
                a.category,
                a.daily_limit_seconds,
                a.is_enabled,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND date(l.started_at) = date('now') THEN l.duration_seconds ELSE 0 END), 0) AS today_seconds
             FROM applications a
             LEFT JOIN activity_logs l ON l.application_id = a.id AND l.activity_type = 'app'
             WHERE a.executable_identifier = ?
             GROUP BY a.id",
        )
        .bind(executable_identifier)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_application(&row))
    }

    /// Records a desktop activity duration segment into `activity_logs`.
    pub async fn record_activity_segment(
        &self,
        application_id: i64,
        started_at: &str,
        ended_at: &str,
        duration_seconds: i64,
        is_idle: bool,
    ) -> Result<(), DatabaseError> {
        sqlx::query(
            "INSERT INTO activity_logs (activity_type, application_id, started_at, ended_at, duration_seconds, is_idle)
             VALUES ('app', ?, ?, ?, ?, ?)",
        )
        .bind(application_id)
        .bind(started_at)
        .bind(ended_at)
        .bind(duration_seconds)
        .bind(if is_idle { 1 } else { 0 })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists all monitored applications with today's accumulated active usage seconds.
    pub async fn list_applications(&self) -> Result<Vec<ApplicationRecord>, DatabaseError> {
        let rows = sqlx::query(
            "SELECT
                a.id,
                a.app_name,
                a.executable_identifier,
                a.category,
                a.daily_limit_seconds,
                a.is_enabled,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND date(l.started_at) = date('now') THEN l.duration_seconds ELSE 0 END), 0) AS today_seconds
             FROM applications a
             LEFT JOIN activity_logs l ON l.application_id = a.id AND l.activity_type = 'app'
             GROUP BY a.id
             ORDER BY today_seconds DESC, a.app_name COLLATE NOCASE ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_application).collect())
    }

    /// Updates an application's productivity category, daily limit, and monitoring enabled state.
    pub async fn update_application_config(
        &self,
        id: i64,
        category: &str,
        daily_limit_seconds: Option<i64>,
        is_enabled: bool,
    ) -> Result<ApplicationRecord, DatabaseError> {
        if !matches!(category, "productive" | "neutral" | "distracting") {
            return Err(DatabaseError::InvalidInput(format!(
                "Unsupported application category: {category}"
            )));
        }
        if let Some(limit) = daily_limit_seconds {
            if limit <= 0 {
                return Err(DatabaseError::InvalidInput(
                    "Daily limit must be greater than zero seconds".to_string(),
                ));
            }
        }

        let res = sqlx::query(
            "UPDATE applications
             SET category = ?,
                 daily_limit_seconds = ?,
                 is_enabled = ?,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?",
        )
        .bind(category)
        .bind(daily_limit_seconds)
        .bind(if is_enabled { 1 } else { 0 })
        .bind(id)
        .execute(&self.pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(DatabaseError::InvalidInput(format!(
                "Application with id {id} not found"
            )));
        }

        let row = sqlx::query(
            "SELECT
                a.id,
                a.app_name,
                a.executable_identifier,
                a.category,
                a.daily_limit_seconds,
                a.is_enabled,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND date(l.started_at) = date('now') THEN l.duration_seconds ELSE 0 END), 0) AS today_seconds
             FROM applications a
             LEFT JOIN activity_logs l ON l.application_id = a.id AND l.activity_type = 'app'
             WHERE a.id = ?
             GROUP BY a.id",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_application(&row))
    }

    /// Lists recent activity timeline entries for today.
    pub async fn list_recent_activity_logs(
        &self,
        limit: i64,
    ) -> Result<Vec<ActivityLogEntry>, DatabaseError> {
        let clamped_limit = limit.clamp(1, 200);
        let rows = sqlx::query(
            "SELECT
                l.id,
                l.activity_type,
                COALESCE(a.app_name, w.domain, 'Unknown') AS target_name,
                a.executable_identifier,
                COALESCE(a.category, w.category, 'neutral') AS category,
                l.started_at,
                l.ended_at,
                l.duration_seconds,
                l.is_idle
             FROM activity_logs l
             LEFT JOIN applications a ON l.application_id = a.id
             LEFT JOIN websites w ON l.website_id = w.id
             ORDER BY l.started_at DESC, l.id DESC
             LIMIT ?",
        )
        .bind(clamped_limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| ActivityLogEntry {
                id: row.get("id"),
                activity_type: row.get("activity_type"),
                target_name: row.get("target_name"),
                executable_identifier: row.get("executable_identifier"),
                category: row.get("category"),
                started_at: row.get("started_at"),
                ended_at: row.get("ended_at"),
                duration_seconds: row.get("duration_seconds"),
                is_idle: row.get::<i64, _>("is_idle") != 0,
            })
            .collect())
    }

    /// Deletes recorded activity logs (privacy deletion control).
    pub async fn clear_activity_history(&self) -> Result<(), DatabaseError> {
        sqlx::query("DELETE FROM activity_logs")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Registers a normalized website domain if unseen and returns its record.
    pub async fn ensure_website(&self, domain: &str) -> Result<WebsiteRecord, DatabaseError> {
        sqlx::query(
            "INSERT INTO websites (domain)
             VALUES (?)
             ON CONFLICT(domain) DO NOTHING",
        )
        .bind(domain)
        .execute(&self.pool)
        .await?;

        self.get_website_by_domain(domain).await
    }

    async fn get_website_by_domain(&self, domain: &str) -> Result<WebsiteRecord, DatabaseError> {
        let row = sqlx::query(
            "SELECT
                w.id,
                w.domain,
                w.exception_pattern,
                w.category,
                w.daily_limit_seconds,
                w.is_blocked,
                w.is_enabled,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND date(l.started_at) = date('now') THEN l.duration_seconds ELSE 0 END), 0) AS today_seconds
             FROM websites w
             LEFT JOIN activity_logs l ON l.website_id = w.id AND l.activity_type = 'website'
             WHERE w.domain = ?
             GROUP BY w.id",
        )
        .bind(domain)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_website(&row))
    }

    /// Records a website activity segment into `activity_logs`.
    pub async fn record_website_activity(
        &self,
        website_id: i64,
        started_at: &str,
        ended_at: &str,
        duration_seconds: i64,
        is_idle: bool,
    ) -> Result<(), DatabaseError> {
        sqlx::query(
            "INSERT INTO activity_logs (activity_type, website_id, started_at, ended_at, duration_seconds, is_idle)
             VALUES ('website', ?, ?, ?, ?, ?)",
        )
        .bind(website_id)
        .bind(started_at)
        .bind(ended_at)
        .bind(duration_seconds)
        .bind(if is_idle { 1 } else { 0 })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists all configured/tracked websites with today's usage seconds.
    pub async fn list_websites(&self) -> Result<Vec<WebsiteRecord>, DatabaseError> {
        let rows = sqlx::query(
            "SELECT
                w.id,
                w.domain,
                w.exception_pattern,
                w.category,
                w.daily_limit_seconds,
                w.is_blocked,
                w.is_enabled,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND date(l.started_at) = date('now') THEN l.duration_seconds ELSE 0 END), 0) AS today_seconds
             FROM websites w
             LEFT JOIN activity_logs l ON l.website_id = w.id AND l.activity_type = 'website'
             GROUP BY w.id
             ORDER BY today_seconds DESC, w.domain COLLATE NOCASE ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_website).collect())
    }

    /// Creates or updates a website rule in SQLite.
    pub async fn upsert_website_config(
        &self,
        domain: &str,
        exception_pattern: Option<&str>,
        category: &str,
        daily_limit_seconds: Option<i64>,
        is_blocked: bool,
        is_enabled: bool,
    ) -> Result<WebsiteRecord, DatabaseError> {
        if !matches!(
            category,
            "productive"
                | "neutral"
                | "distracting"
                | "social_media"
                | "video_entertainment"
                | "communication"
                | "custom"
        ) {
            return Err(DatabaseError::InvalidInput(format!(
                "Unsupported website category: {category}"
            )));
        }
        if let Some(limit) = daily_limit_seconds {
            if limit <= 0 {
                return Err(DatabaseError::InvalidInput(
                    "Daily limit must be greater than zero seconds".to_string(),
                ));
            }
        }

        let clean_exception = exception_pattern
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string);

        sqlx::query(
            "INSERT INTO websites (domain, exception_pattern, category, daily_limit_seconds, is_blocked, is_enabled)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(domain) DO UPDATE SET
                exception_pattern = excluded.exception_pattern,
                category = excluded.category,
                daily_limit_seconds = excluded.daily_limit_seconds,
                is_blocked = excluded.is_blocked,
                is_enabled = excluded.is_enabled,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        )
        .bind(domain)
        .bind(clean_exception)
        .bind(category)
        .bind(daily_limit_seconds)
        .bind(if is_blocked { 1 } else { 0 })
        .bind(if is_enabled { 1 } else { 0 })
        .execute(&self.pool)
        .await?;

        self.get_website_by_domain(domain).await
    }

    /// Removes a website entry by id.
    pub async fn delete_website(&self, id: i64) -> Result<(), DatabaseError> {
        sqlx::query("DELETE FROM websites WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Loads focus & break configuration from `app_settings`.
    pub async fn load_focus_settings(&self) -> Result<FocusSettings, DatabaseError> {
        let map = self.load_settings_prefix("focus.").await?;
        let mut settings = FocusSettings::default();
        if let Some(val) = map.get(SETTING_FOCUS_DURATION_MIN) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.focus_duration_minutes = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_SHORT_BREAK_MIN) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.short_break_minutes = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_LONG_BREAK_MIN) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.long_break_minutes = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_LONG_BREAK_INTERVAL) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.long_break_interval = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_AUTO_START_BREAKS) {
            settings.auto_start_breaks = val == "true";
        }
        if let Some(val) = map.get(SETTING_MANDATORY_BREAKS) {
            settings.mandatory_breaks = val == "true";
        }
        Ok(settings.sanitized())
    }

    /// Persists focus & break configuration into `app_settings`.
    pub async fn save_focus_settings(&self, settings: &FocusSettings) -> Result<(), DatabaseError> {
        let clean = settings.clone().sanitized();
        let pairs = [
            (
                SETTING_FOCUS_DURATION_MIN,
                clean.focus_duration_minutes.to_string(),
            ),
            (
                SETTING_SHORT_BREAK_MIN,
                clean.short_break_minutes.to_string(),
            ),
            (SETTING_LONG_BREAK_MIN, clean.long_break_minutes.to_string()),
            (
                SETTING_LONG_BREAK_INTERVAL,
                clean.long_break_interval.to_string(),
            ),
            (
                SETTING_AUTO_START_BREAKS,
                clean.auto_start_breaks.to_string(),
            ),
            (SETTING_MANDATORY_BREAKS, clean.mandatory_breaks.to_string()),
        ];
        self.upsert_settings(&pairs).await
    }

    /// Creates a new running focus session row in SQLite.
    pub async fn create_focus_session(
        &self,
        planned_duration_seconds: i64,
        started_at: &str,
    ) -> Result<i64, DatabaseError> {
        let res = sqlx::query(
            "INSERT INTO focus_sessions (session_type, planned_duration_seconds, started_at, duration_seconds, completed, status)
             VALUES ('focus', ?, ?, 0, 0, 'running')",
        )
        .bind(planned_duration_seconds)
        .bind(started_at)
        .execute(&self.pool)
        .await?;
        Ok(res.last_insert_rowid())
    }

    /// Marks a focus session as completed or cancelled with its final duration.
    pub async fn finish_focus_session(
        &self,
        id: i64,
        ended_at: &str,
        duration_seconds: i64,
        completed: bool,
    ) -> Result<(), DatabaseError> {
        let status = if completed { "completed" } else { "cancelled" };
        sqlx::query(
            "UPDATE focus_sessions
             SET ended_at = ?,
                 duration_seconds = ?,
                 completed = ?,
                 status = ?
             WHERE id = ?",
        )
        .bind(ended_at)
        .bind(duration_seconds.max(0))
        .bind(if completed { 1 } else { 0 })
        .bind(status)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Creates a new break session row in SQLite.
    pub async fn create_break_session(
        &self,
        break_type: &str,
        focus_session_id: Option<i64>,
        planned_duration_seconds: i64,
        started_at: &str,
    ) -> Result<i64, DatabaseError> {
        let res = sqlx::query(
            "INSERT INTO break_sessions (break_type, focus_session_id, planned_duration_seconds, started_at, duration_seconds, completed)
             VALUES (?, ?, ?, ?, 0, 0)",
        )
        .bind(break_type)
        .bind(focus_session_id)
        .bind(planned_duration_seconds)
        .bind(started_at)
        .execute(&self.pool)
        .await?;
        Ok(res.last_insert_rowid())
    }

    /// Marks a break session as completed or skipped early with its final duration.
    pub async fn finish_break_session(
        &self,
        id: i64,
        ended_at: &str,
        duration_seconds: i64,
        completed: bool,
    ) -> Result<(), DatabaseError> {
        sqlx::query(
            "UPDATE break_sessions
             SET ended_at = ?,
                 duration_seconds = ?,
                 completed = ?
             WHERE id = ?",
        )
        .bind(ended_at)
        .bind(duration_seconds.max(0))
        .bind(if completed { 1 } else { 0 })
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Loads recent focus and break session history from SQLite.
    pub async fn list_focus_history(&self, limit: i64) -> Result<FocusHistory, DatabaseError> {
        let clamped = limit.clamp(1, 100);
        let focus_rows = sqlx::query(
            "SELECT id, planned_duration_seconds, started_at, ended_at, duration_seconds, completed, status
             FROM focus_sessions
             ORDER BY started_at DESC, id DESC
             LIMIT ?",
        )
        .bind(clamped)
        .fetch_all(&self.pool)
        .await?;

        let break_rows = sqlx::query(
            "SELECT id, break_type, focus_session_id, planned_duration_seconds, started_at, ended_at, duration_seconds, completed
             FROM break_sessions
             ORDER BY started_at DESC, id DESC
             LIMIT ?",
        )
        .bind(clamped)
        .fetch_all(&self.pool)
        .await?;

        Ok(FocusHistory {
            focus_sessions: focus_rows
                .into_iter()
                .map(|r| FocusSessionRecord {
                    id: r.get("id"),
                    planned_duration_seconds: r.get("planned_duration_seconds"),
                    started_at: r.get("started_at"),
                    ended_at: r.get("ended_at"),
                    duration_seconds: r.get("duration_seconds"),
                    completed: r.get::<i64, _>("completed") != 0,
                    status: r.get("status"),
                })
                .collect(),
            break_sessions: break_rows
                .into_iter()
                .map(|r| BreakSessionRecord {
                    id: r.get("id"),
                    break_type: r.get("break_type"),
                    focus_session_id: r.get("focus_session_id"),
                    planned_duration_seconds: r.get("planned_duration_seconds"),
                    started_at: r.get("started_at"),
                    ended_at: r.get("ended_at"),
                    duration_seconds: r.get("duration_seconds"),
                    completed: r.get::<i64, _>("completed") != 0,
                })
                .collect(),
        })
    }

    /// Loads progressive intervention policy settings from `app_settings`.
    pub async fn load_intervention_settings(&self) -> Result<InterventionSettings, DatabaseError> {
        let map = self.load_settings_prefix("intervention.").await?;
        let mut settings = InterventionSettings::default();
        if let Some(val) = map.get(SETTING_INTERVENTION_APPROACHING_PCT) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.approaching_threshold_percent = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_INTERVENTION_GRACE_SECONDS) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.grace_period_seconds = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_INTERVENTION_CLOSE_TAB) {
            settings.close_tab_enabled = val == "true";
        }
        if let Some(val) = map.get(SETTING_INTERVENTION_REQUIRE_BREAK) {
            settings.require_break_to_restore = val == "true";
        }
        if let Some(val) = map.get(SETTING_INTERVENTION_OVERRIDE_MIN) {
            if let Ok(parsed) = val.parse::<u32>() {
                settings.override_duration_minutes = parsed;
            }
        }
        if let Some(val) = map.get(SETTING_INTERVENTION_NOTIFICATIONS) {
            settings.notifications_enabled = val == "true";
        }
        Ok(settings.sanitized())
    }

    /// Persists progressive intervention policy settings into `app_settings`.
    pub async fn save_intervention_settings(
        &self,
        settings: &InterventionSettings,
    ) -> Result<(), DatabaseError> {
        let clean = settings.clone().sanitized();
        let pairs = [
            (
                SETTING_INTERVENTION_APPROACHING_PCT,
                clean.approaching_threshold_percent.to_string(),
            ),
            (
                SETTING_INTERVENTION_GRACE_SECONDS,
                clean.grace_period_seconds.to_string(),
            ),
            (
                SETTING_INTERVENTION_CLOSE_TAB,
                clean.close_tab_enabled.to_string(),
            ),
            (
                SETTING_INTERVENTION_REQUIRE_BREAK,
                clean.require_break_to_restore.to_string(),
            ),
            (
                SETTING_INTERVENTION_OVERRIDE_MIN,
                clean.override_duration_minutes.to_string(),
            ),
            (
                SETTING_INTERVENTION_NOTIFICATIONS,
                clean.notifications_enabled.to_string(),
            ),
        ];
        self.upsert_settings(&pairs).await
    }

    /// Resolves a website id by normalized domain if present.
    pub async fn find_website_id(&self, domain: &str) -> Result<Option<i64>, DatabaseError> {
        let row = sqlx::query("SELECT id FROM websites WHERE domain = ?")
            .bind(domain)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get("id")))
    }

    /// Appends an entry to the `intervention_events` audit log.
    pub async fn record_intervention_event(
        &self,
        target_type: &str,
        website_id: Option<i64>,
        application_id: Option<i64>,
        stage: &str,
        action_taken: &str,
        overridden: bool,
    ) -> Result<(), DatabaseError> {
        sqlx::query(
            "INSERT INTO intervention_events (target_type, website_id, application_id, stage, action_taken, overridden)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(target_type)
        .bind(website_id)
        .bind(application_id)
        .bind(stage)
        .bind(action_taken)
        .bind(if overridden { 1 } else { 0 })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists recent intervention events with resolved website or application names.
    pub async fn list_intervention_events(
        &self,
        limit: i64,
    ) -> Result<Vec<InterventionEventRecord>, DatabaseError> {
        let clamped = limit.clamp(1, 100);
        let rows = sqlx::query(
            "SELECT
                e.id,
                e.target_type,
                COALESCE(w.domain, a.app_name, 'Unknown') AS target_name,
                e.stage,
                e.action_taken,
                e.overridden,
                e.occurred_at
             FROM intervention_events e
             LEFT JOIN websites w ON e.website_id = w.id
             LEFT JOIN applications a ON e.application_id = a.id
             ORDER BY e.occurred_at DESC, e.id DESC
             LIMIT ?",
        )
        .bind(clamped)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| InterventionEventRecord {
                id: r.get("id"),
                target_type: r.get("target_type"),
                target_name: r.get("target_name"),
                stage: r.get("stage"),
                action_taken: r.get("action_taken"),
                overridden: r.get::<i64, _>("overridden") != 0,
                occurred_at: r.get("occurred_at"),
            })
            .collect())
    }

    /// Computes daily & weekly analytics, top apps/websites, focus streaks, and achievements.
    pub async fn get_analytics_overview(
        &self,
        period_days: i64,
        character_level: i64,
    ) -> Result<AnalyticsOverview, DatabaseError> {
        let clamped_days = period_days.clamp(1, 30);
        let since_offset = format!("-{} days", clamped_days - 1);
        let week_offset = "-6 days";
        let today = Utc::now().date_naive();

        let activity_rows = sqlx::query(
            "SELECT
                date(l.started_at) AS day,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND l.activity_type = 'app' THEN l.duration_seconds ELSE 0 END), 0) AS app_seconds,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND l.activity_type = 'website' THEN l.duration_seconds ELSE 0 END), 0) AS website_seconds,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND (
                    (l.activity_type = 'app' AND a.category = 'distracting')
                    OR (l.activity_type = 'website' AND w.category IN ('distracting', 'social_media', 'video_entertainment', 'communication'))
                ) THEN l.duration_seconds ELSE 0 END), 0) AS distracting_seconds
             FROM activity_logs l
             LEFT JOIN applications a ON l.application_id = a.id
             LEFT JOIN websites w ON l.website_id = w.id
             WHERE date(l.started_at) >= date('now', ?)
             GROUP BY date(l.started_at)",
        )
        .bind(week_offset)
        .fetch_all(&self.pool)
        .await?;

        let focus_rows = sqlx::query(
            "SELECT
                date(started_at) AS day,
                COALESCE(SUM(duration_seconds), 0) AS focus_seconds
             FROM focus_sessions
             WHERE completed = 1 AND date(started_at) >= date('now', ?)
             GROUP BY date(started_at)",
        )
        .bind(week_offset)
        .fetch_all(&self.pool)
        .await?;

        let break_rows = sqlx::query(
            "SELECT
                date(started_at) AS day,
                COUNT(*) AS break_count
             FROM break_sessions
             WHERE completed = 1 AND date(started_at) >= date('now', ?)
             GROUP BY date(started_at)",
        )
        .bind(week_offset)
        .fetch_all(&self.pool)
        .await?;

        let mut day_map: HashMap<String, DailyTrendPoint> = HashMap::new();
        for offset in (0..7).rev() {
            let d = (today - Duration::days(offset)).format("%Y-%m-%d").to_string();
            day_map.insert(
                d.clone(),
                DailyTrendPoint {
                    date: d,
                    app_seconds: 0,
                    website_seconds: 0,
                    distracting_seconds: 0,
                    focus_minutes: 0,
                    breaks_completed: 0,
                },
            );
        }

        for row in activity_rows {
            let day: String = row.get("day");
            if let Some(point) = day_map.get_mut(&day) {
                point.app_seconds = row.get("app_seconds");
                point.website_seconds = row.get("website_seconds");
                point.distracting_seconds = row.get("distracting_seconds");
            }
        }
        for row in focus_rows {
            let day: String = row.get("day");
            if let Some(point) = day_map.get_mut(&day) {
                let secs: i64 = row.get("focus_seconds");
                point.focus_minutes = secs / 60;
            }
        }
        for row in break_rows {
            let day: String = row.get("day");
            if let Some(point) = day_map.get_mut(&day) {
                point.breaks_completed = row.get("break_count");
            }
        }

        let mut daily_trends: Vec<DailyTrendPoint> = day_map.into_values().collect();
        daily_trends.sort_by(|a, b| a.date.cmp(&b.date));

        let today_str = today.format("%Y-%m-%d").to_string();
        let today_point = daily_trends.iter().find(|p| p.date == today_str);
        let daily_screen_time_seconds = today_point.map(|p| p.app_seconds).unwrap_or(0);
        let daily_distracting_seconds = today_point.map(|p| p.distracting_seconds).unwrap_or(0);
        let weekly_screen_time_seconds = daily_trends.iter().map(|p| p.app_seconds).sum();
        let weekly_distracting_seconds = daily_trends.iter().map(|p| p.distracting_seconds).sum();

        let top_app_rows = sqlx::query(
            "SELECT
                a.app_name,
                a.executable_identifier,
                a.category,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 THEN l.duration_seconds ELSE 0 END), 0) AS total_seconds
             FROM applications a
             INNER JOIN activity_logs l ON l.application_id = a.id AND l.activity_type = 'app'
             WHERE date(l.started_at) >= date('now', ?)
             GROUP BY a.id
             HAVING total_seconds > 0
             ORDER BY total_seconds DESC
             LIMIT 8",
        )
        .bind(&since_offset)
        .fetch_all(&self.pool)
        .await?;

        let top_applications = top_app_rows
            .into_iter()
            .map(|r| UsageBreakdownItem {
                name: r.get("app_name"),
                identifier: r.get("executable_identifier"),
                category: r.get("category"),
                total_seconds: r.get("total_seconds"),
            })
            .collect();

        let top_site_rows = sqlx::query(
            "SELECT
                w.domain,
                w.category,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 THEN l.duration_seconds ELSE 0 END), 0) AS total_seconds
             FROM websites w
             INNER JOIN activity_logs l ON l.website_id = w.id AND l.activity_type = 'website'
             WHERE date(l.started_at) >= date('now', ?)
               AND w.category IN ('distracting', 'social_media', 'video_entertainment', 'communication')
             GROUP BY w.id
             HAVING total_seconds > 0
             ORDER BY total_seconds DESC
             LIMIT 8",
        )
        .bind(&since_offset)
        .fetch_all(&self.pool)
        .await?;

        let top_distracting_websites = top_site_rows
            .into_iter()
            .map(|r| {
                let domain: String = r.get("domain");
                UsageBreakdownItem {
                    name: domain.clone(),
                    identifier: domain,
                    category: r.get("category"),
                    total_seconds: r.get("total_seconds"),
                }
            })
            .collect();

        let focus_totals_row = sqlx::query(
            "SELECT
                COUNT(*) AS total_completed_focus,
                COALESCE(SUM(duration_seconds), 0) AS total_focus_seconds
             FROM focus_sessions
             WHERE completed = 1",
        )
        .fetch_one(&self.pool)
        .await?;

        let break_totals_row = sqlx::query(
            "SELECT COUNT(*) AS total_completed_breaks
             FROM break_sessions
             WHERE completed = 1",
        )
        .fetch_one(&self.pool)
        .await?;

        let streak_date_rows = sqlx::query(
            "SELECT DISTINCT date(started_at) AS day
             FROM focus_sessions
             WHERE completed = 1
             ORDER BY day ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let completed_dates: Vec<String> = streak_date_rows
            .into_iter()
            .filter_map(|r| r.get::<Option<String>, _>("day"))
            .collect();

        let (current_streak_days, longest_streak_days) =
            compute_streak_days(&completed_dates, today);
        let total_focus_seconds: i64 = focus_totals_row.get("total_focus_seconds");

        let streaks = FocusStreakSummary {
            current_streak_days,
            longest_streak_days,
            total_focus_minutes: total_focus_seconds / 60,
            total_completed_focus: focus_totals_row.get("total_completed_focus"),
            total_completed_breaks: break_totals_row.get("total_completed_breaks"),
        };

        let achievements = compute_achievements(&streaks, character_level);

        Ok(AnalyticsOverview {
            period_days: clamped_days,
            daily_screen_time_seconds,
            weekly_screen_time_seconds,
            daily_distracting_seconds,
            weekly_distracting_seconds,
            daily_trends,
            top_applications,
            top_distracting_websites,
            streaks,
            achievements,
        })
    }

    fn row_to_website(row: &sqlx::sqlite::SqliteRow) -> WebsiteRecord {
        WebsiteRecord {
            id: row.get("id"),
            domain: row.get("domain"),
            exception_pattern: row.get("exception_pattern"),
            category: row.get("category"),
            daily_limit_seconds: row.get("daily_limit_seconds"),
            is_blocked: row.get::<i64, _>("is_blocked") != 0,
            is_enabled: row.get::<i64, _>("is_enabled") != 0,
            today_seconds: row.get("today_seconds"),
        }
    }

    fn row_to_application(row: &sqlx::sqlite::SqliteRow) -> ApplicationRecord {
        ApplicationRecord {
            id: row.get("id"),
            app_name: row.get("app_name"),
            executable_identifier: row.get("executable_identifier"),
            category: row.get("category"),
            daily_limit_seconds: row.get("daily_limit_seconds"),
            is_enabled: row.get::<i64, _>("is_enabled") != 0,
            today_seconds: row.get("today_seconds"),
        }
    }

    /// Reads today's aggregated dashboard metrics and character snapshot.
    pub async fn get_dashboard_summary(
        &self,
        character: CharacterSnapshot,
    ) -> Result<DashboardSummary, DatabaseError> {
        let today_row = sqlx::query(
            "SELECT
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND l.activity_type = 'app' THEN l.duration_seconds ELSE 0 END), 0) AS total_app_seconds,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND l.activity_type = 'app' AND a.category = 'distracting' THEN l.duration_seconds ELSE 0 END), 0) AS distracting_app_seconds,
                COALESCE(SUM(CASE WHEN l.is_idle = 0 AND l.activity_type = 'website' AND w.category IN ('distracting', 'social_media', 'video_entertainment', 'communication') THEN l.duration_seconds ELSE 0 END), 0) AS distracting_website_seconds
             FROM activity_logs l
             LEFT JOIN applications a ON l.application_id = a.id
             LEFT JOIN websites w ON l.website_id = w.id
             WHERE date(l.started_at) = date('now')",
        )
        .fetch_one(&self.pool)
        .await?;

        let focus_row = sqlx::query(
            "SELECT COUNT(*) AS count
             FROM focus_sessions
             WHERE completed = 1 AND date(started_at) = date('now')",
        )
        .fetch_one(&self.pool)
        .await?;

        let break_row = sqlx::query(
            "SELECT COUNT(*) AS count
             FROM break_sessions
             WHERE completed = 1 AND date(started_at) = date('now')",
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(DashboardSummary {
            daily_screen_time_seconds: today_row.get("total_app_seconds"),
            distracting_app_seconds: today_row.get("distracting_app_seconds"),
            distracting_website_seconds: today_row.get("distracting_website_seconds"),
            focus_completed_today: focus_row.get("count"),
            breaks_completed_today: break_row.get("count"),
            character,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_initial_migration_and_persists_character_and_companion() {
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join(format!("tabbit_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db_path);

        let manager = DatabaseManager::connect(&db_path)
            .await
            .expect("should connect and migrate");
        manager.ping().await.expect("ping should succeed");

        let mut snapshot = manager
            .load_character_snapshot()
            .await
            .expect("load snapshot");
        assert_eq!(snapshot.name, "Tabbit");
        snapshot.name = "Mochi".to_string();
        snapshot.state = CharacterState::Walking;
        manager
            .save_character_snapshot(&snapshot)
            .await
            .expect("save snapshot");

        let reloaded_snapshot = manager
            .load_character_snapshot()
            .await
            .expect("reload snapshot");
        assert_eq!(reloaded_snapshot.name, "Mochi");
        assert_eq!(reloaded_snapshot.state, CharacterState::Walking);

        let settings = CompanionSettings {
            visible: false,
            always_on_top: false,
            position_x: Some(320),
            position_y: Some(480),
            animation_speed: 1.5,
        };
        manager
            .save_companion_settings(&settings)
            .await
            .expect("save companion settings");
        let reloaded_settings = manager
            .load_companion_settings()
            .await
            .expect("reload companion settings");
        assert_eq!(reloaded_settings, settings);

        let app = manager
            .ensure_application("Discord", "discord.exe")
            .await
            .expect("ensure application");
        let updated_app = manager
            .update_application_config(app.id, "distracting", Some(1800), true)
            .await
            .expect("update app config");
        assert_eq!(updated_app.category, "distracting");
        assert_eq!(updated_app.daily_limit_seconds, Some(1800));

        let now_str = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        manager
            .record_activity_segment(app.id, &now_str, &now_str, 120, false)
            .await
            .expect("record activity segment");

        let summary = manager
            .get_dashboard_summary(reloaded_snapshot)
            .await
            .expect("summary query should succeed");
        assert_eq!(summary.character.name, "Mochi");
        assert_eq!(summary.daily_screen_time_seconds, 120);
        assert_eq!(summary.distracting_app_seconds, 120);

        let focus_id = manager
            .create_focus_session(1500, &now_str)
            .await
            .expect("create focus");
        manager
            .finish_focus_session(focus_id, &now_str, 1500, true)
            .await
            .expect("finish focus");

        let overview = manager
            .get_analytics_overview(7, 2)
            .await
            .expect("analytics overview");
        assert_eq!(overview.daily_trends.len(), 7);
        assert_eq!(overview.daily_screen_time_seconds, 120);
        assert_eq!(overview.streaks.current_streak_days, 1);
        assert_eq!(overview.streaks.total_completed_focus, 1);
        assert!(overview
            .achievements
            .iter()
            .find(|a| a.id == "first_focus")
            .unwrap()
            .unlocked);

        let logs = manager
            .list_recent_activity_logs(10)
            .await
            .expect("list logs");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].target_name, "Discord");

        manager.clear_activity_history().await.expect("clear logs");
        let empty_logs = manager
            .list_recent_activity_logs(10)
            .await
            .expect("list empty logs");
        assert!(empty_logs.is_empty());

        drop(manager);
        let _ = std::fs::remove_file(&db_path);
    }
}
