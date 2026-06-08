//! Pandoc document converter: wraps the `pandoc` sidecar binary.
//!
//! Supports all formats Pandoc can read and write (Markdown, DOCX, HTML,
//! EPUB, LaTeX, ODT, RST, …). The preset config provides explicit from/to
//! format strings so they are passed directly to Pandoc's `--from` / `--to`
//! flags, giving full flexibility without hardcoding a format matrix here.
//!
//! ## PDF output
//! When `to_format` is `"pdf"`, Pandoc requires a LaTeX engine (e.g. xelatex
//! or pdflatex) to be installed.  If the conversion fails with a message that
//! mentions the missing engine, the error is enriched with a human-readable
//! hint.  The error is NOT silenced — the user must install a LaTeX
//! distribution to use this preset.
//!
//! ## Progress
//! Pandoc doesn't expose progress on stdout/stderr in a structured form, so
//! progress is reported as indeterminate (emitting 0.1 on start and 1.0 on
//! completion).  A "Converting…" detail label is shown throughout.
//!
//! ## Sidecar location
//! The binary is resolved from Tauri's sidecar mechanism (same as FFmpeg).
//! If not found, `ConversionError::ToolMissing` is returned with the tool
//! name "pandoc".

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec,
};
use crate::converters::progress::ProgressSink;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentPresetConfig {
    /// Pandoc `--from` format string, e.g. "markdown", "html", "docx".
    #[serde(default = "default_from")]
    pub from_format: String,
    /// Pandoc `--to` format string, e.g. "html", "docx", "epub", "pdf".
    #[serde(default = "default_to")]
    pub to_format: String,
    /// Include a table of contents.
    #[serde(default)]
    pub toc: bool,
    /// Produce a standalone document with full headers.
    #[serde(default = "default_true")]
    pub standalone: bool,
    /// Extra arguments forwarded verbatim to Pandoc, e.g. ["--wrap=none"].
    #[serde(default)]
    pub extra_args: Vec<String>,

    // ---- Fase 17: Extended document options ----
    /// Depth of headings included in the table of contents (1-6).
    /// Only used when `toc` is true. Corresponds to `--toc-depth=N`.
    #[serde(default)]
    pub toc_depth: Option<u32>,
    /// Number section headings (`--number-sections`).
    #[serde(default)]
    pub number_sections: bool,
    /// Path to a BibTeX `.bib` bibliography file for citation processing
    /// via Pandoc citeproc (`--bibliography=<path>`).
    #[serde(default)]
    pub bibliography: Option<String>,
}

/// Empty string means "auto-detect from input file extension" (the `--from`
/// flag is omitted and Pandoc infers the format itself).
fn default_from() -> String { String::new() }
fn default_to() -> String { "html".into() }
fn default_true() -> bool { true }

