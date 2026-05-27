# ADR 005: SQLite for state instead of JSON files

- Status: Accepted
- Date: 2026-05-25

## Context

We need to persist job history, presets, and settings. Options were JSON files in the app data directory, an embedded KV store (`sled`, `redb`), or SQLite via `sqlx`.

## Decision

Use SQLite via `sqlx` 0.8 with embedded migrations. WAL mode, `busy_timeout=5000`, foreign keys on.

## Rationale

- **Concurrent reads**: WAL lets the UI list history while the queue is writing progress.
- **Atomic schema changes**: Migrations are versioned and embedded; rollbacks are well-understood.
- **Crash safety**: WAL + atomic commits beat hand-rolled file replacement.
- **Query power**: Sorting history, filtering by status, aggregating bytes saved is one SQL away.
- **Mature**: SQLite is the gold standard for embedded data.

## Trade-offs

- A native dependency (bundled, statically linked). Slightly larger binary than a JSON file scheme.
- Slightly heavier startup than reading a single JSON. Mitigated by pool reuse and WAL.
- We do not use `query!` macros (would require compile-time DB or `sqlx-offline`); we use `query` / `query_as` with manual parameter binding.

## Alternatives considered

- **JSON files**: Risky under concurrent writes from the queue; manual locking is bug-prone.
- **`sled` / `redb`**: Mature for KV but lose the SQL surface we want for history queries.
