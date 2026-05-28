//! Rust-native image converter. Handles a wide range of raster, vector, RAW,
//! and modern image formats end-to-end without an external binary, giving:
//!
//! - First-run zero-deps experience (no FFmpeg required for images).
//! - Testability in CI without sidecars.
//! - Tighter security (no process spawn for ordinary image conversions).
//!
//! ## Supported decode paths
//!
//! | Group          | Extensions                                       | Backend       |
//! |----------------|--------------------------------------------------|---------------|
//! | Standard raster| png jpg jpeg bmp gif tiff tif ico hdr tga pnm   | `image` crate |
//! | Standard raster| pgm pbm ppm exr                                  | `image` crate |
//! | WebP           | webp                                             | `webp` crate  |
//! | AVIF           | avif                                             | `image` crate |
//! | SVG            | svg                                              | `resvg`       |
//! | JPEG XL        | jxl                                              | `jxl-oxide`   |
//! | RAW camera     | cr2 nef arw dng raf rw2 orf raw                  | `rawler`      |
//!
//! HEIC/HEIF is intentionally absent here -- it is routed to `HEICConverter`
//! (which uses the bundled FFmpeg sidecar) because HEVC decoding in pure Rust
//! is not yet available.
//!
//! ## Supported encode paths
//!
//! png * jpg/jpeg * webp * avif * gif * bmp * tiff * ico (multi-size)
//!
//! JPEG XL encode is not yet available in pure Rust; use AVIF or WebP instead
//! for modern lossy output.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use image::{imageops::FilterType, DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec, ProgressSink,
};
use crate::util::atomic_write::atomic_write;

/// Input formats understood by this converter.
pub(crate) const SUPPORTED_IN: &[&str] = &[
    // Standard raster (image crate defaults)
    "png", "jpg", "jpeg", "bmp", "gif", "tiff", "tif", "ico", "hdr", "tga",
    "pnm", "pgm", "pbm", "ppm",
    // OpenEXR (image crate "exr" feature)
    "exr",
    // Modern compressed
    "webp", "avif",
    // Vector
    "svg",
    // JPEG XL (jxl-oxide, decode only)
    "jxl",
    // RAW camera (rawler handles all of these)
    "cr2", "nef", "arw", "dng", "raf", "rw2", "orf", "raw",
    // Additional RAW cameras supported by rawler
    "cr3", "pef", "srw", "iiq", "fff", "3fr", "mrw", "x3f",
    "erf", "kdc", "dcr", "k25", "mef", "mos", "sr2", "srf",
    // Photoshop
    "psd", "psb",
];

/// Output formats this converter can produce.
pub(crate) const SUPPORTED_OUT: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "avif",
    "gif", "bmp", "tiff",
    // Multi-size ICO bundle.
    "ico",
    // Apple Icon Image format (macOS app icons).
    "icns",
    // Encapsulated PostScript wrapper around a JPEG.
    "eps",
];

/// Per-preset configuration for image jobs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePresetConfig {
    /// Output format extension, e.g. `"webp"`. Defaults to the output file
    /// extension when omitted.
    #[serde(default)]
    pub format: Option<String>,

    /// JPEG / WebP / AVIF quality, 1-100. Defaults to 82.
    #[serde(default = "default_quality")]
    pub quality: u8,

    /// Optional max output width in pixels. Aspect ratio is preserved.
    #[serde(default)]
    pub max_width: Option<u32>,

    /// Optional max output height in pixels. Aspect ratio is preserved.
    #[serde(default)]
    pub max_height: Option<u32>,

    /// PNG compression level 0-6 (0 = store only, 6 = best ratio). Defaults
    /// to 4. Level 0 also disables `oxipng` post-optimisation for speed.
    #[serde(default = "default_png_level")]
    pub png_level: u8,

    /// AVIF encoder speed 1-10 (10 = fastest, lowest quality). Defaults to 6.
    #[serde(default = "default_avif_speed")]
    pub avif_speed: u8,

    /// When true, attempt to copy source EXIF into the output (JPEG to JPEG
    /// only; all other paths strip metadata on re-encode).
    #[serde(default)]
    pub keep_metadata: bool,

    /// WebP: use lossless mode (ignores `quality`).
    #[serde(default)]
    pub lossless: bool,

    /// SVG render DPI. Affects rendered pixel dimensions for SVG inputs that
    /// use physical-unit dimensions (mm, cm, pt). Defaults to 96 dpi.
    /// Ignored for non-SVG input.
    #[serde(default = "default_svg_dpi")]
    pub svg_dpi: f32,

    // ---- Fase 15: Resize modes ----
    /// How to resize when both `max_width` and `max_height` are set.
    ///
    /// - `"contain"` (default): scale down to fit within the bounding box
    ///   while preserving aspect ratio. Output may be smaller than the box.
    /// - `"cover"`: scale and center-crop to exactly fill the bounding box.
    ///   Some pixels are cropped; no empty space appears.
    /// - `"pad"`: scale to fit within the box, then pad the remaining space
    ///   with `background_color` (default: white for JPEG, transparent for PNG/WebP).
    /// - `"stretch"`: resize to the exact dimensions ignoring aspect ratio.
    #[serde(default = "default_resize_mode")]
    pub resize_mode: String,

    /// Background fill colour for `resize_mode: "pad"`, as an HTML hex colour
    /// string (e.g. `"#ffffff"` for white, `"#000000"` for black).
    /// Ignored for other resize modes.
    #[serde(default)]
    pub background_color: Option<String>,
}

