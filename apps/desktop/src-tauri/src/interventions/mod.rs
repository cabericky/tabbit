use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::character::CharacterState;

pub const DEFAULT_GRACE_SECONDS: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionStage {
    Normal,
    Approaching,
    LimitReached,
    Grace,
    Enforcement,
    BreakCompleted,
}

impl InterventionStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Approaching => "approaching",
            Self::LimitReached => "limit_reached",
            Self::Grace => "grace",
            Self::Enforcement => "enforcement",
            Self::BreakCompleted => "break_completed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InterventionSettings {
    pub approaching_threshold_percent: u32,
    pub grace_period_seconds: u32,
    /// Must remain explicitly opt-in by the user (safeguard in TABBIT.md Section 7).
    pub close_tab_enabled: bool,
    pub require_break_to_restore: bool,
    pub override_duration_minutes: u32,
    pub notifications_enabled: bool,
}

impl Default for InterventionSettings {
    fn default() -> Self {
        Self {
            approaching_threshold_percent: 80,
            grace_period_seconds: DEFAULT_GRACE_SECONDS,
            close_tab_enabled: false,
            require_break_to_restore: true,
            override_duration_minutes: 15,
            notifications_enabled: true,
        }
    }
}

impl InterventionSettings {
    pub fn sanitized(mut self) -> Self {
        self.approaching_threshold_percent = self.approaching_threshold_percent.clamp(50, 99);
        self.grace_period_seconds = self.grace_period_seconds.clamp(0, 300);
        self.override_duration_minutes = self.override_duration_minutes.clamp(1, 120);
        self
    }

