TABBIT
Development Guide & Project Specification

Project Name: Tabbit
Project Type: Cross-platform desktop productivity application
Target Platforms: Windows and macOS
Primary Purpose: Prevent procrastination, encourage healthy screen-time habits, and help users maintain focus through a gamified pixel-art desktop companion.

1. Instructions to the Development

You are an expert software engineer responsible for designing and developing Tabbit, a cross-platform desktop application.

Your responsibility is to build a fully functional, maintainable, secure, and visually polished desktop application.

You must follow the architecture, technology stack, requirements, and development guidelines outlined in this document.

General development instructions
Follow the specified technology stack unless a technical limitation requires an alternative.
Prioritize functionality, maintainability, performance, and cross-platform compatibility.
Do not implement placeholder functionality and represent it as completed functionality.
Do not hardcode application data that should come from the database or operating system.
Keep the frontend, backend, database, and browser extension properly separated.
Use modular and reusable components.
Implement error handling and logging.
Test functionality before considering a feature complete.
Ask for clarification when a requirement is ambiguous and making an assumption could significantly affect the architecture.
Maintain documentation as the project evolves.

Important: Develop the application incrementally. Do not attempt to implement every feature simultaneously.

Before implementing a feature, understand its dependencies and how it interacts with the existing architecture.

2. Project Overview

Tabbit is a desktop application designed to help users avoid excessive social media consumption and procrastination.

The application operates in the background and monitors users' active applications and browser activity.

Its distinguishing feature is a pixelated companion that appears on the desktop and reacts to the user's digital behavior.

When users spend too much time on distracting websites or applications, the character intervenes by displaying warnings, performing animations, and encouraging users to take breaks.

The application should make productivity feel interactive and enjoyable rather than restrictive.

Core concept

Tabbit consists of four primary systems:

Desktop application monitoring.
Browser activity monitoring.
Pixel companion and animation system.
Focus and break management system.

These systems must communicate with one another through a centralized application backend.

3. Technology Stack

Use the following technologies as the default development stack.

Component	Technology
Desktop framework	Tauri 2
Frontend framework	React
Programming language	TypeScript
Native backend	Rust
Styling	Tailwind CSS
UI components	shadcn/ui
Character rendering	PixiJS
Interface animations	Framer Motion
Local database	SQLite
Database integration	SQLx
Browser extension	TypeScript + WebExtensions
Browser communication	Native Messaging
Version control	Git
Repository hosting	GitHub
Unit testing	Vitest
End-to-end testing	Playwright
Desktop packaging	Tauri Bundler
3.1 Desktop framework: Tauri 2

Tauri 2 will serve as the foundation of the application.

Responsibilities:

Create native desktop application windows.
Manage the application lifecycle.
Display the main dashboard.
Display the floating companion.
Handle system tray functionality.
Manage operating system integrations.
Communicate with the Rust backend.

The application must support Windows and macOS.

3.2 Frontend: React and TypeScript

React and TypeScript will handle the application's interface.

Use React components for:

Dashboard.
Settings.
Usage analytics.
Focus timer.
Break timer.
Application management.
Website management.
Character customization.

Keep UI components modular and reusable.

3.3 Native backend: Rust

Rust will handle functionality requiring native operating system access.

Responsibilities:

Detect active desktop applications.
Monitor foreground windows.
Track application usage duration.
Receive browser activity events.
Process productivity rules.
Manage focus sessions.
Communicate with the database.
Control the floating companion window.
Handle native notifications.
Manage application lifecycle events.
3.4 Character rendering: PixiJS

PixiJS will render the pixelated companion.

Use sprite sheets and animation states rather than creating individual graphics programmatically.

Character animations must be independent of the main dashboard interface.

3.5 Database: SQLite

SQLite will store application data locally.

All monitoring and productivity data should remain on the user's device by default.

Do not introduce cloud synchronization unless explicitly requested.

4. Application Architecture

The application must follow a modular architecture.