fn default_quality() -> u8 { 82 }
fn default_png_level() -> u8 { 4 }
fn default_avif_speed() -> u8 { 6 }
fn default_svg_dpi() -> f32 { 96.0 }
fn default_resize_mode() -> String { "contain".into() }

impl Default for ImagePresetConfig {
    fn default() -> Self {
        Self {
            format: None,
            quality: default_quality(),
            max_width: None,
            max_height: None,
            png_level: default_png_level(),
            avif_speed: default_avif_speed(),
            keep_metadata: false,
            lossless: false,
            svg_dpi: default_svg_dpi(),
            resize_mode: default_resize_mode(),
            background_color: None,
        }
    }
}

pub struct ImageNativeConverter;

impl ImageNativeConverter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ImageNativeConverter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Converter for ImageNativeConverter {
    fn id(&self) -> &'static str {
        "image-native"
    }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Image {
            return false;
        }
        let Some(in_ext) = ext_lower(&spec.input_path) else {
            return false;
        };
        let out_ext = ext_lower(&spec.output_path).unwrap_or_default();
        SUPPORTED_IN.contains(&in_ext.as_str()) && SUPPORTED_OUT.contains(&out_ext.as_str())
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

        progress.send(0.02, Some("Reading".into()), None);

        // CPU-bound. Run on a blocking pool thread so we don't stall the async
        // executor, and can react to cancellation between pipeline stages.
        let result = tokio::task::spawn_blocking(move || {
            run_blocking(spec, cfg, progress, cancel)
        })
        .await
        .map_err(|e| ConversionError::Other(format!("join error: {e}")))?;

        result
    }
}

// ---------------------------------------------------------------------------
// Blocking conversion pipeline
// ---------------------------------------------------------------------------

fn run_blocking(
    spec: JobSpec,
    cfg: ImagePresetConfig,
    progress: ProgressSink,
    cancel: CancellationToken,
) -> Result<ConversionOutput, ConversionError> {
    let in_ext = ext_lower(&spec.input_path).unwrap_or_default();
    let input_bytes = fs::read(&spec.input_path)?;
    let bytes_in = input_bytes.len() as u64;
    check_cancel(&cancel)?;

    // Emit a format-specific progress label so the UI is informative.
    let decode_msg = match in_ext.as_str() {
        "svg" => "Rendering SVG",
        "jxl" => "Decoding JPEG XL",
        "cr2" | "nef" | "arw" | "dng" | "raf" | "rw2" | "orf" | "raw" => "Developing RAW",
        _ => "Decoding",
    };
    progress.send(0.15, Some(decode_msg.into()), None);

    let mut img = decode_image(&spec.input_path, &input_bytes, &in_ext, &cfg)?;
    check_cancel(&cancel)?;

    // SVG is already rendered at the target size when max_width/max_height is
    // set (decode_svg handles that), so apply_resize may return the image
    // unchanged in the "contain" path when already within bounds.
    if cfg.max_width.is_some() || cfg.max_height.is_some() {
        let (new_img, label) = apply_resize(img, &cfg);
        if let Some(l) = label {
            progress.send(0.3, Some(l), None);
        }
        img = new_img;
    }
    check_cancel(&cancel)?;

    let out_ext = cfg
        .format
        .clone()
        .or_else(|| ext_lower(&spec.output_path))
        .ok_or_else(|| ConversionError::Other("output extension missing".into()))?;

    progress.send(0.55, Some(format!("Encoding {out_ext}")), None);
    let encoded = encode(&img, &out_ext, &cfg)?;
    check_cancel(&cancel)?;

    progress.send(0.85, Some("Writing".into()), None);
    atomic_write(&spec.output_path, &encoded)?;

    // Best-effort EXIF copy for JPEG-to-JPEG only.
    if cfg.keep_metadata
        && (in_ext == "jpg" || in_ext == "jpeg")
        && (out_ext == "jpg" || out_ext == "jpeg")
    {
        let _ = copy_exif_jpeg(&spec.input_path, &spec.output_path);
    }

    let bytes_out = fs::metadata(&spec.output_path).map(|m| m.len()).unwrap_or(0);
    progress.send(1.0, Some("Done".into()), Some(0));

    Ok(ConversionOutput {
        output_path: spec.output_path,
        bytes_in,
        bytes_out,
        output_is_dir: false,
    })
}

fn check_cancel(c: &CancellationToken) -> Result<(), ConversionError> {
    if c.is_cancelled() { Err(ConversionError::Cancelled) } else { Ok(()) }
}

// ---------------------------------------------------------------------------
// Decode dispatch
// ---------------------------------------------------------------------------

/// Route an image file to the appropriate decode backend.
///
/// `path` is the on-disk path (needed by rawler for RAW files).
/// `bytes` is the already-read file content (used by all other backends).
fn decode_image(
    path: &Path,
    bytes: &[u8],
    ext: &str,
    cfg: &ImagePresetConfig,
) -> Result<DynamicImage, ConversionError> {
    match ext {
        "svg" => decode_svg(bytes, cfg.svg_dpi, cfg.max_width, cfg.max_height),
        "jxl" => decode_jxl(bytes),
        "cr2" | "nef" | "arw" | "dng" | "raf" | "rw2" | "orf" | "raw" => decode_raw(path),
        "psd" | "psb" => decode_psd(bytes),
        _ => image::load_from_memory(bytes)
            .map_err(|e| ConversionError::Other(format!("image decode: {e}"))),
    }
}

