//! Built-in preset definitions and seed logic.
//!
//! Each preset is a small JSON blob keyed by `id`. Built-ins are upserted on
//! startup so a release can update them; user-created presets are untouched.

use serde_json::json;
use sqlx::SqlitePool;

use crate::db::presets;

pub async fn seed_builtins(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let builtins = [
        // Image
        (
            "img-webp-web",
            "Image → WebP for Web",
            "image",
            json!({"format": "webp", "quality": 80, "max_width": 1920}),
        ),
        (
            "img-jpeg-share",
            "Image → JPEG (share-friendly)",
            "image",
            json!({"format": "jpg", "quality": 82, "max_width": 2048}),
        ),
        (
            "img-png-lossless",
            "Image → PNG (lossless, optimised)",
            "image",
            json!({"format": "png", "png_level": 4}),
        ),
        (
            "img-avif-archive",
            "Image → AVIF (small archive)",
            "image",
            json!({"format": "avif", "quality": 60, "avif_speed": 6}),
        ),
        // Video
        (
            "vid-mp4-1080",
            "Video → MP4 (H.264 1080p)",
            "video",
            json!({
                "video_codec": "libx264",
                "preset": "medium",
                "crf": 23,
                "max_height": 1080,
                "audio_codec": "aac",
                "audio_bitrate": "160k"
            }),
        ),
        (
            "vid-webm-vp9",
            "Video → WebM (VP9, web)",
            "video",
            json!({
                "video_codec": "libvpx-vp9",
                "crf": 31,
                "video_bitrate": "0",
                "audio_codec": "libopus",
                "audio_bitrate": "128k"
            }),
        ),
        // Audio
        (
            "aud-mp3-192",
            "Audio → MP3 (192 kbps)",
            "audio",
            json!({"audio_codec": "libmp3lame", "audio_bitrate": "192k"}),
        ),
        (
            "aud-opus-128",
            "Audio → Opus (128 kbps)",
            "audio",
            json!({"audio_codec": "libopus", "audio_bitrate": "128k"}),
        ),
        // Image - additional output formats (added with Phase 7)
        (
            "img-gif-web",
            "Image → GIF (web, 800 px wide)",
            "image",
            json!({"format": "gif", "max_width": 800}),
        ),
        (
            "img-bmp-compat",
            "Image → BMP (legacy compatibility)",
            "image",
            json!({"format": "bmp"}),
        ),
        (
            "img-tiff-archive",
            "Image → TIFF (archival, with metadata)",
            "image",
            json!({"format": "tiff", "keep_metadata": true}),
        ),
        (
            "img-ico-app",
            "Image → ICO (app icon, 256 px)",
            "image",
            json!({"format": "ico", "max_width": 256, "max_height": 256}),
        ),
        (
            "img-thumbnail",
            "Image → WebP thumbnail (256 px)",
            "image",
            json!({"format": "webp", "quality": 75, "max_width": 256, "max_height": 256}),
        ),
        // RAW camera development
        (
            "raw-to-jpeg",
            "RAW camera → JPEG (quick develop, 90 q)",
            "image",
            json!({"format": "jpg", "quality": 90, "max_width": 4096}),
        ),
        (
            "raw-to-tiff",
            "RAW camera → TIFF (archival, with metadata)",
            "image",
            json!({"format": "tiff", "keep_metadata": true}),
        ),
        // HEIC / HEIF (Apple)
        (
            "heic-to-jpeg",
            "HEIC/HEIF → JPEG (share-friendly)",
            "image",
            json!({"format": "jpg", "quality": 88, "max_width": 2048}),
        ),
        (
            "heic-to-png",
            "HEIC/HEIF → PNG (lossless)",
            "image",
            json!({"format": "png", "png_level": 4}),
        ),
        // SVG rasterisation
        (
            "svg-to-png",
            "SVG → PNG (96 dpi, screen)",
            "image",
            json!({"format": "png", "svg_dpi": 96.0, "png_level": 4}),
        ),
        (
            "svg-to-png-hi",
            "SVG → PNG (144 dpi, HiDPI / Retina)",
            "image",
            json!({"format": "png", "svg_dpi": 144.0, "png_level": 4}),
        ),
        // ---- ICNS / EPS / PSD new in Phase 13 ----
        (
            "img-icns-app",
            "Image → ICNS (macOS app icon)",
            "image",
            json!({"format": "icns"}),
        ),
        (
            "img-eps-print",
            "Image → EPS (print-ready PostScript)",
            "image",
            json!({"format": "eps", "quality": 95}),
        ),
        // ---- PDF ----
        (
            "pdf-to-png-150dpi",
            "PDF → PNG pages (150 dpi)",
            "pdf",
            json!({"direction": "to_images", "image_format": "png", "dpi": 150}),
        ),
        (
            "pdf-to-jpg-150dpi",
            "PDF → JPEG pages (150 dpi)",
            "pdf",
            json!({"direction": "to_images", "image_format": "jpg", "dpi": 150, "quality": 85}),
        ),
        (
            "img-to-pdf-a4",
            "Image(s) → PDF (A4)",
            "pdf",
            json!({"direction": "to_pdf", "page_size": "a4", "quality": 90}),
        ),
        (
            "img-to-pdf-letter",
            "Image(s) → PDF (Letter)",
            "pdf",
            json!({"direction": "to_pdf", "page_size": "letter", "quality": 90}),
        ),
        // ---- Archive ----
        (
            "archive-extract",
            "Archive → Extract (auto-detect format)",
            "archive",
            json!({"operation": "extract"}),
        ),
        (
            "archive-zip-normal",
            "Files → ZIP (normal compression)",
            "archive",
            json!({"operation": "compress", "format": "zip", "level": 6}),
        ),
        (
            "archive-tgz",
            "Files → TAR.GZ",
            "archive",
            json!({"operation": "compress", "format": "tar.gz"}),
        ),
        (
            "archive-zst",
            "Files → TAR.ZST (fast, small)",
            "archive",
            json!({"operation": "compress", "format": "tar.zst"}),
        ),
        // ---- Font ----
        (
            "font-to-woff",
            "Font → WOFF1 (web-optimised)",
            "font",
            json!({"target_format": "woff"}),
        ),
        (
            "font-woff-to-ttf",
            "WOFF1 → TTF (desktop font)",
            "font",
            json!({"target_format": "ttf"}),
        ),
        // ---- Spreadsheet ----
        (
            "xlsx-to-csv",
            "XLSX/ODS → CSV",
            "spreadsheet",
            json!({"target_format": "csv"}),
        ),
        (
            "csv-to-xlsx",
            "CSV → XLSX",
            "spreadsheet",
            json!({"target_format": "xlsx"}),
        ),
        (
            "csv-to-tsv",
            "CSV ↔ TSV conversion",
            "spreadsheet",
            json!({"target_format": "tsv"}),
        ),
        // ---- Documents (Pandoc) ----
        (
            "doc-md-to-html",
            "Markdown → HTML (standalone)",
            "document",
            json!({"from_format": "markdown", "to_format": "html", "standalone": true}),
        ),
        (
            "doc-md-to-docx",
            "Markdown → DOCX",
            "document",
            json!({"from_format": "markdown", "to_format": "docx", "standalone": true}),
        ),
        (
            "doc-docx-to-md",
            "DOCX → Markdown",
            "document",
            json!({"from_format": "docx", "to_format": "markdown", "standalone": false}),
        ),
        (
            "doc-html-to-md",
            "HTML → Markdown",
            "document",
            json!({"from_format": "html", "to_format": "markdown", "standalone": false}),
        ),
        (
            "doc-md-to-epub",
            "Markdown → EPUB (ebook)",
            "document",
            json!({"from_format": "markdown", "to_format": "epub", "standalone": true, "toc": true}),
        ),
        (
            "doc-md-to-pdf",
            "Markdown → PDF (requires LaTeX)",
            "document",
            json!({"from_format": "markdown", "to_format": "pdf", "standalone": true, "toc": false}),
        ),
    ];

    for (id, name, kind, cfg) in builtins.iter() {
        presets::upsert_builtin(pool, id, name, kind, &cfg.to_string()).await?;
    }
    Ok(())
}