text
TABBIT
│
├── Desktop Application
│   │
│   ├── React Frontend
│   │   ├── Dashboard
│   │   ├── Settings
│   │   ├── Analytics
│   │   ├── Focus Timer
│   │   └── Character Interface
│   │
│   ├── Tauri Runtime
│   │   ├── Window Management
│   │   ├── System Tray
│   │   └── Native Notifications
│   │
│   └── Rust Backend
│       ├── Activity Monitor
│       ├── Browser Communication
│       ├── Focus Manager
│       ├── Break Manager
│       ├── Intervention Manager
│       ├── Character State Manager
│       └── Database Manager
│
├── Browser Extension
│   ├── Tab Monitoring
│   ├── Website Classification
│   ├── Usage Tracking
│   ├── Navigation Events
│   └── Native Messaging
│
└── SQLite Database
    ├── Applications
    ├── Websites
    ├── Activity Logs
    ├── Focus Sessions
    ├── Break Sessions
    ├── User Settings
    └── Character Data

Architecture requirements
The Rust backend must be the central authority for productivity rules.
The browser extension must communicate with the desktop application through Native Messaging.
The frontend must receive application state through defined backend interfaces.
The browser extension must not independently implement competing versions of the productivity rules.
The database must persist relevant user settings and activity records.
The application must continue operating when the dashboard window is closed or minimized.
5. Functional Requirements
5.1 Desktop Application Monitoring

The application must detect which desktop application is currently in the foreground.

Examples include:

Google Chrome.
Mozilla Firefox.
Discord.
Steam.
Spotify.
Other installed applications.
Required functionality
Detect the active foreground application.
Identify the application using an appropriate process identifier or executable identifier.
Record when an application becomes active.
Record when an application stops being active.
Calculate the application's active usage duration.
Categorize applications as productive, neutral, or distracting.
Allow users to configure application categories.
Allow users to configure usage limits.
Platform-specific implementation

Windows:

Use appropriate Win32 APIs to identify foreground windows and retrieve relevant process information.

macOS:

Use NSWorkspace and appropriate Core Graphics or Accessibility APIs where necessary.

Request required permissions transparently.

Do not assume that monitoring permissions are automatically granted.

Important behavior

Only count active foreground usage.

An application running in the background must not automatically count as active usage.

The monitoring system should account for idle periods and user inactivity.

5.2 Browser Monitoring

Browser monitoring is a fundamental feature.

Develop a separate browser extension that communicates with the desktop application.

Initial browser support
Google Chrome.
Chromium-based browsers where compatible.
Mozilla Firefox.

Do not assume that all browsers support identical extension APIs or Native Messaging behavior.

Implement and test browser compatibility individually.

Browser extension functionality

The extension must:

Detect the active browser tab.
Detect tab activation changes.
Identify the current website.
Record navigation events.
Track time spent on individual websites.
Detect when a browser becomes inactive.
Communicate activity information to the desktop application.
Support website blocking when the user has enabled it.
Website classification

Users must be able to configure distracting websites.

Example categories:

Category	Examples
Social media	Facebook, Instagram, TikTok
Video entertainment	YouTube, Netflix
Communication	Discord, Reddit
Productive	Google Docs, Notion
Custom	User-defined websites

Provide a customizable website list.

Do not assume that an entire domain is always distracting. Users should be able to configure exceptions.

Privacy requirements
Avoid collecting browsing history unrelated to configured monitoring.
Prefer storing domain information instead of full URLs.
Do not collect page contents.
Do not capture passwords or form inputs.
Explain browser extension permissions to users.
Keep activity information local by default.
5.3 Pixelated Desktop Companion

The pixelated companion is Tabbit's primary distinguishing feature.

It should appear as a floating desktop character.

Requirements
Transparent background.
Always-on-top window when enabled.
Frameless window.
Draggable character.
Configurable screen position.
Low resource consumption.
Independent animation system.
Ability to hide or show the companion.
Character states

Implement the following animation states:

State	Description
IDLE	Character stands or performs an idle animation.
WALKING	Character walks around.
HAPPY	Character celebrates productive behavior.
CONCERNED	Character notices excessive usage.
WARNING	Character warns the user.
RUNNING	Character performs a running animation.
BREAK	Character rests during a break.
SLEEPING	Character sleeps during prolonged inactivity.
CELEBRATING	Character celebrates a completed focus session.
Animation architecture