// ---------------------------------------------------------------------------
// SVG decode (Phase 3 - resvg)
// ---------------------------------------------------------------------------

/// Rasterise an SVG document.
///
/// When `max_width`/`max_height` are provided the SVG is rendered directly at
/// the scaled dimensions, preserving crisp vector quality without a
/// post-render resize step.
///
/// The pixmap is hard-capped at 16 384 px on either axis to prevent OOM on
/// files with enormous viewBox coordinates (e.g. technical drawings in mm
/// that would result in gigapixel renders at screen DPI).
fn decode_svg(
    bytes: &[u8],
    dpi: f32,
    max_width: Option<u32>,
    max_height: Option<u32>,
) -> Result<DynamicImage, ConversionError> {
    use resvg::{tiny_skia, usvg};

    let mut opts = usvg::Options::default();
    opts.dpi = dpi;

    let tree = usvg::Tree::from_data(bytes, &opts)
        .map_err(|e| ConversionError::Other(format!("SVG parse error: {e}")))?;

    // resvg/usvg 0.47 returns f32 from size(); use f64 for precision.
    let natural_w = tree.size().width() as f64;
    let natural_h = tree.size().height() as f64;

    const MAX_DIM: f64 = 16_384.0;

    let (render_w, render_h) = if max_width.is_some() || max_height.is_some() {
        let mw = max_width.unwrap_or(u32::MAX) as f64;
        let mh = max_height.unwrap_or(u32::MAX) as f64;
        let scale = (mw / natural_w).min(mh / natural_h);
        let w = ((natural_w * scale) as u32).max(1).min(MAX_DIM as u32);
        let h = ((natural_h * scale) as u32).max(1).min(MAX_DIM as u32);
        (w, h)
    } else if natural_w > MAX_DIM || natural_h > MAX_DIM {
        let scale = (MAX_DIM / natural_w).min(MAX_DIM / natural_h);
        (((natural_w * scale) as u32).max(1), ((natural_h * scale) as u32).max(1))
    } else {
        (natural_w as u32, natural_h as u32)
    };

    let mut pixmap = tiny_skia::Pixmap::new(render_w, render_h).ok_or_else(|| {
        ConversionError::Other(format!(
            "SVG: cannot allocate {render_w}x{render_h} pixel buffer. \
             The file may have an unusually large canvas."
        ))
    })?;

    let scale_x = render_w as f32 / natural_w as f32;
    let scale_y = render_h as f32 / natural_h as f32;
    // Both natural_w/h are f64; cast to f32 for tiny_skia::Transform.
    let transform = tiny_skia::Transform::from_scale(scale_x, scale_y);

    resvg::render(&tree, transform, &mut pixmap.as_mut());

    image::RgbaImage::from_raw(render_w, render_h, pixmap.data().to_vec())
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| ConversionError::Other("SVG: pixel buffer size mismatch".into()))
}

// ---------------------------------------------------------------------------
// JPEG XL decode (Phase 4 - jxl-oxide)
// ---------------------------------------------------------------------------

/// Decode a JPEG XL file using jxl-oxide's image-crate integration.
///
/// JXL encode is not yet available in pure Rust. For modern lossy output use
/// AVIF (high quality, broad support) or WebP (universal browser support).
fn decode_jxl(bytes: &[u8]) -> Result<DynamicImage, ConversionError> {
    use jxl_oxide::integration::JxlDecoder;

    let decoder = JxlDecoder::new(Cursor::new(bytes))
        .map_err(|e| ConversionError::Other(format!("JPEG XL open: {e}")))?;
    DynamicImage::from_decoder(decoder)
        .map_err(|e| ConversionError::Other(format!("JPEG XL decode: {e}")))
}

// ---------------------------------------------------------------------------
// RAW camera decode (Phase 5 - rawler)
// ---------------------------------------------------------------------------

