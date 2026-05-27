//! Converter trait, common types, and registry.
//!
//! ## Design
//!
//! Each conversion backend (native image crates, FFmpeg sidecar, etc.)
//! implements [`Converter`]. A [`Registry`] holds them and dispatches a
//! [`JobSpec`] to the first converter whose [`Converter::supports`] returns
//! true.
//!
//! Why a trait and not enums + match: adding a new backend (Pandoc,
//! LibreOffice, plugin) should not require touching the dispatcher. It just
//! registers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio_util::sync::CancellationToken;

pub mod ffmpeg;
pub mod heic;
pub mod image_native;
pub mod progress;

pub use progress::{Progress, ProgressSink};

/// Top-level kind of media a job operates on. Used for routing and UI grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobKind {
    Image,
    Video,
    Audio,
    Document,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::Image => "image",
            JobKind::Video => "video",
            JobKind::Audio => "audio",
            JobKind::Document => "document",
        }
    }
}

/// What the user wants done. Carries everything a converter needs to execute.
#[derive(Debug, Clone)]
pub struct JobSpec {
    pub id: String,
    pub kind: JobKind,
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    /// Converter-specific configuration parsed from the preset's `config_json`.
    pub preset_config: serde_json::Value,
}

/// Output of a finished conversion.
#[derive(Debug, Clone)]
pub struct ConversionOutput {
    pub output_path: PathBuf,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

/// Failure mode surfaced to the UI. The `Display` impl is the user-facing
/// message; keep it actionable.
#[derive(Debug, thiserror::Error)]
pub enum ConversionError {
    #[error("Input file not found: {0}")]
    InputMissing(PathBuf),

    #[error("Unsupported conversion: this preset cannot process the input format.")]
    Unsupported,

    #[error("Cancelled")]
    Cancelled,

    #[error("Required tool missing: {tool}. Run `pnpm fetch-binaries` to install.")]
    ToolMissing { tool: &'static str },

    #[error("{0}")]
    Tool(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Other(String),
}

impl From<anyhow::Error> for ConversionError {
    fn from(e: anyhow::Error) -> Self {
        Self::Other(format!("{e:#}"))
    }
}

/// Implementors plug into the registry to handle specific job kinds.
#[async_trait]
pub trait Converter: Send + Sync {
    /// Stable identifier used in logs and tests.
    fn id(&self) -> &'static str;

    /// Cheap acceptance check. Should not touch disk beyond reading extension
    /// or quick sniffing if absolutely needed.
    fn supports(&self, spec: &JobSpec) -> bool;

    /// Run the conversion. Implementations must:
    /// - check `cancel.is_cancelled()` at safe yield points
    /// - emit progress through `progress` (0.0..=1.0)
    /// - write to a temporary path and atomic-rename on success
    async fn convert(
        &self,
        spec: JobSpec,
        progress: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError>;
}

/// Holds an ordered list of converters; first match wins.
pub struct Registry {
    converters: Vec<Arc<dyn Converter>>,
    #[allow(dead_code)] // Held for future converters that need it.
    handle: AppHandle,
}

impl Registry {
    pub fn with_defaults(handle: AppHandle) -> Self {
        let converters: Vec<Arc<dyn Converter>> = vec![
            // Native image converter first -- covers the common raster, SVG,
            // JXL, and RAW paths without spawning any process.
            Arc::new(image_native::ImageNativeConverter::new()),
            // HEIC/HEIF requires HEVC decode; route through the bundled
            // FFmpeg sidecar which ships with libheif support (GPL build).
            Arc::new(heic::HEICConverter::new(handle.clone())),
            // FFmpeg covers video + audio. Requires sidecar binaries.
            Arc::new(ffmpeg::FfmpegConverter::new(handle.clone())),
        ];
        Self { converters, handle }
    }

    /// Find the first registered converter that accepts the spec.
    pub fn pick(&self, spec: &JobSpec) -> Option<Arc<dyn Converter>> {
        self.converters.iter().find(|c| c.supports(spec)).cloned()
    }
}

/// Helpful: file extension lowercased, no leading dot.
pub fn ext_lower(p: &Path) -> Option<String> {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext_lower_returns_lowercase_no_dot() {
        assert_eq!(ext_lower(Path::new("foo.PNG")).as_deref(), Some("png"));
        assert_eq!(ext_lower(Path::new("foo.tar.GZ")).as_deref(), Some("gz"));
        assert_eq!(ext_lower(Path::new("foo")).as_deref(), None);
    }

    #[test]
    fn jobkind_roundtrips_through_serde_lower() {
        let s = serde_json::to_string(&JobKind::Image).unwrap();
        assert_eq!(s, "\"image\"");
        let parsed: JobKind = serde_json::from_str("\"video\"").unwrap();
        assert_eq!(parsed, JobKind::Video);
    }
}
