#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::character::{CharacterState, CharacterStateManager};
use crate::database::DatabaseManager;

/// Represents an active foreground application sample from the OS.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundAppInfo {
    pub app_name: String,
    pub executable_identifier: String,
    pub idle_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRecord {
    pub id: i64,
    pub app_name: String,
    pub executable_identifier: String,
    pub category: String,
    pub daily_limit_seconds: Option<i64>,
    pub is_enabled: bool,
    pub today_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityLogEntry {
    pub id: i64,
    pub activity_type: String,
    pub target_name: String,
    pub executable_identifier: Option<String>,
    pub category: String,
    pub started_at: String,
    pub ended_at: String,
    pub duration_seconds: i64,
    pub is_idle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringSettings {
    pub enabled: bool,
    pub idle_threshold_seconds: u64,
}

impl Default for MonitoringSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            idle_threshold_seconds: 120,
        }
    }
}

impl MonitoringSettings {
    pub fn sanitized(mut self) -> Self {
        self.idle_threshold_seconds = self.idle_threshold_seconds.clamp(15, 3600);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringPermissionStatus {
    pub platform: String,
    pub granted: bool,
    pub can_request: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LiveActivityStatus {
    pub current_app_name: Option<String>,
    pub current_executable: Option<String>,
    pub is_idle: bool,
    pub idle_seconds: u64,
    pub monitoring_enabled: bool,
}

/// Platform-independent interface for OS foreground application and idle detection.
pub trait PlatformActivityProvider: Send + Sync {
    fn sample_foreground(&self) -> Result<Option<ForegroundAppInfo>, String>;
    fn permission_status(&self) -> MonitoringPermissionStatus;
}

/// Creates the platform-appropriate foreground activity provider.
pub fn create_platform_provider() -> Box<dyn PlatformActivityProvider> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsActivityProvider)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacosActivityProvider)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(UnsupportedPlatformProvider)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
struct UnsupportedPlatformProvider;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
impl PlatformActivityProvider for UnsupportedPlatformProvider {
    fn sample_foreground(&self) -> Result<Option<ForegroundAppInfo>, String> {
        Ok(None)
    }

