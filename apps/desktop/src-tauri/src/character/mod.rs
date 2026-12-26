use std::str::FromStr;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

/// Canonical animation states rendered by the PixiJS companion window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CharacterState {
    Idle,
    Walking,
    Happy,
    Concerned,
    Warning,
    Running,
    Break,
    Sleeping,
    Celebrating,
}

impl CharacterState {
    /// Returns the uppercase string representation stored in SQLite and JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Walking => "WALKING",
            Self::Happy => "HAPPY",
            Self::Concerned => "CONCERNED",
            Self::Warning => "WARNING",
            Self::Running => "RUNNING",
            Self::Break => "BREAK",
            Self::Sleeping => "SLEEPING",
            Self::Celebrating => "CELEBRATING",
        }
    }

    /// Returns a friendly default speech bubble prompt for reactive states.
    pub fn default_message(self) -> Option<&'static str> {
        match self {
            Self::Idle => None,
            Self::Walking => None,
            Self::Happy => Some("You're making great progress!"),
            Self::Concerned => Some("You've been scrolling for a while!"),
            Self::Warning => Some("Maybe it's time for a break?"),
            Self::Running => Some("Let's get back to work!"),
            Self::Break => Some("Time to rest!"),
            Self::Sleeping => Some("Zzz..."),
            Self::Celebrating => Some("You did great today!"),
        }
    }
}

