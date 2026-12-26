use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::broadcast;
use tracing::{info, warn};
use uuid::Uuid;

use crate::character::CharacterStateManager;
use crate::database::DatabaseManager;
use crate::interventions::{InterventionManager, InterventionStage};
use crate::notifications::send_native_notification;
use crate::{
    AppState, EVENT_ACTIVITY_UPDATED, EVENT_CHARACTER_STATE_CHANGED, EVENT_INTERVENTION_UPDATED,
};

pub const NATIVE_MESSAGING_HOST_NAME: &str = "com.tabbit.desktop";
pub const FIREFOX_EXTENSION_ID: &str = "tabbit@tabbit.desktop";
pub const DEFAULT_CHROMIUM_EXTENSION_ID: &str = "kdkplkjdfmmpplbhghhbkcmplpjddpjk";
const MAX_IPC_LINE_BYTES: usize = 64 * 1024;
#[cfg(target_os = "windows")]
const WINDOWS_PIPE_NAME: &str = r"\\.\pipe\tabbit-ipc";

pub const EVENT_BROWSER_STATUS_CHANGED: &str = "browser:status-changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteRecord {
    pub id: i64,
    pub domain: String,
    pub exception_pattern: Option<String>,
    pub category: String,
    pub daily_limit_seconds: Option<i64>,
    pub is_blocked: bool,
    pub is_enabled: bool,
    pub today_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BrowserExtensionStatus {
    pub connected: bool,
    pub browser: Option<String>,
    pub extension_version: Option<String>,
    pub active_domain: Option<String>,
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMessagingRegistrationStatus {
    pub host_name: String,
    pub host_binary_path: String,
    pub host_binary_exists: bool,
    pub chromium_registered: bool,
    pub edge_registered: bool,
    pub firefox_registered: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteRuleEntry {
    pub domain: String,
    pub exception_pattern: Option<String>,
    pub category: String,
    pub daily_limit_seconds: Option<i64>,
    pub is_blocked: bool,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesSyncPayload {
    pub websites: Vec<WebsiteRuleEntry>,
    pub close_tab_enabled: bool,
    pub grace_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserEnvelope {
    pub version: u8,
    pub id: String,
    pub timestamp: String,
    #[serde(rename = "type")]
    pub msg_type: String,
    pub payload: Value,
}

pub fn is_distracting_website_category(category: &str) -> bool {
    matches!(
        category,
        "distracting" | "social_media" | "video_entertainment" | "communication"
    )
}

/// Normalizes a domain or URL into a clean lowercase hostname without `www.` or port.
pub fn normalize_domain(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return Err("Domain input is empty or contains invalid characters".to_string());
    }

    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let host_port = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    let host_only = host_port
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(host_port);
    let host_no_port = host_only
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();

    let normalized = host_no_port
        .strip_prefix("www.")
        .unwrap_or(&host_no_port)
        .to_string();

    if normalized.is_empty() || normalized.len() > 253 {
        return Err("Normalized domain length is invalid".to_string());
    }
    if !normalized.contains('.')
        || normalized.starts_with('.')
        || normalized.ends_with('.')
        || !normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(format!("Invalid domain format: {normalized}"));
    }

    Ok(normalized)
}

/// Parses and validates untrusted JSON payloads from browser extensions.
pub fn parse_and_validate_envelope(raw: &str) -> Result<BrowserEnvelope, String> {
    if raw.len() > MAX_IPC_LINE_BYTES {
        return Err("Message exceeds maximum allowed size".to_string());
    }
    let env: BrowserEnvelope =
        serde_json::from_str(raw).map_err(|err| format!("Malformed JSON envelope: {err}"))?;
    if env.version != 1 {
        return Err(format!("Unsupported protocol version: {}", env.version));
    }
    if env.id.trim().is_empty() || env.id.len() > 128 {
        return Err("Invalid message id".to_string());
    }
    if !matches!(
        env.msg_type.as_str(),
        "HELLO"
            | "TAB_ACTIVE"
            | "NAVIGATION"
            | "BROWSER_IDLE"
            | "BROWSER_FOCUS_CHANGED"
            | "HEARTBEAT"
            | "OVERRIDE_REQUEST"
    ) {
        return Err(format!("Unsupported extension message type: {}", env.msg_type));
    }
    Ok(env)
}

#[derive(Debug, Clone)]
struct ActiveWebsiteSegment {
    website_id: i64,
    domain: String,
    category: String,
    daily_limit_seconds: Option<i64>,
    is_blocked: bool,
    is_enabled: bool,
    base_today_seconds: i64,
    started_at: DateTime<Utc>,
    last_tick_at: DateTime<Utc>,
    unflushed_seconds: i64,
}

/// Tracks active website browsing segments and produces protocol responses.
pub struct BrowserActivityTracker {
    current: Option<ActiveWebsiteSegment>,
    status: BrowserExtensionStatus,
    is_idle: bool,
    is_focused: bool,
}

impl BrowserActivityTracker {
    pub fn new() -> Self {
        Self {
            current: None,
            status: BrowserExtensionStatus::default(),
            is_idle: false,
            is_focused: true,
        }
    }

    pub fn status(&self) -> BrowserExtensionStatus {
        self.status.clone()
    }

    pub async fn mark_disconnected(&mut self, db: &DatabaseManager) -> bool {
        let changed = self.flush_current(db).await.unwrap_or(false);
        self.status.connected = false;
        self.status.active_domain = None;
        changed
    }

    pub async fn handle_envelope(
        &mut self,
        db: &DatabaseManager,
        character: &CharacterStateManager,
        interventions: &mut InterventionManager,
        env: BrowserEnvelope,
        now: DateTime<Utc>,
    ) -> (Vec<String>, bool, bool, bool) {
        let now_str = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.status.connected = true;
        self.status.last_seen_at = Some(now_str.clone());

        let mut replies = Vec::new();
        let mut db_changed = false;
        let mut char_changed = false;
        let mut intervention_changed = false;

        match env.msg_type.as_str() {
            "HELLO" => {
                self.status.browser = env
                    .payload
                    .get("browser")
                    .and_then(Value::as_str)
                    .map(|s| s.chars().take(32).collect());
                self.status.extension_version = env
                    .payload
                    .get("extensionVersion")
                    .and_then(Value::as_str)
                    .map(|s| s.chars().take(32).collect());

                if let Ok(sync) = build_rules_sync_message(db, interventions, now).await {
                    replies.push(sync);
                }
                replies.push(build_ack_message(&env.id, true, None));
            }
            "BROWSER_IDLE" => {
                let state_str = env
                    .payload
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or("active");
                self.is_idle = matches!(state_str, "idle" | "locked");
                if self.is_idle {
                    db_changed |= self.flush_current(db).await.unwrap_or(false);
                    self.status.active_domain = None;
                }
                replies.push(build_ack_message(&env.id, true, None));
            }
            "BROWSER_FOCUS_CHANGED" => {
                let state_str = env
                    .payload
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or("active");
                self.is_focused = state_str != "unfocused";
                if !self.is_focused {
                    db_changed |= self.flush_current(db).await.unwrap_or(false);
                }
                replies.push(build_ack_message(&env.id, true, None));
            }
            "TAB_ACTIVE" | "NAVIGATION" | "HEARTBEAT" => {
                let raw_domain = env
                    .payload
                    .get("domain")
                    .or_else(|| env.payload.get("activeDomain"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());

                let Some(raw_domain) = raw_domain else {
                    db_changed |= self.flush_current(db).await.unwrap_or(false);
                    self.status.active_domain = None;
                    replies.push(build_ack_message(&env.id, true, None));
                    return (replies, db_changed, char_changed, intervention_changed);
                };

                let normalized = match normalize_domain(raw_domain) {
                    Ok(d) => d,
                    Err(err) => {
                        replies.push(build_error_message(&env.id, "INVALID_DOMAIN", &err));
                        return (replies, db_changed, char_changed, intervention_changed);
                    }
                };

                if env.msg_type == "BROWSER_IDLE" || self.is_idle || !self.is_focused {
                    db_changed |= self.flush_current(db).await.unwrap_or(false);
                    self.status.active_domain = Some(normalized);
                    replies.push(build_ack_message(&env.id, true, None));
                    return (replies, db_changed, char_changed, intervention_changed);
                }

                self.status.active_domain = Some(normalized.clone());

                let same_domain = self
                    .current
                    .as_ref()
                    .is_some_and(|seg| seg.domain == normalized);

                if same_domain {
                    let hint_elapsed = env
                        .payload
                        .get("elapsedSeconds")
                        .and_then(Value::as_i64)
                        .unwrap_or(0)
                        .clamp(0, 60);
                    if let Some(seg) = self.current.as_mut() {
                        let wall_delta = (now - seg.last_tick_at).num_seconds().clamp(0, 60);
                        let delta = wall_delta.max(hint_elapsed);
                        seg.unflushed_seconds += delta;
                        seg.last_tick_at = now;

                        if seg.unflushed_seconds >= 30 {
                            db_changed |= self.flush_checkpoint(db, now).await.unwrap_or(false);
                        }
                    }
                } else {
                    let _ = self.flush_current(db).await;
                    if let Ok(record) = db.ensure_website(&normalized).await {
                        self.current = Some(ActiveWebsiteSegment {
                            website_id: record.id,
                            domain: record.domain,
                            category: record.category,
                            daily_limit_seconds: record.daily_limit_seconds,
                            is_blocked: record.is_blocked,
                            is_enabled: record.is_enabled,
                            base_today_seconds: record.today_seconds,
                            started_at: now,
                            last_tick_at: now,
                            unflushed_seconds: 0,
                        });
                        db_changed = true;
                    }
                }

                if let Some(seg) = self.current.as_ref() {
                    if seg.is_enabled
                        && (seg.is_blocked || is_distracting_website_category(&seg.category))
                    {
                        let total = seg.base_today_seconds + seg.unflushed_seconds;
                        if let Some(transition) = interventions.evaluate_website(
                            seg.website_id,
                            &seg.domain,
                            total,
                            seg.daily_limit_seconds,
                            seg.is_blocked,
                            now,
                        ) {
                            intervention_changed = true;
                            character.set_state(
                                transition.character_state,
                                Some(transition.character_message.clone()),
                            );
                            char_changed = true;

                            if interventions.settings().notifications_enabled {
                                if let (Some(title), Some(body)) =
                                    (&transition.notification_title, &transition.notification_body)
                                {
                                    send_native_notification(title, body);
                                }
                            }

                            let _ = db
                                .record_intervention_event(
                                    "website",
                                    transition.website_id,
                                    None,
                                    transition.stage.as_str(),
                                    &transition.action_taken,
                                    false,
                                )
                                .await;

                            if transition.send_extension_command {
                                replies.push(build_intervention_command_message(
                                    &transition.domain,
                                    transition.stage,
                                    &transition.action_taken,
                                    &transition.reason,
                                ));
                            }
                            if transition.push_rules_sync {
                                if let Ok(sync) = build_rules_sync_message(db, interventions, now).await {
                                    replies.push(sync);
                                }
                            }
                        }
                    }
                }

                replies.push(build_ack_message(&env.id, true, None));
            }
            "OVERRIDE_REQUEST" => {
                let raw_domain = env
                    .payload
                    .get("domain")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                match normalize_domain(raw_domain) {
                    Ok(domain) => {
                        let website_id = db.find_website_id(&domain).await.unwrap_or(None);
                        let entry = interventions.grant_emergency_override(&domain, website_id, now);
                        let _ = db
                            .record_intervention_event(
                                "website",
                                website_id,
                                None,
                                InterventionStage::Normal.as_str(),
                                "emergency_override",
                                true,
                            )
                            .await;
                        intervention_changed = true;
                        if let Ok(sync) = build_rules_sync_message(db, interventions, now).await {
                            replies.push(sync);
                        }
                        replies.push(build_intervention_command_message(
                            &domain,
                            InterventionStage::Normal,
                            "none",
                            &entry.reason,
                        ));
                        replies.push(build_ack_message(
                            &env.id,
                            true,
                            Some(&entry.reason),
                        ));
                    }
                    Err(err) => {
                        replies.push(build_error_message(&env.id, "INVALID_DOMAIN", &err));
                    }
                }
            }
            _ => {}
        }

        (replies, db_changed, char_changed, intervention_changed)
    }

    async fn flush_checkpoint(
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

        let started = seg.started_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let ended = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let duration = seg.unflushed_seconds;
        db.record_website_activity(seg.website_id, &started, &ended, duration, false)
            .await
            .map_err(|err| err.to_string())?;

        seg.base_today_seconds += duration;
        seg.started_at = now;
        seg.last_tick_at = now;
        seg.unflushed_seconds = 0;
        Ok(true)
    }

    pub async fn flush_current(&mut self, db: &DatabaseManager) -> Result<bool, String> {
        let Some(seg) = self.current.take() else {
            return Ok(false);
        };
        if !seg.is_enabled || seg.unflushed_seconds <= 0 {
            return Ok(false);
        }

        let started = seg.started_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let ended = seg.last_tick_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        db.record_website_activity(
            seg.website_id,
            &started,
            &ended,
            seg.unflushed_seconds,
            false,
        )
        .await
        .map_err(|err| err.to_string())?;
        Ok(true)
    }
}

pub async fn build_rules_sync_message(
    db: &DatabaseManager,
    interventions: &InterventionManager,
    now: DateTime<Utc>,
) -> Result<String, String> {
    let websites = db.list_websites().await.map_err(|e| e.to_string())?;
    let settings = interventions.settings();
    let payload = RulesSyncPayload {
        websites: websites
            .into_iter()
            .map(|w| {
                let effective_blocked = (w.is_blocked || interventions.is_enforced(&w.domain, now))
                    && !interventions.is_overridden(&w.domain, now);
                WebsiteRuleEntry {
                    domain: w.domain,
                    exception_pattern: w.exception_pattern,
                    category: w.category,
                    daily_limit_seconds: w.daily_limit_seconds,
                    is_blocked: effective_blocked,
                    is_enabled: w.is_enabled,
                }
            })
            .collect(),
        close_tab_enabled: settings.close_tab_enabled,
        grace_seconds: settings.grace_period_seconds,
    };

    Ok(json!({
        "version": 1,
        "id": Uuid::new_v4().to_string(),
        "timestamp": now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "type": "RULES_SYNC",
        "payload": payload,
    })
    .to_string())
}

pub fn build_intervention_command_message(
    domain: &str,
    stage: InterventionStage,
    action: &str,
    reason: &str,
) -> String {
    json!({
        "version": 1,
        "id": Uuid::new_v4().to_string(),
        "timestamp": Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "type": "INTERVENTION_COMMAND",
        "payload": {
            "domain": domain,
            "stage": stage.as_str(),
            "action": action,
            "reason": reason,
        }
    })
    .to_string()
}

fn build_ack_message(request_id: &str, ok: bool, message: Option<&str>) -> String {
    json!({
        "version": 1,
        "id": Uuid::new_v4().to_string(),
        "timestamp": Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "type": "ACK",
        "payload": {
            "requestId": request_id,
            "ok": ok,
            "message": message,
        }
    })
    .to_string()
}

fn build_error_message(request_id: &str, code: &str, message: &str) -> String {
    json!({
        "version": 1,
        "id": Uuid::new_v4().to_string(),
        "timestamp": Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "type": "ERROR",
        "payload": {
            "requestId": request_id,
            "ok": false,
            "code": code,
            "message": message,
        }
    })
    .to_string()
}

/// Processes a single newline-delimited IPC line against `AppState` and returns JSON replies.
pub async fn process_ipc_line(app: &AppHandle, raw_line: &str) -> Vec<String> {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let envelope = match parse_and_validate_envelope(trimmed) {
        Ok(env) => env,
        Err(err) => {
            return vec![build_error_message("unknown", "INVALID_MESSAGE", &err)];
        }
    };

    let state = app.state::<AppState>();
    let (replies, db_changed, char_changed, intervention_changed, status) = {
        let mut tracker = state.browser_tracker.lock().await;
        let mut interventions = state.interventions.lock().await;
        let (replies, db_changed, char_changed, intervention_changed) = tracker
            .handle_envelope(
                &state.db,
                &state.character,
                &mut interventions,
                envelope,
                Utc::now(),
            )
            .await;
        (
            replies,
            db_changed,
            char_changed,
            intervention_changed,
            tracker.status(),
        )
    };

    let _ = app.emit(EVENT_BROWSER_STATUS_CHANGED, &status);
    if db_changed {
        let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    }
    if char_changed {
        let snap = state.character.snapshot();
        let _ = app.emit(EVENT_CHARACTER_STATE_CHANGED, &snap);
    }
    if intervention_changed {
        let _ = app.emit(EVENT_INTERVENTION_UPDATED, ());
    }

    replies
}

async fn serve_ipc_stream<S>(app: AppHandle, stream: S, mut broadcast_rx: broadcast::Receiver<String>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut lines = BufReader::new(read_half).lines();

    loop {
        tokio::select! {
            line_res = lines.next_line() => {
                match line_res {
                    Ok(Some(line)) => {
                        let replies = process_ipc_line(&app, &line).await;
                        for reply in replies {
                            if write_half.write_all(reply.as_bytes()).await.is_err()
                                || write_half.write_all(b"\n").await.is_err()
                                || write_half.flush().await.is_err()
                            {
                                break;
                            }
                        }
                    }
                    _ => break,
                }
            }
            push_res = broadcast_rx.recv() => {
                if let Ok(msg) = push_res {
                    if write_half.write_all(msg.as_bytes()).await.is_err()
                        || write_half.write_all(b"\n").await.is_err()
                        || write_half.flush().await.is_err()
                    {
                        break;
                    }
                }
            }
        }
    }

    let state = app.state::<AppState>();
    let (changed, status) = {
        let mut tracker = state.browser_tracker.lock().await;
        let changed = tracker.mark_disconnected(&state.db).await;
        (changed, tracker.status())
    };
    let _ = app.emit(EVENT_BROWSER_STATUS_CHANGED, &status);
    if changed {
        let _ = app.emit(EVENT_ACTIVITY_UPDATED, ());
    }
}

/// Spawns the local Named Pipe (Windows) or Unix Socket (macOS) server for `tabbit-nm-host`.
pub fn spawn_browser_ipc_server(app_handle: AppHandle, broadcast_tx: broadcast::Sender<String>) {
    tauri::async_runtime::spawn(async move {
        #[cfg(target_os = "windows")]
        {
            use tokio::net::windows::named_pipe::ServerOptions;
            let mut server = match ServerOptions::new()
                .first_pipe_instance(true)
                .create(WINDOWS_PIPE_NAME)
            {
                Ok(s) => s,
                Err(err) => {
                    warn!("Failed to bind Windows named pipe {WINDOWS_PIPE_NAME}: {err}");
                    return;
                }
            };
            info!("Browser IPC named pipe listening on {WINDOWS_PIPE_NAME}");

            loop {
                if server.connect().await.is_err() {
                    break;
                }
                let connected_client = server;
                server = match ServerOptions::new().create(WINDOWS_PIPE_NAME) {
                    Ok(next) => next,
                    Err(err) => {
                        warn!("Failed to recreate Windows named pipe instance: {err}");
                        break;
                    }
                };
                let app_clone = app_handle.clone();
                let rx = broadcast_tx.subscribe();
                tauri::async_runtime::spawn(serve_ipc_stream(app_clone, connected_client, rx));
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            use tokio::net::UnixListener;
            let socket_path = std::env::var_os("HOME")
                .map(|home| {
                    PathBuf::from(home)
                        .join("Library")
                        .join("Application Support")
                        .join("Tabbit")
                        .join("tabbit.sock")
                })
                .unwrap_or_else(|| PathBuf::from("/tmp/tabbit.sock"));

            if let Some(parent) = socket_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(&socket_path);

            let listener = match UnixListener::bind(&socket_path) {
                Ok(l) => l,
                Err(err) => {
                    warn!("Failed to bind Unix socket {}: {err}", socket_path.display());
                    return;
                }
            };
            info!("Browser IPC socket listening on {}", socket_path.display());

            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let app_clone = app_handle.clone();
                        let rx = broadcast_tx.subscribe();
                        tauri::async_runtime::spawn(serve_ipc_stream(app_clone, stream, rx));
                    }
                    Err(err) => {
                        warn!("Unix socket accept warning: {err}");
                        break;
                    }
                }
            }
        }
    });
}

/// Resolves the expected path to `tabbit-nm-host(.exe)` next to the running desktop executable.
pub fn resolve_native_host_binary_path() -> PathBuf {
    let binary_name = if cfg!(target_os = "windows") {
        "tabbit-nm-host.exe"
    } else {
        "tabbit-nm-host"
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(binary_name);
            if candidate.exists() {
                return candidate;
            }
            return candidate;
        }
    }
    PathBuf::from(binary_name)
}