Create a centralized character state manager.

The character should not independently calculate website usage.

Instead, the backend should communicate the current character state to the rendering layer.

Use PixiJS to render sprite animations.

Support configurable animation speed and character positioning.

Character behavior

Examples:

Normal browsing: Idle animation.
Approaching a usage limit: Concerned animation.
Exceeding a usage limit: Warning animation.
Break period: Resting animation.
Completed focus session: Celebration animation.

The character should provide short messages through a speech bubble.

Example messages:

"You've been scrolling for a while!"
"Maybe it's time for a break?"
"Let's get back to work!"
"You did great today!"
"Time to rest!"
6. Focus and Break Management

Develop a configurable focus and break management system.

Focus functionality

Users should be able to:

Start a focus session.
Pause a session.
Resume a session.
End a session.
Configure focus duration.
Configure break duration.
Enable automatic breaks.
Default configuration

Use these as initial defaults, not mandatory restrictions.

Setting	Default
Focus duration	25 minutes
Short break	5 minutes
Long break	15 minutes
Long break interval	4 focus sessions

Allow users to customize these values.

Break functionality

When a break begins:

Update the character's state.
Display a break reminder.
Start the break timer.
Record the break session.
Notify the user when the break ends.

The user should be able to configure whether the break is mandatory or optional.

7. Intervention and Website Blocking

This is one of the application's most important systems.

The objective is to prevent excessive use of distracting websites without unnecessarily disrupting legitimate work.

Progressive intervention model

Implement the following example intervention sequence:

Stage	Behavior
Normal	Track usage silently.
Approaching limit	Character displays a warning.
Limit reached	Character performs a warning animation.
Grace period	User receives a final reminder.
Enforcement	Configured blocking action is activated.
Break completed	Website access can be restored.

The actual durations must be configurable.

Enforcement mechanisms

Use browser-extension-controlled interventions.

Possible mechanisms:

Display a blocking page.
Temporarily prevent access to configured websites.
Close a distracting tab if the user explicitly enabled that behavior.
Offer a configurable grace period.
Require a break before resuming access.
Important safeguards

Do not:

Forcefully terminate the browser process.
Close unrelated tabs.
Silently discard unsaved work.
Override operating system security settings.
Make blocking impossible to disable or configure.
Implement hidden monitoring.

Any destructive intervention must be explicitly enabled by the user.

Provide an emergency override and a clear explanation of why a website was blocked.

8. Database Design

Use SQLite for persistent local storage.

Create database migrations rather than manually modifying database structures.

Suggested schema:

users
Column	Type
id	INTEGER
username	TEXT
created_at	DATETIME
applications
Column	Type
id	INTEGER
app_name	TEXT
executable_identifier	TEXT
category	TEXT
daily_limit	INTEGER
is_enabled	BOOLEAN
websites
Column	Type
id	INTEGER
domain	TEXT
category	TEXT
daily_limit	INTEGER
is_blocked	BOOLEAN
is_enabled	BOOLEAN
activity_logs
Column	Type
id	INTEGER
activity_type	TEXT
application_id	INTEGER
website_id	INTEGER
started_at	DATETIME
ended_at	DATETIME
duration_seconds	INTEGER
focus_sessions
Column	Type
id	INTEGER
started_at	DATETIME
ended_at	DATETIME
duration_seconds	INTEGER
completed	BOOLEAN
break_sessions
Column	Type
id	INTEGER
started_at	DATETIME
ended_at	DATETIME
duration_seconds	INTEGER
completed	BOOLEAN
app_settings
Column	Type
id	INTEGER
setting_key	TEXT
setting_value	TEXT
character_data
Column	Type
id	INTEGER
character_name	TEXT
character_experience	INTEGER
character_level	INTEGER
character_state	TEXT
customization_data	TEXT
Database requirements
Use appropriate primary keys.
Implement foreign keys.
Use indexes for frequently queried columns.
Use transactions where appropriate.
Store timestamps consistently in UTC.
Handle database migrations.
Handle corrupted or unavailable databases gracefully.

