//! FFmpeg sidecar adapter.
//!
//! Spawns the bundled `ffmpeg` binary via `tauri-plugin-shell` (sandboxed by
//! the capability config). Parses `-progress pipe:1` key/value lines for
//! deterministic progress, and falls back to stderr regex parsing if needed.
//!
//! ## Why a separate process
//!
//! Embedding FFmpeg as a library (FFI) would taint the whole binary with
//! GPL/LGPL constraints. Calling it as a separate process is the same
//! approach HandBrake, OBS, and Shotcut take and lets us ship a GPL build
//! while keeping our app code under its own license.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use super::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec, ProgressSink,
};
use crate::util::atomic_write::ensure_parent_dir;

/// Args that the user can tweak per preset.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FfmpegPresetConfig {
    /// Override the video codec, e.g. "libx264", "libx265", "libsvtav1".
    #[serde(default)]
    pub video_codec: Option<String>,
    /// Override the audio codec, e.g. "aac", "libopus".
    #[serde(default)]
    pub audio_codec: Option<String>,
    /// Video bitrate string, e.g. "2M". When set with `crf`, bitrate wins.
    #[serde(default)]
    pub video_bitrate: Option<String>,
    /// Constant Rate Factor (x264/x265/svtav1). Quality, lower is better.
    #[serde(default)]
    pub crf: Option<u32>,
    /// Encoder preset name (x264/x265: "fast", "medium", "slow"...).
    #[serde(default)]
    pub preset: Option<String>,
    /// Audio bitrate, e.g. "128k".
    #[serde(default)]
    pub audio_bitrate: Option<String>,
    /// Resize: width in pixels. Height is auto when omitted.
    #[serde(default)]
    pub max_width: Option<u32>,
    #[serde(default)]
    pub max_height: Option<u32>,
    /// Sample rate (audio), e.g. 44100.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Number of channels (audio).
    #[serde(default)]
    pub channels: Option<u32>,
    /// Extra raw args appended just before the output path. Trusted input
    /// (preset author == app or power user). Each entry is one argv slot.
    #[serde(default)]
    pub extra_args: Vec<String>,

    // ---- Fase 16: Trim ----
    /// Seek offset in seconds placed *before* the input (`-ss`). This is the
    /// fast-seek variant: it is inaccurate by up to a GOP but fast for long
    /// files. For precise trimming (at the cost of speed) set this to 0 and
    /// use `-ss` in `extra_args` after the input.
    #[serde(default)]
    pub trim_start_sec: Option<f64>,
    /// Maximum output duration in seconds (`-t`). Applied after the seek.
    #[serde(default)]
    pub trim_duration_sec: Option<f64>,

    // ---- Fase 13: Frame extraction / thumbnail ----
    /// Stop after encoding this many video frames. 1 = single thumbnail.
    /// When set, the audio track is suppressed automatically (`-an`).
    #[serde(default)]
    pub vframes: Option<u32>,

    // ---- Fase 11: Audio normalization ----
    /// Apply EBU R128 loudness normalisation via the `loudnorm` filter
    /// (`I=-16 TP=-1.5 LRA=11`). Incompatible with `audio_codec: "copy"`.
    #[serde(default)]
    pub normalize_audio: bool,

    // ---- Fase 13: High-quality two-pass GIF ----
    /// Use two-pass palette-based GIF encoding (palettegen + paletteuse).
    /// Only applies when the output extension is `gif`. Ignored otherwise.
    /// Produces dramatically better colour fidelity than single-pass GIF.
    #[serde(default)]
    pub gif_palette: bool,
    /// Frames per second for GIF output. Defaults to 10 when unset.
    /// Values above 25 are clamped by most browsers anyway.
    #[serde(default)]
    pub gif_fps: Option<u32>,
}

const VIDEO_EXTS: &[&str] = &[
    // Common modern formats
    "mp4", "mov", "mkv", "webm", "avi", "m4v", "ts",
    // Legacy Windows (WMV/ASF container)
    "wmv", "asf",
    // Flash legacy
    "flv", "f4v",
    // Optical disc
    "vob", "m2ts", "mts",
    // Mobile
    "3gp", "3g2",
    // RealMedia
    "rm", "rmvb",
    // Other / professional
    "divx", "xvid", "mxf", "dv",
];

const AUDIO_EXTS: &[&str] = &[
    // Common compressed
    "mp3", "m4a", "aac", "ogg", "opus", "wav", "flac",
    // Windows Media Audio
    "wma",
    // Lossless / high-quality
    "ape", "mka",
    // Apple Core Audio
    "caf",
    // Broadcast / surround
    "dts", "ac3", "eac3",
    // Mobile / voice
    "amr",
    // Legacy RealAudio
    "ra",
];