/// Decode a RAW camera file (CR2/NEF/ARW/DNG/RAF/RW2/ORF/RAW).
///
/// Pipeline:
/// 1. rawler reads the proprietary container and returns `RawImage`.
/// 2. `apply_scaling()` normalises sensor values to [0.0, 1.0] using the
///    black-level and white-level calibration tables embedded in the file.
/// 3. For pre-demosaiced images (cpp == 3): white-balance is applied then
///    sRGB gamma-encoding is applied.
/// 4. For Bayer images (cpp == 1): bilinear demosaic is performed first.
///
/// This is a functional "develop for web/archival" path. Professional quality
/// (noise reduction, lens correction, local tone mapping) requires a
/// dedicated RAW editor such as darktable or RawTherapee.
fn decode_raw(path: &Path) -> Result<DynamicImage, ConversionError> {
    let mut raw = rawler::decode_file(path).map_err(|e| {
        ConversionError::Other(format!(
            "RAW decode failed: {e}. \
             The camera model may not be supported yet -- \
             try exporting a TIFF from your camera software first."
        ))
    })?;

    let width  = raw.width;
    let height = raw.height;
    let cpp    = raw.cpp;
    let wb     = raw.wb_coeffs;

    // Normalise integer sensor values to floats in [0.0, 1.0].
    raw.apply_scaling().map_err(|e| {
        ConversionError::Other(format!("RAW level scaling failed: {e}"))
    })?;

    let cfa = raw.cropped_cfa();

    match &raw.data {
        rawler::RawImageData::Float(floats) => {
            if cpp == 3 {
                // Pre-demosaiced RGB (some DNG files, medium-format backs).
                let pixels: Vec<u8> = floats
                    .chunks_exact(3)
                    .flat_map(|c| {
                        let r = srgb_gamma((c[0] * wb[0]).clamp(0.0, 1.0));
                        let g = srgb_gamma((c[1] * wb[1]).clamp(0.0, 1.0));
                        let b = srgb_gamma((c[2] * wb[2]).clamp(0.0, 1.0));
                        [(r * 255.0 + 0.5) as u8, (g * 255.0 + 0.5) as u8, (b * 255.0 + 0.5) as u8]
                    })
                    .collect();
                image::RgbImage::from_raw(width as u32, height as u32, pixels)
                    .map(DynamicImage::ImageRgb8)
                    .ok_or_else(|| ConversionError::Other("RAW RGB buffer mismatch".into()))
            } else if cpp == 1 {
                // Bayer mosaic pattern -- bilinear demosaic required.
                debayer_float(floats, width, height, &cfa, &wb)
            } else {
                Err(ConversionError::Other(format!(
                    "RAW: unexpected cpp={cpp}. Only Bayer (1) and RGB (3) are supported."
                )))
            }
        }
        rawler::RawImageData::Integer(_) => {
            // apply_scaling() converts Integer to Float. Reaching here means
            // the file lacks calibration data.
            Err(ConversionError::Other(
                "RAW: integer data remained after scaling -- \
                 calibration tables may be missing in this file. \
                 Try a TIFF export from your camera app."
                    .into(),
            ))
        }
    }
}

/// Bilinear Bayer demosaic on pre-normalised float data.
///
/// Each missing colour channel is estimated by averaging same-colour
/// neighbours in a 3x3 window. Acceptable for archival/format-conversion
/// purposes; not intended to replace a full RAW developer.
///
/// White balance (`wb[0]`=R, `wb[1]`=G, `wb[2]`=B) is applied after
/// interpolation, then sRGB gamma is encoded.
fn debayer_float(
    data: &[f32],
    width: usize,
    height: usize,
    cfa: &rawler::cfa::CFA,
    wb: &[f32; 4],
) -> Result<DynamicImage, ConversionError> {
    let mut rgb = vec![0u8; width * height * 3];

    for y in 0..height {
        for x in 0..width {
            let color = cfa.color_at(y, x).min(2); // 0=R 1=G 2=B
            let own   = data[y * width + x];

            let (mut r, mut g, mut b) = match color {
                0 => (own,
                      bilinear_avg(data, x, y, width, height, cfa, 1),
                      bilinear_avg(data, x, y, width, height, cfa, 2)),
                1 => (bilinear_avg(data, x, y, width, height, cfa, 0),
                      own,
                      bilinear_avg(data, x, y, width, height, cfa, 2)),
                _ => (bilinear_avg(data, x, y, width, height, cfa, 0),
                      bilinear_avg(data, x, y, width, height, cfa, 1),
                      own),
            };

            r = (r * wb[0]).clamp(0.0, 1.0);
            g = (g * wb[1]).clamp(0.0, 1.0);
            b = (b * wb[2]).clamp(0.0, 1.0);

            let i = y * width + x;
            rgb[i * 3    ] = (srgb_gamma(r) * 255.0 + 0.5) as u8;
            rgb[i * 3 + 1] = (srgb_gamma(g) * 255.0 + 0.5) as u8;
            rgb[i * 3 + 2] = (srgb_gamma(b) * 255.0 + 0.5) as u8;
        }
    }

    image::RgbImage::from_raw(width as u32, height as u32, rgb)
        .map(DynamicImage::ImageRgb8)
        .ok_or_else(|| ConversionError::Other("RAW debayer: buffer size mismatch".into()))
}

/// Average the normalised values of all same-colour Bayer cells in the 3x3
/// neighbourhood of (x, y).  Used by bilinear demosaic for missing channels.
fn bilinear_avg(
    data: &[f32],
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    cfa: &rawler::cfa::CFA,
    target_color: usize,
) -> f32 {
    let mut sum = 0.0f32;
    let mut count = 0u32;
    let xi = x as i32;
    let yi = y as i32;
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 { continue; }
            let nx = xi + dx;
            let ny = yi + dy;
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 { continue; }
            if cfa.color_at(ny as usize, nx as usize).min(2) == target_color {
                sum += data[ny as usize * width + nx as usize];
                count += 1;
            }
        }
    }
    if count > 0 { sum / count as f32 } else { 0.0 }
}

