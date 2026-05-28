# Tauri command API

All commands are invoked from the frontend via `@tauri-apps/api/core`'s `invoke`. The thin wrapper in `src/lib/tauri.ts` exposes them as typed functions. Errors are propagated as rejected promises carrying a human-readable message.

## Conventions

- Command names are `snake_case`.
- Inputs use a single typed argument object where applicable.
- All paths are absolute. Relative paths are rejected by the backend.
- Cancellations resolve normally; the job row's `status` becomes `cancelled`.

## Jobs

### `submit_job(input: SubmitJobInput) -> SubmitJobOutput`

Schedules a new conversion. The output path is derived if not provided and protected against overwriting an existing file (numeric suffix is appended). The job row is inserted with `status='queued'` and is picked up by the queue.

```ts
type SubmitJobInput = {
  input_path: string;
  preset_id: string;
  output_path?: string;         // optional explicit override
  additional_inputs?: string[]; // extra files/folders for multi-input jobs (e.g. archive compress)
};
type SubmitJobOutput = {
  job_id: string;
  output_path: string;
};
```

For archive-compress jobs, `input_path` is the first file or folder to include and `additional_inputs` contains any remaining items. The backend combines all of them into the archive. Errors: `InputMissing`, `Unsupported`, plus any IO error reaching the database.

### `list_jobs() -> JobRow[]`

Returns all job rows ordered by `created_at` descending.

### `cancel_job(id: string) -> boolean`

Signals cancellation for a queued or running job. Returns `true` if a job with that id existed in the queue. Cancellation is cooperative; a converter at a non-cancellable stage (final WebP encode, for example) may take a moment longer.

### `retry_job(id: string) -> SubmitJobOutput`

Re-queues a failed or cancelled job with the same input, preset, and output path. Overwrites the existing row's progress and clears the error.

### `clear_finished() -> number`

Removes all rows whose status is `success`, `error`, or `cancelled`. Returns the number deleted.

## Presets

### `list_presets() -> PresetRow[]`

### `get_preset(id: string) -> PresetRow | null`

### `create_preset(input: { name, kind, config, is_default? }) -> PresetRow`

The config blob is validated against the relevant Zod schema on the frontend before sending; the backend persists it as JSON. The `id` is generated server-side.

### `update_preset(id: string, patch: { name?, config?, is_default? }) -> PresetRow`

### `delete_preset(id: string) -> boolean`

Built-in presets cannot be deleted.

## Settings

### `get_settings() -> Record<string, string>`

### `get_setting(key: string) -> string | null`

### `set_setting(key: string, value: string | null) -> void`

A `null` value deletes the key. Known keys today: `theme`, `default_output_dir`, `show_onboarding`.

## File system helpers

### `probe_file(path: string) -> FileProbe`

Returns size, mime guess, and the inferred `JobKind` for a path. Used to colour the drop zone and validate inputs early.

```ts
type FileProbe = {
  path: string;
  size: number;
  mime?: string;
  kind?: JobKind;
};
```

### `reveal_in_explorer(path: string) -> void`

Opens the OS file manager focused on `path`. Platform-specific: `explorer.exe /select,...` on Windows, `open -R` on macOS, `xdg-open` on the parent directory on Linux.

## System diagnostics

### `check_ffmpeg_version() -> string`

Returns the FFmpeg version string (from `ffmpeg -version`) or an error message if the sidecar is not available. Used in the Settings page diagnostics section.

### `check_pandoc_version() -> string`

Returns the Pandoc version string (from `pandoc --version`) or an error message. Used in the Settings page. When Pandoc is absent, document conversion jobs will fail immediately with a clear error.

## Events

The backend emits two event streams; subscribe with `tauri.onJobProgress` / `tauri.onJobStatus`.

```ts
type ProgressEvent = {
  job_id: string;
  fraction: number;        // 0..=1
  stage?: string;
  eta_ms?: number;
};

type StatusEvent = {
  job_id: string;
  status: 'queued' | 'running' | 'success' | 'error' | 'cancelled';
  error?: string;
  bytes_in?: number;
  bytes_out?: number;
  duration_ms?: number;
};
```

Progress events are throttled to roughly 4 Hz; the database row is updated when the fraction has moved by at least 5 percentage points since the last persisted update.