The schema is a starting point. Adjust it when necessary to support correct relationships and data integrity.

9. Application User Interface

Create a polished desktop interface.

Design direction

The visual identity should combine:

Retro pixel-art aesthetics.
Modern desktop application design.
Minimalist layouts.
Dark and light themes.
Soft colors.
Rounded interface elements.
Subtle animations.

The application should not look like an outdated retro game.

Use pixel art primarily for the mascot and selected visual elements.

Main dashboard

The dashboard should contain:

Daily screen-time summary.
Total distracting application usage.
Total distracting website usage.
Remaining daily limits.
Current focus session.
Break status.
Character status.
Usage charts.
Sidebar navigation

Suggested navigation:

Dashboard
Activity
Focus
Websites
Applications
Character
Settings
Activity page

Display:

Application usage.
Website usage.
Daily activity timeline.
Usage categories.
Historical usage statistics.
Settings page

Include:

General settings.
Monitoring permissions.
Application categories.
Website categories.
Usage limits.
Focus configuration.
Break configuration.
Character settings.
Startup behavior.
Privacy controls.
Character page

Allow users to:

Rename their character.
Select available characters.
Customize appearance.
View character experience.
View achievements.
Configure character visibility.
10. Analytics and Gamification

Implement analytics that help users understand their digital habits.

Analytics

Display:

Daily screen time.
Weekly screen time.
Most-used applications.
Most-visited distracting websites.
Focus time.
Completed breaks.
Historical trends.
Gamification

Implement a simple experience system.

Users may earn experience points by:

Completing focus sessions.
Taking scheduled breaks.
Staying within configured usage limits.
Maintaining focus streaks.

Possible future additions:

Character levels.
Unlockable outfits.
Character evolution.
Daily challenges.
Achievements.
Multiple character types.

Gamification must encourage healthy habits rather than punish users for missing goals.

11. Operating System Integration

The application must behave like a native desktop application.

Windows

Support:

Application startup configuration.
System tray.
Foreground application detection.
Native notifications.
Floating windows.
Application packaging.
macOS

Support:

Application startup configuration.
Menu bar integration.
Foreground application detection.
Native notifications.
Floating windows.
Application packaging.
Required privacy permissions.
Cross-platform requirements

Do not assume that Windows and macOS expose identical functionality.

Implement operating-system-specific modules behind shared Rust interfaces.

For example:

text
activity_monitor/
    mod.rs
    windows.rs
    macos.rs


The frontend should not need to know which operating system is being used for standard monitoring functionality.

12. Security and Privacy Requirements

Privacy is a core product requirement.

The application must:

Process activity locally.
Avoid collecting unnecessary browsing information.
Avoid collecting page contents.
Avoid capturing credentials.
Explain all required permissions.
Provide monitoring controls.
Provide data deletion functionality.
Avoid sending user activity to external services.
Validate all browser-extension messages.
Restrict Tauri IPC commands to the minimum required permissions.

Use Tauri's security capabilities and capability-based permissions.

Do not expose unrestricted shell execution or filesystem access to the frontend.

Treat browser-extension messages as untrusted input.

13. Suggested Project Structure

Use a modular monorepo structure.

text
tabbit/
│
├── apps/
│   └── desktop/
│       ├── src/
│       │   ├── components/
│       │   ├── pages/
│       │   ├── hooks/
│       │   ├── services/
│       │   ├── stores/
│       │   ├── types/
│       │   ├── animations/
│       │   └── styles/
│       │
│       ├── src-tauri/
│       │   ├── src/
│       │   │   ├── activity_monitor/
│       │   │   ├── browser/
│       │   │   ├── focus/
│       │   │   ├── breaks/
│       │   │   ├── interventions/
│       │   │   ├── character/
│       │   │   ├── database/
│       │   │   ├── notifications/
│       │   │   └── main.rs
│       │   │
│       │   └── Cargo.toml
│       │
│       └── package.json
│
├── extensions/
│   ├── chromium/
│   │   ├── manifest.json
│   │   ├── src/
│   │   └── package.json
│   │
│   └── firefox/
│       ├── manifest.json
│       ├── src/
│       └── package.json
│
├── shared/
│   ├── types/
│   └── constants/
│
├── assets/
│   ├── characters/
│   ├── sprites/
│   ├── icons/
│   └── sounds/
│
├── docs/
│   ├── ARCHITECTURE.md
│   ├── DATABASE.md
│   ├── BROWSER_EXTENSION.md
│   └── DEVELOPMENT.md
│
├── README.md
└── .gitignore