impl FromStr for CharacterState {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "IDLE" => Ok(Self::Idle),
            "WALKING" => Ok(Self::Walking),
            "HAPPY" => Ok(Self::Happy),
            "CONCERNED" => Ok(Self::Concerned),
            "WARNING" => Ok(Self::Warning),
            "RUNNING" => Ok(Self::Running),
            "BREAK" => Ok(Self::Break),
            "SLEEPING" => Ok(Self::Sleeping),
            "CELEBRATING" => Ok(Self::Celebrating),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterCustomization {
    pub accent_color: String,
}

impl Default for CharacterCustomization {
    fn default() -> Self {
        Self {
            accent_color: "#38a885".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSnapshot {
    pub name: String,
    pub character_type: String,
    pub state: CharacterState,
    pub experience: i64,
    pub level: i64,
    pub message: Option<String>,
    pub customization: CharacterCustomization,
}

impl Default for CharacterSnapshot {
    fn default() -> Self {
        Self {
            name: "Tabbit".to_string(),
            character_type: "classic".to_string(),
            state: CharacterState::Idle,
            experience: 0,
            level: 1,
            message: Some("Ready to help you focus today!".to_string()),
            customization: CharacterCustomization::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompanionSettings {
    pub visible: bool,
    pub always_on_top: bool,
    pub position_x: Option<i32>,
    pub position_y: Option<i32>,
    pub animation_speed: f64,
}

impl Default for CompanionSettings {
    fn default() -> Self {
        Self {
            visible: true,
            always_on_top: true,
            position_x: None,
            position_y: None,
            animation_speed: 1.0,
        }
    }
}

impl CompanionSettings {
    /// Clamps animation speed into a safe range for PixiJS sprite playback.
    pub fn sanitized(mut self) -> Self {
        if !self.animation_speed.is_finite() {
            self.animation_speed = 1.0;
        }
        self.animation_speed = self.animation_speed.clamp(0.25, 2.5);
        self
    }
}

/// Centralized in-memory state authority for the pixel companion.
pub struct CharacterStateManager {
    snapshot: RwLock<CharacterSnapshot>,
    settings: RwLock<CompanionSettings>,
}

impl CharacterStateManager {
    pub fn new(snapshot: CharacterSnapshot, settings: CompanionSettings) -> Self {
        Self {
            snapshot: RwLock::new(snapshot),
            settings: RwLock::new(settings.sanitized()),
        }
    }

    pub fn snapshot(&self) -> CharacterSnapshot {
        self.snapshot
            .read()
            .expect("character snapshot lock poisoned")
            .clone()
    }

    pub fn settings(&self) -> CompanionSettings {
        self.settings
            .read()
            .expect("companion settings lock poisoned")
            .clone()
    }

    /// Updates the active animation state and optional speech bubble text.
    pub fn set_state(&self, state: CharacterState, message: Option<String>) -> CharacterSnapshot {
        let mut guard = self
            .snapshot
            .write()
            .expect("character snapshot lock poisoned");
        guard.state = state;
        guard.message = message
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .or_else(|| state.default_message().map(str::to_string));
        guard.clone()
    }

    /// Renames the companion character after validating the name.
    pub fn rename(&self, name: &str) -> Result<CharacterSnapshot, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Character name cannot be empty".to_string());
        }
        if trimmed.chars().count() > 32 {
            return Err("Character name must be 32 characters or fewer".to_string());
        }

        let mut guard = self
            .snapshot
            .write()
            .expect("character snapshot lock poisoned");
        guard.name = trimmed.to_string();
        Ok(guard.clone())
    }

    /// Updates the selected character variant/palette and customization metadata.
    pub fn update_customization(
        &self,
        character_type: &str,
        customization: CharacterCustomization,
    ) -> Result<CharacterSnapshot, String> {
        if !matches!(
            character_type,
            "classic" | "mint" | "sunset" | "midnight"
        ) {
            return Err(format!("Unsupported character type: {character_type}"));
        }

        let mut guard = self
            .snapshot
            .write()
            .expect("character snapshot lock poisoned");
        guard.character_type = character_type.to_string();
        guard.customization = customization;
        Ok(guard.clone())
    }

    /// Awards experience points and updates level (`100 XP` per level).
    pub fn award_experience(&self, xp: i64) -> CharacterSnapshot {
        let mut guard = self
            .snapshot
            .write()
            .expect("character snapshot lock poisoned");
        if xp > 0 {
            guard.experience += xp;
            guard.level = 1 + (guard.experience / 100);
        }
        guard.clone()
    }

    pub fn update_settings(&self, next: CompanionSettings) -> CompanionSettings {
        let clean = next.sanitized();
        let mut guard = self
            .settings
            .write()
            .expect("companion settings lock poisoned");
        *guard = clean.clone();
        clean
    }

    pub fn set_position(&self, x: i32, y: i32) -> CompanionSettings {
        let mut guard = self
            .settings
            .write()
            .expect("companion settings lock poisoned");
        guard.position_x = Some(x);
        guard.position_y = Some(y);
        guard.clone()
    }

    pub fn toggle_visibility(&self) -> CompanionSettings {
        let mut guard = self
            .settings
            .write()
            .expect("companion settings lock poisoned");
        guard.visible = !guard.visible;
        guard.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_state_and_clamps_animation_speed() {
        let manager = CharacterStateManager::new(
            CharacterSnapshot::default(),
            CompanionSettings {
                animation_speed: 9.0,
                ..CompanionSettings::default()
            },
        );

        assert_eq!(manager.settings().animation_speed, 2.5);

        let updated = manager.set_state(CharacterState::Warning, None);
        assert_eq!(updated.state, CharacterState::Warning);
        assert_eq!(
            updated.message.as_deref(),
            Some("Maybe it's time for a break?")
        );

        let custom = manager.set_state(
            CharacterState::Happy,
            Some("  Nice focus streak!  ".to_string()),
        );
        assert_eq!(custom.message.as_deref(), Some("Nice focus streak!"));
    }

    #[test]
    fn validates_character_rename_and_customization() {
        let manager =
            CharacterStateManager::new(CharacterSnapshot::default(), CompanionSettings::default());
        assert!(manager.rename("   ").is_err());
        let renamed = manager.rename("Pixel").expect("valid name");
        assert_eq!(renamed.name, "Pixel");

        assert!(manager
            .update_customization("invalid", CharacterCustomization::default())
            .is_err());
        let customized = manager
            .update_customization(
                "mint",
                CharacterCustomization {
                    accent_color: "#43b897".to_string(),
                },
            )
            .expect("valid character type");
        assert_eq!(customized.character_type, "mint");

        let leveled = manager.award_experience(250);
        assert_eq!(leveled.experience, 250);
        assert_eq!(leveled.level, 3);
    }
}
