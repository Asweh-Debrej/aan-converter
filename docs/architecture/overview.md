# Architecture overview

Aan Converter is a Tauri 2 desktop application: a Rust backend exposes typed commands to a React frontend running inside the platform webview. All work happens on-device.

## High-level layout

```
+--------------------- Webview (React) ---------------------+
|  Router  ─►  AppShell  ─►  HomePage / SettingsPage        |
|                              │                            |
|  Zustand stores (queue, ui, presets, settings)            |
|                    ◄── Tauri events                       |
+------------------------┬----------------------------------+
                         │ invoke + listen (IPC)
+------------------------┴----------------------------------+
|                Tauri Rust backend (lib.rs)                |
|  Commands ─► JobQueue ─► Converter Registry               |
|                                ├─► ImageNativeConverter   |
|                                ├─► FfmpegConverter        |
|                                ├─► PdfConverter           |
|                                ├─► ArchiveConverter       |
|                                ├─► FontConverter          |
|                                ├─► SpreadsheetConverter   |
|                                └─► PandocConverter        |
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

`Converter` trait: `id`, `supports(JobKind)`, `convert(...)`. Implementations:

- **`ImageNativeConverter`** (`image_native.rs`): pure-Rust pipeline using `image`, `oxipng`, `ravif`, and `webp`. Decodes input, optionally resizes (Lanczos3), strips EXIF, encodes to PNG/JPEG/WebP/AVIF/ICO/BMP/TIFF/GIF/EPS/ICNS. Also handles PSD, RAW, HDR via `psd` + `rawler` + `exr` crates. Blocking work runs inside `spawn_blocking`.
- **`FfmpegConverter`** (`ffmpeg.rs`): invokes the FFmpeg sidecar. Handles video and audio conversion. Parses `-progress pipe:1` for live progress. Writes to `.partial.<ext>` and renames on success.
- **`PdfConverter`** (`pdf.rs`): uses `pdfium-render` to render each PDF page as an image (PNG/JPEG/WebP) into an output directory, assembles images into a minimal PDF, merges multiple PDFs, or extracts the text layer from a PDF into a `.txt` file. Direction is controlled by `config.direction` (`to_images` | `to_pdf` | `merge_pdf` | `to_text`). The `to_text` direction uses pdfium's built-in text extraction -- no external tools required -- and is the recommended path for PDF-to-plaintext conversion (see the built-in `pdf-to-txt` preset).
- **`ArchiveConverter`** (`archive.rs`): compresses files/folders into ZIP, TAR.GZ, or TAR.ZST, or extracts existing archives. Uses `zip 2`, `tar`, `flate2`, `zstd`, `bzip2`, `xz2`. All extract paths are validated with `safe_join` to prevent zip-slip attacks. Compress jobs accept `extra_inputs` (additional files/folders alongside the primary `input_path`).
- **`FontConverter`** (`font.rs`): converts TTF/OTF to WOFF1 and back. WOFF1 uses deflate compression via `flate2` (pure Rust, no binary dependencies).
- **`SpreadsheetConverter`** (`spreadsheet.rs`): reads XLSX/XLS/ODS/CSV/TSV via `calamine`, writes via `rust_xlsxwriter` (XLSX) or `csv` (CSV/TSV). Uses the `Data` enum from calamine 0.25.
- **`PandocConverter`** (`pandoc.rs`): shells out to the bundled `pandoc` sidecar. Converts between Markdown, HTML, DOCX, ODT, RST, EPUB, LaTeX, PDF, and many other formats. Parses stderr to surface actionable errors (e.g. LaTeX-not-found for PDF output). Also accepts PDF as input (`from_format: "pdf"`); requires Pandoc 3.x (built-in PDF reader) or `pdftotext` from poppler-utils on the host. For a zero-dependency PDF-to-text path, prefer the `pdf-to-txt` preset (kind=pdf, direction=to_text) which uses the bundled pdfium library.

### `src-tauri/src/security/paths.rs`

`sanitize_filename`, `contains_parent_segment`, `safe_join`, `normalise`. All filesystem paths submitted by the frontend pass through here before being touched.

### `src-tauri/src/util/atomic_write.rs`

Helper that writes to a sibling `.partial` file, fsyncs, and renames into place so we never expose a half-written file.

### `src-tauri/src/db/`

Pool opened with WAL, busy_timeout 5s, FKs on. Migrations are embedded with `sqlx::migrate!("./migrations")`. Modules: `history` (jobs), `presets`, `settings` (kv). The `jobs` table has an `additional_inputs` JSON column that stores extra file paths for archive-compress and other multi-input jobs.

### `src-tauri/src/presets/`

`seed_builtins` upserts all built-in presets at startup. Covers all job kinds including PDF (5 presets: `to_images`, `to_text`, `to_pdf`, `merge_pdf`), Archive (4 presets), Font (2 presets), Spreadsheet (3 presets), and Document/Pandoc presets including `doc-pdf-to-txt` (PDF → plain text via Pandoc, requires Pandoc 3.x or pdftotext) and `doc-md-to-pdf` (requires LaTeX).

### `src-tauri/src/commands/`

All `#[tauri::command]` handlers live here: `jobs`, `presets`, `settings`, `fs`, `system`. They translate IPC calls into typed backend operations and never block the runtime. The `system` module exposes `check_ffmpeg_version` and `check_pandoc_version` for the settings diagnostics view.

