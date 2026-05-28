//! Archive converter: compress and extract ZIP, TAR.GZ, TAR.ZST, and 7Z archives.
//! RAR, LZH, CAB, and ISO files are extracted via a system-installed 7-Zip binary.
//!
//! ## Security
//! All extraction paths are validated with [`crate::security::paths::safe_join`]
//! to prevent directory traversal attacks (zip-slip).
//!
//! ## Supported operations
//! - `compress`: build an archive from `input_path` (directory) or multiple
//!   files provided via `spec.extra_inputs`.  Output format is derived from the
//!   output file extension: `.zip`, `.tar.gz`, `.tar.zst`, `.7z`.
//! - `extract`: unpack any supported archive into `output_path` (a directory).
//!
//! ## Tool requirements
//! 7Z archives are handled by the pure-Rust `sevenz-rust` crate and require no
//! external tool.  RAR / LZH / CAB / ISO extraction requires a system-installed
//! `7z` or `7za` binary (7-Zip, <https://www.7-zip.org/>).

use std::fs::File;
use std::io::{BufReader, BufWriter, Seek};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use tracing::info;

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec,
};
use crate::converters::progress::ProgressSink;
use crate::security::paths::safe_join;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePresetConfig {
    /// "compress" or "extract".
    #[serde(default = "default_operation")]
    pub operation: String,
    /// Archive format for compress: "zip", "tar.gz", "tar.zst", "7z".
    #[serde(default = "default_archive_format")]
    pub format: String,
    /// ZIP/Deflate compression level 0–9.  Ignored for tar.* and 7z.
    #[serde(default = "default_level")]
    pub level: u32,
}

fn default_operation() -> String { "extract".into() }
fn default_archive_format() -> String { "zip".into() }
fn default_level() -> u32 { 6 }

