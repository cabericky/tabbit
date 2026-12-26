PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS applications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app_name TEXT NOT NULL,
    executable_identifier TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL DEFAULT 'neutral' CHECK (category IN ('productive', 'neutral', 'distracting')),
    daily_limit_seconds INTEGER,
    is_enabled INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS websites (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    domain TEXT NOT NULL UNIQUE,
    exception_pattern TEXT,
    category TEXT NOT NULL DEFAULT 'neutral' CHECK (category IN ('productive', 'neutral', 'distracting', 'social_media', 'video_entertainment', 'communication', 'custom')),
    daily_limit_seconds INTEGER,
    is_blocked INTEGER NOT NULL DEFAULT 0 CHECK (is_blocked IN (0, 1)),
    is_enabled INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS activity_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    activity_type TEXT NOT NULL CHECK (activity_type IN ('app', 'website')),
    application_id INTEGER REFERENCES applications(id) ON DELETE SET NULL,
    website_id INTEGER REFERENCES websites(id) ON DELETE SET NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    duration_seconds INTEGER NOT NULL CHECK (duration_seconds >= 0),
    is_idle INTEGER NOT NULL DEFAULT 0 CHECK (is_idle IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_activity_logs_started_at ON activity_logs(started_at);
CREATE INDEX IF NOT EXISTS idx_activity_logs_app_started ON activity_logs(application_id, started_at);
CREATE INDEX IF NOT EXISTS idx_activity_logs_web_started ON activity_logs(website_id, started_at);

CREATE TABLE IF NOT EXISTS focus_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_type TEXT NOT NULL DEFAULT 'focus' CHECK (session_type = 'focus'),
    planned_duration_seconds INTEGER NOT NULL CHECK (planned_duration_seconds > 0),
    started_at TEXT NOT NULL,
    ended_at TEXT,
    duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK (duration_seconds >= 0),
    completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'running' CHECK (status IN ('running', 'paused', 'completed', 'cancelled'))
);

CREATE INDEX IF NOT EXISTS idx_focus_sessions_started_at ON focus_sessions(started_at);

CREATE TABLE IF NOT EXISTS break_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    break_type TEXT NOT NULL CHECK (break_type IN ('short', 'long')),
    focus_session_id INTEGER REFERENCES focus_sessions(id) ON DELETE SET NULL,
    planned_duration_seconds INTEGER NOT NULL CHECK (planned_duration_seconds > 0),
    started_at TEXT NOT NULL,
    ended_at TEXT,
    duration_seconds INTEGER NOT NULL DEFAULT 0 CHECK (duration_seconds >= 0),
    completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_break_sessions_started_at ON break_sessions(started_at);

CREATE TABLE IF NOT EXISTS intervention_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_type TEXT NOT NULL CHECK (target_type IN ('app', 'website')),
    website_id INTEGER REFERENCES websites(id) ON DELETE SET NULL,
    application_id INTEGER REFERENCES applications(id) ON DELETE SET NULL,
    stage TEXT NOT NULL CHECK (stage IN ('normal', 'approaching', 'limit_reached', 'grace', 'enforcement', 'break_completed')),
    action_taken TEXT NOT NULL,
    overridden INTEGER NOT NULL DEFAULT 0 CHECK (overridden IN (0, 1)),
    occurred_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_intervention_events_occurred_at ON intervention_events(occurred_at);

CREATE TABLE IF NOT EXISTS app_settings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    setting_key TEXT NOT NULL UNIQUE,
    setting_value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS character_data (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    character_name TEXT NOT NULL DEFAULT 'Tabbit',
    character_type TEXT NOT NULL DEFAULT 'default',
    character_experience INTEGER NOT NULL DEFAULT 0 CHECK (character_experience >= 0),
    character_level INTEGER NOT NULL DEFAULT 1 CHECK (character_level >= 1),
    character_state TEXT NOT NULL DEFAULT 'IDLE',
    customization_data TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

INSERT OR IGNORE INTO users (id, username) VALUES (1, 'Local User');
INSERT OR IGNORE INTO character_data (id, character_name, character_type, character_experience, character_level, character_state, customization_data)
VALUES (1, 'Tabbit', 'default', 0, 1, 'IDLE', '{}');
