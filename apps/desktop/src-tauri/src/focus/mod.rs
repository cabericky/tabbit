use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::breaks::{
    next_break_type, BreakType, DEFAULT_LONG_BREAK_INTERVAL, DEFAULT_LONG_BREAK_MINUTES,
    DEFAULT_SHORT_BREAK_MINUTES,
};

pub const DEFAULT_FOCUS_MINUTES: u32 = 25;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FocusSettings {
    pub focus_duration_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub long_break_interval: u32,
    pub auto_start_breaks: bool,
    pub mandatory_breaks: bool,
}

impl Default for FocusSettings {
    fn default() -> Self {
        Self {
            focus_duration_minutes: DEFAULT_FOCUS_MINUTES,
            short_break_minutes: DEFAULT_SHORT_BREAK_MINUTES,
            long_break_minutes: DEFAULT_LONG_BREAK_MINUTES,
            long_break_interval: DEFAULT_LONG_BREAK_INTERVAL,
            auto_start_breaks: false,
            mandatory_breaks: false,
        }
    }
}

impl FocusSettings {
    pub fn sanitized(mut self) -> Self {
        self.focus_duration_minutes = self.focus_duration_minutes.clamp(1, 180);
        self.short_break_minutes = self.short_break_minutes.clamp(1, 60);
        self.long_break_minutes = self.long_break_minutes.clamp(1, 120);
        self.long_break_interval = self.long_break_interval.clamp(1, 12);
        self
    }