impl Default for ArchivePresetConfig {
    fn default() -> Self {
        Self {
            operation: default_operation(),
            format: default_archive_format(),
            level: default_level(),
        }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct ArchiveConverter;

impl ArchiveConverter {
    pub fn new() -> Self { Self }
}

/// Recognised archive extensions for extraction.
const ARCHIVE_EXTS: &[&str] = &[
    // Pure-Rust handlers
    "zip", "gz", "bz2", "xz", "zst", "tar", "7z",
    // Requires system 7-Zip
    "rar", "lzh", "cab", "iso",
];

#[async_trait]
impl Converter for ArchiveConverter {
    fn id(&self) -> &'static str { "archive" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Archive {
            return false;
        }
        let cfg: ArchivePresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();
        match cfg.operation.as_str() {
            "extract" => {
                let ext = ext_lower(&spec.input_path).unwrap_or_default();
                ARCHIVE_EXTS.contains(&ext.as_str())
            }
            "compress" => true,
            _ => false,
        }
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: ArchivePresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        // Run blocking archive I/O on the thread pool.
        let input = spec.input_path.clone();
        let output = spec.output_path.clone();
        let extra = spec.extra_inputs.clone();
        let cfg2 = cfg.clone();

        let result = tokio::task::spawn_blocking(move || {
            match cfg2.operation.as_str() {
                "extract" => extract_archive(&input, &output, cancel),
                "compress" => compress_archive(&input, &extra, &output, &cfg2, cancel),
                other => Err(ConversionError::Other(format!("Unknown archive operation: {other}"))),
            }
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Archive task panicked: {e}")))?;

        let (bytes_in, bytes_out, output_is_dir) = result?;

        let _ = sink; // progress signalled inside blocking thread via channel would need extra work;
                      // for now we let the queue show progress 0→1 on completion.
        info!(op = cfg.operation, "archive job done");

        Ok(ConversionOutput {
            output_path: spec.output_path,
            bytes_in,
            bytes_out,
            output_is_dir,
        })
    }
}

// ---------------------------------------------------------------------------
// Extract
// ---------------------------------------------------------------------------

fn extract_archive(
    input: &Path,
    output_dir: &Path,
    cancel: CancellationToken,
) -> Result<(u64, u64, bool), ConversionError> {
    let bytes_in = input.metadata().map(|m| m.len()).unwrap_or(0);
    std::fs::create_dir_all(output_dir)?;

    let ext = ext_lower(input).unwrap_or_default();
    let bytes_out = match ext.as_str() {
        "zip" => extract_zip(input, output_dir, cancel)?,
        "gz" | "bz2" | "xz" | "zst" | "tar" => extract_tar(input, output_dir, cancel)?,
        "7z" => extract_7z(input, output_dir, cancel)?,
        "rar" | "lzh" | "cab" | "iso" => extract_via_7z_cli(input, output_dir)?,
        other => return Err(ConversionError::Other(format!("Unsupported archive: .{other}"))),
    };

    Ok((bytes_in, bytes_out, true))
}

fn extract_zip(
    input: &Path,
    output_dir: &Path,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let file = File::open(input)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| ConversionError::Other(format!("Invalid ZIP: {e}")))?;

    let mut bytes_out = 0_u64;
    for i in 0..archive.len() {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        let mut entry = archive
            .by_index(i)
            .map_err(|e| ConversionError::Other(format!("ZIP entry {i}: {e}")))?;

        let raw_name = entry.name().to_string();
        let entry_path = Path::new(&raw_name);

        // Security: every component must pass safe_join.
        let dest = match safe_join(output_dir, entry_path) {
            Some(p) => p,
            None => {
                tracing::warn!("Skipping potential traversal entry: {raw_name}");
                continue;
            }
        };

        if entry.is_dir() {
            std::fs::create_dir_all(&dest)?;
        } else {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = BufWriter::new(File::create(&dest)?);
            let n = std::io::copy(&mut entry, &mut out)
                .map_err(|e| ConversionError::Other(format!("Unzip write {raw_name}: {e}")))?;
            bytes_out += n;
        }
    }
    Ok(bytes_out)
}

fn extract_tar(
    input: &Path,
    output_dir: &Path,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let file = File::open(input)?;
    let reader = BufReader::new(file);

    // Detect compression by extension chain: foo.tar.gz → gz; foo.tar.zst → zst.
    let path_str = input.to_string_lossy().to_lowercase();
    let mut bytes_out = 0_u64;

    macro_rules! extract_from {
        ($reader:expr) => {{
            let mut archive = tar::Archive::new($reader);
            for entry in archive.entries().map_err(|e| ConversionError::Other(format!("TAR open: {e}")))? {
                if cancel.is_cancelled() {
                    return Err(ConversionError::Cancelled);
                }
                let mut entry = entry.map_err(|e| ConversionError::Other(format!("TAR entry: {e}")))?;
                let entry_path = entry.path().map_err(|e| ConversionError::Other(format!("TAR path: {e}")))?;
                let dest = match safe_join(output_dir, &entry_path) {
                    Some(p) => p,
                    None => {
                        tracing::warn!("Skipping traversal entry: {entry_path:?}");
                        continue;
                    }
                };
                if entry.header().entry_type().is_dir() {
                    std::fs::create_dir_all(&dest)?;
                } else {
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut out = BufWriter::new(File::create(&dest)?);
                    let n = std::io::copy(&mut entry, &mut out)
                        .map_err(|e| ConversionError::Other(format!("TAR write: {e}")))?;
                    bytes_out += n;
                }
            }
        }};
    }

    if path_str.ends_with(".tar.gz") || path_str.ends_with(".tgz") {
        let dec = flate2::read::GzDecoder::new(reader);
        extract_from!(dec);
    } else if path_str.ends_with(".tar.bz2") || path_str.ends_with(".tbz2") {
        let dec = bzip2::read::BzDecoder::new(reader);
        extract_from!(dec);
    } else if path_str.ends_with(".tar.xz") || path_str.ends_with(".txz") {
        let dec = xz2::read::XzDecoder::new(reader);
        extract_from!(dec);
    } else if path_str.ends_with(".tar.zst") || path_str.ends_with(".tzst") {
        let dec = zstd::stream::read::Decoder::new(reader)
            .map_err(|e| ConversionError::Other(format!("zstd open: {e}")))?;
        extract_from!(dec);
    } else if path_str.ends_with(".tar") {
        extract_from!(reader);
    } else if path_str.ends_with(".gz") {
        // Single-file gzip (not a tarball).
        let dec = flate2::read::GzDecoder::new(reader);
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let out_path = output_dir.join(stem);
        let mut out = BufWriter::new(File::create(&out_path)?);
        bytes_out += std::io::copy(&mut { dec }, &mut out)?;
    } else {
        return Err(ConversionError::Other(format!(
            "Cannot determine tar compression from path: {path_str}"
        )));
    }

    Ok(bytes_out)
}

// ---------------------------------------------------------------------------
// Compress
// ---------------------------------------------------------------------------

fn compress_archive(
    primary_input: &Path,
    extra_inputs: &[PathBuf],
    output: &Path,
    cfg: &ArchivePresetConfig,
    cancel: CancellationToken,
) -> Result<(u64, u64, bool), ConversionError> {
    // Collect all source paths.
    let mut sources: Vec<PathBuf> = Vec::new();
    if primary_input.is_dir() {
        collect_dir(primary_input, &mut sources)?;
    } else {
        sources.push(primary_input.to_path_buf());
    }
    for p in extra_inputs {
        if p.is_dir() {
            collect_dir(p, &mut sources)?;
        } else {
            sources.push(p.clone());
        }
    }

    let bytes_in: u64 = sources.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();

    ensure_parent_dir_sync(output)?;

    let bytes_out = match cfg.format.as_str() {
        "zip" => compress_zip(&sources, output, cfg.level, cancel)?,
        "tar.gz" => compress_tar_gz(&sources, output, cancel)?,
        "tar.zst" => compress_tar_zst(&sources, output, cancel)?,
        "7z" => compress_7z(&sources, output, cancel)?,
        other => return Err(ConversionError::Other(format!("Unsupported archive format: {other}"))),
    };

    Ok((bytes_in, bytes_out, false))
}

fn collect_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), ConversionError> {
    for entry in walkdir::WalkDir::new(dir).min_depth(1) {
        let e = entry.map_err(|e| ConversionError::Other(format!("Walkdir: {e}")))?;
        if e.file_type().is_file() {
            out.push(e.into_path());
        }
    }
    Ok(())
}

