/**
 * Type definitions mirroring the Rust backend's serializable types.
 *
 * Keep these in sync manually with `src-tauri/src/db/history.rs`,
 * `src-tauri/src/db/presets.rs`, `src-tauri/src/converters/progress.rs`,
 * and `src-tauri/src/commands/*.rs`. A future improvement is to generate
 * these via `tauri-specta`.
 */

export type JobStatus = 'queued' | 'running' | 'success' | 'failed' | 'cancelled';
export type JobKind =
  | 'image'
  | 'video'
  | 'audio'
  | 'document'
  | 'pdf'
  | 'archive'
  | 'font'
  | 'spreadsheet'
  | 'presentation'
  | 'ebook'
  | 'vector';

export interface JobRow {
  id: string;
  kind: JobKind;
  input_path: string;
  output_path: string;
  preset_id: string | null;
  status: JobStatus;
  progress: number;
  error: string | null;
  bytes_in: number | null;
  bytes_out: number | null;
  duration_ms: number | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
  /** True when the output is a directory (PDF→pages, archive extract). */
  output_is_dir: boolean;
  /** JSON array of additional input paths used for archive compress. */
  additional_inputs: string | null;
}

export interface PresetRow {
  id: string;
  name: string;
  kind: JobKind;
  config_json: string;
  is_builtin: number;
  created_at: string;
}

export interface SettingRow {
  key: string;
  value: string;
}

/** Status of an optional system tool (LibreOffice, Calibre, Inkscape, 7-Zip). */
export interface SystemToolStatus {
  name: string;
  key: string;
  path: string | null;
  available: boolean;
  installUrl: string;
  description: string;
}

export interface ProgressEvent {
  job_id: string;
  fraction: number;
  detail: string | null;
  eta_seconds: number | null;
}

export interface StatusEvent {
  job_id: string;
  status: JobStatus;
  error: string | null;
}

export interface SubmitJobInput {
  input_path: string;
  output_dir?: string | null;
  output_name?: string | null;
  preset_id: string;
  /** Extra input file paths for multi-file archive compress. */
  additional_inputs?: string[] | null;
}

export interface SubmitJobOutput {
  job_id: string;
  output_path: string;
}

export interface FileProbe {
  path: string;
  size: number;
  mime: string | null;
  kind: JobKind | null;
  ext: string | null;
}