The project structure may be adjusted as development progresses, provided the modular separation is maintained.

14. Development Roadmap

Develop Tabbit through the following phases.

Phase 1: Project Initialization

Objectives:

Initialize the Git repository.
Set up Tauri 2.
Set up React and TypeScript.
Configure Tailwind CSS.
Configure shadcn/ui.
Establish the Rust backend.
Configure SQLite.
Create the initial dashboard.
Establish project documentation.

Deliverable:

A working desktop application that launches on Windows and macOS.

Phase 2: Character Implementation

Objectives:

Create the floating transparent window.
Integrate PixiJS.
Load character sprite sheets.
Implement idle animation.
Implement walking animation.
Implement warning animation.
Implement running animation.
Implement break animation.
Implement character positioning.
Connect character states to the backend.

Deliverable:

A functional floating pixel companion.

Phase 3: Desktop Monitoring

Objectives:

Implement Windows foreground application detection.
Implement macOS foreground application detection.
Implement active usage tracking.
Implement application categorization.
Implement configurable application limits.
Persist application usage in SQLite.
Implement monitoring permissions.

Deliverable:

A working desktop activity monitoring system.

Phase 4: Browser Extension

Objectives:

Create Chromium extension.
Create Firefox extension.
Implement active tab detection.
Implement navigation tracking.
Implement website usage tracking.
Implement Native Messaging.
Connect extension events to the Rust backend.
Test browser compatibility.

Deliverable:

A working browser monitoring system.

Phase 5: Focus and Break Management

Objectives:

Implement focus timer.
Implement break timer.
Implement configurable schedules.
Implement automatic reminders.
Connect character states to focus sessions.
Record session history.

Deliverable:

A working focus and break management system.

Phase 6: Intervention System

Objectives:

Implement configurable usage thresholds.
Implement warning notifications.
Implement progressive intervention.
Implement website blocking.
Implement configurable tab closing.
Implement grace periods.
Implement emergency overrides.

Deliverable:

A working distraction prevention system.

Phase 7: Analytics and Gamification

Objectives:

Implement daily statistics.
Implement weekly statistics.
Implement application analytics.
Implement website analytics.
Implement character experience.
Implement achievements.
Implement focus streaks.

Deliverable:

A complete productivity dashboard with gamification.

Phase 8: Testing and Distribution

Objectives:

Test Windows compatibility.
Test macOS compatibility.
Test browser extension integration.
Test database persistence.
Test monitoring accuracy.
Test permissions.
Test performance.
Test application startup and shutdown.
Create installers.
Write installation documentation.

Deliverable:

A distributable Windows and macOS application.

15. Testing Requirements

Every major module must have tests.

Frontend

Test:

Dashboard rendering.
Settings functionality.
Timer interactions.
Character state display.
Usage statistics.
Backend

Test:

Application detection.
Usage calculations.
Focus session management.
Break session management.
Database operations.
Intervention rules.
Browser extension

Test:

Active tab detection.
Website identification.
Tab switching.
Browser inactivity.
Native Messaging.
Blocking behavior.
Integration testing

Verify that:

The browser extension successfully connects to the desktop application.
Browser activity reaches the Rust backend.
The backend updates usage statistics.
Usage thresholds trigger the correct character state.
The intervention system activates when configured.
Break completion updates the application state.
Activity information persists after restarting the application.

Do not mark a feature as complete until its essential behavior has been tested.

16. Coding Standards

Follow these development standards.