pub struct FfmpegConverter {
    handle: AppHandle,
}

impl FfmpegConverter {
    pub fn new(handle: AppHandle) -> Self {
        Self { handle }
    }
}

#[async_trait]
impl Converter for FfmpegConverter {
    fn id(&self) -> &'static str {
        "ffmpeg"
    }

    fn supports(&self, spec: &JobSpec) -> bool {
        matches!(spec.kind, JobKind::Video | JobKind::Audio)
            && spec
                .output_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some()
    }

    async fn convert(
        &self,
        spec: JobSpec,
        progress: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: FfmpegPresetConfig = if spec.preset_config.is_null() {
            FfmpegPresetConfig::default()
        } else {
            serde_json::from_value(spec.preset_config.clone())
                .map_err(|e| ConversionError::Other(format!("invalid ffmpeg preset: {e}")))?
        };

        if !spec.input_path.exists() {
            return Err(ConversionError::InputMissing(spec.input_path.clone()));
        }
        ensure_parent_dir(&spec.output_path)?;

        // Dispatch to 2-pass GIF encoder when requested.
        let out_ext = ext_lower(&spec.output_path).unwrap_or_default();
        if out_ext == "gif" && cfg.gif_palette {
            return convert_gif_two_pass(&self.handle, spec, cfg, progress, cancel).await;
        }

        // Probe duration so we can compute progress as out_time / duration.
        let duration_sec = ffprobe_duration(&self.handle, &spec.input_path).await.ok();
        let bytes_in = std::fs::metadata(&spec.input_path).map(|m| m.len()).unwrap_or(0);

        progress.send(0.02, Some("Starting FFmpeg".into()), None);

        let tmp_out = tmp_output_path(&spec.output_path);
        let args = build_args(&spec, &cfg, &tmp_out);
        debug!(args = ?args, "ffmpeg argv");

        let shell = self.handle.shell();
        let cmd = shell
            .sidecar("ffmpeg")
            .map_err(|_| ConversionError::ToolMissing { tool: "ffmpeg" })?;
        let (mut rx, child) = cmd
            .args(args)
            .spawn()
            .map_err(|e| ConversionError::Tool(format!("ffmpeg spawn: {e}")))?;

        let started = Instant::now();
        let mut last_emit = Instant::now();
        let mut last_out_us: u64 = 0;

        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    let _ = child.kill();
                    let _ = std::fs::remove_file(&tmp_out);
                    return Err(ConversionError::Cancelled);
                }
                ev = rx.recv() => match ev {
                    Some(CommandEvent::Stdout(bytes)) => {
                        let line = String::from_utf8_lossy(&bytes);
                        if let Some((k, v)) = parse_kv(&line) {
                            if k == "out_time_us" || k == "out_time_ms" {
                                if let Ok(n) = v.parse::<u64>() {
                                    last_out_us = if k == "out_time_us" { n } else { n * 1000 };
                                }
                            }
                            if k == "progress" && v == "end" {
                                progress.send(1.0, Some("Finalising".into()), Some(0));
                            }
                        }
                    }
                    Some(CommandEvent::Stderr(_)) => {
                        // Surfaced via tracing on failure; ignore otherwise.
                    }
                    Some(CommandEvent::Terminated(payload)) => {
                        if payload.code != Some(0) {
                            let _ = std::fs::remove_file(&tmp_out);
                            return Err(ConversionError::Tool(format!(
                                "ffmpeg exited with code {:?}",
                                payload.code
                            )));
                        }
                        break;
                    }
                    Some(CommandEvent::Error(e)) => {
                        warn!(error = %e, "ffmpeg error event");
                    }
                    Some(_) | None => {
                        // The channel may close on Terminated. Loop will see
                        // Terminated event before None in normal flow.
                        if rx.is_closed() {
                            break;
                        }
                    }
                }
            }

            // Throttle UI updates to ~4Hz so we don't spam the bridge.
            if last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                if let Some(total) = duration_sec {
                    let done = (last_out_us as f64) / 1_000_000.0;
                    let frac = (done / total.max(0.001)).clamp(0.0, 0.99);
                    let eta = if frac > 0.01 {
                        let elapsed = started.elapsed().as_secs_f64();
                        let total_est = elapsed / frac;
                        Some((total_est - elapsed).max(0.0) as u64)
                    } else {
                        None
                    };
                    progress.send(frac, Some(format!("{:.1}s / {:.1}s", done, total)), eta);
                } else {
                    // Without duration we can only show indeterminate-ish.
                    progress.send(0.5, Some("Processing".into()), None);
                }
            }
        }

        // Atomically commit by renaming tmp_out → final path.
        std::fs::rename(&tmp_out, &spec.output_path)
            .map_err(|e| ConversionError::Tool(format!("rename: {e}")))?;

        let bytes_out = std::fs::metadata(&spec.output_path)
            .map(|m| m.len())
            .unwrap_or(0);

        progress.send(1.0, Some("Done".into()), Some(0));

        Ok(ConversionOutput {
            output_path: spec.output_path,
            bytes_in,
            bytes_out,
            output_is_dir: false,
        })
    }
}

