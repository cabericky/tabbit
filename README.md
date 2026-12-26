# Tabbit

Cross-platform desktop productivity application featuring a gamified pixel-art companion built with **Tauri 2**, **React + TypeScript**, **Tailwind CSS**, **shadcn/ui**, **PixiJS**, **Rust**, and **SQLite (SQLx)**.

## Project Structure

- `apps/desktop` — Tauri 2 desktop application (`src/` React frontend, `src-tauri/` Rust backend + SQLite migrations)
- `shared/` — Shared TypeScript types and constants
- `extensions/` — Chromium & Firefox WebExtensions (Phase 4)
- `binaries/` — Native Messaging host IPC bridge (Phase 4)
- `assets/` — Character sprites, icons, and sounds
- `docs/` — Architecture, database, browser extension, and development guides

## Quick Start

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for prerequisite installation and local run commands.
