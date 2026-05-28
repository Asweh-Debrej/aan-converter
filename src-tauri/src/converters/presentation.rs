//! Presentation converter: PPTX / ODP / PPT → PDF / PNG slides / other formats.
//!
//! Delegates all conversion to LibreOffice (`soffice`) in headless mode.
//!
//! ## Tool requirement
//! LibreOffice must be installed on the host machine.  Download it from
//! <https://www.libreoffice.org/download/>.  It is NOT bundled with the app
//! because the installer exceeds 200 MB.
//!
//! ## Detection
//! [`find_libreoffice`] searches the system `PATH` first, then falls back to
//! well-known platform-specific installation directories.
//!
//! ## Slide image export
//! When `target_format` is `"png"` or `"jpg"`, LibreOffice exports each slide
//! as a separate image (`{stem}1.png`, `{stem}2.png`, …) into a temporary
//! directory, which is then moved to the requested output directory.  The job
//! is therefore marked `output_is_dir = true` for image exports.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use tracing::info;

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec,
};
use crate::converters::progress::ProgressSink;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresentationPresetConfig {
    /// Target format: "pdf", "pptx", "odp", "png", "jpg".
    #[serde(default = "default_target")]
    pub target_format: String,
}

fn default_target() -> String { "pdf".into() }

impl Default for PresentationPresetConfig {
    fn default() -> Self {
        Self { target_format: default_target() }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct PresentationConverter;

impl PresentationConverter {
    pub fn new() -> Self { Self }

    /// Find the LibreOffice `soffice` binary on the host machine.
    pub fn find_libreoffice() -> Option<PathBuf> {
        crate::util::system_tools::find_system_tool("soffice", &[
            // Windows standard installation paths
            r"C:\Program Files\LibreOffice\program",
            r"C:\Program Files (x86)\LibreOffice\program",
            // macOS app bundle
            "/Applications/LibreOffice.app/Contents/MacOS",
            // Linux system and homebrew paths
            "/usr/bin",
            "/usr/local/bin",
            "/opt/libreoffice/program",
            "/opt/homebrew/bin",
        ])
    }
}

/// Input extensions handled by this converter.
const PRESENTATION_EXTS: &[&str] = &[
    "ppt", "pptx", "pptm", "odp", "key",
    "pps", "ppsx", "potx", "sda",
];

/// Output formats we can request from LibreOffice.
const PRESENTATION_OUT: &[&str] = &["pdf", "pptx", "odp", "png", "jpg"];

#[async_trait]
impl Converter for PresentationConverter {
    fn id(&self) -> &'static str { "presentation" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Presentation { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        PRESENTATION_EXTS.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: PresentationPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        let soffice = Self::find_libreoffice().ok_or_else(|| ConversionError::Other(
            "LibreOffice is required for presentation conversion. \
             Install it from https://www.libreoffice.org/download/ \
             and make sure `soffice` is in your PATH.".into()
        ))?;

        let target = cfg.target_format.clone();
        if !PRESENTATION_OUT.contains(&target.as_str()) {
            return Err(ConversionError::Other(
                format!("Unsupported presentation output format: {target}")
            ));
        }

        let input = spec.input_path.clone();
        let output = spec.output_path.clone();
        let bytes_in = tokio::fs::metadata(&input).await.map(|m| m.len()).unwrap_or(0);

        sink.send(0.1, Some("Starting LibreOffice…".to_string()), None);