TypeScript
Use strict TypeScript.
Avoid any wherever possible.
Define shared interfaces.
Separate business logic from UI components.
Use reusable React hooks.
Avoid unnecessarily large components.
Rust
Use clear module boundaries.
Handle errors explicitly.
Avoid unnecessary unsafe code.
Use asynchronous operations where appropriate.
Avoid blocking the main application thread.
Document complex native API integrations.
Database
Use migrations.
Use parameterized queries.
Maintain data integrity.
Avoid unnecessary database writes.
Implement appropriate indexing.
General
Use descriptive variable names.
Write maintainable code.
Avoid duplicated business logic.
Keep dependencies up to date.
Document non-obvious architectural decisions.
Do not commit secrets or sensitive local data.
17. Performance Requirements

Tabbit is intended to operate continuously in the background.

Therefore, performance is important.

Prioritize:

Low idle CPU usage.
Low memory consumption.
Efficient activity polling.
Event-driven browser monitoring.
Efficient database writes.
Lightweight character animations.
Minimal unnecessary React re-rendering.

Do not use unnecessarily frequent polling when native operating system events are available.

The application should remain responsive while monitoring is active.

18. Definition of Done

The initial release (MVP) can be considered complete when all the following conditions are satisfied:

Application launches on Windows.
Application launches on macOS.
Main dashboard is functional.
SQLite database works.
Floating character appears.
Character animations work.
Desktop foreground application monitoring works.
Application usage duration is tracked.
Browser extension installs successfully.
Browser extension connects to the desktop application.
Website usage duration is tracked.
Users can configure distracting websites.
Users can configure application limits.
Focus timer works.
Break timer works.
Character reacts to usage thresholds.
Configured website interventions work.
Usage information persists after restarting.
Monitoring permissions are properly handled.
Privacy settings are available.
Windows and macOS builds are tested.

Advanced gamification and character customization can be introduced after the MVP.

19. Instructions for the Development Workflow

Follow this workflow throughout the project.

Step 1: Analyze

Read this entire specification.

Identify architectural dependencies and potential implementation challenges.

Step 2: Plan

Create:

Technical implementation plan.
Project directory structure.
Database migration plan.
Component architecture.
Backend module architecture.
Browser extension architecture.

Identify operating-system-specific requirements early.

Step 3: Initialize

Set up the repository and configure the development environment.

Verify that the initial Tauri application works before introducing additional functionality.

Step 4: Implement incrementally

Develop one phase at a time.

For each feature:

Explain the intended implementation.
Identify affected modules.
Implement the functionality.
Run relevant tests.
Fix errors.
Update documentation.
Report completion.
Step 5: Verify

Do not assume that a feature works simply because the code compiles.

Test actual operating system behavior wherever possible.

If a feature requires testing on macOS, do not claim that it is verified based only on Windows testing, and vice versa.

Step 6: Document

Maintain:

README.md
ARCHITECTURE.md
DATABASE.md
DEVELOPMENT.md
BROWSER_EXTENSION.md

Keep documentation consistent with the implementation.

20. First Task for the Development

Do not immediately start implementing every feature.

Your first assignment is to analyze this specification and prepare the foundation for development.

Complete these tasks:

Review the requirements and identify technical dependencies.
Identify functionality that differs between Windows and macOS.
Identify browser extension compatibility requirements.
Propose the final project directory structure.
Define the initial database architecture.
Define the communication protocol between the browser extension and Rust backend.
Identify potential technical limitations.
Create a phased implementation checklist.
Initialize the Tauri 2 + React + TypeScript + Rust project.
Verify that the initial application launches successfully.

After completing these tasks, present a development summary and wait for approval before proceeding to the next major implementation phase.

Final Project Vision

Tabbit should become more than a traditional website blocker.

It should be a friendly desktop companion that helps people build healthier digital habits.

Its identity should revolve around the relationship between the user and their pixelated companion.

The application should feel:

Friendly rather than restrictive.
Playful rather than distracting.
Encouraging rather than judgmental.
Useful rather than intrusive.
Lightweight rather than resource-intensive.

Core product philosophy: Help users take control of their screen time without making productivity feel like a punishment.