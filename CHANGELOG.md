# Changelog

All notable changes to EveryTracker are documented here. The format is loosely based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Milestones end in a `.0` release (0.1.0, 0.2.0 …); fixes inside a milestone are patch bumps.

## [Unreleased]

## [0.0.1] - 2026-11-28

First commit. Nothing is usable as a tracker yet; this milestone proves the foundations.

### Added

- Tauri v2 shell with React 19, TypeScript, Vite and Tailwind CSS.
- SQLite schema (migration 0001): entries, seasons, episodes, tags, entry tags, credits, external
  ids, metadata cache, custom fields, custom values, settings, and the `v_entries` view that derives
  the score → grade mapping.
- Repository layer for entries: create, read, update (partial patches), soft delete, restore, hard
  delete, filtering, sorting and counts. No Tauri dependency, tested against in-memory SQLite.
- Guard that refuses to open a database created by a newer schema version.
- Single-instance lock so two launches cannot write the same database.
- Typed IPC commands and a single `invoke` wrapper on the frontend.
- Shared Rust/TypeScript contract fixtures (`contract/`) checking field names, enum values and the
  score → grade vector from both sides.
- Scaffolding screen showing database path, schema version, integrity result and live CRUD.

### Notes

- The scaffolding screen is temporary and is replaced by the Library in v0.1.0.
- File logging, backups, the trash UI and export arrive in later milestones.