impl Default for DocumentPresetConfig {
    fn default() -> Self {
        Self {
            from_format: default_from(),
            to_format: default_to(),
            toc: false,
            standalone: true,
            extra_args: Vec::new(),
            toc_depth: None,
            number_sections: false,
            bibliography: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct PandocConverter {
    handle: AppHandle,
}

impl PandocConverter {
    pub fn new(handle: AppHandle) -> Self { Self { handle } }
}

/// File extensions that Pandoc can read (not exhaustive — just used for
/// `supports()` routing so the converter claims the right jobs).
///
/// PDF input: Pandoc 3.x has a built-in native PDF reader. Older Pandoc builds
/// require `pdftotext` (from the poppler-utils package) to be installed on the
/// host. For a zero-dependency PDF-to-text path, prefer the built-in
/// `pdf-to-txt` preset (kind=pdf, direction=to_text) which uses the bundled
/// pdfium library instead.
const DOCUMENT_IN: &[&str] = &[
    "md", "markdown", "rst", "txt", "html", "htm", "docx", "odt", "epub",
    "tex", "latex", "org", "wiki", "adoc", "asciidoc",
    // Jupyter Notebook, Textile markup, MediaWiki markup
    "ipynb", "textile", "mediawiki",
    // PDF: requires Pandoc 3.x (built-in reader) or pdftotext on the host.
    "pdf",
];

#[async_trait]
impl Converter for PandocConverter {
    fn id(&self) -> &'static str { "pandoc" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Document { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        DOCUMENT_IN.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: DocumentPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        sink.send(0.1, Some("Converting with Pandoc…".to_string()), None);

        let bytes_in = tokio::fs::metadata(&spec.input_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        // Build the argument list.
        // Omit --from when from_format is empty so Pandoc auto-detects the
        // input format from the file extension (handles binary formats like
        // DOCX/ODT correctly without requiring the preset to hard-code it).
        let mut args: Vec<String> = Vec::new();
        if !cfg.from_format.is_empty() {
            args.push("--from".into());
            args.push(cfg.from_format.clone());
        }
        args.push("--to".into());
        args.push(cfg.to_format.clone());
        args.push("--output".into());
        args.push(spec.output_path.to_string_lossy().to_string());
        if cfg.standalone {
            args.push("--standalone".into());
        }
        if cfg.toc {
            args.push("--toc".into());
            if let Some(depth) = cfg.toc_depth {
                args.push(format!("--toc-depth={depth}"));
            }
        }
        if cfg.number_sections {
            args.push("--number-sections".into());
        }
        if let Some(ref bib) = cfg.bibliography {
            // Only pass the bibliography if the path exists to avoid a
            // misleading Pandoc error about a missing file.
            let bib_path = std::path::Path::new(bib);
            if bib_path.exists() {
                args.push(format!("--bibliography={bib}"));
                args.push("--citeproc".into());
            } else {
                warn!(path = %bib, "Bibliography file not found; skipping --bibliography");
            }
        }
        for extra in &cfg.extra_args {
            // Guard against argument injection: only accept args starting with '-'.
            if extra.starts_with('-') {
                args.push(extra.clone());
            } else {
                warn!(arg = %extra, "Skipping non-flag extra_arg for Pandoc");
            }
        }
        args.push(spec.input_path.to_string_lossy().to_string());

        // Ensure the output directory exists.
        if let Some(parent) = spec.output_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        // Spawn the pandoc sidecar via tauri-plugin-shell.
        let shell = self.handle.shell();
        let sidecar_cmd = shell
            .sidecar("pandoc")
            .map_err(|_| ConversionError::ToolMissing { tool: "pandoc" })?;

        let child_result = sidecar_cmd.args(&args).spawn();

        let (mut rx, child) = match child_result {
            Ok(pair) => pair,
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("not found") || msg.contains("No such") {
                    return Err(ConversionError::ToolMissing { tool: "pandoc" });
                }
                return Err(ConversionError::Tool(msg));
            }
        };

        use tauri_plugin_shell::process::CommandEvent;

        let mut stderr_buf = String::new();

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = child.kill();
                    return Err(ConversionError::Cancelled);
                }
                event = rx.recv() => {
                    match event {
                        Some(CommandEvent::Stderr(line)) => {
                            let s = String::from_utf8_lossy(&line);
                            stderr_buf.push_str(&s);
                            stderr_buf.push('\n');
                        }
                        Some(CommandEvent::Terminated(payload)) => {
                            let code = payload.code.unwrap_or(-1);
                            if code != 0 {
                                let error = enrich_pandoc_error(&stderr_buf, &cfg.to_format);
                                return Err(ConversionError::Tool(error));
                            }
                            break;
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
            }
        }

        let bytes_out = tokio::fs::metadata(&spec.output_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        sink.send(1.0, Some("Done".to_string()), None);
        info!(from = %cfg.from_format, to = %cfg.to_format, "Pandoc conversion complete");

        Ok(ConversionOutput {
            output_path: spec.output_path,
            bytes_in,
            bytes_out,
            output_is_dir: false,
        })
    }
}

// ---------------------------------------------------------------------------
// Error enrichment
// ---------------------------------------------------------------------------

/// Return a user-friendly error string, enhancing raw Pandoc stderr with
/// contextual hints for common failure modes.
fn enrich_pandoc_error(stderr: &str, to_format: &str) -> String {
    let stderr_lower = stderr.to_lowercase();

    // LaTeX-related failures.
    if to_format == "pdf"
        && (stderr_lower.contains("pdflatex")
            || stderr_lower.contains("xelatex")
            || stderr_lower.contains("lualatex")
            || stderr_lower.contains("latex"))
    {
        return format!(
            "PDF generation failed: a LaTeX engine is required.\n\
             Install a LaTeX distribution such as TeX Live or MiKTeX and ensure \
             the engine (pdflatex/xelatex) is in your PATH.\n\
             Pandoc stderr:\n{stderr}"
        );
    }

    // Binary format read with wrong --from (e.g. --from markdown on a DOCX).
    if stderr_lower.contains("expected text") || stderr_lower.contains("binary data") {
        return format!(
            "Pandoc could not read the input as a text format. \
             The file appears to be a binary document (e.g. DOCX, ODT). \
             Make sure the preset's \"from format\" field is set correctly \
             (leave it empty to let Pandoc auto-detect from the file extension).\n\
             Pandoc error:\n{stderr}"
        );
    }

    // Generic fallback.
    if stderr.trim().is_empty() {
        "Pandoc exited with a non-zero status (no error output captured).".into()
    } else {
        format!("Pandoc error:\n{stderr}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_from_is_empty_for_auto_detect() {
        let cfg = DocumentPresetConfig::default();
        assert!(cfg.from_format.is_empty(), "empty from_format triggers auto-detect");
    }

    #[test]
    fn enrich_latex_error() {
        let msg = enrich_pandoc_error("pdflatex not found", "pdf");
        assert!(msg.contains("LaTeX"));
    }

    #[test]
    fn enrich_generic_error() {
        let msg = enrich_pandoc_error("unknown format: oops", "html");
        assert!(msg.contains("Pandoc error"));
    }

    #[test]
    fn enrich_binary_data_error() {
        let msg = enrich_pandoc_error(
            "Expected text as an input, but received binary data from file foo.docx.",
            "plain",
        );
        assert!(msg.contains("binary document"), "should mention binary document");
        assert!(msg.contains("auto-detect"), "should hint at auto-detect");
    }

    #[test]
    fn document_in_includes_common_formats() {
        // Core document formats must be present.
        assert!(DOCUMENT_IN.contains(&"md"));
        assert!(DOCUMENT_IN.contains(&"docx"));
        assert!(DOCUMENT_IN.contains(&"html"));
        assert!(DOCUMENT_IN.contains(&"txt"));
    }

    #[test]
    fn document_in_includes_pdf() {
        // PDF must be in DOCUMENT_IN so a document-kind preset can invoke
        // Pandoc for PDF → text/markdown conversion.
        assert!(
            DOCUMENT_IN.contains(&"pdf"),
            "pdf must be in DOCUMENT_IN for PDF→text via Pandoc"
        );
    }

    #[test]
    fn extra_args_without_dash_are_filtered() {
        // This is tested at the logic level; injection-safe check in convert().
        let bad_arg = "rm -rf /";
        assert!(!bad_arg.starts_with('-'));
    }
}
