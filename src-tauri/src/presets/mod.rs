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
            "pdf-to-txt",
            "PDF → Plain text (text layer extraction)",
            "pdf",
            json!({"direction": "to_text"}),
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
        // ---- Document presets (Phase 25) ----
        (
            "doc-md-to-rst",
            "Markdown → reStructuredText",
            "document",
            json!({"from_format": "markdown", "to_format": "rst", "standalone": false}),
        ),
        (
            "doc-md-to-latex",
            "Markdown → LaTeX (.tex)",
            "document",
            json!({"from_format": "markdown", "to_format": "latex", "standalone": true}),
        ),
        (
            "doc-md-to-man",
            "Markdown → Man page",
            "document",
            json!({"from_format": "markdown", "to_format": "man", "standalone": true}),
        ),
        (
            "doc-to-txt",
            "Document → Plain text (auto-detect format)",
            "document",
            json!({"from_format": "", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-docx-to-txt",
            "DOCX → Plain text",
            "document",
            json!({"from_format": "docx", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-odt-to-txt",
            "ODT → Plain text",
            "document",
            json!({"from_format": "odt", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-html-to-txt",
            "HTML → Plain text",
            "document",
            json!({"from_format": "html", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-latex-to-txt",
            "LaTeX → Plain text",
            "document",
            json!({"from_format": "latex", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-rst-to-txt",
            "reStructuredText → Plain text",
            "document",
            json!({"from_format": "rst", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-org-to-txt",
            "Org-mode → Plain text",
            "document",
            json!({"from_format": "org", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-adoc-to-txt",
            "AsciiDoc → Plain text",
            "document",
            json!({"from_format": "asciidoc", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-ipynb-to-txt",
            "Jupyter Notebook → Plain text",
            "document",
            json!({"from_format": "ipynb", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-pdf-to-txt",
            "PDF → Plain text via Pandoc (requires Pandoc 3.x or pdftotext)",
            "document",
            json!({"from_format": "pdf", "to_format": "plain", "standalone": false}),
        ),
        (
            "doc-docx-to-html",
            "DOCX → HTML (standalone)",
            "document",
            json!({"from_format": "docx", "to_format": "html", "standalone": true}),
        ),
        (
            "doc-html-to-docx",
            "HTML → DOCX",
            "document",
            json!({"from_format": "html", "to_format": "docx", "standalone": true}),
        ),
        (
            "doc-rst-to-html",
            "reStructuredText → HTML",
            "document",
            json!({"from_format": "rst", "to_format": "html", "standalone": true}),
        ),
        (
            "doc-md-to-asciidoc",
            "Markdown → AsciiDoc",
            "document",
            json!({"from_format": "markdown", "to_format": "asciidoc", "standalone": false}),
        ),
        // ---- Font (Phase 20) ----
        (
            "font-to-woff2",
            "Font → WOFF2 (modern web font)",
            "font",
            json!({"target_format": "woff2"}),
        ),
        (
            "font-woff2-to-ttf",
            "WOFF2 → TTF (desktop font)",
            "font",
            json!({"target_format": "ttf"}),
        ),
        (
            "font-to-eot",
            "Font → EOT (legacy IE web font)",
            "font",
            json!({"target_format": "eot"}),
        ),
        (
            "font-eot-to-ttf",
            "EOT → TTF",
            "font",
            json!({"target_format": "ttf"}),
        ),
        // ---- Archive (Phase 21) ----
        (
            "archive-7z-normal",
            "Files → 7Z (normal compression)",
            "archive",
            json!({"operation": "compress", "format": "7z"}),
        ),
        (
            "archive-extract-rar",
            "RAR → Extract (requires 7-Zip)",
            "archive",
            json!({"operation": "extract"}),
        ),
        // ---- Spreadsheet (Phase 26) ----
        (
            "xlsx-to-ods",
            "XLSX → ODS (requires LibreOffice)",
            "spreadsheet",
            json!({"target_format": "ods"}),
        ),
        (
            "ods-to-xlsx",
            "ODS → XLSX",
            "spreadsheet",
            json!({"target_format": "xlsx"}),
        ),
        // ---- Presentation (Phase 23) ----
        (
            "pres-pptx-to-pdf",
            "PPTX → PDF (requires LibreOffice)",
            "presentation",
            json!({"target_format": "pdf"}),
        ),
        (
            "pres-pptx-to-odp",
            "PPTX → ODP (requires LibreOffice)",
            "presentation",
            json!({"target_format": "odp"}),
        ),
        (
            "pres-odp-to-pptx",
            "ODP → PPTX (requires LibreOffice)",
            "presentation",
            json!({"target_format": "pptx"}),
        ),
        (
            "pres-pptx-to-images",
            "PPTX → PNG slides (requires LibreOffice)",
            "presentation",
            json!({"target_format": "png"}),
        ),
        // ---- Ebook (Phase 24) ----
        (
            "ebook-epub-to-mobi",
            "EPUB → MOBI (requires Calibre)",
            "ebook",
            json!({"target_format": "mobi"}),
        ),
        (
            "ebook-mobi-to-epub",
            "MOBI → EPUB (requires Calibre)",
            "ebook",
            json!({"target_format": "epub"}),
        ),
        (
            "ebook-epub-to-pdf",
            "EPUB → PDF (requires Calibre)",
            "ebook",
            json!({"target_format": "pdf"}),
        ),
        (
            "ebook-cbr-to-epub",
            "CBR/CBZ → EPUB comic (requires Calibre)",
            "ebook",
            json!({"target_format": "epub"}),
        ),
        (
            "ebook-azw-to-epub",
            "AZW/MOBI → EPUB (requires Calibre)",
            "ebook",
            json!({"target_format": "epub", "embed_fonts": true}),
        ),
        // ---- Vector (Phase 27) ----
        (
            "vec-svg-to-png-96",
            "SVG → PNG (96 dpi, requires Inkscape)",
            "vector",
            json!({"target_format": "png", "dpi": 96}),
        ),
        (
            "vec-svg-to-png-300",
            "SVG → PNG (300 dpi print, requires Inkscape)",
            "vector",
            json!({"target_format": "png", "dpi": 300}),
        ),
        (
            "vec-svg-to-pdf",
            "SVG → PDF (requires Inkscape)",
            "vector",
            json!({"target_format": "pdf", "dpi": 96}),
        ),
        (
            "vec-eps-to-svg",
            "EPS → SVG (requires Inkscape)",
            "vector",
            json!({"target_format": "svg", "dpi": 96}),
        ),

        // ==================================================================
        // Fase 10: Extended video presets (H.265, AV1, MOV, MKV)
        // ==================================================================
        (
            "vid-mp4-h265-1080",
            "Video → MP4 H.265 1080p",
            "video",
            json!({"video_codec": "libx265", "preset": "medium", "crf": 28, "max_height": 1080, "audio_codec": "aac", "audio_bitrate": "160k", "container": "mp4"}),
        ),
        (
            "vid-mp4-h265-720",
            "Video → MP4 H.265 720p",
            "video",
            json!({"video_codec": "libx265", "preset": "medium", "crf": 28, "max_height": 720, "audio_codec": "aac", "audio_bitrate": "128k", "container": "mp4"}),
        ),
        (
            "vid-mp4-av1-1080",
            "Video → MP4 AV1 1080p (slow encode)",
            "video",
            json!({"video_codec": "libsvtav1", "crf": 35, "preset": "8", "max_height": 1080, "audio_codec": "libopus", "audio_bitrate": "128k", "container": "mp4"}),
        ),
        (
            "vid-mov-h264",
            "Video → MOV H.264",
            "video",
            json!({"video_codec": "libx264", "preset": "medium", "crf": 23, "audio_codec": "aac", "audio_bitrate": "192k", "container": "mov"}),
        ),
        (
            "vid-mkv-h265",
            "Video → MKV H.265 (high quality)",
            "video",
            json!({"video_codec": "libx265", "preset": "slow", "crf": 24, "audio_codec": "libopus", "audio_bitrate": "192k", "container": "mkv"}),
        ),
        (
            "vid-webm-vp9-1080",
            "Video → WebM VP9 1080p",
            "video",
            json!({"video_codec": "libvpx-vp9", "crf": 31, "video_bitrate": "0", "max_height": 1080, "audio_codec": "libopus", "audio_bitrate": "128k", "container": "webm"}),
        ),
        // Video → Audio extraction (Fase 10)
        (
            "vid-extract-mp3",
            "Video → Extract audio as MP3",
            "audio",
            json!({"audio_codec": "libmp3lame", "audio_bitrate": "192k"}),
        ),
        (
            "vid-extract-aac",
            "Video → Extract audio as AAC/M4A",
            "audio",
            json!({"audio_codec": "aac", "audio_bitrate": "256k"}),
        ),

        // ==================================================================
        // Fase 11: Extended audio presets
        // ==================================================================
        (
            "aud-flac-lossless",
            "Audio → FLAC (lossless)",
            "audio",
            json!({"audio_codec": "flac"}),
        ),
        (
            "aud-wav-pcm",
            "Audio → WAV PCM 16-bit 44.1 kHz",
            "audio",
            json!({"audio_codec": "pcm_s16le", "sample_rate": 44100}),
        ),
        (
            "aud-aac-256",
            "Audio → AAC 256k (high quality)",
            "audio",
            json!({"audio_codec": "aac", "audio_bitrate": "256k"}),
        ),
        (
            "aud-ogg-192",
            "Audio → OGG Vorbis 192k",
            "audio",
            json!({"audio_codec": "libvorbis", "audio_bitrate": "192k"}),
        ),
        (
            "aud-alac",
            "Audio → ALAC (Apple Lossless, M4A)",
            "audio",
            json!({"audio_codec": "alac"}),
        ),
        (
            "aud-mp3-320",
            "Audio → MP3 320k (maximum quality)",
            "audio",
            json!({"audio_codec": "libmp3lame", "audio_bitrate": "320k"}),
        ),
        (
            "aud-mono-voice",
            "Audio → Mono voice (Opus 32k, 16 kHz)",
            "audio",
            json!({"audio_codec": "libopus", "audio_bitrate": "32k", "channels": 1, "sample_rate": 16000}),
        ),

        // ==================================================================
        // Fase 12: PDF merge
        // ==================================================================
        (
            "pdf-merge",
            "PDF → Merge multiple PDFs into one",
            "pdf",
            json!({"direction": "merge_pdf", "dpi": 200, "quality": 90, "page_size": "fit"}),
        ),
        (
            "pdf-to-webp-150dpi",
            "PDF → WebP images (150 dpi)",
            "pdf",
            json!({"direction": "to_images", "image_format": "webp", "dpi": 150, "quality": 85}),
        ),

        // ==================================================================
        // Fase 13: Video → GIF (2-pass) and video thumbnails
        // ==================================================================
        (
            "vid-to-gif-480",
            "Video → GIF 480 px wide (10 fps, palette)",
            "video",
            json!({"gif_palette": true, "gif_fps": 10, "max_width": 480, "container": "gif"}),
        ),
        (
            "vid-to-gif-320",
            "Video → GIF 320 px wide (8 fps, palette)",
            "video",
            json!({"gif_palette": true, "gif_fps": 8, "max_width": 320, "container": "gif"}),
        ),
        (
            "vid-thumbnail",
            "Video → Thumbnail at 3 s (JPEG)",
            "video",
            json!({"vframes": 1, "trim_start_sec": 3.0, "container": "jpg"}),
        ),

        // ==================================================================
        // Fase 15: Social media image presets (cover resize mode)
        // ==================================================================
        (
            "img-instagram-square",
            "Image → Instagram square (1080x1080)",
            "image",
            json!({"format": "jpg", "quality": 85, "max_width": 1080, "max_height": 1080, "resize_mode": "cover"}),
        ),
        (
            "img-instagram-portrait",
            "Image → Instagram portrait (1080x1350)",
            "image",
            json!({"format": "jpg", "quality": 85, "max_width": 1080, "max_height": 1350, "resize_mode": "cover"}),
        ),
        (
            "img-og-image",
            "Image → Open Graph / Facebook (1200x630)",
            "image",
            json!({"format": "jpg", "quality": 85, "max_width": 1200, "max_height": 630, "resize_mode": "cover"}),
        ),
        (
            "img-twitter-header",
            "Image → Twitter / X header (1500x500)",
            "image",
            json!({"format": "jpg", "quality": 85, "max_width": 1500, "max_height": 500, "resize_mode": "cover"}),
        ),
        (
            "img-banner-hd",
            "Image → HD banner 1920x1080 (black letterbox)",
            "image",
            json!({"format": "jpg", "quality": 85, "max_width": 1920, "max_height": 1080, "resize_mode": "pad", "background_color": "#000000"}),
        ),
        (
            "img-youtube-thumbnail",
            "Image → YouTube thumbnail (1280x720)",
            "image",
            json!({"format": "jpg", "quality": 90, "max_width": 1280, "max_height": 720, "resize_mode": "cover"}),
        ),

        // ==================================================================
        // Fase 16: Audio / video trim presets
        // ==================================================================
        (
            "vid-clip-720p-30s",
            "Video → Clip first 30 s (720p MP4)",
            "video",
            json!({"video_codec": "libx264", "crf": 23, "max_height": 720, "audio_codec": "aac", "trim_duration_sec": 30.0, "container": "mp4"}),
        ),
        (
            "aud-trim-first-60s",
            "Audio → First 60 s (MP3)",
            "audio",
            json!({"audio_codec": "libmp3lame", "audio_bitrate": "192k", "trim_duration_sec": 60.0}),
        ),
        (
            "aud-normalize",
            "Audio → Normalize loudness (EBU R128, MP3)",
            "audio",
            json!({"audio_codec": "libmp3lame", "audio_bitrate": "192k", "normalize_audio": true}),
        ),
        (
            "aud-normalize-opus",
            "Audio → Normalize loudness (EBU R128, Opus)",
            "audio",
            json!({"audio_codec": "libopus", "audio_bitrate": "128k", "normalize_audio": true}),
        ),

        // ==================================================================
        // Fase 17: Extended Pandoc formats
        // ==================================================================
        (
            "doc-docx-to-odt",
            "DOCX → ODT (LibreOffice compatible)",
            "document",
            json!({"from_format": "docx", "to_format": "odt", "standalone": true}),
        ),
        (
            "doc-odt-to-docx",
            "ODT → DOCX",
            "document",
            json!({"from_format": "odt", "to_format": "docx", "standalone": true}),
        ),
        (
            "doc-md-to-docbook",
            "Markdown → DocBook XML",
            "document",
            json!({"from_format": "markdown", "to_format": "docbook5", "standalone": true}),
        ),
        (
            "doc-md-to-jats",
            "Markdown → JATS XML (scientific)",
            "document",
            json!({"from_format": "markdown", "to_format": "jats_archiving", "standalone": true}),
        ),
        (
            "doc-md-to-mediawiki",
            "Markdown → MediaWiki markup",
            "document",
            json!({"from_format": "markdown", "to_format": "mediawiki", "standalone": false}),
        ),
        (
            "doc-md-to-textile",
            "Markdown → Textile",
            "document",
            json!({"from_format": "markdown", "to_format": "textile", "standalone": false}),
        ),
        (
            "doc-md-to-opml",
            "Markdown → OPML outline",
            "document",
            json!({"from_format": "markdown", "to_format": "opml", "standalone": true}),
        ),
        (
            "doc-ipynb-to-md",
            "Jupyter Notebook → Markdown",
            "document",
            json!({"from_format": "ipynb", "to_format": "markdown", "standalone": false}),
        ),
        (
            "doc-md-to-ipynb",
            "Markdown → Jupyter Notebook",
            "document",
            json!({"from_format": "markdown", "to_format": "ipynb", "standalone": true}),
        ),
        (
            "doc-md-to-html-toc",
            "Markdown → HTML with numbered TOC",
            "document",
            json!({"from_format": "markdown", "to_format": "html", "standalone": true, "toc": true, "toc_depth": 3, "number_sections": true}),
        ),
    ];

    for (id, name, kind, cfg) in builtins.iter() {
        presets::upsert_builtin(pool, id, name, kind, &cfg.to_string()).await?;
    }
    Ok(())
}