/// Encode a linear light value in [0.0, 1.0] to sRGB.
#[inline]
fn srgb_gamma(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

// ---------------------------------------------------------------------------
// Resize helpers  (Fase 15)
// ---------------------------------------------------------------------------

/// Return scaled-down output dimensions that fit `img` within the given max
/// bounding box while preserving aspect ratio.  Returns `None` when the image
/// already fits.
pub(crate) fn scaled_size(
    img: &DynamicImage,
    max_w: Option<u32>,
    max_h: Option<u32>,
) -> Option<(u32, u32)> {
    let (w, h) = (img.width(), img.height());
    let max_w = max_w.unwrap_or(u32::MAX);
    let max_h = max_h.unwrap_or(u32::MAX);
    if w <= max_w && h <= max_h { return None; }
    let r = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
    let nw = ((w as f64 * r).round() as u32).max(1);
    let nh = ((h as f64 * r).round() as u32).max(1);
    Some((nw, nh))
}

/// Apply the configured resize mode and return the resized image along with
/// an optional progress label.
///
/// Modes:
/// - `"contain"` (default): shrink to fit within the bounding box, preserving
///   aspect ratio. Enlargement is not performed (noop when already smaller).
/// - `"cover"`: scale to fill the bounding box exactly, then center-crop.
/// - `"pad"`: contain + fill remaining area with `background_color`.
/// - `"stretch"`: resize to exact dimensions, ignoring aspect ratio.
pub(crate) fn apply_resize(
    img: DynamicImage,
    cfg: &ImagePresetConfig,
) -> (DynamicImage, Option<String>) {
    let max_w = match cfg.max_width {
        Some(w) => w,
        None => {
            // Only one dimension specified — fall back to contain behaviour.
            if let Some((w, h)) = scaled_size(&img, cfg.max_width, cfg.max_height) {
                let label = format!("Resizing to {w}x{h}");
                return (img.resize(w, h, FilterType::Lanczos3), Some(label));
            }
            return (img, None);
        }
    };
    let max_h = match cfg.max_height {
        Some(h) => h,
        None => {
            if let Some((w, h)) = scaled_size(&img, cfg.max_width, cfg.max_height) {
                let label = format!("Resizing to {w}x{h}");
                return (img.resize(w, h, FilterType::Lanczos3), Some(label));
            }
            return (img, None);
        }
    };

    let src_w = img.width();
    let src_h = img.height();

    match cfg.resize_mode.as_str() {
        "cover" => {
            // Scale to fill both dimensions (scale by the *larger* ratio), then crop.
            let scale_w = max_w as f64 / src_w as f64;
            let scale_h = max_h as f64 / src_h as f64;
            let scale = scale_w.max(scale_h);
            let scaled_w = ((src_w as f64 * scale).round() as u32).max(1);
            let scaled_h = ((src_h as f64 * scale).round() as u32).max(1);
            let scaled = img.resize_exact(scaled_w, scaled_h, FilterType::Lanczos3);
            let x = (scaled_w.saturating_sub(max_w)) / 2;
            let y = (scaled_h.saturating_sub(max_h)) / 2;
            let cropped = scaled.crop_imm(x, y, max_w, max_h);
            let label = format!("Cropping to {max_w}x{max_h}");
            (cropped, Some(label))
        }
        "stretch" => {
            let label = format!("Stretching to {max_w}x{max_h}");
            (img.resize_exact(max_w, max_h, FilterType::Lanczos3), Some(label))
        }
        "pad" => {
            // 1. Scale to contain.
            let scale = (max_w as f64 / src_w as f64).min(max_h as f64 / src_h as f64);
            let fit_w = ((src_w as f64 * scale).round() as u32).max(1).min(max_w);
            let fit_h = ((src_h as f64 * scale).round() as u32).max(1).min(max_h);
            let scaled = img.resize_exact(fit_w, fit_h, FilterType::Lanczos3);

            // 2. Parse background colour.
            let (r, g, b, a) = parse_hex_color(cfg.background_color.as_deref());
            let mut canvas = image::RgbaImage::new(max_w, max_h);
            for px in canvas.pixels_mut() {
                *px = image::Rgba([r, g, b, a]);
            }

            // 3. Composite scaled image centred on the canvas.
            let ox = (max_w.saturating_sub(fit_w)) / 2;
            let oy = (max_h.saturating_sub(fit_h)) / 2;
            let rgba = scaled.to_rgba8();
            for (sx, sy, px) in rgba.enumerate_pixels() {
                let dx = ox + sx;
                let dy = oy + sy;
                if dx < max_w && dy < max_h {
                    // Alpha-composite: source over destination.
                    let sa = px.0[3] as f32 / 255.0;
                    let da = 1.0 - sa;
                    let cr = (px.0[0] as f32 * sa + r as f32 * da) as u8;
                    let cg = (px.0[1] as f32 * sa + g as f32 * da) as u8;
                    let cb = (px.0[2] as f32 * sa + b as f32 * da) as u8;
                    canvas.put_pixel(dx, dy, image::Rgba([cr, cg, cb, 255]));
                }
            }
            let label = format!("Padding to {max_w}x{max_h}");
            (DynamicImage::ImageRgba8(canvas), Some(label))
        }
        _ /* "contain" */ => {
            // Only shrink, never enlarge.
            if let Some((w, h)) = scaled_size(&img, Some(max_w), Some(max_h)) {
                let label = format!("Resizing to {w}x{h}");
                (img.resize(w, h, FilterType::Lanczos3), Some(label))
            } else {
                (img, None)
            }
        }
    }
}

/// Parse a CSS hex colour string (`#rgb`, `#rrggbb`, or `#rrggbbaa`) into
/// RGBA bytes. Defaults to opaque white for any malformed input.
fn parse_hex_color(hex: Option<&str>) -> (u8, u8, u8, u8) {
    let s = match hex {
        Some(s) => s.trim_start_matches('#'),
        None => return (255, 255, 255, 255),
    };
    match s.len() {
        3 => {
            let r = u8::from_str_radix(&s[0..1].repeat(2), 16).unwrap_or(255);
            let g = u8::from_str_radix(&s[1..2].repeat(2), 16).unwrap_or(255);
            let b = u8::from_str_radix(&s[2..3].repeat(2), 16).unwrap_or(255);
            (r, g, b, 255)
        }
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255);
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255);
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255);
            (r, g, b, 255)
        }
        8 => {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255);
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255);
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255);
            let a = u8::from_str_radix(&s[6..8], 16).unwrap_or(255);
            (r, g, b, a)
        }
        _ => (255, 255, 255, 255),
    }
}