        let target_str = target.clone();
        let result = tokio::task::spawn_blocking(move || {
            run_libreoffice_convert(&soffice, &input, &output, &target, cancel)
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Presentation task panicked: {e}")))??;

        let output_is_dir = matches!(target_str.as_str(), "png" | "jpg");
        let bytes_out = if output_is_dir {
            dir_total_size(&result)
        } else {
            result.metadata().map(|m| m.len()).unwrap_or(0)
        };

        sink.send(1.0, Some("Done".to_string()), None);
        info!(target = %target_str, "presentation conversion done");

        Ok(ConversionOutput {
            output_path: result,
            bytes_in,
            bytes_out,
            output_is_dir,
        })
    }
}

// ---------------------------------------------------------------------------
// LibreOffice invocation
// ---------------------------------------------------------------------------

/// Run `soffice --headless --convert-to <target_format> --outdir <tmpdir> <input>`.
///
/// Returns the final output path (a file or a directory for slide images).
fn run_libreoffice_convert(
    soffice: &Path,
    input: &Path,
    output: &Path,
    target_format: &str,
    cancel: CancellationToken,
) -> Result<PathBuf, ConversionError> {
    // Use a temporary directory so LibreOffice can write freely.
    let tmpdir = tempfile::tempdir()
        .map_err(|e| ConversionError::Other(format!("Failed to create temp dir: {e}")))?;
    let tmp_path = tmpdir.path().to_path_buf();

    let status = std::process::Command::new(soffice)
        .args([
            "--headless",
            "--convert-to", target_format,
            "--outdir", &tmp_path.to_string_lossy(),
            &input.to_string_lossy(),
        ])
        .status()
        .map_err(|e| ConversionError::Other(format!("LibreOffice failed to launch: {e}")))?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    if !status.success() {
        return Err(ConversionError::Other(format!(
            "LibreOffice exited with code {}. Make sure the file is not password-protected.",
            status.code().unwrap_or(-1)
        )));
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    if matches!(target_format, "png" | "jpg") {
        // Slide images: LibreOffice produces {stem}1.ext, {stem}2.ext, etc.
        // Collect them and move into the output directory.
        let slide_ext = target_format;
        let slides: Vec<PathBuf> = std::fs::read_dir(&tmp_path)
            .map_err(|e| ConversionError::Other(format!("Read tmpdir: {e}")))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.extension().and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case(slide_ext))
                    .unwrap_or(false)
            })
            .collect();

        if slides.is_empty() {
            return Err(ConversionError::Other(
                "LibreOffice did not produce any slide images.".into()
            ));
        }

        std::fs::create_dir_all(output)
            .map_err(|e| ConversionError::Other(format!("Create output dir: {e}")))?;
        for slide in &slides {
            let name = slide.file_name().unwrap_or_default();
            std::fs::rename(slide, output.join(name))
                .map_err(|e| ConversionError::Other(format!("Move slide: {e}")))?;
        }
        Ok(output.to_path_buf())
    } else {
        // Single file output.
        let expected = tmp_path.join(format!("{stem}.{target_format}"));
        if expected.exists() {
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::rename(&expected, output)
                .map_err(|e| ConversionError::Other(format!("Move output: {e}")))?;
            Ok(output.to_path_buf())
        } else {
            // LibreOffice may have chosen a different output extension;
            // scan the tmpdir for any file whose stem matches.
            let found = std::fs::read_dir(&tmp_path)
                .ok()
                .and_then(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .find(|p| {
                            p.file_stem().and_then(|s| s.to_str())
                                .map(|s| s.eq_ignore_ascii_case(stem))
                                .unwrap_or(false)
                        })
                });
            match found {
                Some(p) => {
                    if let Some(parent) = output.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::rename(&p, output)
                        .map_err(|e| ConversionError::Other(format!("Move output: {e}")))?;
                    Ok(output.to_path_buf())
                }
                None => Err(ConversionError::Other(format!(
                    "LibreOffice did not produce an output file for format '{target_format}'."
                ))),
            }
        }
    }
}

fn dir_total_size(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_returns_false_for_wrong_kind() {
        use crate::converters::JobSpec;
        use std::collections::HashMap;
        let spec = JobSpec {
            id: "t".into(),
            kind: crate::converters::JobKind::Image,
            input_path: PathBuf::from("test.pptx"),
            output_path: PathBuf::from("test.pdf"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(!PresentationConverter::new().supports(&spec));
    }

    #[test]
    fn supports_pptx_with_presentation_kind() {
        use crate::converters::JobSpec;
        let spec = JobSpec {
            id: "t".into(),
            kind: crate::converters::JobKind::Presentation,
            input_path: PathBuf::from("slides.pptx"),
            output_path: PathBuf::from("slides.pdf"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(PresentationConverter::new().supports(&spec));
    }
}