fn build_chromium_manifest(host_path: &Path, extension_id: &str) -> Value {
    json!({
        "name": NATIVE_MESSAGING_HOST_NAME,
        "description": "Tabbit Desktop Native Messaging Host",
        "path": host_path.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": [
            format!("chrome-extension://{extension_id}/")
        ]
    })
}

fn build_firefox_manifest(host_path: &Path) -> Value {
    json!({
        "name": NATIVE_MESSAGING_HOST_NAME,
        "description": "Tabbit Desktop Native Messaging Host",
        "path": host_path.to_string_lossy(),
        "type": "stdio",
        "allowed_extensions": [FIREFOX_EXTENSION_ID]
    })
}

#[cfg(target_os = "windows")]
pub fn get_native_messaging_status(app_data_dir: &Path) -> NativeMessagingRegistrationStatus {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let _ = app_data_dir;
    let host_path = resolve_native_host_binary_path();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let chrome_key = format!(r"Software\Google\Chrome\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}");
    let edge_key = format!(r"Software\Microsoft\Edge\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}");
    let firefox_key = format!(r"Software\Mozilla\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}");

    let chromium_registered = hkcu.open_subkey(chrome_key).is_ok();
    let edge_registered = hkcu.open_subkey(edge_key).is_ok();
    let firefox_registered = hkcu.open_subkey(firefox_key).is_ok();

    NativeMessagingRegistrationStatus {
        host_name: NATIVE_MESSAGING_HOST_NAME.to_string(),
        host_binary_path: host_path.to_string_lossy().into_owned(),
        host_binary_exists: host_path.exists(),
        chromium_registered,
        edge_registered,
        firefox_registered,
        message: if chromium_registered || edge_registered || firefox_registered {
            "Native Messaging host manifests are registered for your browsers."
        } else {
            "Click Register Native Messaging Host to connect Chrome, Edge, and Firefox."
        }
        .to_string(),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn get_native_messaging_status(_app_data_dir: &Path) -> NativeMessagingRegistrationStatus {
    let host_path = resolve_native_host_binary_path();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let chrome_manifest = home
        .join("Library/Application Support/Google/Chrome/NativeMessagingHosts")
        .join(format!("{NATIVE_MESSAGING_HOST_NAME}.json"));
    let edge_manifest = home
        .join("Library/Application Support/Microsoft Edge/NativeMessagingHosts")
        .join(format!("{NATIVE_MESSAGING_HOST_NAME}.json"));
    let firefox_manifest = home
        .join("Library/Application Support/Mozilla/NativeMessagingHosts")
        .join(format!("{NATIVE_MESSAGING_HOST_NAME}.json"));

    let chromium_registered = chrome_manifest.exists();
    let edge_registered = edge_manifest.exists();
    let firefox_registered = firefox_manifest.exists();

    NativeMessagingRegistrationStatus {
        host_name: NATIVE_MESSAGING_HOST_NAME.to_string(),
        host_binary_path: host_path.to_string_lossy().into_owned(),
        host_binary_exists: host_path.exists(),
        chromium_registered,
        edge_registered,
        firefox_registered,
        message: if chromium_registered || edge_registered || firefox_registered {
            "Native Messaging host manifests are registered for your browsers."
        } else {
            "Click Register Native Messaging Host to install macOS browser manifests."
        }
        .to_string(),
    }
}

#[cfg(target_os = "windows")]
pub fn register_native_messaging_hosts(
    app_data_dir: &Path,
    chromium_extension_id: Option<&str>,
) -> Result<NativeMessagingRegistrationStatus, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let host_path = resolve_native_host_binary_path();
    let nm_dir = app_data_dir.join("native-messaging");
    std::fs::create_dir_all(&nm_dir).map_err(|e| e.to_string())?;

    let ext_id = chromium_extension_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_CHROMIUM_EXTENSION_ID);

    let chromium_manifest_path = nm_dir.join(format!("{NATIVE_MESSAGING_HOST_NAME}.chromium.json"));
    let firefox_manifest_path = nm_dir.join(format!("{NATIVE_MESSAGING_HOST_NAME}.firefox.json"));

    std::fs::write(
        &chromium_manifest_path,
        serde_json::to_string_pretty(&build_chromium_manifest(&host_path, ext_id))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    std::fs::write(
        &firefox_manifest_path,
        serde_json::to_string_pretty(&build_firefox_manifest(&host_path))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for subkey in [
        format!(r"Software\Google\Chrome\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}"),
        format!(r"Software\Microsoft\Edge\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}"),
    ] {
        let (key, _) = hkcu.create_subkey(&subkey).map_err(|e| e.to_string())?;
        key.set_value("", &chromium_manifest_path.to_string_lossy().as_ref())
            .map_err(|e| e.to_string())?;
    }

    let firefox_subkey =
        format!(r"Software\Mozilla\NativeMessagingHosts\{NATIVE_MESSAGING_HOST_NAME}");
    let (ff_key, _) = hkcu
        .create_subkey(&firefox_subkey)
        .map_err(|e| e.to_string())?;
    ff_key
        .set_value("", &firefox_manifest_path.to_string_lossy().as_ref())
        .map_err(|e| e.to_string())?;

    Ok(get_native_messaging_status(app_data_dir))
}

#[cfg(not(target_os = "windows"))]
pub fn register_native_messaging_hosts(
    app_data_dir: &Path,
    chromium_extension_id: Option<&str>,
) -> Result<NativeMessagingRegistrationStatus, String> {
    let host_path = resolve_native_host_binary_path();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set".to_string())?;
    let ext_id = chromium_extension_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_CHROMIUM_EXTENSION_ID);

    let chromium_json = serde_json::to_string_pretty(&build_chromium_manifest(&host_path, ext_id))
        .map_err(|e| e.to_string())?;
    let firefox_json = serde_json::to_string_pretty(&build_firefox_manifest(&host_path))
        .map_err(|e| e.to_string())?;

    for dir in [
        home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts"),
        home.join("Library/Application Support/Microsoft Edge/NativeMessagingHosts"),
    ] {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join(format!("{NATIVE_MESSAGING_HOST_NAME}.json")),
            &chromium_json,
        )
        .map_err(|e| e.to_string())?;
    }

    let ff_dir = home.join("Library/Application Support/Mozilla/NativeMessagingHosts");
    std::fs::create_dir_all(&ff_dir).map_err(|e| e.to_string())?;
    std::fs::write(
        ff_dir.join(format!("{NATIVE_MESSAGING_HOST_NAME}.json")),
        &firefox_json,
    )
    .map_err(|e| e.to_string())?;

    Ok(get_native_messaging_status(app_data_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::{CharacterSnapshot, CharacterState, CompanionSettings};
    use crate::interventions::InterventionSettings;
    use chrono::Duration;

    #[test]
    fn normalizes_domains_and_rejects_invalid_envelopes() {
        assert_eq!(
            normalize_domain("https://www.YouTube.com/watch?v=123").unwrap(),
            "youtube.com"
        );
        assert_eq!(normalize_domain("reddit.com:443").unwrap(), "reddit.com");
        assert!(normalize_domain("chrome://settings").is_err());
        assert!(normalize_domain("not a domain").is_err());

        assert!(parse_and_validate_envelope(r#"{"version":2,"id":"1","timestamp":"t","type":"HELLO","payload":{}}"#).is_err());
        assert!(parse_and_validate_envelope(r#"{"version":1,"id":"1","timestamp":"t","type":"EXEC","payload":{}}"#).is_err());
        assert!(parse_and_validate_envelope(r#"{"version":1,"id":"1","timestamp":"t","type":"HELLO","payload":{}}"#).is_ok());
    }

    #[tokio::test]
    async fn tracks_website_usage_and_triggers_companion_warning() {
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join(format!("tabbit_browser_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db_path);

        let db = DatabaseManager::connect(&db_path).await.expect("connect db");
        db.upsert_website_config("youtube.com", None, "video_entertainment", Some(60), false, true)
            .await
            .expect("seed youtube rule");

        let char_mgr =
            CharacterStateManager::new(CharacterSnapshot::default(), CompanionSettings::default());
        let mut interventions = InterventionManager::new(InterventionSettings {
            grace_period_seconds: 0,
            notifications_enabled: false,
            ..InterventionSettings::default()
        });
        let mut tracker = BrowserActivityTracker::new();

        let t0 = Utc::now();
        let hello = parse_and_validate_envelope(
            r#"{"version":1,"id":"m1","timestamp":"2026-12-24T00:00:00Z","type":"HELLO","payload":{"browser":"chrome","extensionVersion":"0.1.0"}}"#,
        )
        .unwrap();
        let (replies, _, _, _) = tracker
            .handle_envelope(&db, &char_mgr, &mut interventions, hello, t0)
            .await;
        assert_eq!(replies.len(), 2);
        assert!(replies[0].contains("RULES_SYNC"));

        let tab_active = parse_and_validate_envelope(
            r#"{"version":1,"id":"m2","timestamp":"2026-12-24T00:00:01Z","type":"TAB_ACTIVE","payload":{"domain":"https://www.youtube.com/watch?v=abc"}}"#,
        )
        .unwrap();
        tracker
            .handle_envelope(
                &db,
                &char_mgr,
                &mut interventions,
                tab_active,
                t0 + Duration::seconds(1),
            )
            .await;

        let heartbeat = parse_and_validate_envelope(
            r#"{"version":1,"id":"m3","timestamp":"2026-12-24T00:01:01Z","type":"HEARTBEAT","payload":{"activeDomain":"youtube.com","elapsedSeconds":60}}"#,
        )
        .unwrap();
        let (hb_replies, db_changed, char_changed, intervention_changed) = tracker
            .handle_envelope(
                &db,
                &char_mgr,
                &mut interventions,
                heartbeat,
                t0 + Duration::seconds(61),
            )
            .await;
        assert!(db_changed);
        assert!(char_changed);
        assert!(intervention_changed);
        assert_eq!(char_mgr.snapshot().state, CharacterState::Running);
        assert!(hb_replies.iter().any(|r| r.contains("INTERVENTION_COMMAND")));

        let websites = db.list_websites().await.expect("list websites");
        let yt = websites
            .iter()
            .find(|w| w.domain == "youtube.com")
            .expect("youtube record");
        assert_eq!(yt.today_seconds, 60);

        drop(db);
        let _ = std::fs::remove_file(&db_path);
    }
}
