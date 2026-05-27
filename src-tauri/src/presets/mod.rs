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
        // JPEG XL
        (
            "jxl-to-webp",
            "JPEG XL → WebP (modern web)",
            "image",
            json!({"format": "webp", "quality": 82}),
        ),
    ];

    for (id, name, kind, cfg) in builtins.iter() {
        presets::upsert_builtin(pool, id, name, kind, &cfg.to_string()).await?;
    }
    Ok(())
}