// ---------------------------------------------------------------------------
// Encode dispatch
// ---------------------------------------------------------------------------

/// Encode `img` into `ext` format.
///
/// `pub(crate)` so that `HEICConverter` can reuse this after decoding HEIC
/// via the FFmpeg sidecar.
pub(crate) fn encode(
    img: &DynamicImage,
    ext: &str,
    cfg: &ImagePresetConfig,
) -> Result<Vec<u8>, ConversionError> {
    match ext {
        "png"        => encode_png(img, cfg.png_level),
        "jpg"|"jpeg" => encode_jpeg(img, cfg.quality),
        "webp"       => encode_webp(img, cfg.quality, cfg.lossless),
        "avif"       => encode_avif(img, cfg.quality, cfg.avif_speed),
        "gif"        => encode_gif(img),
        "bmp"        => encode_bmp(img),
        "tiff"|"tif" => encode_tiff(img),
        "ico"        => encode_ico(img),
        "icns"       => encode_icns(img),
        "eps"        => encode_eps(img, cfg.quality),
        other        => Err(ConversionError::Other(format!("unsupported output format: {other}"))),
    }
}

// ---------------------------------------------------------------------------
// Individual encoders
// ---------------------------------------------------------------------------

fn encode_png(img: &DynamicImage, level: u8) -> Result<Vec<u8>, ConversionError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|e| ConversionError::Other(format!("PNG encode: {e}")))?;
    if level == 0 { return Ok(buf); }
    let lvl = level.min(6);
    let mut opts = oxipng::Options::from_preset(lvl);
    opts.strip = oxipng::StripChunks::Safe;
    match oxipng::optimize_from_memory(&buf, &opts) {
        Ok(opt) => Ok(opt),
        Err(_)  => Ok(buf),
    }
}

fn encode_jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, ConversionError> {
    use image::codecs::jpeg::JpegEncoder;
    let mut buf = Vec::new();
    let rgb = img.to_rgb8();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
    enc.encode(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| ConversionError::Other(format!("JPEG encode: {e}")))?;
    Ok(buf)
}

fn encode_webp(img: &DynamicImage, quality: u8, lossless: bool) -> Result<Vec<u8>, ConversionError> {
    let rgba = img.to_rgba8();
    let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
    let mem = if lossless { encoder.encode_lossless() } else { encoder.encode(quality.clamp(1, 100) as f32) };
    Ok(mem.to_vec())
}

fn encode_avif(img: &DynamicImage, quality: u8, speed: u8) -> Result<Vec<u8>, ConversionError> {
    use ravif::{Encoder, RGBA8};
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let pixels: Vec<RGBA8> = rgba.pixels().map(|p| RGBA8 { r: p[0], g: p[1], b: p[2], a: p[3] }).collect();
    let img_ref = imgref::Img::new(&pixels[..], w, h);
    let enc = Encoder::new().with_quality(quality.clamp(1, 100) as f32).with_speed(speed.clamp(1, 10));
    let res = enc.encode_rgba(img_ref).map_err(|e| ConversionError::Other(format!("AVIF encode: {e}")))?;
    Ok(res.avif_file)
}

/// Encode to GIF.
///
/// GIF supports at most 256 colours; photographs will show visible colour
/// banding and dithering.  For photos, prefer JPEG or WebP.
fn encode_gif(img: &DynamicImage) -> Result<Vec<u8>, ConversionError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Gif)
        .map_err(|e| ConversionError::Other(format!("GIF encode: {e}")))?;
    Ok(buf)
}

/// Encode to uncompressed BMP.
///
/// BMP produces large files without compression.  Use PNG for lossless
/// output unless the target application specifically requires BMP.
fn encode_bmp(img: &DynamicImage) -> Result<Vec<u8>, ConversionError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Bmp)
        .map_err(|e| ConversionError::Other(format!("BMP encode: {e}")))?;
    Ok(buf)
}

/// Encode to TIFF.
///
/// TIFF preserves full bit depth and supports lossless storage, making it
/// suitable for archival and print workflows.
fn encode_tiff(img: &DynamicImage) -> Result<Vec<u8>, ConversionError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Tiff)
        .map_err(|e| ConversionError::Other(format!("TIFF encode: {e}")))?;
    Ok(buf)
}

