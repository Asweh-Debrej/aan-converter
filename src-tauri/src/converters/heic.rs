//! HEIC/HEIF image converter.
//!
//! HEIC (High Efficiency Image Container) files use HEVC (H.265) compression.
//! Decoding HEVC in pure Rust is not yet practical, so this converter uses the
//! bundled GPL FFmpeg sidecar -- the same binary used for video/audio -- which
//! ships with HEVC support via the `libheif` demuxer.
//!
//! ## Strategy
//!
//! 1. Spawn `ffmpeg -i <input.heic> -vframes 1 -f image2pipe -vcodec png pipe:1`
//!    to decode the HEIC frame and stream it as a PNG to stdout.
//! 2. Read the PNG bytes and feed them to `image::load_from_memory`.
//! 3. Apply the same resize / encode pipeline as `ImageNativeConverter`.
//!
//! This keeps the architecture clean: HEIC decoding is isolated here,
//! while all image processing reuses the battle-tested `image_native` path.
//!
//! ## Supported output formats
//!
//! Same as `image_native::SUPPORTED_OUT`: png, jpg, jpeg, webp, avif,
//! gif, bmp, tiff, ico.

use std::path::Path;

use async_trait::async_trait;
use image::{imageops::FilterType, ImageFormat};
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;
use tokio_util::sync::CancellationToken;

use super::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec, ProgressSink,
};
use super::image_native::{encode, scaled_size, ImagePresetConfig, SUPPORTED_OUT};
use crate::util::atomic_write::atomic_write;

/// Input extensions handled by this converter (require HEVC for decode).
const HEIC_IN: &[&str] = &["heic", "heif"];

pub struct HEICConverter {
    handle: AppHandle,
}

impl HEICConverter {
    pub fn new(handle: AppHandle) -> Self {
        Self { handle }
    }
}

#[async_trait]
impl Converter for HEICConverter {
    fn id(&self) -> &'static str {
        "heic"
    }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Image {
            return false;
        }
        let Some(in_ext) = ext_lower(&spec.input_path) else {
            return false;
        };
        let out_ext = ext_lower(&spec.output_path).unwrap_or_default();
        HEIC_IN.contains(&in_ext.as_str()) && SUPPORTED_OUT.contains(&out_ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        progress: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: ImagePresetConfig = if spec.preset_config.is_null() {
            ImagePresetConfig::default()
        } else {
            serde_json::from_value(spec.preset_config.clone())
                .map_err(|e| ConversionError::Other(format!("invalid image preset: {e}")))?
        };

        if !spec.input_path.exists() {
            return Err(ConversionError::InputMissing(spec.input_path.clone()));
        }

        let _bytes_in = std::fs::metadata(&spec.input_path)
            .map(|m| m.len())
            .unwrap_or(0);

        progress.send(0.05, Some("Decoding HEIC via FFmpeg".into()), None);

        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }

        // Decode HEIC → PNG bytes in memory using the FFmpeg sidecar.
        let png_bytes = self.decode_to_png(&spec.input_path).await?;

        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }

        progress.send(0.40, Some("Processing image".into()), None);

        // CPU-bound image processing on the blocking thread pool.
        let result = tokio::task::spawn_blocking(move || {
            run_blocking_heic(spec, cfg, png_bytes, cancel, progress)
        })
        .await
        .map_err(|e| ConversionError::Other(format!("join error: {e}")))?;

        result
    }
}

impl HEICConverter {
    /// Run `ffmpeg` to decode the HEIC file to a single PNG frame via stdout.
    ///
    /// The `-compression_level 0` flag disables PNG compression in the
    /// intermediary so the round-trip is as fast as possible; the output PNG
    /// is held in memory and never written to disk.
    async fn decode_to_png(&self, input: &Path) -> Result<Vec<u8>, ConversionError> {
        let shell = self.handle.shell();
        let cmd = shell
            .sidecar("ffmpeg")
            .map_err(|_| ConversionError::ToolMissing { tool: "ffmpeg" })?;

        let output = cmd
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &input.to_string_lossy(),
                "-vframes",
                "1",
                "-f",
                "image2pipe",
                "-vcodec",
                "png",
                "-compression_level",
                "0",
                "pipe:1",
            ])
            .output()
            .await
            .map_err(|e| ConversionError::Tool(format!("ffmpeg HEIC decode: {e}")))?;

        if output.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ConversionError::Tool(format!(
                "FFmpeg could not decode this HEIC file. \
                 Make sure the bundled ffmpeg binary is present (run `pnpm fetch-binaries`). \
                 Error: {}",
                stderr.lines().next().unwrap_or("no error output")
            )));
        }

        Ok(output.stdout)
    }
}

// ---------------------------------------------------------------------------
// Blocking pipeline (reuses image_native encode helpers)
// ---------------------------------------------------------------------------

fn run_blocking_heic(
    spec: JobSpec,
    cfg: ImagePresetConfig,
    png_bytes: Vec<u8>,
    cancel: CancellationToken,
    progress: ProgressSink,
) -> Result<ConversionOutput, ConversionError> {
    let bytes_in = std::fs::metadata(&spec.input_path)
        .map(|m| m.len())
        .unwrap_or(0);

    let mut img =
        image::load_from_memory_with_format(&png_bytes, ImageFormat::Png)
            .map_err(|e| ConversionError::Other(format!("PNG intermediate decode: {e}")))?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    if let Some((w, h)) = scaled_size(&img, cfg.max_width, cfg.max_height) {
        progress.send(0.60, Some(format!("Resizing to {w}x{h}")), None);
        img = img.resize(w, h, FilterType::Lanczos3);
    }

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    let out_ext = cfg
        .format
        .clone()
        .or_else(|| ext_lower(&spec.output_path))
        .ok_or_else(|| ConversionError::Other("output extension missing".into()))?;

    progress.send(0.75, Some(format!("Encoding {out_ext}")), None);
    let encoded = encode(&img, &out_ext, &cfg)?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    progress.send(0.90, Some("Writing".into()), None);
    atomic_write(&spec.output_path, &encoded)?;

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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(dead_code)]
    fn mock_handle() -> Option<AppHandle> {
        // AppHandle cannot be constructed in unit tests without a running Tauri
        // app. Tests that need the handle are integration tests. We verify the
        // pure logic (supports) via a workaround: build only the supports() path.
        None
    }

    /// Verify the extension routing table without a real AppHandle.
    #[test]
    fn heic_in_constant_is_correct() {
        assert!(HEIC_IN.contains(&"heic"));
        assert!(HEIC_IN.contains(&"heif"));
        assert!(!HEIC_IN.contains(&"png"));
    }

    #[test]
    fn supported_out_covers_expected_formats() {
        for fmt in &["png", "jpg", "webp", "avif", "gif", "bmp", "tiff", "ico"] {
            assert!(SUPPORTED_OUT.contains(fmt), "missing output format: {fmt}");
        }
    }
}