/// Output extension fallback. We write to `<final>.partial.<ext>` so a crash
/// never leaves a partial-but-named file in place.
fn tmp_output_path(final_path: &PathBuf) -> PathBuf {
    let ext = ext_lower(final_path).unwrap_or_else(|| "out".into());
    let mut p = final_path.clone();
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("output").to_string();
    p.set_file_name(format!("{stem}.partial.{ext}"));
    p
}

fn parse_kv(line: &str) -> Option<(&str, &str)> {
    let mut it = line.splitn(2, '=');
    Some((it.next()?.trim(), it.next()?.trim()))
}

fn build_args(spec: &JobSpec, cfg: &FfmpegPresetConfig, output: &PathBuf) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-nostats".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
    ];

    // Fast seek placed *before* the input for large-file performance.
    // Placed after -progress flags but before -i to trigger container seek.
    if let Some(ss) = cfg.trim_start_sec {
        args.extend(["-ss".into(), format!("{ss:.3}")]);
    }

    args.extend(["-i".into(), spec.input_path.to_string_lossy().into_owned()]);

    // Duration cap placed after -i (output-side, frame-accurate).
    if let Some(t) = cfg.trim_duration_sec {
        args.extend(["-t".into(), format!("{t:.3}")]);
    }

    // Video options
    if matches!(spec.kind, JobKind::Video) {
        if let Some(v) = &cfg.video_codec {
            args.extend(["-c:v".into(), v.clone()]);
        }
        if let Some(p) = &cfg.preset {
            args.extend(["-preset".into(), p.clone()]);
        }
        if let Some(crf) = cfg.crf {
            args.extend(["-crf".into(), crf.to_string()]);
        }
        if let Some(b) = &cfg.video_bitrate {
            args.extend(["-b:v".into(), b.clone()]);
        }
        if cfg.max_width.is_some() || cfg.max_height.is_some() {
            let w = cfg.max_width.map(|n| n.to_string()).unwrap_or_else(|| "-2".into());
            let h = cfg.max_height.map(|n| n.to_string()).unwrap_or_else(|| "-2".into());
            args.extend(["-vf".into(), format!("scale={w}:{h}:flags=lanczos")]);
        }
    }

    // Frame-extraction / thumbnail: stop after N video frames and drop audio.
    if let Some(n) = cfg.vframes {
        args.extend(["-vframes".into(), n.to_string()]);
        args.extend(["-an".into()]);
    }

    // Audio options (apply to both video + audio jobs since video carries audio).
    // Skip if vframes mode (no audio track needed for thumbnails).
    if cfg.vframes.is_none() {
        if let Some(c) = &cfg.audio_codec {
            args.extend(["-c:a".into(), c.clone()]);
        }
        if let Some(b) = &cfg.audio_bitrate {
            args.extend(["-b:a".into(), b.clone()]);
        }
        if let Some(sr) = cfg.sample_rate {
            args.extend(["-ar".into(), sr.to_string()]);
        }
        if let Some(ch) = cfg.channels {
            args.extend(["-ac".into(), ch.to_string()]);
        }
        // EBU R128 loudness normalisation. Incompatible with codec copy.
        if cfg.normalize_audio {
            let ac = cfg.audio_codec.as_deref().unwrap_or("");
            if ac != "copy" {
                args.extend(["-af".into(), "loudnorm=I=-16:TP=-1.5:LRA=11".into()]);
            }
        }
        // Audio-only outputs: drop video track to avoid attached cover-art issues.
        if matches!(spec.kind, JobKind::Audio) {
            args.extend(["-vn".into()]);
        }
    }

    for extra in &cfg.extra_args {
        args.push(extra.clone());
    }

    args.push(output.to_string_lossy().into_owned());
    args
}

