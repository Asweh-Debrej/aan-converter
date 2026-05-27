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

    let kind = match preset.kind.as_str() {
        "image" => JobKind::Image,
        "video" => JobKind::Video,
        "audio" => JobKind::Audio,
        "document" => JobKind::Document,
        other => return Err(format!("Unknown preset kind: {other}")),
    };

    let cfg: serde_json::Value = serde_json::from_str(&preset.config_json)
        .map_err(|e| format!("preset config invalid: {e}"))?;

    let out_ext = derive_extension(&cfg, kind)?;
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string();
    let raw_name = input.output_name.unwrap_or_else(|| format!("{stem}.{out_ext}"));
    let safe_name = sanitize_filename(&raw_name);
    let safe_name = ensure_extension(&safe_name, &out_ext);

    let output_dir = match input.output_dir {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => input_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")),
    };
    let mut output_path = output_dir.join(safe_name);
    output_path = avoid_overwrite(output_path);

    let spec = JobSpec {
        id: Uuid::new_v4().to_string(),
        kind,
        input_path: input_path.clone(),
        output_path: output_path.clone(),
        preset_config: cfg,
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
    submit_job(
        state,
        SubmitJobInput {
            input_path: row.input_path,
            output_dir: None,
            output_name: None,
            preset_id,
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

fn derive_extension(cfg: &serde_json::Value, kind: JobKind) -> Result<String, String> {
    if let Some(f) = cfg.get("format").and_then(|v| v.as_str()) {
        return Ok(f.to_string());
    }
    Ok(match kind {
        JobKind::Image => "png".into(),
        JobKind::Video => "mp4".into(),
        JobKind::Audio => "mp3".into(),
        JobKind::Document => "pdf".into(),
    })
}

fn ensure_extension(name: &str, ext: &str) -> String {
    let p = std::path::Path::new(name);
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
