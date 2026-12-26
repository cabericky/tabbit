pub mod activity_monitor;
pub mod analytics;
pub mod breaks;
pub mod browser;
pub mod character;
pub mod database;
pub mod focus;
pub mod interventions;
pub mod notifications;

use std::path::PathBuf;
use std::sync::RwLock;
use std::time::Duration;

use chrono::Utc;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent};
use tokio::sync::{broadcast, Mutex};
use tracing::{error, info, warn};

use crate::activity_monitor::{
    create_platform_provider, ActivityLogEntry, ApplicationRecord, LiveActivityStatus,
    MonitoringPermissionStatus, MonitoringSettings, UsageTracker,
};
use crate::analytics::AnalyticsOverview;
use crate::breaks::BreakType;
use crate::browser::{
    build_intervention_command_message, build_rules_sync_message,
    get_native_messaging_status as query_nm_status, normalize_domain,
    register_native_messaging_hosts as apply_nm_registration, spawn_browser_ipc_server,
    BrowserActivityTracker, BrowserExtensionStatus, NativeMessagingRegistrationStatus,
    WebsiteRecord,
};
use crate::character::{
    CharacterCustomization, CharacterSnapshot, CharacterState, CharacterStateManager,
    CompanionSettings,
};
use crate::database::DatabaseManager;
use crate::focus::{
    FocusBreakManager, FocusHistory, FocusSettings, FocusTimerSnapshot, TimerMode,
    TimerTickOutcome,
};
use crate::interventions::{
    InterventionEventRecord, InterventionManager, InterventionSettings, InterventionStage,
    InterventionStatusEntry,
};
use crate::notifications::send_native_notification;

pub const EVENT_CHARACTER_STATE_CHANGED: &str = "character:state-changed";
pub const EVENT_COMPANION_SETTINGS_CHANGED: &str = "character:settings-changed";
pub const EVENT_ACTIVITY_UPDATED: &str = "activity:updated";
pub const EVENT_FOCUS_TIMER_UPDATED: &str = "focus:timer-updated";
pub const EVENT_INTERVENTION_UPDATED: &str = "intervention:updated";

