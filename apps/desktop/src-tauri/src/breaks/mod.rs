use serde::{Deserialize, Serialize};

pub const DEFAULT_SHORT_BREAK_MINUTES: u32 = 5;
pub const DEFAULT_LONG_BREAK_MINUTES: u32 = 15;
pub const DEFAULT_LONG_BREAK_INTERVAL: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakType {
    Short,
    Long,
}

impl BreakType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Long => "long",
        }
    }

    pub fn reminder_title(self) -> &'static str {
        match self {
            Self::Short => "Short Break Started",
            Self::Long => "Long Break Started",
        }
    }

    pub fn reminder_body(self, duration_minutes: u32) -> String {
        match self {
            Self::Short => format!("Nice focus! Take a {duration_minutes}-minute short break."),
            Self::Long => format!("Great streak! Enjoy a {duration_minutes}-minute long break."),
        }
    }
}

/// Determines whether the next scheduled break should be short or long.
pub fn next_break_type(completed_focus_in_cycle: u32, long_break_interval: u32) -> BreakType {
    let interval = long_break_interval.max(1);
    if completed_focus_in_cycle > 0 && completed_focus_in_cycle.is_multiple_of(interval) {
        BreakType::Long
    } else {
        BreakType::Short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_short_and_long_breaks_by_cycle_interval() {
        assert_eq!(next_break_type(1, 4), BreakType::Short);
        assert_eq!(next_break_type(2, 4), BreakType::Short);
        assert_eq!(next_break_type(3, 4), BreakType::Short);
        assert_eq!(next_break_type(4, 4), BreakType::Long);
        assert_eq!(next_break_type(8, 4), BreakType::Long);
    }
}