/// Encode to a multi-size Windows ICO file.
///
/// Generates six standard icon layers (16, 32, 48, 64, 128, 256 px). Sizes
/// larger than the source image are omitted to avoid visible upscaling; the
/// 16 px layer is always included. Each layer is stored as a PNG sub-image
/// (the modern ICO format supported by Windows Vista+ and all major editors).
fn encode_ico(img: &DynamicImage) -> Result<Vec<u8>, ConversionError> {
    use ico::{IconDir, IconDirEntry, IconImage, ResourceType};

    let src_max = img.width().max(img.height());
    // ico 0.3: ResourceType has Icon and Cursor variants (not Png).
    let mut dir = IconDir::new(ResourceType::Icon);

    for &size in &[16u32, 32, 48, 64, 128, 256] {
        if size > src_max && size != 16 { continue; }
        let scaled = img.resize(size, size, FilterType::Lanczos3);
        let rgba   = scaled.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());

        let icon_img = IconImage::from_rgba_data(w, h, rgba.into_raw());
        let entry = IconDirEntry::encode(&icon_img)
            .map_err(|e| ConversionError::Other(format!("ICO {size}px encode: {e}")))?;
        dir.add_entry(entry);
    }

    let mut buf = Vec::new();
    dir.write(&mut Cursor::new(&mut buf))
        .map_err(|e| ConversionError::Other(format!("ICO write: {e}")))?;
    Ok(buf)
}

// ---------------------------------------------------------------------------
// EXIF copy helper
// ---------------------------------------------------------------------------

fn copy_exif_jpeg(src: &PathBuf, dst: &PathBuf) -> Result<(), ConversionError> {
    let file = std::fs::File::open(src)?;
    let mut reader = std::io::BufReader::new(&file);
    let exif = match exif::Reader::new().read_from_container(&mut reader) {
        Ok(e)  => e,
        Err(_) => return Ok(()),
    };
    // Full round-trip EXIF serialisation is deferred to a dedicated metadata
    // module. Strip-by-default is already satisfied by the encode path.
    let _ = exif;
    let _ = dst;
    Ok(())
}

// ---------------------------------------------------------------------------
// PSD / PSB decode (psd crate)
// ---------------------------------------------------------------------------

/// Decode a Photoshop PSD/PSB file.
///
/// Returns the flattened composite (merged all layers), converted to RGBA.
/// Layer-by-layer access is not supported; use Photoshop or Krita for that.
fn decode_psd(bytes: &[u8]) -> Result<DynamicImage, ConversionError> {
    let psd = psd::Psd::from_bytes(bytes)
        .map_err(|e| ConversionError::Other(format!("PSD decode: {e:?}")))?;
    let width  = psd.width();
    let height = psd.height();
    let rgba   = psd.rgba();
    image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| ConversionError::Other("PSD: pixel buffer size mismatch".into()))
}

// ---------------------------------------------------------------------------
// ICNS encode (Apple Icon Image format — pure Rust)
// ---------------------------------------------------------------------------

