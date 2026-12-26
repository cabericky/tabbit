# Architecture

Tabbit separates UI presentation, OS/native monitoring, local persistence, and browser event capture:

1. **React Frontend (`apps/desktop/src`)**:
   - `main` window (`index.html`): Dashboard, Character customization, Focus/Break views, Analytics, Settings.
   - `companion` window (`companion.html`): Transparent, frameless, always-on-top floating window rendering the PixiJS sprite-sheet animation (`assets/sprites/tabbit-sheet.{png,json}`) and speech bubbles independently of the dashboard.
   - Communicates with Rust strictly through typed Tauri IPC commands and broadcast events (`character:state-changed`, `character:settings-changed`).
2. **Rust Backend (`apps/desktop/src-tauri/src`)**: Single source of truth for productivity rules, `CharacterStateManager`, system tray lifecycle, OS foreground detection (`activity_monitor/{windows,macos}.rs` + `UsageTracker` batched persistence), `FocusBreakManager` (1s Pomodoro timer loop, break scheduling, XP awards, native OS notifications in `notifications/mod.rs`), `InterventionManager` (progressive `normal -> approaching -> grace -> enforcement -> break_completed` policy engine, opt-in tab close, emergency overrides, and `intervention_events` audit log), `analytics/mod.rs` (daily/weekly trends, top app/website breakdowns, focus streaks, and milestone achievements), browser extension IPC (`browser/mod.rs`), and SQLite persistence.
3. **Browser Extension + Native Messaging (`extensions/` + `binaries/native-messaging-host`)**: Captures active tab/domain/idle events and enforces configured website interventions, communicating with the Rust backend over Native Messaging stdio → local IPC (Named Pipe on Windows, Unix Domain Socket on macOS).
4. **SQLite (`sqlx`)**: Local-first persistent storage with sequential SQL migrations and UTC timestamps.
