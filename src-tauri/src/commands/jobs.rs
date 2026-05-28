use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::converters::{JobKind, JobSpec};
use crate::db::{history, presets};
use crate::security::paths::sanitize_filename;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct SubmitJobInput {
    pub input_path: String,
    /// Output directory chosen by the user, or empty to default next to input.
    #[serde(default)]
    pub output_dir: Option<String>,
    /// Optional explicit output filename (sanitized server-side).
    #[serde(default)]
    pub output_name: Option<String>,
    pub preset_id: String,
    /// Extra input paths for multi-file operations (archive compress).
    #[serde(default)]
    pub additional_inputs: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct SubmitJobOutput {
    pub job_id: String,
    pub output_path: String,
}

#[tauri::command]
pub async fn submit_job(
    state: State<'_, AppState>,
    input: SubmitJobInput,
) -> Result<SubmitJobOutput, String> {
    let input_path = PathBuf::from(&input.input_path);
    if !input_path.exists() {
        return Err(format!("Input file does not exist: {}", input.input_path));
    }

    // Load preset to determine target format and kind.
    let preset = presets::get(&state.db, &input.preset_id)
        .await
        .map_err(|e| format!("db: {e}"))?
        .ok_or_else(|| format!("Preset not found: {}", input.preset_id))?;

    let kind = parse_kind(&preset.kind)?;

    let cfg: serde_json::Value = serde_json::from_str(&preset.config_json)
        .map_err(|e| format!("preset config invalid: {e}"))?;

    let extra_inputs: Vec<PathBuf> = input
        .additional_inputs
        .unwrap_or_default()
        .iter()
        .map(PathBuf::from)
        .collect();

    let (out_ext, output_is_dir) = derive_extension_and_dir_flag(&cfg, kind)?;
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string();

    let output_dir = match input.output_dir {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => input_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")),
    };

    let output_path = if output_is_dir {
        // For directory outputs (PDF→pages, archive extract), the output path
        // is a directory named after the input file stem.
        let raw_name = input.output_name.as_deref().unwrap_or(&stem);
        let safe_name = sanitize_filename(raw_name);
        let dir_path = output_dir.join(safe_name);
        avoid_overwrite(dir_path)
    } else {
        let raw_name = input
            .output_name
            .as_deref()
            .map(|n| n.to_string())
            .unwrap_or_else(|| format!("{stem}.{out_ext}"));
        let safe_name = sanitize_filename(&raw_name);
        let safe_name = ensure_extension(&safe_name, &out_ext);
        avoid_overwrite(output_dir.join(safe_name))
    };

    let spec = JobSpec {
        id: Uuid::new_v4().to_string(),
        kind,
        input_path: input_path.clone(),
        output_path: output_path.clone(),
        preset_config: cfg,
        extra_inputs,
        output_is_dir,
    };

    let job_id = state
        .queue
        .submit(spec, Some(input.preset_id))
        .await
        .map_err(|e| format!("submit: {e}"))?;

    Ok(SubmitJobOutput {
        job_id,
        output_path: output_path.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub async fn cancel_job(state: State<'_, AppState>, job_id: String) -> Result<bool, String> {
    Ok(state.queue.cancel(&job_id))
}

#[tauri::command]
pub async fn retry_job(state: State<'_, AppState>, job_id: String) -> Result<String, String> {
    let row = history::get(&state.db, &job_id)
        .await
        .map_err(|e| format!("db: {e}"))?
        .ok_or_else(|| "Job not found".to_string())?;
    let preset_id = row.preset_id.clone().ok_or("Original preset was deleted")?;

    // Restore extra inputs from the JSON stored in the DB.
    let additional_inputs: Option<Vec<String>> = row
        .additional_inputs
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok());

    submit_job(
        state,
        SubmitJobInput {
            input_path: row.input_path,
            output_dir: None,
            output_name: None,
            preset_id,
            additional_inputs,
        },
    )
    .await
    .map(|o| o.job_id)
}

#[tauri::command]
pub async fn list_jobs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<history::JobRow>, String> {
    history::list(&state.db, limit.unwrap_or(100))
        .await
        .map_err(|e| format!("db: {e}"))
}

#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> Result<u64, String> {
    history::delete_finished(&state.db)
        .await
        .map_err(|e| format!("db: {e}"))
}

/// Prune finished jobs older than `max_age_days` days.
/// Returns the number of rows deleted (0 when max_age_days is None or 0).
#[tauri::command]
pub async fn prune_history(
    state: State<'_, AppState>,
    max_age_days: Option<i64>,
) -> Result<u64, String> {
    let days = match max_age_days {
        Some(d) if d > 0 => d,
        _ => return Ok(0),
    };
    history::delete_older_than(&state.db, days)
        .await
        .map_err(|e| format!("db: {e}"))
}

pub fn parse_kind(s: &str) -> Result<JobKind, String> {
    match s {
        "image" => Ok(JobKind::Image),
        "video" => Ok(JobKind::Video),
        "audio" => Ok(JobKind::Audio),
        "document" => Ok(JobKind::Document),
        "pdf" => Ok(JobKind::Pdf),
        "archive" => Ok(JobKind::Archive),
        "font" => Ok(JobKind::Font),
        "spreadsheet" => Ok(JobKind::Spreadsheet),
        other => Err(format!("Unknown preset kind: {other}")),
    }
}

/// Returns `(output_extension, output_is_directory)`.
///
/// When `output_is_directory` is true the caller should use the stem of the
/// input file as the output directory name rather than appending an extension.
fn derive_extension_and_dir_flag(
    cfg: &serde_json::Value,
    kind: JobKind,
) -> Result<(String, bool), String> {
    match kind {
        JobKind::Image => {
            let ext = cfg
                .get("format")
                .and_then(|v| v.as_str())
                .unwrap_or("png")
                .to_string();
            Ok((ext, false))
        }
        JobKind::Video => {
            let ext = cfg
                .get("container")
                .and_then(|v| v.as_str())
                .unwrap_or("mp4")
                .to_string();
            Ok((ext, false))
        }
        JobKind::Audio => {
            let ext = cfg
                .get("codec")
                .and_then(|v| v.as_str())
                .map(audio_codec_to_ext)
                .unwrap_or_else(|| "mp3".into());
            Ok((ext, false))
        }
        JobKind::Document => {
            let ext = cfg
                .get("to_format")
                .and_then(|v| v.as_str())
                .map(pandoc_format_to_ext)
                .unwrap_or_else(|| "html".into());
            Ok((ext, false))
        }
        JobKind::Pdf => {
            let dir = cfg
                .get("direction")
                .and_then(|v| v.as_str())
                .unwrap_or("to_images");
            if dir == "to_pdf" {
                Ok(("pdf".into(), false))
            } else {
                // PDF→images writes into a directory.
                let fmt = cfg
                    .get("image_format")
                    .and_then(|v| v.as_str())
                    .unwrap_or("png")
                    .to_string();
                Ok((fmt, true))
            }
        }
        JobKind::Archive => {
            let op = cfg
                .get("operation")
                .and_then(|v| v.as_str())
                .unwrap_or("extract");
            if op == "compress" {
                let fmt = cfg
                    .get("format")
                    .and_then(|v| v.as_str())
                    .unwrap_or("zip");
                let ext = match fmt {
                    "tar.gz" => "tar.gz",
                    "tar.zst" => "tar.zst",
                    _ => "zip",
                };
                Ok((ext.into(), false))
            } else {
                // extract → output is a directory
                Ok(("".into(), true))
            }
        }
        JobKind::Font => {
            let ext = cfg
                .get("target_format")
                .and_then(|v| v.as_str())
                .unwrap_or("woff")
                .to_string();
            Ok((ext, false))
        }
        JobKind::Spreadsheet => {
            let ext = cfg
                .get("target_format")
                .and_then(|v| v.as_str())
                .unwrap_or("csv")
                .to_string();
            Ok((ext, false))
        }
    }
}

fn audio_codec_to_ext(codec: &str) -> String {
    match codec {
        "aac" => "m4a",
        "vorbis" => "ogg",
        "flac" => "flac",
        "opus" => "opus",
        "pcm_s16le" | "pcm_s24le" | "pcm_f32le" => "wav",
        _ => "mp3",
    }
    .into()
}

fn pandoc_format_to_ext(fmt: &str) -> String {
    match fmt {
        "markdown" | "gfm" | "commonmark" => "md",
        "docx" => "docx",
        "odt" => "odt",
        "epub" | "epub2" | "epub3" => "epub",
        "latex" | "beamer" => "tex",
        "pdf" => "pdf",
        "rst" => "rst",
        "org" => "org",
        "mediawiki" | "wiki" => "wiki",
        "asciidoc" => "adoc",
        "rtf" => "rtf",
        "textile" => "textile",
        _ => fmt,
    }
    .into()
}

fn ensure_extension(name: &str, ext: &str) -> String {
    if ext.is_empty() { return name.to_string(); }
    let p = std::path::Path::new(name);
    // Handle compound extensions like tar.gz: check if name already ends with ".tar.gz"
    if name.to_ascii_lowercase().ends_with(&format!(".{}", ext.to_ascii_lowercase())) {
        return name.to_string();
    }
    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case(ext)).unwrap_or(false) {
        name.to_string()
    } else {
        format!("{name}.{ext}")
    }
}

fn avoid_overwrite(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    for n in 1..=9999 {
        let candidate = if ext.is_empty() {
            parent.join(format!("{stem} ({n})"))
        } else {
            parent.join(format!("{stem} ({n}).{ext}"))
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}
