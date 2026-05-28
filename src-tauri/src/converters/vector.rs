//! Vector graphics converter: SVG / AI / EPS / EMF / WMF → SVG / PNG / PDF / EPS.
//!
//! Delegates all conversion to Inkscape in headless mode.
//!
//! ## Tool requirement
//! Inkscape must be installed on the host machine.  Download it from
//! <https://inkscape.org/release/>.  It is NOT bundled with the app.
//!
//! ## Detection
//! [`find_inkscape`] searches the system `PATH` first, then falls back to
//! well-known platform-specific installation directories.
//!
//! ## Invocation
//! ```text
//! inkscape --export-type=<fmt> --export-dpi=<dpi> --export-filename=<output> <input>
//! ```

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
pub struct VectorPresetConfig {
    /// Target format: "svg", "png", "pdf", "eps".
    #[serde(default = "default_target")]
    pub target_format: String,
    /// Dots per inch for raster export (PNG).  Defaults to 96.
    #[serde(default = "default_dpi")]
    pub dpi: u32,
}

fn default_target() -> String { "svg".into() }
fn default_dpi() -> u32 { 96 }

impl Default for VectorPresetConfig {
    fn default() -> Self {
        Self { target_format: default_target(), dpi: default_dpi() }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct VectorConverter;

impl VectorConverter {
    pub fn new() -> Self { Self }

    /// Find the Inkscape binary on the host machine.
    pub fn find_inkscape() -> Option<PathBuf> {
        crate::util::system_tools::find_system_tool("inkscape", &[
            // Windows standard installation paths
            r"C:\Program Files\Inkscape\bin",
            r"C:\Program Files (x86)\Inkscape\bin",
            // macOS app bundle
            "/Applications/Inkscape.app/Contents/MacOS",
            // Linux system paths
            "/usr/bin",
            "/usr/local/bin",
            "/opt/homebrew/bin",
        ])
    }
}

/// Input extensions handled by this converter.
const VECTOR_EXTS_IN: &[&str] = &["svg", "svgz", "ai", "eps", "emf", "wmf"];

/// Output formats we can request from Inkscape.
const VECTOR_EXTS_OUT: &[&str] = &["svg", "png", "pdf", "eps"];

#[async_trait]
impl Converter for VectorConverter {
    fn id(&self) -> &'static str { "vector" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Vector { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        VECTOR_EXTS_IN.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: VectorPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        let inkscape = Self::find_inkscape().ok_or_else(|| ConversionError::Other(
            "Inkscape is required for vector conversion. \
             Install it from https://inkscape.org/release/ \
             and make sure `inkscape` is in your PATH.".into()
        ))?;

        let target = cfg.target_format.clone();
        if !VECTOR_EXTS_OUT.contains(&target.as_str()) {
            return Err(ConversionError::Other(
                format!("Unsupported vector output format: {target}")
            ));
        }

        let input = spec.input_path.clone();
        let output = spec.output_path.clone();
        let bytes_in = tokio::fs::metadata(&input).await.map(|m| m.len()).unwrap_or(0);
        let dpi = cfg.dpi;

        sink.send(0.1, Some("Starting Inkscape…".to_string()), None);

        let target_str = target.clone();
        let result = tokio::task::spawn_blocking(move || {
            run_inkscape(&inkscape, &input, &output, &target, dpi, cancel)
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Vector task panicked: {e}")))??;

        let bytes_out = result.metadata().map(|m| m.len()).unwrap_or(0);

        sink.send(1.0, Some("Done".to_string()), None);
        info!(target = %target_str, dpi, "vector conversion done");

        Ok(ConversionOutput {
            output_path: result,
            bytes_in,
            bytes_out,
            output_is_dir: false,
        })
    }
}

// ---------------------------------------------------------------------------
// Inkscape invocation
// ---------------------------------------------------------------------------

fn run_inkscape(
    inkscape: &Path,
    input: &Path,
    output: &Path,
    target_format: &str,
    dpi: u32,
    cancel: CancellationToken,
) -> Result<PathBuf, ConversionError> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Inkscape uses the output file extension to determine the format,
    // so ensure the output has the correct extension.
    let output_with_ext = output.with_extension(target_format);

    let status = std::process::Command::new(inkscape)
        .args([
            &format!("--export-type={target_format}"),
            &format!("--export-dpi={dpi}"),
            &format!("--export-filename={}", output_with_ext.to_string_lossy()),
            &input.to_string_lossy() as &str,
        ])
        .status()
        .map_err(|e| ConversionError::Other(format!("Inkscape failed to launch: {e}")))?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    if !status.success() {
        return Err(ConversionError::Other(format!(
            "Inkscape exited with code {}.",
            status.code().unwrap_or(-1)
        )));
    }

    if !output_with_ext.exists() {
        return Err(ConversionError::Other(
            "Inkscape did not produce an output file.".into()
        ));
    }

    // If output path differs from output_with_ext, rename.
    if output_with_ext != output {
        std::fs::rename(&output_with_ext, output)
            .map_err(|e| ConversionError::Other(format!("Rename output: {e}")))?;
        Ok(output.to_path_buf())
    } else {
        Ok(output_with_ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_returns_false_for_wrong_kind() {
        use crate::converters::JobSpec;
        let spec = JobSpec {
            id: "t".into(),
            kind: crate::converters::JobKind::Image,
            input_path: PathBuf::from("icon.svg"),
            output_path: PathBuf::from("icon.png"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(!VectorConverter::new().supports(&spec));
    }

    #[test]
    fn supports_svg_with_vector_kind() {
        use crate::converters::JobSpec;
        let spec = JobSpec {
            id: "t".into(),
            kind: crate::converters::JobKind::Vector,
            input_path: PathBuf::from("icon.svg"),
            output_path: PathBuf::from("icon.png"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(VectorConverter::new().supports(&spec));
    }
}