// ---------------------------------------------------------------------------
// Two-pass GIF encoder  (Fase 13)
// ---------------------------------------------------------------------------

/// Encode a video file to an optimised GIF using FFmpeg's two-pass
/// `palettegen` / `paletteuse` filter pair.
///
/// Pass 1 analyses the video and writes an optimal 256-colour palette PNG to
/// a temporary file. Pass 2 encodes the GIF using that palette. The approach
/// produces dramatically better colour fidelity and dithering than naively
/// piping video through a GIF encoder in a single pass.
///
/// A temporary file is created in the same directory as the output so that
/// both the app process and FFmpeg can access it without cross-filesystem
/// rename issues. It is cleaned up after pass 2 regardless of outcome.
async fn convert_gif_two_pass(
    handle: &AppHandle,
    spec: JobSpec,
    cfg: FfmpegPresetConfig,
    progress: ProgressSink,
    cancel: CancellationToken,
) -> Result<ConversionOutput, ConversionError> {
    ensure_parent_dir(&spec.output_path)?;

    let bytes_in = std::fs::metadata(&spec.input_path).map(|m| m.len()).unwrap_or(0);
    let fps = cfg.gif_fps.unwrap_or(10).clamp(1, 50);
    let scale = match (cfg.max_width, cfg.max_height) {
        (Some(w), _) => format!("scale={w}:-1:flags=lanczos"),
        (_, Some(h)) => format!("scale=-1:{h}:flags=lanczos"),
        _ => "scale=480:-1:flags=lanczos".into(),
    };

    // Create palette temp file next to the output.
    let palette_path = {
        let dir = spec.output_path.parent().unwrap_or(std::path::Path::new("."));
        let stem = spec.output_path.file_stem().and_then(|s| s.to_str()).unwrap_or("gif");
        dir.join(format!("{stem}.palette.tmp.png"))
    };

    // Pass 1: generate palette.
    progress.send(0.05, Some("Generating palette (pass 1)…".into()), None);
    {
        let vf1 = format!("fps={fps},{scale},palettegen");
        let pass1_args: Vec<String> = vec![
            "-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-i".into(), spec.input_path.to_string_lossy().into_owned(),
            "-vf".into(), vf1,
            palette_path.to_string_lossy().into_owned(),
        ];
        run_ffmpeg_simple(handle, pass1_args, &cancel).await.map_err(|e| {
            let _ = std::fs::remove_file(&palette_path);
            e
        })?;
    }

    if cancel.is_cancelled() {
        let _ = std::fs::remove_file(&palette_path);
        return Err(ConversionError::Cancelled);
    }

    // Pass 2: encode GIF using palette.
    progress.send(0.5, Some("Encoding GIF (pass 2)…".into()), None);
    {
        let tmp_out = tmp_output_path(&spec.output_path);
        let lavfi = format!(
            "fps={fps},{scale} [x]; [x][1:v] paletteuse=dither=bayer:bayer_scale=5"
        );
        let pass2_args: Vec<String> = vec![
            "-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into(),
            "-i".into(), spec.input_path.to_string_lossy().into_owned(),
            "-i".into(), palette_path.to_string_lossy().into_owned(),
            "-lavfi".into(), lavfi,
            tmp_out.to_string_lossy().into_owned(),
        ];
        let result = run_ffmpeg_simple(handle, pass2_args, &cancel).await;
        let _ = std::fs::remove_file(&palette_path);

        if cancel.is_cancelled() {
            let _ = std::fs::remove_file(&tmp_out);
            return Err(ConversionError::Cancelled);
        }
        result?;

        std::fs::rename(&tmp_out, &spec.output_path)
            .map_err(|e| ConversionError::Tool(format!("rename: {e}")))?;
    }

    let bytes_out = std::fs::metadata(&spec.output_path).map(|m| m.len()).unwrap_or(0);
    progress.send(1.0, Some("Done".into()), Some(0));

    Ok(ConversionOutput {
        output_path: spec.output_path,
        bytes_in,
        bytes_out,
        output_is_dir: false,
    })
}