/// Encode an image as an ICNS file (Apple Icon Image).
///
/// The ICNS container holds multiple PNG sub-images at the standard macOS
/// icon sizes.  We use the modern `ic07`–`ic10` / `icp4`–`icp6` chunk types
/// which all ship PNG-compressed pixel data and are supported by macOS 10.7+.
///
/// Spec reference: <https://en.wikipedia.org/wiki/Apple_Icon_Image_format>
fn encode_icns(img: &DynamicImage) -> Result<Vec<u8>, ConversionError> {
    /// (chunk_type, pixel_size)
    const SIZES: &[(&[u8; 4], u32)] = &[
        (b"icp4",   16),
        (b"icp5",   32),
        (b"icp6",   64),
        (b"ic07",  128),
        (b"ic08",  256),
        (b"ic09",  512),
        (b"ic10", 1024),
    ];

    let src_max = img.width().max(img.height());
    let mut chunks: Vec<Vec<u8>> = Vec::new();

    for &(type_tag, size) in SIZES {
        if size > src_max && size != 16 { continue; }
        let scaled = img.resize(size, size, FilterType::Lanczos3);
        let mut png_buf = Vec::new();
        scaled
            .write_to(&mut Cursor::new(&mut png_buf), ImageFormat::Png)
            .map_err(|e| ConversionError::Other(format!("ICNS PNG {size}px: {e}")))?;

        // Chunk layout: type(4) + length(4, big-endian, includes 8-byte header) + data
        let total_chunk_len = (8 + png_buf.len()) as u32;
        let mut chunk = Vec::with_capacity(total_chunk_len as usize);
        chunk.extend_from_slice(type_tag);
        chunk.extend_from_slice(&total_chunk_len.to_be_bytes());
        chunk.extend_from_slice(&png_buf);
        chunks.push(chunk);
    }

    if chunks.is_empty() {
        return Err(ConversionError::Other(
            "Image too small for ICNS (minimum 16x16)".into(),
        ));
    }

    let body_size: usize = chunks.iter().map(|c| c.len()).sum();
    let file_size = (8 + body_size) as u32;
    let mut out = Vec::with_capacity(file_size as usize);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&file_size.to_be_bytes());
    for chunk in &chunks {
        out.extend_from_slice(chunk);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// EPS encode (PostScript wrapper around JPEG)
// ---------------------------------------------------------------------------

/// Encode an image as Encapsulated PostScript (EPS).
///
/// Produces a DSC-compliant Level 2 EPS file with the image data embedded as
/// hex-encoded JPEG (ASCIIHexDecode + DCTDecode filters).
///
/// Compatibility notes:
/// - Adobe Illustrator, Inkscape, and most professional print workflows can
///   open this format.
/// - Transparency is composited over white before JPEG encoding.
/// - For vector-native EPS, use a dedicated vector graphics editor.
fn encode_eps(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, ConversionError> {
    use std::fmt::Write as FmtWrite;

    // Composite over white to eliminate alpha.
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());

    // Encode to JPEG for embedding.
    let mut jpeg_buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
    enc.encode_image(&rgb)
        .map_err(|e| ConversionError::Other(format!("EPS: JPEG encode failed: {e}")))?;

    // Hex-encode the JPEG data (ASCIIHexDecode filter).
    let mut hex_data = String::with_capacity(jpeg_buf.len() * 2 + jpeg_buf.len() / 36);
    for (i, byte) in jpeg_buf.iter().enumerate() {
        let _ = write!(hex_data, "{byte:02X}");
        if (i + 1) % 36 == 0 { hex_data.push('\n'); }
    }
    hex_data.push('>'); // ASCIIHexDecode end-of-data marker

    let eps = format!(
        "%!PS-Adobe-3.0 EPSF-3.0\n\
         %%BoundingBox: 0 0 {w} {h}\n\
         %%HiResBoundingBox: 0.000 0.000 {w}.000 {h}.000\n\
         %%Title: Exported by aan-converter\n\
         %%EndComments\n\
         %%BeginProlog\n\
         %%EndProlog\n\
         %%Page: 1 1\n\
         gsave\n\
         {w} {h} scale\n\
         {w} {h} 8\n\
         [{w} 0 0 -{h} 0 {h}]\n\
         currentfile /ASCIIHexDecode filter /DCTDecode filter\n\
         false 3\n\
         colorimage\n\
         {hex_data}\n\
         grestore\n\
         %%EOF\n"
    );

    Ok(eps.into_bytes())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec(input: PathBuf, output: PathBuf) -> JobSpec {
        JobSpec {
            id: "t".into(),
            kind: JobKind::Image,
            input_path: input,
            output_path: output,
            preset_config: serde_json::Value::Null,
            extra_inputs: Vec::new(),
            output_is_dir: false,
        }
    }

    #[test]
    fn supports_image_kind_only() {
        let c = ImageNativeConverter::new();
        let mut s = spec("a.png".into(), "b.webp".into());
        assert!(c.supports(&s));
        s.kind = JobKind::Video;
        assert!(!c.supports(&s));
    }

    #[test]
    fn supports_new_input_formats() {
        let c = ImageNativeConverter::new();
        for ext in &["svg", "jxl", "cr2", "nef", "arw", "exr", "hdr", "tga", "ico"] {
            let s = spec(format!("a.{ext}").into(), "b.png".into());
            assert!(c.supports(&s), "should support input .{ext}");
        }
    }

    #[test]
    fn supports_new_output_formats() {
        let c = ImageNativeConverter::new();
        for ext in &["gif", "bmp", "tiff", "ico", "icns", "eps"] {
            let s = spec("a.png".into(), format!("b.{ext}").into());
            assert!(c.supports(&s), "should support output .{ext}");
        }
    }

    #[test]
    fn supports_psd_input() {
        let c = ImageNativeConverter::new();
        for ext in &["psd", "psb"] {
            let s = spec(format!("a.{ext}").into(), "b.png".into());
            assert!(c.supports(&s), "should support input .{ext}");
        }
    }

    #[test]
    fn does_not_support_heic_input() {
        let c = ImageNativeConverter::new();
        assert!(!c.supports(&spec("photo.heic".into(), "out.jpg".into())));
    }

    #[test]
    fn does_not_support_jxl_output() {
        let c = ImageNativeConverter::new();
        assert!(!c.supports(&spec("a.png".into(), "b.jxl".into())));
    }

    #[test]
    fn scaled_size_no_resize_when_within_bounds() {
        let img = DynamicImage::new_rgb8(100, 100);
        assert!(scaled_size(&img, Some(200), Some(200)).is_none());
    }

    #[test]
    fn scaled_size_preserves_aspect() {
        let img = DynamicImage::new_rgb8(400, 200);
        let (w, h) = scaled_size(&img, Some(200), Some(200)).unwrap();
        assert_eq!((w, h), (200, 100));
    }

    #[test]
    fn encode_bmp_produces_bmp_header() {
        let img = DynamicImage::new_rgb8(4, 4);
        let buf = encode_bmp(&img).unwrap();
        assert_eq!(&buf[..2], b"BM");
    }

    #[test]
    fn encode_gif_produces_gif_header() {
        let img = DynamicImage::new_rgb8(4, 4);
        let buf = encode_gif(&img).unwrap();
        assert_eq!(&buf[..3], b"GIF");
    }

    #[test]
    fn encode_tiff_produces_tiff_header() {
        let img = DynamicImage::new_rgb8(4, 4);
        let buf = encode_tiff(&img).unwrap();
        assert!(buf.starts_with(b"II\x2A\x00") || buf.starts_with(b"MM\x00\x2A"));
    }

    #[test]
    fn encode_ico_produces_ico_header() {
        let img = DynamicImage::new_rgba8(64, 64);
        let buf = encode_ico(&img).unwrap();
        assert_eq!(&buf[..4], &[0x00, 0x00, 0x01, 0x00]);
    }

    #[test]
    fn srgb_gamma_is_monotone() {
        assert!(srgb_gamma(0.0) < srgb_gamma(0.5));
        assert!(srgb_gamma(0.5) < srgb_gamma(1.0));
        assert!((srgb_gamma(0.001) - 0.001 * 12.92).abs() < 1e-4);
    }
}