## Frontend layout

- `src/router/index.tsx`: code-based TanStack router with `/` and `/settings` under a root that renders `<AppShell><Outlet /></AppShell>`.
- `src/stores/`: Zustand stores.
  - `queue-store`: subscribes to `job://progress` and `job://status` and refetches the row from SQLite when a job reaches a terminal status (to pick up byte counts / duration). `submit()` accepts an optional `additional_inputs` array for multi-file jobs.
  - `presets-store`: shared cache of all presets, used by both the sidebar (`PresetList`) and the drop zone (`DropZone`) so format hints and archive-staging mode can be derived without duplicate fetches.
  - `ui-store`: selected preset ID, sidebar size, intake open state.
  - `settings-store`: user settings (theme, output directory, notifications).
- `src/features/`: feature folders.
  - `home/HomePage.tsx`: layout shell; loads queue, subscribes to events, and pre-fetches the preset cache.
  - `intake/DropZone.tsx`: default file drop zone. Switches to `ArchiveStagingZone` when the selected preset is an archive-compress preset.
  - `intake/ArchiveStagingZone.tsx`: multi-file staging UI for archive-compress jobs. Accepts drops, file picker, and folder picker; submits all staged items as a single job with `additional_inputs`.
  - `presets/PresetList.tsx`: collapsible kind groups (state persisted to localStorage). Displays a LaTeX warning icon on document presets that target PDF output.
  - `presets/PresetEditorDialog.tsx`: full-featured preset editor with per-kind config forms and a LaTeX warning callout when `to_format === 'pdf'`.
  - `queue/QueueView.tsx`: job list with filter tabs, kind icons, enriched error messages (LaTeX detection), and smart success stats (folder vs file output).
  - `settings/SettingsPage.tsx`: FFmpeg and Pandoc version checks plus theme and output-directory settings.
- `src/components/ui/`: shadcn-style primitives (`button`, `card`, `progress`, ...).
- `src/lib/tauri.ts`: thin wrapper around `invoke` and `listen` so the rest of the app only sees typed promises and unsubscribe handles.
- `src/lib/utils.ts`: shared utilities including `getPresetFormatHint`, `isLatexPreset`, `isArchiveCompressPreset`, and `enrichPandocError`.


## Event contract

| Event           | Payload                                                      | When                                  |
| --------------- | ------------------------------------------------------------ | ------------------------------------- |
| `job://progress`| `{ job_id, fraction, stage?, eta_ms? }`                      | Throttled (~4 Hz) during a running job |
| `job://status`  | `{ job_id, status, error?, bytes_in?, bytes_out?, duration_ms? }` | Status transitions (queued→running→{success|error|cancelled}) |

## Tauri capabilities

Permissions are enumerated in `src-tauri/capabilities/default.json`. No wildcards. Shell scope is restricted to `binaries/ffmpeg` and `binaries/ffprobe`. Dialog and notification are read-only / display-only.

## ADRs

See [adr/](adr).