/// Spawn an FFmpeg sidecar with the given args, wait for exit, and return an
/// error if the process exits non-zero. Does not track progress — suitable
/// for short passes like palettegen.
async fn run_ffmpeg_simple(
    handle: &AppHandle,
    args: Vec<String>,
    cancel: &CancellationToken,
) -> Result<(), ConversionError> {
    use tauri_plugin_shell::process::CommandEvent;

    let shell = handle.shell();
    let cmd = shell
        .sidecar("ffmpeg")
        .map_err(|_| ConversionError::ToolMissing { tool: "ffmpeg" })?;
    let (mut rx, child) = cmd
        .args(args)
        .spawn()
        .map_err(|e| ConversionError::Tool(format!("ffmpeg spawn: {e}")))?;

    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                let _ = child.kill();
                return Err(ConversionError::Cancelled);
            }
            ev = rx.recv() => match ev {
                Some(CommandEvent::Terminated(payload)) => {
                    if payload.code != Some(0) {
                        return Err(ConversionError::Tool(format!(
                            "ffmpeg exited with code {:?}", payload.code
                        )));
                    }
                    break;
                }
                Some(_) | None => {
                    if rx.is_closed() { break; }
                }
            }
        }
    }
    Ok(())
}

/// Run `ffprobe` to get the input duration in seconds.
pub async fn ffprobe_duration(handle: &AppHandle, input: &PathBuf) -> Result<f64, ConversionError> {
    let shell = handle.shell();
    let cmd = shell.sidecar("ffprobe").map_err(|_| ConversionError::ToolMissing { tool: "ffprobe" })?;
    let output = cmd
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            &input.to_string_lossy(),
        ])
        .output()
        .await
        .map_err(|e| ConversionError::Tool(format!("ffprobe: {e}")))?;
    let s = String::from_utf8_lossy(&output.stdout);
    s.trim()
        .parse::<f64>()
        .map_err(|e| ConversionError::Tool(format!("ffprobe parse: {e}")))
}

/// Return whether the file extension is a known video/audio target.
pub fn classify_av(ext: &str) -> Option<JobKind> {
    if VIDEO_EXTS.contains(&ext) {
        Some(JobKind::Video)
    } else if AUDIO_EXTS.contains(&ext) {
        Some(JobKind::Audio)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec(kind: JobKind) -> JobSpec {
        JobSpec {
            id: "t".into(),
            kind,
            input_path: PathBuf::from("in.mp4"),
            output_path: PathBuf::from("out.webm"),
            preset_config: serde_json::Value::Null,
            extra_inputs: vec![],
            output_is_dir: false,
        }
    }

    #[test]
    fn build_args_inserts_codec_and_scale() {
        let cfg = FfmpegPresetConfig {
            video_codec: Some("libvpx-vp9".into()),
            crf: Some(31),
            max_width: Some(1280),
            ..Default::default()
        };
        let args = build_args(&spec(JobKind::Video), &cfg, &PathBuf::from("out.webm"));
        assert!(args.windows(2).any(|w| w[0] == "-c:v" && w[1] == "libvpx-vp9"));
        assert!(args.windows(2).any(|w| w[0] == "-crf" && w[1] == "31"));
        assert!(args.iter().any(|a| a.contains("scale=1280:-2")));
        assert_eq!(args.last().unwrap(), "out.webm");
    }

    #[test]
    fn audio_jobs_get_vn() {
        let cfg = FfmpegPresetConfig::default();
        let args = build_args(&spec(JobKind::Audio), &cfg, &PathBuf::from("out.mp3"));
        assert!(args.iter().any(|a| a == "-vn"));
    }

    #[test]
    fn parse_kv_handles_progress_lines() {
        assert_eq!(parse_kv("out_time_us=1200000"), Some(("out_time_us", "1200000")));
        assert_eq!(parse_kv("progress=end"), Some(("progress", "end")));
        assert_eq!(parse_kv("no-equals"), None);
    }

    #[test]
    fn classify_av_recognises_common_formats() {
        assert_eq!(classify_av("mp4"),  Some(JobKind::Video));
        assert_eq!(classify_av("mkv"),  Some(JobKind::Video));
        assert_eq!(classify_av("wmv"),  Some(JobKind::Video));
        assert_eq!(classify_av("flv"),  Some(JobKind::Video));
        assert_eq!(classify_av("m2ts"), Some(JobKind::Video));
        assert_eq!(classify_av("3gp"),  Some(JobKind::Video));
        assert_eq!(classify_av("mxf"),  Some(JobKind::Video));
        assert_eq!(classify_av("mp3"),  Some(JobKind::Audio));
        assert_eq!(classify_av("wma"),  Some(JobKind::Audio));
        assert_eq!(classify_av("flac"), Some(JobKind::Audio));
        assert_eq!(classify_av("dts"),  Some(JobKind::Audio));
        assert_eq!(classify_av("png"),  None);
        assert_eq!(classify_av("heic"), None); // routed to HEICConverter
    }
}
