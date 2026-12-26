use std::collections::BTreeSet;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyTrendPoint {
    pub date: String,
    pub app_seconds: i64,
    pub website_seconds: i64,
    pub distracting_seconds: i64,
    pub focus_minutes: i64,
    pub breaks_completed: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageBreakdownItem {
    pub name: String,
    pub identifier: String,
    pub category: String,
    pub total_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FocusStreakSummary {
    pub current_streak_days: i64,
    pub longest_streak_days: i64,
    pub total_focus_minutes: i64,
    pub total_completed_focus: i64,
    pub total_completed_breaks: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AchievementItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub unlocked: bool,
    pub progress: i64,
    pub target: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsOverview {
    pub period_days: i64,
    pub daily_screen_time_seconds: i64,
    pub weekly_screen_time_seconds: i64,
    pub daily_distracting_seconds: i64,
    pub weekly_distracting_seconds: i64,
    pub daily_trends: Vec<DailyTrendPoint>,
    pub top_applications: Vec<UsageBreakdownItem>,
    pub top_distracting_websites: Vec<UsageBreakdownItem>,
    pub streaks: FocusStreakSummary,
    pub achievements: Vec<AchievementItem>,
}

/// Computes current and longest consecutive focus day streaks from UTC date strings (`YYYY-MM-DD`).
pub fn compute_streak_days(completed_dates: &[String], today: NaiveDate) -> (i64, i64) {
    let unique: BTreeSet<NaiveDate> = completed_dates
        .iter()
        .filter_map(|raw| NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok())
        .collect();

    if unique.is_empty() {
        return (0, 0);
    }

    let mut longest = 0_i64;
    let mut run = 0_i64;
    let mut prev: Option<NaiveDate> = None;
    for day in &unique {
        if prev.is_some_and(|p| *day == p + Duration::days(1)) {
            run += 1;
        } else {
            run = 1;
        }
        if run > longest {
            longest = run;
        }
        prev = Some(*day);
    }

    let mut current = 0_i64;
    let mut cursor = if unique.contains(&today) {
        Some(today)
    } else if unique.contains(&(today - Duration::days(1))) {
        Some(today - Duration::days(1))
    } else {
        None
    };

    while let Some(day) = cursor {
        if unique.contains(&day) {
            current += 1;
            cursor = Some(day - Duration::days(1));
        } else {
            break;
        }
    }

    (current, longest)
}

/// Builds gamification achievement progress from real SQLite statistics.
pub fn compute_achievements(
    streaks: &FocusStreakSummary,
    character_level: i64,
) -> Vec<AchievementItem> {
    let specs = [
        (
            "first_focus",
            "First Focus",
            "Complete your very first focus session.",
            streaks.total_completed_focus,
            1_i64,
        ),
        (
            "break_taker",
            "Mindful Rest",
            "Complete a scheduled break session.",
            streaks.total_completed_breaks,
            1_i64,
        ),
        (
            "focus_hour",
            "Deep Work Hour",
            "Accumulate 60 minutes of completed focus time.",
            streaks.total_focus_minutes,
            60_i64,
        ),
        (
            "streak_3",
            "Three-Day Rhythm",
            "Maintain a 3-day focus streak.",
            streaks.longest_streak_days,
            3_i64,
        ),
        (
            "streak_7",
            "Weekly Habit",
            "Maintain a 7-day focus streak.",
            streaks.longest_streak_days,
            7_i64,
        ),
        (
            "level_5",
            "Trusted Companion",
            "Reach Companion Level 5 through healthy focus habits.",
            character_level,
            5_i64,
        ),
    ];

    specs
        .into_iter()
        .map(|(id, title, description, raw_progress, target)| {
            let progress = raw_progress.clamp(0, target);
            AchievementItem {
                id: id.to_string(),
                title: title.to_string(),
                description: description.to_string(),
                unlocked: raw_progress >= target,
                progress,
                target,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_current_and_longest_focus_streaks() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let dates = vec![
            "2026-12-20".to_string(),
            "2026-12-21".to_string(),
            "2026-12-22".to_string(),
            "2026-12-23".to_string(),
            "2026-12-25".to_string(),
            "2026-12-26".to_string(),
        ];
        let (current, longest) = compute_streak_days(&dates, today);
        assert_eq!(current, 2);
        assert_eq!(longest, 4);
    }

    #[test]
    fn computes_achievements_from_milestones() {
        let streaks = FocusStreakSummary {
            current_streak_days: 3,
            longest_streak_days: 3,
            total_focus_minutes: 75,
            total_completed_focus: 3,
            total_completed_breaks: 2,
        };
        let items = compute_achievements(&streaks, 2);
        assert!(items.iter().find(|a| a.id == "first_focus").unwrap().unlocked);
        assert!(items.iter().find(|a| a.id == "break_taker").unwrap().unlocked);
        assert!(items.iter().find(|a| a.id == "focus_hour").unwrap().unlocked);
        assert!(items.iter().find(|a| a.id == "streak_3").unwrap().unlocked);
        assert!(!items.iter().find(|a| a.id == "streak_7").unwrap().unlocked);
        assert!(!items.iter().find(|a| a.id == "level_5").unwrap().unlocked);
    }
}
