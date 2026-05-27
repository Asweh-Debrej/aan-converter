# Architecture overview

Aan Converter is a Tauri 2 desktop application: a Rust backend exposes typed commands to a React frontend running inside the platform webview. All work happens on-device.

## High-level layout

```
+--------------------- Webview (React) ---------------------+
|  Router  ─►  AppShell  ─►  HomePage / SettingsPage        |
|                              │                            |
|  Zustand stores (queue, ui, settings) ◄── Tauri events    |
+------------------------┬----------------------------------+
                         │ invoke + listen (IPC)
+------------------------┴----------------------------------+
|                Tauri Rust backend (lib.rs)                |
|  Commands ─► JobQueue ─► Converter Registry               |
|                                ├─► ImageNative (image,    |
|                                │   webp, ravif, oxipng)   |
|                                └─► FfmpegConverter        |
|                                     (shell sidecar)       |
|  SQLite (sqlx, WAL)  ◄── migrations + history/presets     |
+-----------------------------------------------------------+
```

## Modules

### `src-tauri/src/lib.rs`

Tauri builder: registers shell, fs, dialog, os, notification, and global-shortcut plugins; builds the SQLite pool inside a one-shot tokio runtime; runs migrations; seeds built-in presets; marks any queued/running jobs left over from a crash as failed; wires the IPC handler.

### `src-tauri/src/state.rs`

Holds the long-lived application state: `db: SqlitePool`, `queue: Arc<JobQueue>`, `registry: Arc<Registry>`, `temp_dir`, and the shared tokio runtime handle.

### `src-tauri/src/queue/`

`JobQueue` owns the in-process scheduler. A semaphore caps concurrency at `cpu_count().clamp(2, 8)`. Each job:

1. Loads the row from SQLite, marks it `running`, emits `job://status`.
2. Picks a converter from the `Registry` and invokes it.
3. Receives progress on a bounded mpsc; emits `job://progress` to the webview; persists `progress` to SQLite when the delta crosses 5 percent.
4. On success/failure/cancellation, finalises the row, writes byte counts and duration, emits a terminal `job://status`.

Cancellation is implemented with `tokio_util::CancellationToken`s kept in a `DashMap` keyed by job id.

### `src-tauri/src/converters/`

`Converter` trait: `id`, `supports(JobKind)`, `convert(...)`. Two implementations:

- `ImageNativeConverter` (`image_native.rs`): pure-Rust pipeline. Decodes with `image`, optionally resizes with Lanczos3, strips EXIF by default, encodes to PNG (oxipng), JPEG, WebP, or AVIF (ravif). All blocking work runs inside `tokio::task::spawn_blocking`. Cancellation is checked between decode/resize/encode stages.
- `FfmpegConverter` (`ffmpeg.rs`): invokes the FFmpeg sidecar via `tauri-plugin-shell`. Uses `-progress pipe:1` and parses `out_time_us` for live progress. Writes to `<stem>.partial.<ext>` and renames on success. `tokio::select!` against the cancellation token kills the child and removes the partial file.

### `src-tauri/src/security/paths.rs`

`sanitize_filename`, `contains_parent_segment`, `safe_join`, `normalise`. All filesystem paths submitted by the frontend pass through here before being touched.

### `src-tauri/src/util/atomic_write.rs`

Helper that writes to a sibling `.partial` file, fsyncs, and renames into place so we never expose a half-written file.

### `src-tauri/src/db/`

Pool opened with WAL, busy_timeout 5s, FKs on. Migrations are embedded with `sqlx::migrate!("./migrations")`. Modules: `history` (jobs), `presets`, `settings` (kv).

### `src-tauri/src/presets/`

`seed_builtins` upserts the eight built-in presets at startup.

### `src-tauri/src/commands/`

All `#[tauri::command]` handlers live here: `jobs`, `presets`, `settings`, `fs`. They translate IPC calls into typed backend operations and never block the runtime.

## Frontend layout

- `src/router/index.tsx`: code-based TanStack router with `/` and `/settings` under a root that renders `<AppShell><Outlet /></AppShell>`.
- `src/stores/`: Zustand stores. `queue-store` subscribes to `job://progress` and `job://status` and refetches the row from SQLite when a job reaches a terminal status (to pick up byte counts / duration).
- `src/features/`: feature folders (`home`, `intake`, `presets`, `queue`, `settings`, `onboarding`).
- `src/components/ui/`: shadcn-style primitives (`button`, `card`, `progress`, ...).
- `src/lib/tauri.ts`: thin wrapper around `invoke` and `listen` so the rest of the app only sees typed promises and unsubscribe handles.

## Event contract

| Event           | Payload                                                      | When                                  |
| --------------- | ------------------------------------------------------------ | ------------------------------------- |
| `job://progress`| `{ job_id, fraction, stage?, eta_ms? }`                      | Throttled (~4 Hz) during a running job |
| `job://status`  | `{ job_id, status, error?, bytes_in?, bytes_out?, duration_ms? }` | Status transitions (queued→running→{success|error|cancelled}) |

## Tauri capabilities

Permissions are enumerated in `src-tauri/capabilities/default.json`. No wildcards. Shell scope is restricted to `binaries/ffmpeg` and `binaries/ffprobe`. Dialog and notification are read-only / display-only.

## ADRs

See [adr/](adr).