    pub fn enforcement_action(&self) -> &'static str {
        if self.close_tab_enabled {
            "close_tab"
        } else {
            "block_page"
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionStatusEntry {
    pub domain: String,
    pub stage: InterventionStage,
    pub action_taken: String,
    pub grace_remaining_seconds: Option<i64>,
    pub override_expires_at: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionEventRecord {
    pub id: i64,
    pub target_type: String,
    pub target_name: String,
    pub stage: String,
    pub action_taken: String,
    pub overridden: bool,
    pub occurred_at: String,
}

#[derive(Debug, Clone)]
pub struct InterventionTransition {
    pub website_id: Option<i64>,
    pub domain: String,
    pub stage: InterventionStage,
    pub action_taken: String,
    pub reason: String,
    pub character_state: CharacterState,
    pub character_message: String,
    pub notification_title: Option<String>,
    pub notification_body: Option<String>,
    pub send_extension_command: bool,
    pub push_rules_sync: bool,
}

#[derive(Debug, Clone)]
struct DomainInterventionState {
    website_id: Option<i64>,
    stage: InterventionStage,
    grace_started_at: Option<DateTime<Utc>>,
    override_until: Option<DateTime<Utc>>,
    reason: String,
    action_taken: String,
}

/// Central policy engine for progressive website interventions and safeguards.
pub struct InterventionManager {
    settings: InterventionSettings,
    domains: HashMap<String, DomainInterventionState>,
}

impl InterventionManager {
    pub fn new(settings: InterventionSettings) -> Self {
        Self {
            settings: settings.sanitized(),
            domains: HashMap::new(),
        }
    }

    pub fn settings(&self) -> InterventionSettings {
        self.settings.clone()
    }

    pub fn update_settings(&mut self, next: InterventionSettings) -> InterventionSettings {
        let clean = next.sanitized();
        self.settings = clean.clone();
        clean
    }

    /// Returns true if an emergency override is currently active for `domain`.
    pub fn is_overridden(&self, domain: &str, now: DateTime<Utc>) -> bool {
        self.domains
            .get(domain)
            .and_then(|s| s.override_until)
            .is_some_and(|until| now < until)
    }

    /// Returns true if `domain` is currently enforced by the progressive policy engine.
    pub fn is_enforced(&self, domain: &str, now: DateTime<Utc>) -> bool {
        if self.is_overridden(domain, now) {
            return false;
        }
        self.domains
            .get(domain)
            .is_some_and(|s| s.stage == InterventionStage::Enforcement)
    }

    /// Evaluates progressive intervention transitions for active website usage.
    pub fn evaluate_website(
        &mut self,
        website_id: i64,
        domain: &str,
        today_seconds: i64,
        daily_limit_seconds: Option<i64>,
        is_manually_blocked: bool,
        now: DateTime<Utc>,
    ) -> Option<InterventionTransition> {
        if let Some(entry) = self.domains.get_mut(domain) {
            if let Some(until) = entry.override_until {
                if now < until {
                    return None;
                }
                entry.override_until = None;
                if entry.stage == InterventionStage::Normal {
                    entry.stage = InterventionStage::Normal;
                }
            }
        }

        if is_manually_blocked {
            let action = self.settings.enforcement_action().to_string();
            let already_enforced = self
                .domains
                .get(domain)
                .is_some_and(|s| s.stage == InterventionStage::Enforcement);
            if already_enforced {
                return None;
            }
            let reason = format!("{domain} is blocked by your website rules.");
            self.domains.insert(
                domain.to_string(),
                DomainInterventionState {
                    website_id: Some(website_id),
                    stage: InterventionStage::Enforcement,
                    grace_started_at: None,
                    override_until: None,
                    reason: reason.clone(),
                    action_taken: action.clone(),
                },
            );
            return Some(InterventionTransition {
                website_id: Some(website_id),
                domain: domain.to_string(),
                stage: InterventionStage::Enforcement,
                action_taken: action,
                reason: reason.clone(),
                character_state: CharacterState::Warning,
                character_message: format!("Let's step away from {domain}!"),
                notification_title: Some("Website Blocked".to_string()),
                notification_body: Some(reason),
                send_extension_command: true,
                push_rules_sync: true,
            });
        }

        let Some(limit) = daily_limit_seconds.filter(|v| *v > 0) else {
            return None;
        };

        let current_stage = self
            .domains
            .get(domain)
            .map(|s| s.stage)
            .unwrap_or(InterventionStage::Normal);

        if today_seconds >= limit {
            match current_stage {
                InterventionStage::Enforcement => return None,
                InterventionStage::Grace => {
                    let grace_started = self
                        .domains
                        .get(domain)
                        .and_then(|s| s.grace_started_at)
                        .unwrap_or(now);
                    let elapsed = (now - grace_started).num_seconds();
                    if elapsed >= i64::from(self.settings.grace_period_seconds) {
                        return self.activate_enforcement(Some(website_id), domain, now);
                    }
                    return None;
                }
                _ => {
                    if self.settings.grace_period_seconds == 0 {
                        return self.activate_enforcement(Some(website_id), domain, now);
                    }
                    let reason = format!(
                        "Daily limit reached on {domain}. Grace period ({}s) started.",
                        self.settings.grace_period_seconds
                    );
                    self.domains.insert(
                        domain.to_string(),
                        DomainInterventionState {
                            website_id: Some(website_id),
                            stage: InterventionStage::Grace,
                            grace_started_at: Some(now),
                            override_until: None,
                            reason: reason.clone(),
                            action_taken: "none".to_string(),
                        },
                    );
                    return Some(InterventionTransition {
                        website_id: Some(website_id),
                        domain: domain.to_string(),
                        stage: InterventionStage::Grace,
                        action_taken: "none".to_string(),
                        reason: reason.clone(),
                        character_state: CharacterState::Warning,
                        character_message: format!(
                            "Limit reached on {domain}! Wrapping up in {}s...",
                            self.settings.grace_period_seconds
                        ),
                        notification_title: Some("Final Reminder".to_string()),
                        notification_body: Some(reason),
                        send_extension_command: true,
                        push_rules_sync: false,
                    });
                }
            }
        }

        let approaching_pct = i64::from(self.settings.approaching_threshold_percent);
        if today_seconds * 100 >= limit * approaching_pct && current_stage == InterventionStage::Normal
        {
            let reason = format!("Approaching daily limit on {domain}.");
            self.domains.insert(
                domain.to_string(),
                DomainInterventionState {
                    website_id: Some(website_id),
                    stage: InterventionStage::Approaching,
                    grace_started_at: None,
                    override_until: None,
                    reason: reason.clone(),
                    action_taken: "none".to_string(),
                },
            );
            return Some(InterventionTransition {
                website_id: Some(website_id),
                domain: domain.to_string(),
                stage: InterventionStage::Approaching,
                action_taken: "none".to_string(),
                reason,
                character_state: CharacterState::Concerned,
                character_message: format!("Approaching your daily limit on {domain}."),
                notification_title: None,
                notification_body: None,
                send_extension_command: false,
                push_rules_sync: false,
            });
        }

        None
    }

    fn activate_enforcement(
        &mut self,
        website_id: Option<i64>,
        domain: &str,
        _now: DateTime<Utc>,
    ) -> Option<InterventionTransition> {
        let action = self.settings.enforcement_action().to_string();
        let reason = if self.settings.require_break_to_restore {
            format!("Daily limit reached on {domain}. Complete a break or use an emergency override to resume.")
        } else {
            format!("Daily limit reached on {domain}.")
        };

        self.domains.insert(
            domain.to_string(),
            DomainInterventionState {
                website_id,
                stage: InterventionStage::Enforcement,
                grace_started_at: None,
                override_until: None,
                reason: reason.clone(),
                action_taken: action.clone(),
            },
        );

        Some(InterventionTransition {
            website_id,
            domain: domain.to_string(),
            stage: InterventionStage::Enforcement,
            action_taken: action,
            reason: reason.clone(),
            character_state: CharacterState::Running,
            character_message: format!("Time's up on {domain}! Let's get back on track."),
            notification_title: Some("Focus Intervention Activated".to_string()),
            notification_body: Some(reason),
            send_extension_command: true,
            push_rules_sync: true,
        })
    }

    /// Checks active grace timers once per second so enforcement triggers promptly.
    pub fn tick_grace_expirations(&mut self, now: DateTime<Utc>) -> Vec<InterventionTransition> {
        let grace_limit = i64::from(self.settings.grace_period_seconds);
        let expired: Vec<(Option<i64>, String)> = self
            .domains
            .iter()
            .filter_map(|(domain, state)| {
                if state.stage == InterventionStage::Grace {
                    if let Some(started) = state.grace_started_at {
                        if (now - started).num_seconds() >= grace_limit {
                            return Some((state.website_id, domain.clone()));
                        }
                    }
                }
                None
            })
            .collect();

        let mut transitions = Vec::new();
        for (website_id, domain) in expired {
            if let Some(t) = self.activate_enforcement(website_id, &domain, now) {
                transitions.push(t);
            }
        }
        transitions
    }

    /// Grants a temporary emergency override for `domain`.
    pub fn grant_emergency_override(
        &mut self,
        domain: &str,
        website_id: Option<i64>,
        now: DateTime<Utc>,
    ) -> InterventionStatusEntry {
        let expires_at = now + Duration::minutes(i64::from(self.settings.override_duration_minutes));
        let expires_str = expires_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let reason = format!(
            "Emergency override active for {} minutes.",
            self.settings.override_duration_minutes
        );

        let resolved_id = website_id.or_else(|| self.domains.get(domain).and_then(|s| s.website_id));
        self.domains.insert(
            domain.to_string(),
            DomainInterventionState {
                website_id: resolved_id,
                stage: InterventionStage::Normal,
                grace_started_at: None,
                override_until: Some(expires_at),
                reason: reason.clone(),
                action_taken: "none".to_string(),
            },
        );

        InterventionStatusEntry {
            domain: domain.to_string(),
            stage: InterventionStage::Normal,
            action_taken: "none".to_string(),
            grace_remaining_seconds: None,
            override_expires_at: Some(expires_str),
            reason,
        }
    }

    /// Restores website access when a break completes (returns restored `(website_id, domain)`).
    pub fn on_break_completed(&mut self) -> Vec<(Option<i64>, String)> {
        let enforced: Vec<(Option<i64>, String)> = self
            .domains
            .iter()
            .filter_map(|(domain, state)| {
                if state.stage == InterventionStage::Enforcement
                    || state.stage == InterventionStage::Grace
                {
                    Some((state.website_id, domain.clone()))
                } else {
                    None
                }
            })
            .collect();

        for (_, domain) in &enforced {
            self.domains.remove(domain);
        }
        enforced
    }

    /// Clears a single domain intervention entry.
    pub fn clear_domain(&mut self, domain: &str) -> bool {
        self.domains.remove(domain).is_some()
    }

    /// Lists active interventions (approaching, grace, enforcement, or active override).
    pub fn list_active(&self, now: DateTime<Utc>) -> Vec<InterventionStatusEntry> {
        let grace_total = i64::from(self.settings.grace_period_seconds);
        let mut items: Vec<InterventionStatusEntry> = self
            .domains
            .iter()
            .filter_map(|(domain, state)| {
                let override_active = state.override_until.is_some_and(|u| now < u);
                if state.stage == InterventionStage::Normal && !override_active {
                    return None;
                }
                let grace_remaining = if state.stage == InterventionStage::Grace {
                    state
                        .grace_started_at
                        .map(|started| (grace_total - (now - started).num_seconds()).max(0))
                } else {
                    None
                };
                let override_expires_at = state
                    .override_until
                    .filter(|u| now < *u)
                    .map(|u| u.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));

                Some(InterventionStatusEntry {
                    domain: domain.clone(),
                    stage: state.stage,
                    action_taken: state.action_taken.clone(),
                    grace_remaining_seconds: grace_remaining,
                    override_expires_at,
                    reason: state.reason.clone(),
                })
            })
            .collect();

        items.sort_by(|a, b| a.domain.cmp(&b.domain));
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progresses_from_approaching_to_grace_to_enforcement_and_restores_on_break() {
        let settings = InterventionSettings {
            approaching_threshold_percent: 80,
            grace_period_seconds: 30,
            close_tab_enabled: false,
            require_break_to_restore: true,
            override_duration_minutes: 10,
            notifications_enabled: false,
        };
        let mut mgr = InterventionManager::new(settings);
        let t0 = Utc::now();

        // Normal (50 / 100s)
        assert!(mgr
            .evaluate_website(1, "youtube.com", 50, Some(100), false, t0)
            .is_none());

        // Approaching (80 / 100s)
        let t_app = mgr
            .evaluate_website(1, "youtube.com", 80, Some(100), false, t0)
            .expect("approaching transition");
        assert_eq!(t_app.stage, InterventionStage::Approaching);
        assert_eq!(t_app.character_state, CharacterState::Concerned);

        // Limit reached -> Grace period starts
        let t_grace = mgr
            .evaluate_website(
                1,
                "youtube.com",
                100,
                Some(100),
                false,
                t0 + Duration::seconds(10),
            )
            .expect("grace transition");
        assert_eq!(t_grace.stage, InterventionStage::Grace);
        assert!(t_grace.send_extension_command);

        // Grace expires after 30s -> Enforcement (block_page by default)
        let expired = mgr.tick_grace_expirations(t0 + Duration::seconds(41));
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].stage, InterventionStage::Enforcement);
        assert_eq!(expired[0].action_taken, "block_page");
        assert!(mgr.is_enforced("youtube.com", t0 + Duration::seconds(41)));

        // Emergency override temporarily lifts enforcement
        let override_entry =
            mgr.grant_emergency_override("youtube.com", Some(1), t0 + Duration::seconds(42));
        assert!(override_entry.override_expires_at.is_some());
        assert!(!mgr.is_enforced("youtube.com", t0 + Duration::seconds(43)));

        // Re-enforce after override and test break restoration
        mgr.clear_domain("youtube.com");
        let _ = mgr.evaluate_website(1, "youtube.com", 110, Some(100), false, t0);
        let _ = mgr.tick_grace_expirations(t0 + Duration::seconds(35));
        let restored = mgr.on_break_completed();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].1, "youtube.com");
        assert!(!mgr.is_enforced("youtube.com", t0 + Duration::seconds(36)));
    }
}
