-- Initial schema. Designed so each table maps 1:1 to a Rust model.
-- Times stored as RFC3339 strings for ergonomic JSON serialization.

CREATE TABLE IF NOT EXISTS presets (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL,           -- 'image' | 'video' | 'audio' | 'document'
    config_json TEXT NOT NULL,           -- preset-kind-specific JSON
    is_builtin  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX IF NOT EXISTS idx_presets_kind ON presets(kind);

CREATE TABLE IF NOT EXISTS jobs (
    id           TEXT PRIMARY KEY,
    kind         TEXT NOT NULL,          -- 'image' | 'video' | 'audio' | 'document'
    input_path   TEXT NOT NULL,
    output_path  TEXT NOT NULL,
    preset_id    TEXT,                   -- nullable: preset may be deleted later
    status       TEXT NOT NULL,          -- 'queued' | 'running' | 'success' | 'failed' | 'cancelled'
    progress     REAL NOT NULL DEFAULT 0,
    error        TEXT,
    bytes_in     INTEGER,
    bytes_out    INTEGER,
    duration_ms  INTEGER,                -- conversion wall time
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    started_at   TEXT,
    finished_at  TEXT,
    FOREIGN KEY (preset_id) REFERENCES presets(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status);
CREATE INDEX IF NOT EXISTS idx_jobs_created ON jobs(created_at DESC);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