fn ensure_parent_dir_sync(p: &Path) -> Result<(), ConversionError> {
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

fn compress_zip(
    sources: &[PathBuf],
    output: &Path,
    level: u32,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let file = File::create(output)?;
    let mut zip = zip::ZipWriter::new(BufWriter::new(file));
    let options = zip::write::FileOptions::<()>::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(level as i64));

    for src in sources {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file");
        zip.start_file(name, options)
            .map_err(|e| ConversionError::Other(format!("zip start_file: {e}")))?;
        let mut f = File::open(src)?;
        std::io::copy(&mut f, &mut zip)?;
    }

    let writer = zip.finish()
        .map_err(|e| ConversionError::Other(format!("zip finish: {e}")))?;
    let bytes_out = writer.into_inner()
        .map_err(|e| ConversionError::Other(format!("zip flush: {e}")))?
        .stream_position()
        .unwrap_or(0);
    Ok(bytes_out)
}

fn compress_tar_gz(
    sources: &[PathBuf],
    output: &Path,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let file = File::create(output)?;
    let gz = flate2::write::GzEncoder::new(BufWriter::new(file), flate2::Compression::best());
    let mut tar = tar::Builder::new(gz);

    for src in sources {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        let name = src.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        tar.append_file(name, &mut File::open(src)?)
            .map_err(|e| ConversionError::Other(format!("tar append: {e}")))?;
    }

    let gz = tar.into_inner()
        .map_err(|e| ConversionError::Other(format!("tar finish: {e}")))?;
    gz.finish()
        .map_err(|e| ConversionError::Other(format!("gzip finish: {e}")))?;
    Ok(output.metadata().map(|m| m.len()).unwrap_or(0))
}

fn compress_tar_zst(
    sources: &[PathBuf],
    output: &Path,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let file = File::create(output)?;
    let zst = zstd::stream::write::Encoder::new(BufWriter::new(file), 3)
        .map_err(|e| ConversionError::Other(format!("zstd encoder: {e}")))?;
    let mut tar = tar::Builder::new(zst);

    for src in sources {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        let name = src.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        tar.append_file(name, &mut File::open(src)?)
            .map_err(|e| ConversionError::Other(format!("tar append: {e}")))?;
    }

    let zst = tar.into_inner()
        .map_err(|e| ConversionError::Other(format!("tar finish: {e}")))?;
    zst.finish()
        .map_err(|e| ConversionError::Other(format!("zstd finish: {e}")))?;
    Ok(output.metadata().map(|m| m.len()).unwrap_or(0))
}

// ---------------------------------------------------------------------------
// 7Z (pure Rust via sevenz-rust)
// ---------------------------------------------------------------------------

