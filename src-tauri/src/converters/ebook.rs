//! Ebook converter: EPUB / MOBI / AZW / FB2 / etc. ↔ various ebook formats.
//!
//! Delegates all conversion to Calibre's `ebook-convert` command-line tool.
//!
//! ## Tool requirement
//! Calibre must be installed on the host machine.  Download it from
//! <https://calibre-ebook.com/download>.  It is NOT bundled with the app.
//!
//! ## Detection
//! [`find_calibre`] searches the system `PATH` first, then falls back to
//! well-known platform-specific installation directories.
//!
//! ## Invocation
//! ```text
//! ebook-convert <input> <output.ext> [--embed-all-fonts]
//! ```
//! The output format is determined purely by the output file extension.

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
pub struct EbookPresetConfig {
    /// Target format: "epub", "mobi", "azw3", "pdf", "txt", "htmlz", "rtf", "lit", "fb2".
    #[serde(default = "default_target")]
    pub target_format: String,
    /// Embed all fonts in the output file (passes `--embed-all-fonts`).
    #[serde(default)]
    pub embed_fonts: bool,
}

fn default_target() -> String { "epub".into() }

impl Default for EbookPresetConfig {
    fn default() -> Self {
        Self { target_format: default_target(), embed_fonts: false }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct EbookConverter;

impl EbookConverter {
    pub fn new() -> Self { Self }

    /// Find the Calibre `ebook-convert` binary on the host machine.
    pub fn find_calibre() -> Option<PathBuf> {
        crate::util::system_tools::find_system_tool("ebook-convert", &[
            // Windows standard installation paths
            r"C:\Program Files\Calibre2",
            r"C:\Program Files (x86)\Calibre2",
            // macOS app bundle
            "/Applications/calibre.app/Contents/MacOS",
            // Linux system paths
            "/usr/bin",
            "/usr/local/bin",
            "/opt/homebrew/bin",
        ])
    }
}

/// Input extensions handled by this converter.
const EBOOK_EXTS_IN: &[&str] = &[
    "epub", "mobi", "azw", "azw3", "azw4",
    "fb2", "lit", "chm", "cbr", "cbz",
    "pdb", "htmlz", "djvu",
    "txt", "html", "htm",
];

/// Output formats we can request from Calibre.
const EBOOK_EXTS_OUT: &[&str] = &[
    "epub", "mobi", "azw3", "pdf", "txt", "rtf",
    "htmlz", "fb2", "lit", "pdb",
];

#[async_trait]
impl Converter for EbookConverter {
    fn id(&self) -> &'static str { "ebook" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Ebook { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        EBOOK_EXTS_IN.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: EbookPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        let ebook_convert = Self::find_calibre().ok_or_else(|| ConversionError::Other(
            "Calibre is required for ebook conversion. \
             Install it from https://calibre-ebook.com/download \
             and make sure `ebook-convert` is in your PATH.".into()
        ))?;

        let target = cfg.target_format.clone();
        if !EBOOK_EXTS_OUT.contains(&target.as_str()) {
            return Err(ConversionError::Other(
                format!("Unsupported ebook output format: {target}")
            ));
        }

        let input = spec.input_path.clone();
        let output = spec.output_path.clone();
        let bytes_in = tokio::fs::metadata(&input).await.map(|m| m.len()).unwrap_or(0);

        sink.send(0.1, Some("Starting Calibre…".to_string()), None);

        let embed = cfg.embed_fonts;
        let target_str = target.clone();
        let result = tokio::task::spawn_blocking(move || {
            run_ebook_convert(&ebook_convert, &input, &output, &target, embed, cancel)
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Ebook task panicked: {e}")))??;

        let bytes_out = result.metadata().map(|m| m.len()).unwrap_or(0);

        sink.send(1.0, Some("Done".to_string()), None);
        info!(target = %target_str, "ebook conversion done");

        Ok(ConversionOutput {
            output_path: result,
            bytes_in,
            bytes_out,
            output_is_dir: false,
        })
    }
}

// ---------------------------------------------------------------------------
// Calibre invocation
// ---------------------------------------------------------------------------

/// Run `ebook-convert <input> <output> [--embed-all-fonts]`.
fn run_ebook_convert(
    ebook_convert: &Path,
    input: &Path,
    output: &Path,
    target_format: &str,
    embed_fonts: bool,
    cancel: CancellationToken,
) -> Result<PathBuf, ConversionError> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Build output path with the correct extension.
    let output_with_ext = output.with_extension(target_format);

    let mut cmd = std::process::Command::new(ebook_convert);
    cmd.arg(&input.to_string_lossy() as &str);
    cmd.arg(&output_with_ext.to_string_lossy() as &str);
    if embed_fonts {
        cmd.arg("--embed-all-fonts");
    }

    let status = cmd
        .status()
        .map_err(|e| ConversionError::Other(format!("ebook-convert failed to launch: {e}")))?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    if !status.success() {
        return Err(ConversionError::Other(format!(
            "ebook-convert exited with code {}. \
             Make sure the input file is a valid ebook and not DRM-protected.",
            status.code().unwrap_or(-1)
        )));
    }

    if !output_with_ext.exists() {
        return Err(ConversionError::Other(
            "ebook-convert did not produce an output file.".into()
        ));
    }

    // If the requested output path differs in extension, rename.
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
            input_path: PathBuf::from("book.epub"),
            output_path: PathBuf::from("book.mobi"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(!EbookConverter::new().supports(&spec));
    }

    #[test]
    fn supports_epub_with_ebook_kind() {
        use crate::converters::JobSpec;
        let spec = JobSpec {
            id: "t".into(),
            kind: crate::converters::JobKind::Ebook,
            input_path: PathBuf::from("book.epub"),
            output_path: PathBuf::from("book.mobi"),
            preset_config: serde_json::json!({}),
            extra_inputs: vec![],
            output_is_dir: false,
        };
        assert!(EbookConverter::new().supports(&spec));
    }
}