/// Shared application state managed by Tauri.
pub struct AppState {
    pub db: DatabaseManager,
    pub character: CharacterStateManager,
    pub monitoring_settings: RwLock<MonitoringSettings>,
    pub live_activity: RwLock<LiveActivityStatus>,
    pub tracker: Mutex<UsageTracker>,
    pub browser_tracker: Mutex<BrowserActivityTracker>,
    pub browser_rules_tx: broadcast::Sender<String>,
    pub focus_manager: Mutex<FocusBreakManager>,
    pub interventions: Mutex<InterventionManager>,
    pub app_data_dir: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendHealth {
    pub status: String,
    pub database_connected: bool,
    pub platform: String,
    pub version: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub daily_screen_time_seconds: i64,
    pub distracting_app_seconds: i64,
    pub distracting_website_seconds: i64,
    pub focus_completed_today: i64,
    pub breaks_completed_today: i64,
    pub character: CharacterSnapshot,
}

fn apply_companion_window_settings(app: &AppHandle, settings: &CompanionSettings, move_window: bool) {
    let Some(window) = app.get_webview_window("companion") else {
        warn!("Companion window handle not found");
        return;
    };

    if let Err(err) = window.set_always_on_top(settings.always_on_top) {
        warn!("Failed to set companion always_on_top: {err}");
    }

    if move_window {
        if let (Some(x), Some(y)) = (settings.position_x, settings.position_y) {
            if let Err(err) = window.set_position(PhysicalPosition::new(x, y)) {
                warn!("Failed to position companion window: {err}");
            }
        }
    }

    let vis_res = if settings.visible {
        window.show()
    } else {
        window.hide()
    };
    if let Err(err) = vis_res {
        warn!("Failed to toggle companion visibility: {err}");
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[tauri::command]
async fn get_backend_health(state: State<'_, AppState>) -> Result<BackendHealth, String> {
    let db_ok = state.db.ping().await.is_ok();
    Ok(BackendHealth {
        status: if db_ok {
            "ready".to_string()
        } else {
            "degraded".to_string()
        },
        database_connected: db_ok,
        platform: std::env::consts::OS.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[tauri::command]
async fn get_dashboard_summary(state: State<'_, AppState>) -> Result<DashboardSummary, String> {
    let snapshot = state.character.snapshot();
    state
        .db
        .get_dashboard_summary(snapshot)
        .await
        .map_err(|err| format!("Failed to load dashboard summary: {err}"))
}

#[tauri::command]
async fn get_character_snapshot(state: State<'_, AppState>) -> Result<CharacterSnapshot, String> {
    Ok(state.character.snapshot())
}

#[tauri::command]
async fn set_character_state(
    app: AppHandle,
    state: State<'_, AppState>,
    next_state: CharacterState,
    message: Option<String>,
) -> Result<CharacterSnapshot, String> {
    let snapshot = state.character.set_state(next_state, message);
    state
        .db
        .save_character_snapshot(&snapshot)
        .await
        .map_err(|err| format!("Failed to save character state: {err}"))?;
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn rename_character(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<CharacterSnapshot, String> {
    let snapshot = state.character.rename(&name)?;
    state
        .db
        .save_character_snapshot(&snapshot)
        .await
        .map_err(|err| format!("Failed to save character name: {err}"))?;
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn update_character_customization(
    app: AppHandle,
    state: State<'_, AppState>,
    character_type: String,
    customization: CharacterCustomization,
) -> Result<CharacterSnapshot, String> {
    let snapshot = state
        .character
        .update_customization(&character_type, customization)?;
    state
        .db
        .save_character_snapshot(&snapshot)
        .await
        .map_err(|err| format!("Failed to save character customization: {err}"))?;
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn get_analytics_overview(
    state: State<'_, AppState>,
    period_days: Option<i64>,
) -> Result<AnalyticsOverview, String> {
    let level = state.character.snapshot().level;
    state
        .db
        .get_analytics_overview(period_days.unwrap_or(7), level)
        .await
        .map_err(|err| format!("Failed to load analytics overview: {err}"))
}

#[tauri::command]
async fn get_companion_settings(state: State<'_, AppState>) -> Result<CompanionSettings, String> {
    Ok(state.character.settings())
}

#[tauri::command]
async fn update_companion_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: CompanionSettings,
) -> Result<CompanionSettings, String> {
    let previous = state.character.settings();
    let updated = state.character.update_settings(settings);
    state
        .db
        .save_companion_settings(&updated)
        .await
        .map_err(|err| format!("Failed to save companion settings: {err}"))?;

    let position_changed =
        previous.position_x != updated.position_x || previous.position_y != updated.position_y;
    apply_companion_window_settings(&app, &updated, position_changed);
    let _ = app.emit(EVENT_COMPANION_SETTINGS_CHANGED, &updated);
    Ok(updated)
}

#[tauri::command]
async fn set_companion_position(
    app: AppHandle,
    state: State<'_, AppState>,
    x: i32,
    y: i32,
) -> Result<CompanionSettings, String> {
    let updated = state.character.set_position(x, y);
    state
        .db
        .save_companion_settings(&updated)
        .await
        .map_err(|err| format!("Failed to save companion position: {err}"))?;
    let _ = app.emit(EVENT_COMPANION_SETTINGS_CHANGED, &updated);
    Ok(updated)
}

#[tauri::command]
async fn toggle_companion_visibility(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CompanionSettings, String> {
    let updated = state.character.toggle_visibility();
    state
        .db
        .save_companion_settings(&updated)
        .await
        .map_err(|err| format!("Failed to toggle companion visibility: {err}"))?;
    apply_companion_window_settings(&app, &updated, false);
    let _ = app.emit(EVENT_COMPANION_SETTINGS_CHANGED, &updated);
    Ok(updated)
}

#[tauri::command]
async fn list_applications(state: State<'_, AppState>) -> Result<Vec<ApplicationRecord>, String> {
    state
        .db
        .list_applications()
        .await
        .map_err(|err| format!("Failed to list applications: {err}"))
}

#[tauri::command]
async fn update_application_config(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    category: String,
    daily_limit_seconds: Option<i64>,
    is_enabled: bool,
) -> Result<ApplicationRecord, String> {
    let updated = state
        .db
        .update_application_config(id, &category, daily_limit_seconds, is_enabled)
        .await
        .map_err(|err| err.to_string())?;
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(updated)
}

#[tauri::command]
async fn list_recent_activity_logs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<ActivityLogEntry>, String> {
    state
        .db
        .list_recent_activity_logs(limit.unwrap_or(50))
        .await
        .map_err(|err| format!("Failed to load activity logs: {err}"))
}

#[tauri::command]
async fn get_monitoring_settings(state: State<'_, AppState>) -> Result<MonitoringSettings, String> {
    Ok(state
        .monitoring_settings
        .read()
        .expect("monitoring settings lock poisoned")
        .clone())
}

#[tauri::command]
async fn update_monitoring_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: MonitoringSettings,
) -> Result<MonitoringSettings, String> {
    let clean = settings.sanitized();
    state
        .db
        .save_monitoring_settings(&clean)
        .await
        .map_err(|err| format!("Failed to save monitoring settings: {err}"))?;
    {
        let mut guard = state
            .monitoring_settings
            .write()
            .expect("monitoring settings lock poisoned");
        *guard = clean.clone();
    }
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(clean)
}

#[tauri::command]
async fn get_monitoring_permissions() -> Result<MonitoringPermissionStatus, String> {
    let provider = create_platform_provider();
    Ok(provider.permission_status())
}

#[tauri::command]
async fn get_live_activity_status(state: State<'_, AppState>) -> Result<LiveActivityStatus, String> {
    Ok(state
        .live_activity
        .read()
        .expect("live activity lock poisoned")
        .clone())
}

#[tauri::command]
async fn clear_activity_history(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut tracker = state.tracker.lock().await;
        let _ = tracker.flush_current(&state.db).await;
    }
    {
        let mut browser_tracker = state.browser_tracker.lock().await;
        let _ = browser_tracker.flush_current(&state.db).await;
    }
    state
        .db
        .clear_activity_history()
        .await
        .map_err(|err| format!("Failed to clear activity history: {err}"))?;
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(())
}

#[tauri::command]
async fn list_websites(state: State<'_, AppState>) -> Result<Vec<WebsiteRecord>, String> {
    state
        .db
        .list_websites()
        .await
        .map_err(|err| format!("Failed to list websites: {err}"))
}

#[tauri::command]
async fn upsert_website_config(
    app: AppHandle,
    state: State<'_, AppState>,
    domain: String,
    exception_pattern: Option<String>,
    category: String,
    daily_limit_seconds: Option<i64>,
    is_blocked: bool,
    is_enabled: bool,
) -> Result<WebsiteRecord, String> {
    let normalized = normalize_domain(&domain)?;
    let record = state
        .db
        .upsert_website_config(
            &normalized,
            exception_pattern.as_deref(),
            &category,
            daily_limit_seconds,
            is_blocked,
            is_enabled,
        )
        .await
        .map_err(|err| err.to_string())?;

    {
        let interventions = state.interventions.lock().await;
        if let Ok(sync_msg) = build_rules_sync_message(&state.db, &interventions, Utc::now()).await {
            let _ = state.browser_rules_tx.send(sync_msg);
        }
    }
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(record)
}

#[tauri::command]
async fn delete_website(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    state
        .db
        .delete_website(id)
        .await
        .map_err(|err| format!("Failed to delete website: {err}"))?;
    {
        let interventions = state.interventions.lock().await;
        if let Ok(sync_msg) = build_rules_sync_message(&state.db, &interventions, Utc::now()).await {
            let _ = state.browser_rules_tx.send(sync_msg);
        }
    }
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(())
}

#[tauri::command]
async fn get_browser_extension_status(
    state: State<'_, AppState>,
) -> Result<BrowserExtensionStatus, String> {
    let tracker = state.browser_tracker.lock().await;
    Ok(tracker.status())
}

#[tauri::command]
async fn get_native_messaging_status(
    state: State<'_, AppState>,
) -> Result<NativeMessagingRegistrationStatus, String> {
    Ok(query_nm_status(&state.app_data_dir))
}

#[tauri::command]
async fn register_native_messaging_hosts(
    state: State<'_, AppState>,
    chromium_extension_id: Option<String>,
) -> Result<NativeMessagingRegistrationStatus, String> {
    apply_nm_registration(&state.app_data_dir, chromium_extension_id.as_deref())
}

#[tauri::command]
async fn get_focus_settings(state: State<'_, AppState>) -> Result<FocusSettings, String> {
    let mgr = state.focus_manager.lock().await;
    Ok(mgr.settings())
}

#[tauri::command]
async fn update_focus_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: FocusSettings,
) -> Result<FocusSettings, String> {
    let clean = settings.sanitized();
    state
        .db
        .save_focus_settings(&clean)
        .await
        .map_err(|err| format!("Failed to save focus settings: {err}"))?;
    let snapshot = {
        let mut mgr = state.focus_manager.lock().await;
        mgr.update_settings(clean.clone());
        mgr.snapshot()
    };
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    Ok(clean)
}

#[tauri::command]
async fn get_focus_timer_status(state: State<'_, AppState>) -> Result<FocusTimerSnapshot, String> {
    let mgr = state.focus_manager.lock().await;
    Ok(mgr.snapshot())
}

#[tauri::command]
async fn start_focus_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusTimerSnapshot, String> {
    let now = Utc::now();
    let now_str = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let planned_seconds = {
        let mut mgr = state.focus_manager.lock().await;
        let snap = mgr.start_focus(None, now)?;
        snap.planned_seconds as i64
    };

    let session_id = state
        .db
        .create_focus_session(planned_seconds, &now_str)
        .await
        .map_err(|err| format!("Failed to record focus session: {err}"))?;

    let snapshot = {
        let mut mgr = state.focus_manager.lock().await;
        mgr.set_active_session_id(session_id);
        mgr.snapshot()
    };

    let char_snap = state.character.set_state(
        CharacterState::Happy,
        Some("Focus session started! You got this!".to_string()),
    );
    let _ = state.db.save_character_snapshot(&char_snap).await;
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn pause_focus_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusTimerSnapshot, String> {
    let snapshot = {
        let mut mgr = state.focus_manager.lock().await;
        mgr.pause()?
    };
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn resume_focus_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusTimerSnapshot, String> {
    let snapshot = {
        let mut mgr = state.focus_manager.lock().await;
        mgr.resume()?
    };
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn end_focus_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusTimerSnapshot, String> {
    let now_str = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let (prev_mode, session_id, elapsed, snapshot) = {
        let mut mgr = state.focus_manager.lock().await;
        let (prev_mode, session_id, elapsed) = mgr.end_early(false)?;
        (prev_mode, session_id, elapsed, mgr.snapshot())
    };

    if let Some(id) = session_id {
        if prev_mode == TimerMode::Focus {
            let _ = state
                .db
                .finish_focus_session(id, &now_str, i64::from(elapsed), false)
                .await;
        } else if prev_mode.is_break() {
            let _ = state
                .db
                .finish_break_session(id, &now_str, i64::from(elapsed), false)
                .await;
        }
    }

    let char_snap = state.character.set_state(CharacterState::Idle, None);
    let _ = state.db.save_character_snapshot(&char_snap).await;
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    Ok(snapshot)
}

#[tauri::command]
async fn start_break_session(
    app: AppHandle,
    state: State<'_, AppState>,
    break_type: Option<BreakType>,
) -> Result<FocusTimerSnapshot, String> {
    let now = Utc::now();
    let now_str = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let (chosen_type, focus_id, planned_seconds) = {
        let mut mgr = state.focus_manager.lock().await;
        let resolved = break_type.unwrap_or_else(|| mgr.suggested_next_break());
        let focus_id = mgr.snapshot().active_focus_session_id;
        let snap = mgr.start_break(resolved, None, focus_id, now)?;
        (resolved, focus_id, snap.planned_seconds as i64)
    };

    let break_id = state
        .db
        .create_break_session(chosen_type.as_str(), focus_id, planned_seconds, &now_str)
        .await
        .map_err(|err| format!("Failed to record break session: {err}"))?;

    let snapshot = {
        let mut mgr = state.focus_manager.lock().await;
        mgr.set_active_session_id(break_id);
        mgr.snapshot()
    };

    let duration_minutes = (planned_seconds / 60) as u32;
    let char_snap = state
        .character
        .set_state(CharacterState::Break, Some("Time to rest!".to_string()));
    let _ = state.db.save_character_snapshot(&char_snap).await;
    send_native_notification(
        chosen_type.reminder_title(),
        &chosen_type.reminder_body(duration_minutes),
    );
    let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
    let _ = app.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
async fn skip_break_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<FocusTimerSnapshot, String> {
    end_focus_session(app, state).await
}

#[tauri::command]
async fn list_focus_history(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<FocusHistory, String> {
    state
        .db
        .list_focus_history(limit.unwrap_or(20))
        .await
        .map_err(|err| format!("Failed to load focus history: {err}"))
}

#[tauri::command]
async fn get_intervention_settings(
    state: State<'_, AppState>,
) -> Result<InterventionSettings, String> {
    let mgr = state.interventions.lock().await;
    Ok(mgr.settings())
}

#[tauri::command]
async fn update_intervention_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: InterventionSettings,
) -> Result<InterventionSettings, String> {
    let clean = settings.sanitized();
    state
        .db
        .save_intervention_settings(&clean)
        .await
        .map_err(|err| format!("Failed to save intervention settings: {err}"))?;
    let sync_msg = {
        let mut mgr = state.interventions.lock().await;
        mgr.update_settings(clean.clone());
        build_rules_sync_message(&state.db, &mgr, Utc::now())
            .await
            .ok()
    };
    if let Some(msg) = sync_msg {
        let _ = state.browser_rules_tx.send(msg);
    }
    let _ = app.emit(EVENT_INTERVENTION_UPDATED, ());
    Ok(clean)
}

#[tauri::command]
async fn list_active_interventions(
    state: State<'_, AppState>,
) -> Result<Vec<InterventionStatusEntry>, String> {
    let mgr = state.interventions.lock().await;
    Ok(mgr.list_active(Utc::now()))
}

#[tauri::command]
async fn list_intervention_events(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<InterventionEventRecord>, String> {
    state
        .db
        .list_intervention_events(limit.unwrap_or(30))
        .await
        .map_err(|err| format!("Failed to load intervention events: {err}"))
}

#[tauri::command]
async fn grant_emergency_override(
    app: AppHandle,
    state: State<'_, AppState>,
    domain: String,
) -> Result<InterventionStatusEntry, String> {
    let normalized = normalize_domain(&domain)?;
    let website_id = state.db.find_website_id(&normalized).await.unwrap_or(None);
    let now = Utc::now();

    let (entry, sync_msg) = {
        let mut mgr = state.interventions.lock().await;
        let entry = mgr.grant_emergency_override(&normalized, website_id, now);
        let sync = build_rules_sync_message(&state.db, &mgr, now).await.ok();
        (entry, sync)
    };

    let _ = state
        .db
        .record_intervention_event(
            "website",
            website_id,
            None,
            InterventionStage::Normal.as_str(),
            "emergency_override",
            true,
        )
        .await;

    if let Some(msg) = sync_msg {
        let _ = state.browser_rules_tx.send(msg);
    }
    let cmd = build_intervention_command_message(
        &normalized,
        InterventionStage::Normal,
        "none",
        &entry.reason,
    );
    let _ = state.browser_rules_tx.send(cmd);
    let _ = app.emit(EVENT_INTERVENTION_UPDATED, ());
    Ok(entry)
}

#[tauri::command]
async fn clear_intervention(
    app: AppHandle,
    state: State<'_, AppState>,
    domain: String,
) -> Result<(), String> {
    let normalized = normalize_domain(&domain)?;
    let sync_msg = {
        let mut mgr = state.interventions.lock().await;
        mgr.clear_domain(&normalized);
        build_rules_sync_message(&state.db, &mgr, Utc::now())
            .await
            .ok()
    };
    if let Some(msg) = sync_msg {
        let _ = state.browser_rules_tx.send(msg);
    }
    let _ = app.emit(EVENT_INTERVENTION_UPDATED, ());
    Ok(())
}

fn spawn_focus_timer_loop(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        loop {
            ticker.tick().await;
            let state = app_handle.state::<AppState>();

            let (outcome, snapshot_after_tick) = {
                let mut mgr = state.focus_manager.lock().await;
                let outcome = mgr.tick_one_second();
                (outcome, mgr.snapshot())
            };

            match outcome {
                TimerTickOutcome::Unchanged => {}
                TimerTickOutcome::Ticked => {
                    let _ = app_handle.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot_after_tick);
                }
                TimerTickOutcome::FocusCompleted {
                    session_id,
                    elapsed_seconds,
                    next_break,
                } => {
                    let now = Utc::now();
                    let now_str = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
                    if let Some(id) = session_id {
                        let _ = state
                            .db
                            .finish_focus_session(id, &now_str, i64::from(elapsed_seconds), true)
                            .await;
                    }

                    state.character.award_experience(25);

                    if let Some(break_type) = next_break {
                        let break_mins = {
                            let mgr = state.focus_manager.lock().await;
                            mgr.settings().break_duration_minutes(break_type)
                        };
                        let planned = i64::from(break_mins * 60);
                        let break_id = state
                            .db
                            .create_break_session(break_type.as_str(), session_id, planned, &now_str)
                            .await
                            .ok();
                        let updated_snap = {
                            let mut mgr = state.focus_manager.lock().await;
                            mgr.start_break(break_type, break_id, session_id, now)
                                .unwrap_or(snapshot_after_tick)
                        };
                        let char_snap = state
                            .character
                            .set_state(CharacterState::Break, Some("Time to rest!".to_string()));
                        let _ = state.db.save_character_snapshot(&char_snap).await;
                        send_native_notification(
                            break_type.reminder_title(),
                            &break_type.reminder_body(break_mins),
                        );
                        let _ = app_handle.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
                        let _ = app_handle.emit(EVENT_FOCUS_TIMER_UPDATED, &updated_snap);
                    } else {
                        let char_snap = state.character.set_state(
                            CharacterState::Celebrating,
                            Some("You did great today!".to_string()),
                        );
                        let _ = state.db.save_character_snapshot(&char_snap).await;
                        send_native_notification(
                            "Focus Session Complete",
                            "Great work! Ready for a break whenever you are.",
                        );
                        let _ = app_handle.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
                        let _ = app_handle.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot_after_tick);
                    }
                    let _ = app_handle.emit(EVENT_ACTIVITY_UPDATED, ());
                }
                TimerTickOutcome::BreakCompleted {
                    session_id,
                    break_type,
                    elapsed_seconds,
                } => {
                    let now_str = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
                    if let Some(id) = session_id {
                        let _ = state
                            .db
                            .finish_break_session(id, &now_str, i64::from(elapsed_seconds), true)
                            .await;
                    }
                    state.character.award_experience(10);
                    let char_snap = state.character.set_state(
                        CharacterState::Happy,
                        Some("Break complete! Ready for the next round?".to_string()),
                    );
                    let _ = state.db.save_character_snapshot(&char_snap).await;
                    let break_label = if break_type == BreakType::Long {
                        "Long break"
                    } else {
                        "Short break"
                    };
                    send_native_notification(
                        "Break Finished",
                        &format!("{break_label} complete! Ready to focus again?"),
                    );

                    // Restore website access if require_break_to_restore is enabled or interventions were active.
                    let (restored_domains, sync_msg) = {
                        let mut mgr = state.interventions.lock().await;
                        let restored = mgr.on_break_completed();
                        let sync = if restored.is_empty() {
                            None
                        } else {
                            build_rules_sync_message(&state.db, &mgr, Utc::now())
                                .await
                                .ok()
                        };
                        (restored, sync)
                    };
                    if !restored_domains.is_empty() {
                        for (website_id, domain) in restored_domains {
                            let _ = state
                                .db
                                .record_intervention_event(
                                    "website",
                                    website_id,
                                    None,
                                    InterventionStage::BreakCompleted.as_str(),
                                    "restore_access",
                                    false,
                                )
                                .await;
                            let cmd = build_intervention_command_message(
                                &domain,
                                InterventionStage::BreakCompleted,
                                "none",
                                "Break completed! Website access restored.",
                            );
                            let _ = state.browser_rules_tx.send(cmd);
                        }
                        if let Some(msg) = sync_msg {
                            let _ = state.browser_rules_tx.send(msg);
                        }
                        let _ = app_handle.emit(EVENT_INTERVENTION_UPDATED, ());
                    }

                    let _ = app_handle.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
                    let _ = app_handle.emit(EVENT_FOCUS_TIMER_UPDATED, &snapshot_after_tick);
                    let _ = app_handle.emit(EVENT_ACTIVITY_UPDATED, ());
                }
            }

            // Evaluate any active grace-period expirations every second.
            let now = Utc::now();
            let (expired_transitions, sync_msg, notify_enabled) = {
                let mut mgr = state.interventions.lock().await;
                let expired = mgr.tick_grace_expirations(now);
                let sync = if expired.is_empty() {
                    None
                } else {
                    build_rules_sync_message(&state.db, &mgr, now).await.ok()
                };
                (expired, sync, mgr.settings().notifications_enabled)
            };
            if !expired_transitions.is_empty() {
                for t in expired_transitions {
                    let char_snap = state
                        .character
                        .set_state(t.character_state, Some(t.character_message.clone()));
                    let _ = app_handle.emit(EVENT_CHARACTER_STATE_CHANGED, &char_snap);
                    if notify_enabled {
                        if let (Some(title), Some(body)) =
                            (&t.notification_title, &t.notification_body)
                        {
                            send_native_notification(title, body);
                        }
                    }
                    let _ = state
                        .db
                        .record_intervention_event(
                            "website",
                            t.website_id,
                            None,
                            t.stage.as_str(),
                            &t.action_taken,
                            false,
                        )
                        .await;
                    let cmd = build_intervention_command_message(
                        &t.domain,
                        t.stage,
                        &t.action_taken,
                        &t.reason,
                    );
                    let _ = state.browser_rules_tx.send(cmd);
                }
                if let Some(msg) = sync_msg {
                    let _ = state.browser_rules_tx.send(msg);
                }
                let _ = app_handle.emit(EVENT_INTERVENTION_UPDATED, ());
            }
        }
    });
}

fn spawn_activity_monitor(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let provider = std::sync::Arc::new(create_platform_provider());
        let mut ticker = tokio::time::interval(Duration::from_secs(2));

        loop {
            ticker.tick().await;

            let provider_ref = provider.clone();
            let sample_res =
                tokio::task::spawn_blocking(move || provider_ref.sample_foreground()).await;

            let sample = match sample_res {
                Ok(Ok(value)) => value,
                Ok(Err(err)) => {
                    warn!("Foreground monitor sample warning: {err}");
                    None
                }
                Err(err) => {
                    warn!("Foreground monitor task join error: {err}");
                    None
                }
            };

            let state = app_handle.state::<AppState>();
            let settings = state
                .monitoring_settings
                .read()
                .expect("monitoring settings lock poisoned")
                .clone();

            let outcome = {
                let mut tracker = state.tracker.lock().await;
                tracker
                    .process_sample(&state.db, &state.character, &settings, sample, Utc::now())
                    .await
            };

            match outcome {
                Ok((live_status, next_char_state, db_changed)) => {
                    {
                        let mut live_guard = state
                            .live_activity
                            .write()
                            .expect("live activity lock poisoned");
                        *live_guard = live_status;
                    }
                    if next_char_state.is_some() {
                        let snap = state.character.snapshot();
                        let _ = app_handle.emit(EVENT_CHARACTER_STATE_CHANGED, &snap);
                    }
                    if db_changed {
                        let _ = app_handle.emit(EVENT_ACTIVITY_UPDATED, ());
                    }
                }
                Err(err) => warn!("Failed to process foreground sample: {err}"),
            }
        }
    });
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show_dashboard", "Open Dashboard", true, None::<&str>)?;
    let toggle_companion_item =
        MenuItem::with_id(app, "toggle_companion", "Show / Hide Companion", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Tabbit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &toggle_companion_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Tabbit")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show_dashboard" => show_main_window(app),
            "toggle_companion" => {
                let state = app.state::<AppState>();
                let updated = state.character.toggle_visibility();
                apply_companion_window_settings(app, &updated, false);
                let _ = app.emit(EVENT_COMPANION_SETTINGS_CHANGED, &updated);
                let db = state.db.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = db.save_companion_settings(&updated).await {
                        warn!("Failed to persist companion visibility from tray: {err}");
                    }
                });
            }
            "quit" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app_clone.state::<AppState>();
                    {
                        let mut tracker = state.tracker.lock().await;
                        let _ = tracker.flush_current(&state.db).await;
                    }
                    {
                        let mut browser_tracker = state.browser_tracker.lock().await;
                        let _ = browser_tracker.flush_current(&state.db).await;
                    }
                    app_clone.exit(0);
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

/// Initializes logging, SQLite database, tray icon, background monitor, and runs Tauri.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tabbit=info".into()),
        )
        .init();

    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|err| format!("Failed to resolve app data directory: {err}"))?;
            std::fs::create_dir_all(&app_data_dir)?;
            let db_path = app_data_dir.join("tabbit.db");

            let (
                db,
                snapshot,
                companion_settings,
                monitoring_settings,
                focus_settings,
                intervention_settings,
            ) = tauri::async_runtime::block_on(async {
                let db = DatabaseManager::connect(&db_path).await?;
                let snapshot = db.load_character_snapshot().await?;
                let companion_settings = db.load_companion_settings().await?;
                let monitoring_settings = db.load_monitoring_settings().await?;
                let focus_settings = db.load_focus_settings().await?;
                let intervention_settings = db.load_intervention_settings().await?;
                Ok::<_, crate::database::DatabaseError>((
                    db,
                    snapshot,
                    companion_settings,
                    monitoring_settings,
                    focus_settings,
                    intervention_settings,
                ))
            })
            .map_err(|err| {
                error!("Database initialization failed: {err}");
                err.to_string()
            })?;

            info!("Tabbit backend initialized at {}", db_path.display());
            let (browser_rules_tx, _) = broadcast::channel::<String>(32);
            app.manage(AppState {
                db,
                character: CharacterStateManager::new(snapshot, companion_settings.clone()),
                monitoring_settings: RwLock::new(monitoring_settings),
                live_activity: RwLock::new(LiveActivityStatus::default()),
                tracker: Mutex::new(UsageTracker::new()),
                browser_tracker: Mutex::new(BrowserActivityTracker::new()),
                browser_rules_tx: browser_rules_tx.clone(),
                focus_manager: Mutex::new(FocusBreakManager::new(focus_settings)),
                interventions: Mutex::new(InterventionManager::new(intervention_settings)),
                app_data_dir,
            });

            apply_companion_window_settings(app.handle(), &companion_settings, true);
            setup_tray(app.handle())?;
            spawn_activity_monitor(app.handle().clone());
            spawn_browser_ipc_server(app.handle().clone(), browser_rules_tx);
            spawn_focus_timer_loop(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.label() == "companion" {
                    let app = window.app_handle();
                    let state = app.state::<AppState>();
                    let mut settings = state.character.settings();
                    settings.visible = false;
                    let updated = state.character.update_settings(settings);
                    apply_companion_window_settings(app, &updated, false);
                    let _ = app.emit(EVENT_COMPANION_SETTINGS_CHANGED, &updated);
                    let db = state.db.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = db.save_companion_settings(&updated).await;
                    });
                } else {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_backend_health,
            get_dashboard_summary,
            get_character_snapshot,
            set_character_state,
            rename_character,
            update_character_customization,
            get_analytics_overview,
            get_companion_settings,
            update_companion_settings,
            set_companion_position,
            toggle_companion_visibility,
            list_applications,
            update_application_config,
            list_recent_activity_logs,
            get_monitoring_settings,
            update_monitoring_settings,
            get_monitoring_permissions,
            get_live_activity_status,
            clear_activity_history,
            list_websites,
            upsert_website_config,
            delete_website,
            get_browser_extension_status,
            get_native_messaging_status,
            register_native_messaging_hosts,
            get_focus_settings,
            update_focus_settings,
            get_focus_timer_status,
            start_focus_session,
            pause_focus_session,
            resume_focus_session,
            end_focus_session,
            start_break_session,
            skip_break_session,
            list_focus_history,
            get_intervention_settings,
            update_intervention_settings,
            list_active_interventions,
            list_intervention_events,
            grant_emergency_override,
            clear_intervention
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tabbit application");
}