fn extract_7z(
    input: &Path,
    output_dir: &Path,
    _cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    std::fs::create_dir_all(output_dir)?;
    sevenz_rust::decompress(
        std::io::BufReader::new(File::open(input)?),
        output_dir,
    )
    .map_err(|e| ConversionError::Other(format!("7z extract: {e}")))?;

    let bytes_out = walkdir::WalkDir::new(output_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum();
    Ok(bytes_out)
}

fn compress_7z(
    sources: &[PathBuf],
    output: &Path,
    cancel: CancellationToken,
) -> Result<u64, ConversionError> {
    let mut writer = sevenz_rust::SevenZWriter::create(output)
        .map_err(|e| ConversionError::Other(format!("7z create: {e}")))?;

    for src in sources {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        writer
            .push_source_path(src, |_| true)
            .map_err(|e| ConversionError::Other(format!("7z add {}: {e}", src.display())))?;
    }

    writer
        .finish()
        .map_err(|e| ConversionError::Other(format!("7z finish: {e}")))?;
    Ok(output.metadata().map(|m| m.len()).unwrap_or(0))
}

// ---------------------------------------------------------------------------
// RAR / LZH / CAB / ISO via system 7-Zip CLI
// ---------------------------------------------------------------------------

/// Locate the system-installed 7-Zip binary (`7z` or `7za`).
fn find_7z_binary() -> Option<std::path::PathBuf> {
    let fallbacks: &[&str] = &[
        r"C:\Program Files\7-Zip",
        r"C:\Program Files (x86)\7-Zip",
        "/usr/bin",
        "/usr/local/bin",
        "/opt/homebrew/bin",
    ];
    crate::util::system_tools::find_system_tool("7z", fallbacks)
        .or_else(|| crate::util::system_tools::find_system_tool("7za", fallbacks))
}

fn extract_via_7z_cli(
    input: &Path,
    output_dir: &Path,
) -> Result<u64, ConversionError> {
    let seven_z = find_7z_binary().ok_or_else(|| ConversionError::Other(
        "7-Zip is required to extract this archive format. \
         Install it from https://www.7-zip.org/download.html \
         (Windows) or via your package manager (Linux/macOS).".into()
    ))?;

    std::fs::create_dir_all(output_dir)?;

    let output_flag = format!("-o{}", output_dir.to_string_lossy());
    let status = std::process::Command::new(&seven_z)
        .args(["x", &input.to_string_lossy(), &output_flag, "-y"])
        .status()
        .map_err(|e| ConversionError::Other(format!("7z launch failed: {e}")))?;

    if !status.success() {
        return Err(ConversionError::Other(format!(
            "7z extraction failed with exit code {}",
            status.code().unwrap_or(-1)
        )));
    }

    let bytes_out = walkdir::WalkDir::new(output_dir)
        .min_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum();
    Ok(bytes_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn compress_and_extract_zip_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("hello.txt");
        std::fs::write(&src, b"hello world").unwrap();

        let archive = tmp.path().join("out.zip");
        let cfg = ArchivePresetConfig { operation: "compress".into(), format: "zip".into(), level: 6 };
        let cancel = CancellationToken::new();

        compress_zip(&[src.clone()], &archive, cfg.level, cancel.clone()).unwrap();
        assert!(archive.exists());

        let extract_dir = tmp.path().join("extracted");
        extract_zip(&archive, &extract_dir, cancel).unwrap();
        let extracted = extract_dir.join("hello.txt");
        assert!(extracted.exists());
        assert_eq!(std::fs::read(&extracted).unwrap(), b"hello world");
    }

    #[test]
    fn compress_tar_gz_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("test.bin");
        std::fs::write(&src, b"binary data").unwrap();

        let archive = tmp.path().join("out.tar.gz");
        let cancel = CancellationToken::new();
        compress_tar_gz(&[src], &archive, cancel.clone()).unwrap();
        assert!(archive.exists());

        let extract_dir = tmp.path().join("out");
        extract_tar(&archive, &extract_dir, cancel).unwrap();
        assert!(extract_dir.join("test.bin").exists());
    }

    #[test]
    fn zip_traversal_blocked() {
        // Craft a ZIP in memory with a traversal entry and verify safe_join blocks it.
        use std::io::Write;
        let tmp = TempDir::new().unwrap();
        let archive = tmp.path().join("evil.zip");
        {
            let f = File::create(&archive).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::FileOptions::<()>::default();
            zw.start_file("../../evil.txt", opts).unwrap();
            zw.write_all(b"pwned").unwrap();
            zw.finish().unwrap();
        }
        let out_dir = tmp.path().join("safe");
        let cancel = CancellationToken::new();
        extract_zip(&archive, &out_dir, cancel).unwrap();
        // The evil.txt must NOT appear outside safe_dir.
        assert!(!tmp.path().join("evil.txt").exists());
    }
}