    fn permission_status(&self) -> MonitoringPermissionStatus {
        MonitoringPermissionStatus {
            platform: std::env::consts::OS.to_string(),
            granted: false,
            can_request: false,
            message: "Foreground application monitoring is only supported on Windows and macOS."
                .to_string(),
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveSegment {
    application_id: i64,
    app_name: String,
    executable_identifier: String,
    category: String,
    daily_limit_seconds: Option<i64>,
    is_enabled: bool,
    base_today_seconds: i64,
    started_at: DateTime<Utc>,
    last_tick_at: DateTime<Utc>,
    unflushed_seconds: i64,
    is_idle: bool,
}

/// Evaluates reactive companion state from distracting app thresholds and idle status.
pub fn evaluate_companion_reaction(
    category: &str,
    today_seconds: i64,
    daily_limit_seconds: Option<i64>,
    is_idle: bool,
) -> Option<(CharacterState, Option<String>)> {
    if is_idle {
        return Some((CharacterState::Sleeping, Some("Zzz...".to_string())));
    }

    if category == "distracting" {
        if let Some(limit) = daily_limit_seconds.filter(|v| *v > 0) {
            if today_seconds >= limit {
                return Some((
                    CharacterState::Warning,
                    Some("You've reached your daily app limit!".to_string()),
                ));
            }
            if today_seconds * 5 >= limit * 4 {
                return Some((
                    CharacterState::Concerned,
                    Some("Approaching your daily limit for this app.".to_string()),
                ));
            }
        }
    }

    None
}

/// Accumulates foreground usage in memory and batches SQLite writes cleanly.
pub struct UsageTracker {
    current: Option<ActiveSegment>,
    last_reaction_key: Option<String>,
}

impl UsageTracker {
    pub fn new() -> Self {
        Self {
            current: None,
            last_reaction_key: None,
        }
    }

    /// Formats a clean display name from an executable filename (e.g., `code.exe` -> `Code`).
    pub fn display_name_from_executable(executable: &str) -> String {
        let stem = executable
            .strip_suffix(".exe")
            .or_else(|| executable.strip_suffix(".EXE"))
            .unwrap_or(executable);
        let mut chars = stem.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            None => "Unknown App".to_string(),
        }
    }

    pub fn is_self_process(executable: &str) -> bool {
        let lower = executable.to_ascii_lowercase();
        lower == "tabbit.exe" || lower == "tabbit" || lower == "com.tabbit.desktop"
    }

    /// Processes a single foreground poll sample, flushing to SQLite on switch or checkpoint.
    pub async fn process_sample(
        &mut self,
        db: &DatabaseManager,
        character: &CharacterStateManager,
        settings: &MonitoringSettings,
        sample: Option<ForegroundAppInfo>,
        now: DateTime<Utc>,
    ) -> Result<(LiveActivityStatus, Option<CharacterState>, bool), String> {
        if !settings.enabled {
            let changed = self.flush_current(db).await?;
            return Ok((
                LiveActivityStatus {
                    current_app_name: None,
                    current_executable: None,
                    is_idle: false,
                    idle_seconds: 0,
                    monitoring_enabled: false,
                },
                None,
                changed,
            ));
        }

        let Some(sample) = sample else {
            let changed = self.flush_current(db).await?;
            return Ok((
                LiveActivityStatus {
                    monitoring_enabled: true,
                    ..LiveActivityStatus::default()
                },
                None,
                changed,
            ));
        };

        if Self::is_self_process(&sample.executable_identifier) {
            // Do not record Tabbit's own dashboard/companion windows as tracked app usage.
            let changed = self.flush_current(db).await?;
            return Ok((
                LiveActivityStatus {
                    current_app_name: Some(sample.app_name),
                    current_executable: Some(sample.executable_identifier),
                    is_idle: false,
                    idle_seconds: sample.idle_seconds,
                    monitoring_enabled: true,
                },
                None,
                changed,
            ));
        }

        let is_idle = sample.idle_seconds >= settings.idle_threshold_seconds;
        let mut db_changed = false;

        let same_segment = self.current.as_ref().is_some_and(|seg| {
            seg.executable_identifier == sample.executable_identifier && seg.is_idle == is_idle
        });

        if same_segment {
            if let Some(seg) = self.current.as_mut() {
                let delta = (now - seg.last_tick_at).num_seconds().clamp(0, 10);
                seg.unflushed_seconds += delta;
                seg.last_tick_at = now;

                if seg.unflushed_seconds >= 30 {
                    db_changed |= self.flush_segment_checkpoint(db, now).await?;
                }
            }
        } else {
            let _ = self.flush_current(db).await?;
            let record = db
                .ensure_application(&sample.app_name, &sample.executable_identifier)
                .await
                .map_err(|err| err.to_string())?;

            self.current = Some(ActiveSegment {
                application_id: record.id,
                app_name: record.app_name,
                executable_identifier: record.executable_identifier,
                category: record.category,
                daily_limit_seconds: record.daily_limit_seconds,
                is_enabled: record.is_enabled,
                base_today_seconds: record.today_seconds,
                started_at: now,
                last_tick_at: now,
                unflushed_seconds: 0,
                is_idle,
            });
            db_changed = true;
        }

        let mut next_char_state = None;
        if let Some(seg) = self.current.as_ref() {
            let total_today = if seg.is_idle {
                seg.base_today_seconds
            } else {
                seg.base_today_seconds + seg.unflushed_seconds
            };
            if seg.is_enabled {
                if let Some((state, msg)) = evaluate_companion_reaction(
                    &seg.category,
                    total_today,
                    seg.daily_limit_seconds,
                    seg.is_idle,
                ) {
                    let reaction_key = format!("{}:{}", seg.executable_identifier, state.as_str());
                    if self.last_reaction_key.as_deref() != Some(&reaction_key) {
                        self.last_reaction_key = Some(reaction_key);
                        character.set_state(state, msg);
                        next_char_state = Some(state);
                    }
                } else if self.last_reaction_key.is_some() {
                    self.last_reaction_key = None;
                    character.set_state(CharacterState::Idle, None);
                    next_char_state = Some(CharacterState::Idle);
                }
            }
        }

        let status = LiveActivityStatus {
            current_app_name: self.current.as_ref().map(|s| s.app_name.clone()),
            current_executable: self
                .current
                .as_ref()
                .map(|s| s.executable_identifier.clone()),
            is_idle,
            idle_seconds: sample.idle_seconds,
            monitoring_enabled: true,
        };

        Ok((status, next_char_state, db_changed))
    }

    /// Flushes any accumulated seconds in the active segment and resets `started_at`.
    async fn flush_segment_checkpoint(
        &mut self,
        db: &DatabaseManager,
        now: DateTime<Utc>,
    ) -> Result<bool, String> {
        let Some(seg) = self.current.as_mut() else {
            return Ok(false);
        };
        if !seg.is_enabled || seg.unflushed_seconds <= 0 {
            seg.started_at = now;
            seg.unflushed_seconds = 0;
            return Ok(false);
        }

        let started_str = seg.started_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let ended_str = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let duration = seg.unflushed_seconds;

        db.record_activity_segment(
            seg.application_id,
            &started_str,
            &ended_str,
            duration,
            seg.is_idle,
        )
        .await
        .map_err(|err| err.to_string())?;

        if !seg.is_idle {
            seg.base_today_seconds += duration;
        }
        seg.started_at = now;
        seg.last_tick_at = now;
        seg.unflushed_seconds = 0;
        Ok(true)
    }

    /// Flushes and clears the current active segment on switch or stop.
    pub async fn flush_current(&mut self, db: &DatabaseManager) -> Result<bool, String> {
        let Some(seg) = self.current.take() else {
            return Ok(false);
        };
        if !seg.is_enabled || seg.unflushed_seconds <= 0 {
            return Ok(false);
        }

        let started_str = seg.started_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let ended_str = seg
            .last_tick_at
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

        db.record_activity_segment(
            seg.application_id,
            &started_str,
            &ended_str,
            seg.unflushed_seconds,
            seg.is_idle,
        )
        .await
        .map_err(|err| err.to_string())?;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::{CharacterSnapshot, CompanionSettings};
    use chrono::Duration;

    #[test]
    fn evaluates_distracting_thresholds_and_idle() {
        assert_eq!(
            evaluate_companion_reaction("distracting", 50, Some(100), false),
            None
        );
        assert_eq!(
            evaluate_companion_reaction("distracting", 80, Some(100), false).map(|r| r.0),
            Some(CharacterState::Concerned)
        );
        assert_eq!(
            evaluate_companion_reaction("distracting", 100, Some(100), false).map(|r| r.0),
            Some(CharacterState::Warning)
        );
        assert_eq!(
            evaluate_companion_reaction("productive", 500, Some(100), true).map(|r| r.0),
            Some(CharacterState::Sleeping)
        );
    }

    #[tokio::test]
    async fn tracks_and_flushes_usage_on_app_switch() {
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join(format!("tabbit_tracker_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db_path);

        let db = DatabaseManager::connect(&db_path).await.expect("connect db");
        let char_mgr =
            CharacterStateManager::new(CharacterSnapshot::default(), CompanionSettings::default());
        let settings = MonitoringSettings::default();
        let mut tracker = UsageTracker::new();

        let t0 = Utc::now();
        let sample_code = ForegroundAppInfo {
            app_name: "Code".to_string(),
            executable_identifier: "code.exe".to_string(),
            idle_seconds: 0,
        };

        tracker
            .process_sample(&db, &char_mgr, &settings, Some(sample_code.clone()), t0)
            .await
            .expect("first sample");
        tracker
            .process_sample(
                &db,
                &char_mgr,
                &settings,
                Some(sample_code),
                t0 + Duration::seconds(5),
            )
            .await
            .expect("second sample");

        // Switch foreground app -> flushes 5 seconds for code.exe
        let sample_steam = ForegroundAppInfo {
            app_name: "Steam".to_string(),
            executable_identifier: "steam.exe".to_string(),
            idle_seconds: 0,
        };
        tracker
            .process_sample(
                &db,
                &char_mgr,
                &settings,
                Some(sample_steam),
                t0 + Duration::seconds(6),
            )
            .await
            .expect("switch sample");

        let apps = db.list_applications().await.expect("list apps");
        let code_app = apps
            .iter()
            .find(|a| a.executable_identifier == "code.exe")
            .expect("code.exe registered");
        assert_eq!(code_app.today_seconds, 5);

        drop(db);
        let _ = std::fs::remove_file(&db_path);
    }
}
