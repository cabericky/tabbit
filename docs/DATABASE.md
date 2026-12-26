# Database

Tabbit uses local **SQLite** via `sqlx` (`PRAGMA foreign_keys = ON`, `PRAGMA journal_mode = WAL`). All timestamps are stored in UTC ISO-8601 format.

## Initial Schema (`0001_initial.sql`)

- `users`: Local user profile.
- `applications`: Monitored desktop applications, category (`productive | neutral | distracting`), and daily limits.
- `websites`: Tracked domains, exception patterns, categories, daily limits, and block state.
- `activity_logs`: Foreground usage durations for apps and websites with idle flags and time-range indexes.
- `focus_sessions`: Pomodoro/focus session records.
- `break_sessions`: Short/long break records linked optionally to focus sessions.
- `intervention_events`: Progressive intervention & override audit log.
- `app_settings`: Key-value application configuration.
- `character_data`: Companion name, type, XP, level, state, and JSON customization.