    pub fn break_duration_minutes(&self, break_type: BreakType) -> u32 {
        match break_type {
            BreakType::Short => self.short_break_minutes,
            BreakType::Long => self.long_break_minutes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerMode {
    Idle,
    Focus,
    ShortBreak,
    LongBreak,
}

impl TimerMode {
    pub fn is_break(self) -> bool {
        matches!(self, Self::ShortBreak | Self::LongBreak)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerRunStatus {
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusTimerSnapshot {
    pub mode: TimerMode,
    pub status: TimerRunStatus,
    pub active_session_id: Option<i64>,
    pub active_focus_session_id: Option<i64>,
    pub planned_seconds: u32,
    pub remaining_seconds: u32,
    pub elapsed_seconds: u32,
    pub completed_focus_in_cycle: u32,
    pub mandatory_break_active: bool,
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSessionRecord {
    pub id: i64,
    pub planned_duration_seconds: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_seconds: i64,
    pub completed: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakSessionRecord {
    pub id: i64,
    pub break_type: String,
    pub focus_session_id: Option<i64>,
    pub planned_duration_seconds: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_seconds: i64,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusHistory {
    pub focus_sessions: Vec<FocusSessionRecord>,
    pub break_sessions: Vec<BreakSessionRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerTickOutcome {
    Unchanged,
    Ticked,
    FocusCompleted {
        session_id: Option<i64>,
        elapsed_seconds: u32,
        next_break: Option<BreakType>,
    },
    BreakCompleted {
        session_id: Option<i64>,
        break_type: BreakType,
        elapsed_seconds: u32,
    },
}

/// Centralized focus & break timer state machine managed by the Rust backend.
pub struct FocusBreakManager {
    settings: FocusSettings,
    mode: TimerMode,
    status: TimerRunStatus,
    active_session_id: Option<i64>,
    active_focus_session_id: Option<i64>,
    planned_seconds: u32,
    remaining_seconds: u32,
    elapsed_seconds: u32,
    completed_focus_in_cycle: u32,
    started_at: Option<String>,
}

impl FocusBreakManager {
    pub fn new(settings: FocusSettings) -> Self {
        let clean = settings.sanitized();
        let default_secs = clean.focus_duration_minutes * 60;
        Self {
            settings: clean,
            mode: TimerMode::Idle,
            status: TimerRunStatus::Idle,
            active_session_id: None,
            active_focus_session_id: None,
            planned_seconds: default_secs,
            remaining_seconds: default_secs,
            elapsed_seconds: 0,
            completed_focus_in_cycle: 0,
            started_at: None,
        }
    }

    pub fn settings(&self) -> FocusSettings {
        self.settings.clone()
    }

    pub fn update_settings(&mut self, next: FocusSettings) -> FocusSettings {
        let clean = next.sanitized();
        self.settings = clean.clone();
        if self.mode == TimerMode::Idle {
            let secs = clean.focus_duration_minutes * 60;
            self.planned_seconds = secs;
            self.remaining_seconds = secs;
            self.elapsed_seconds = 0;
        }
        clean
    }

    pub fn snapshot(&self) -> FocusTimerSnapshot {
        FocusTimerSnapshot {
            mode: self.mode,
            status: self.status,
            active_session_id: self.active_session_id,
            active_focus_session_id: self.active_focus_session_id,
            planned_seconds: self.planned_seconds,
            remaining_seconds: self.remaining_seconds,
            elapsed_seconds: self.elapsed_seconds,
            completed_focus_in_cycle: self.completed_focus_in_cycle,
            mandatory_break_active: self.mode.is_break() && self.settings.mandatory_breaks,
            started_at: self.started_at.clone(),
        }
    }

    pub fn start_focus(
        &mut self,
        session_id: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<FocusTimerSnapshot, String> {
        if self.mode.is_break() && self.settings.mandatory_breaks {
            return Err("Mandatory break is in progress. Please finish your break first.".to_string());
        }
        if self.mode != TimerMode::Idle {
            return Err("A focus or break session is already active.".to_string());
        }
        let secs = self.settings.focus_duration_minutes * 60;
        self.mode = TimerMode::Focus;
        self.status = TimerRunStatus::Running;
        self.active_session_id = session_id;
        self.active_focus_session_id = session_id;
        self.planned_seconds = secs;
        self.remaining_seconds = secs;
        self.elapsed_seconds = 0;
        self.started_at = Some(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        Ok(self.snapshot())
    }

    pub fn start_break(
        &mut self,
        break_type: BreakType,
        session_id: Option<i64>,
        focus_session_id: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<FocusTimerSnapshot, String> {
        if self.mode == TimerMode::Focus {
            return Err("Finish or end the active focus session before starting a break.".to_string());
        }
        if self.mode.is_break() {
            return Err("A break is already running.".to_string());
        }
        let secs = self.settings.break_duration_minutes(break_type) * 60;
        self.mode = match break_type {
            BreakType::Short => TimerMode::ShortBreak,
            BreakType::Long => TimerMode::LongBreak,
        };
        self.status = TimerRunStatus::Running;
        self.active_session_id = session_id;
        self.active_focus_session_id = focus_session_id;
        self.planned_seconds = secs;
        self.remaining_seconds = secs;
        self.elapsed_seconds = 0;
        self.started_at = Some(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        Ok(self.snapshot())
    }

    pub fn set_active_session_id(&mut self, id: i64) {
        self.active_session_id = Some(id);
        if self.mode == TimerMode::Focus {
            self.active_focus_session_id = Some(id);
        }
    }

    pub fn pause(&mut self) -> Result<FocusTimerSnapshot, String> {
        if self.mode == TimerMode::Idle {
            return Err("No active session to pause.".to_string());
        }
        if self.mode.is_break() && self.settings.mandatory_breaks {
            return Err("Mandatory breaks cannot be paused.".to_string());
        }
        self.status = TimerRunStatus::Paused;
        Ok(self.snapshot())
    }

    pub fn resume(&mut self) -> Result<FocusTimerSnapshot, String> {
        if self.mode == TimerMode::Idle || self.status != TimerRunStatus::Paused {
            return Err("No paused session to resume.".to_string());
        }
        self.status = TimerRunStatus::Running;
        Ok(self.snapshot())
    }

    /// Ends or skips the active session early, returning `(previous_mode, session_id, elapsed)`.
    pub fn end_early(&mut self, force_skip_break: bool) -> Result<(TimerMode, Option<i64>, u32), String> {
        if self.mode == TimerMode::Idle {
            return Err("No active session to end.".to_string());
        }
        if self.mode.is_break() && self.settings.mandatory_breaks && !force_skip_break {
            return Err("Mandatory breaks cannot be skipped early.".to_string());
        }
        let prev_mode = self.mode;
        let prev_id = self.active_session_id;
        let elapsed = self.elapsed_seconds;
        self.reset_to_idle();
        Ok((prev_mode, prev_id, elapsed))
    }

    pub fn tick_one_second(&mut self) -> TimerTickOutcome {
        if self.status != TimerRunStatus::Running || self.mode == TimerMode::Idle {
            return TimerTickOutcome::Unchanged;
        }

        self.elapsed_seconds += 1;
        if self.remaining_seconds > 1 {
            self.remaining_seconds -= 1;
            return TimerTickOutcome::Ticked;
        }

        self.remaining_seconds = 0;
        let finished_mode = self.mode;
        let finished_id = self.active_session_id;
        let elapsed = self.elapsed_seconds;

        match finished_mode {
            TimerMode::Focus => {
                self.completed_focus_in_cycle += 1;
                let next_break = if self.settings.auto_start_breaks {
                    Some(next_break_type(
                        self.completed_focus_in_cycle,
                        self.settings.long_break_interval,
                    ))
                } else {
                    None
                };
                self.reset_to_idle();
                TimerTickOutcome::FocusCompleted {
                    session_id: finished_id,
                    elapsed_seconds: elapsed,
                    next_break,
                }
            }
            TimerMode::ShortBreak | TimerMode::LongBreak => {
                let break_type = if finished_mode == TimerMode::LongBreak {
                    BreakType::Long
                } else {
                    BreakType::Short
                };
                if break_type == BreakType::Long {
                    self.completed_focus_in_cycle = 0;
                }
                self.reset_to_idle();
                TimerTickOutcome::BreakCompleted {
                    session_id: finished_id,
                    break_type,
                    elapsed_seconds: elapsed,
                }
            }
            TimerMode::Idle => TimerTickOutcome::Unchanged,
        }
    }

    pub fn suggested_next_break(&self) -> BreakType {
        next_break_type(
            self.completed_focus_in_cycle,
            self.settings.long_break_interval,
        )
    }

    fn reset_to_idle(&mut self) {
        let secs = self.settings.focus_duration_minutes * 60;
        self.mode = TimerMode::Idle;
        self.status = TimerRunStatus::Idle;
        self.active_session_id = None;
        self.active_focus_session_id = None;
        self.planned_seconds = secs;
        self.remaining_seconds = secs;
        self.elapsed_seconds = 0;
        self.started_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manages_focus_pause_resume_completion_and_mandatory_breaks() {
        let settings = FocusSettings {
            focus_duration_minutes: 1,
            short_break_minutes: 1,
            long_break_minutes: 2,
            long_break_interval: 2,
            auto_start_breaks: true,
            mandatory_breaks: true,
        };
        let mut mgr = FocusBreakManager::new(settings);
        let now = Utc::now();

        let snap = mgr.start_focus(Some(10), now).expect("start focus");
        assert_eq!(snap.mode, TimerMode::Focus);
        assert_eq!(snap.remaining_seconds, 60);

        let paused = mgr.pause().expect("pause");
        assert_eq!(paused.status, TimerRunStatus::Paused);
        assert_eq!(mgr.tick_one_second(), TimerTickOutcome::Unchanged);

        mgr.resume().expect("resume");
        for _ in 0..59 {
            assert_eq!(mgr.tick_one_second(), TimerTickOutcome::Ticked);
        }
        assert_eq!(
            mgr.tick_one_second(),
            TimerTickOutcome::FocusCompleted {
                session_id: Some(10),
                elapsed_seconds: 60,
                next_break: Some(BreakType::Short),
            }
        );

        let break_snap = mgr
            .start_break(BreakType::Short, Some(11), Some(10), now)
            .expect("start short break");
        assert!(break_snap.mandatory_break_active);
        assert!(mgr.end_early(false).is_err());

        for _ in 0..59 {
            assert_eq!(mgr.tick_one_second(), TimerTickOutcome::Ticked);
        }
        assert_eq!(
            mgr.tick_one_second(),
            TimerTickOutcome::BreakCompleted {
                session_id: Some(11),
                break_type: BreakType::Short,
                elapsed_seconds: 60,
            }
        );
    }
}
