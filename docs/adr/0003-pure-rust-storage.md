# ADR 0003: Pure-Rust storage: TOML settings now, `redb` for the index later

- **Status**: Accepted
- **Date**: 2026-12-04

## Context

The PRD (§6.4.5, §7.1) asks for pure-Rust persistence and no C-based SQLite. Settings must be
human-editable. The search index (later) needs a compact binary store with checksums.

## Decision

- **Settings**: TOML, via `serde` and `toml`, at `%APPDATA%\Vexlore\settings.toml`. Writes are
  atomic (temp file, then rename). A corrupt file falls back to defaults.
- **Index and history** (planned): `redb` for the metadata store, and a versioned, checksummed
  binary snapshot (`rkyv` or `postcard`) for the in-memory index.

## Consequences

- The app stores nothing binary today, so there is no migration risk yet.
- When `redb` is introduced, the settings file stays as TOML, because users may edit it.
- Each stored format gets a version number from its first release.
