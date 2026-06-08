//! PDF converter: image → PDF (pure Rust minimal writer) and
//! PDF → images (pdfium-render, gracefully degrades if pdfium is absent).
//!
//! ## Image → PDF
//! Produces a minimal conforming PDF with one page per input image.
//! The image is embedded as a JPEG XObject (or FlateDecode for lossless).
//! Page size options: A4, Letter, Fit (image natural size at 72 dpi).
//!
//! ## PDF → Images
//! Renders each page to a raster image via the pdfium-render crate, which
//! binds the pre-built pdfium shared library at runtime (`dlopen` / `LoadLibrary`).
//! If the library is not present, returns `ConversionError::ToolMissing`.

use std::io::Write;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobSpec, JobKind,
};
use crate::converters::progress::ProgressSink;
use crate::util::atomic_write::atomic_write;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPresetConfig {
    /// Conversion direction: "to_pdf" (image → PDF), "to_images" (PDF → images),
    /// "merge_pdf" (merge PDFs), or "to_text" (extract text layer from PDF).
    #[serde(default = "default_direction")]
    pub direction: String,
    /// Output image format when direction = "to_images". Defaults to "png".
    #[serde(default = "default_image_format")]
    pub image_format: String,
    /// Render DPI when direction = "to_images". Defaults to 150.
    #[serde(default = "default_dpi")]
    pub dpi: f32,
    /// Page size when direction = "to_pdf": "a4", "letter", or "fit".
    #[serde(default = "default_page_size")]
    pub page_size: String,
    /// JPEG quality 1–100 when encoding to JPEG. Defaults to 85.
    #[serde(default = "default_quality")]
    pub quality: u8,
}

fn default_direction() -> String { "to_images".into() }
fn default_image_format() -> String { "png".into() }
fn default_dpi() -> f32 { 150.0 }
fn default_page_size() -> String { "a4".into() }
fn default_quality() -> u8 { 85 }

impl Default for PdfPresetConfig {
    fn default() -> Self {
        Self {
            direction: default_direction(),
            image_format: default_image_format(),
            dpi: default_dpi(),
            page_size: default_page_size(),
            quality: default_quality(),
        }
    }
}

// ---------------------------------------------------------------------------
// Converter struct
// ---------------------------------------------------------------------------

pub struct PdfConverter {
    handle: AppHandle,
}

impl PdfConverter {
    pub fn new(handle: AppHandle) -> Self {
        Self { handle }
    }
}

// Input formats that can be converted to PDF.
const IMAGE_IN: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "avif", "bmp", "gif", "tiff", "tif",
    "hdr", "pnm", "pgm", "pbm", "ppm", "exr", "ico", "svg", "jxl",
    "cr2", "nef", "arw", "dng", "raf", "rw2", "orf", "raw",
];

#[async_trait]
impl Converter for PdfConverter {
    fn id(&self) -> &'static str { "pdf" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Pdf {
            return false;
        }
        let cfg: PdfPresetConfig = serde_json::from_value(spec.preset_config.clone())
            .unwrap_or_default();
        match cfg.direction.as_str() {
            "to_pdf" => {
                let ext = ext_lower(&spec.input_path).unwrap_or_default();
                IMAGE_IN.contains(&ext.as_str())
            }
            "to_text" => {
                ext_lower(&spec.input_path).as_deref() == Some("pdf")
            }
            "to_images" => {
                ext_lower(&spec.input_path).as_deref() == Some("pdf")
            }
            // merge_pdf: primary input and all extra_inputs must be PDF.
            "merge_pdf" => {
                let all_pdfs = |p: &PathBuf| ext_lower(p).as_deref() == Some("pdf");
                all_pdfs(&spec.input_path) && spec.extra_inputs.iter().all(all_pdfs)
            }
            _ => false,
        }
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: PdfPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();
        match cfg.direction.as_str() {
            "to_pdf" => convert_image_to_pdf(spec, sink, cancel, cfg).await,
            "to_text" => convert_pdf_to_text(spec, sink, cancel).await,
            "to_images" => convert_pdf_to_images(spec, sink, cancel, cfg, &self.handle).await,
            "merge_pdf" => merge_pdfs(spec, sink, cancel, cfg, &self.handle).await,
            other => Err(ConversionError::Other(format!("Unknown PDF direction: {other}"))),
        }
    }
}

// ---------------------------------------------------------------------------
// Image → PDF  (pure-Rust minimal PDF writer)
// ---------------------------------------------------------------------------

/// Convert one or more images to a single PDF.
async fn convert_image_to_pdf(
    spec: JobSpec,
    sink: ProgressSink,
    cancel: CancellationToken,
    cfg: PdfPresetConfig,
) -> Result<ConversionOutput, ConversionError> {
    // Collect all input paths: primary + extras (for multi-image PDF).
    let mut inputs: Vec<PathBuf> = vec![spec.input_path.clone()];
    inputs.extend_from_slice(&spec.extra_inputs);

    let n = inputs.len();
    sink.send(0.05, Some("Encoding images…".to_string()), None);

    // Encode each image to JPEG bytes (or PNG for lossless/transparency).
    let mut pages: Vec<EncodedPage> = Vec::with_capacity(n);
    for (i, path) in inputs.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }
        let encoded = encode_image_for_pdf(path, cfg.quality, &cfg.page_size)?;
        pages.push(encoded);
        let frac = 0.05 + 0.75 * ((i + 1) as f64 / n as f64);
        sink.send(frac, Some("Encoding images…".to_string()), None);
    }

    sink.send(0.82, Some("Writing PDF…".to_string()), None);
    let pdf_bytes = build_pdf(&pages, &cfg.page_size)?;

    let bytes_in: u64 = inputs.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();
    let bytes_out = pdf_bytes.len() as u64;

    atomic_write(&spec.output_path, &pdf_bytes)?;
    sink.send(1.0, Some("Done".to_string()), None);

    Ok(ConversionOutput {
        output_path: spec.output_path,
        bytes_in,
        bytes_out,
        output_is_dir: false,
    })
}

struct EncodedPage {
    /// JPEG or PNG bytes of the encoded image.
    data: Vec<u8>,
    /// True when data is JPEG, false for FlateDecode (PNG raw pixels).
    is_jpeg: bool,
    /// Pixel dimensions.
    width: u32,
    height: u32,
    /// Number of colour components (1=grey, 3=rgb, 4=rgba→needs transparency hack).
    components: u8,
}

fn encode_image_for_pdf(
    path: &Path,
    quality: u8,
    _page_size: &str,
) -> Result<EncodedPage, ConversionError> {
    let raw = std::fs::read(path)?;
    let img = image::load_from_memory(&raw)
        .map_err(|e| ConversionError::Other(format!("Failed to decode image: {e}")))?;
    let width = img.width();
    let height = img.height();
    let has_alpha = matches!(img, image::DynamicImage::ImageRgba8(_) | image::DynamicImage::ImageLumaA8(_));

    if has_alpha {
        // Encode as PNG-in-PDF (FlateDecode of raw pixel bytes stripped of alpha
        // by compositing over white, then encoded as RGB JPEG for simplicity).
        let rgb = img.to_rgb8();
        let mut jpeg_buf = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
        encoder.encode_image(&rgb)
            .map_err(|e| ConversionError::Other(format!("JPEG encode failed: {e}")))?;
        Ok(EncodedPage { data: jpeg_buf, is_jpeg: true, width, height, components: 3 })
    } else {
        // Encode as JPEG for maximum PDF compatibility.
        let rgb = img.to_rgb8();
        let mut jpeg_buf = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
        encoder.encode_image(&rgb)
            .map_err(|e| ConversionError::Other(format!("JPEG encode failed: {e}")))?;
        Ok(EncodedPage { data: jpeg_buf, is_jpeg: true, width, height, components: 3 })
    }
}

/// Page dimensions in PDF points (1 pt = 1/72 in).
fn page_pts(page_size: &str, img_w: u32, img_h: u32) -> (f64, f64) {
    match page_size {
        "letter" => (612.0, 792.0),
        "fit" => (img_w as f64 * 72.0 / 96.0, img_h as f64 * 72.0 / 96.0),
        _ /* "a4" */ => (595.276, 841.890),
    }
}

/// Minimal PDF 1.4 writer — no external crate.
fn build_pdf(pages: &[EncodedPage], page_size: &str) -> Result<Vec<u8>, ConversionError> {
    let mut buf: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();

    macro_rules! obj {
        ($id:expr, $body:expr) => {{
            offsets.push(buf.len());
            write!(&mut buf, "{} 0 obj\n{}\nendobj\n", $id, $body).unwrap();
        }};
    }

    buf.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");

    // Per-page objects: each page needs 3 objects (image xobject, content stream, page dict).
    // Object numbering (1-based):
    //   1  = catalogue
    //   2  = pages dict
    //   3..= pages: for page i: 3+i*3 = xobj, 3+i*3+1 = content, 3+i*3+2 = page dict
    let page_count = pages.len();
    let first_page_obj = 3_usize;

    let mut page_refs = Vec::with_capacity(page_count);
    for i in 0..page_count {
        let xobj_id = first_page_obj + i * 3;
        let _content_id = xobj_id + 1;
        let page_id = xobj_id + 2;
        page_refs.push(page_id);
    }

    // Placeholder for catalogue and pages; we write them after pages.
    // First write all page objects to get their offsets.
    // obj 1 = catalogue, obj 2 = pages - write placeholders now.
    // Actually build everything in order:

    // Object 1: Catalogue
    let cat_offset = buf.len();
    offsets.push(cat_offset);
    write!(&mut buf, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n").unwrap();

    // Object 2: Pages (we'll need to patch it, so reserve and come back)
    let pages_offset = buf.len();
    offsets.push(pages_offset);
    let kids_str: String = page_refs.iter().map(|r| format!("{r} 0 R ")).collect();
    write!(
        &mut buf,
        "2 0 obj\n<< /Type /Pages /Kids [{kids_str}] /Count {page_count} >>\nendobj\n"
    ).unwrap();

    for (i, pg) in pages.iter().enumerate() {
        let xobj_id = first_page_obj + i * 3;
        let content_id = xobj_id + 1;
        let page_id = xobj_id + 2;
        let (pw, ph) = page_pts(page_size, pg.width, pg.height);

        // Scale image to fit page while maintaining aspect ratio.
        let scale = (pw / pg.width as f64).min(ph / pg.height as f64);
        let (draw_w, draw_h) = (pg.width as f64 * scale, pg.height as f64 * scale);
        let (ox, oy) = ((pw - draw_w) / 2.0, (ph - draw_h) / 2.0);

        // XObject (inline image data).
        let filter = if pg.is_jpeg { "/DCTDecode" } else { "/FlateDecode" };
        let cs = if pg.components == 1 { "/DeviceGray" } else { "/DeviceRGB" };
        let xobj_len = pg.data.len();

        offsets.push(buf.len());
        write!(
            &mut buf,
            "{xobj_id} 0 obj\n\
             << /Type /XObject /Subtype /Image /Width {w} /Height {h} \
             /ColorSpace {cs} /BitsPerComponent 8 /Filter {filter} /Length {xobj_len} >>\n\
             stream\n",
            w = pg.width, h = pg.height,
        ).unwrap();
        buf.extend_from_slice(&pg.data);
        buf.extend_from_slice(b"\nendstream\nendobj\n");

        // Content stream.
        let content = format!(
            "q\n{draw_w:.4} 0 0 {draw_h:.4} {ox:.4} {oy:.4} cm\n/Im{i} Do\nQ\n"
        );
        let clen = content.len();
        offsets.push(buf.len());
        write!(
            &mut buf,
            "{content_id} 0 obj\n<< /Length {clen} >>\nstream\n{content}endstream\nendobj\n"
        ).unwrap();

        // Page dict.
        offsets.push(buf.len());
        write!(
            &mut buf,
            "{page_id} 0 obj\n\
             << /Type /Page /Parent 2 0 R \
             /MediaBox [0 0 {pw:.4} {ph:.4}] \
             /Resources << /XObject << /Im{i} {xobj_id} 0 R >> >> \
             /Contents {content_id} 0 R >>\n\
             endobj\n"
        ).unwrap();
    }

    // Cross-reference table.
    let xref_offset = buf.len();
    let total_objs = 2 + page_count * 3; // catalogue + pages + 3 per page
    write!(&mut buf, "xref\n0 {}\n", total_objs + 1).unwrap();
    buf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        write!(&mut buf, "{off:010} 00000 n \n").unwrap();
    }

    write!(
        &mut buf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        total_objs + 1,
        xref_offset
    ).unwrap();

    Ok(buf)
}

// ---------------------------------------------------------------------------
// PDF → Images  (pdfium-render)
// ---------------------------------------------------------------------------

async fn convert_pdf_to_images(
    spec: JobSpec,
    sink: ProgressSink,
    cancel: CancellationToken,
    cfg: PdfPresetConfig,
    handle: &AppHandle,
) -> Result<ConversionOutput, ConversionError> {
    // Locate the pdfium shared library next to the app binary.
    let lib_path = find_pdfium_library(handle)?;

    let input_path = spec.input_path.clone();
    let output_dir = spec.output_path.clone();
    let dpi = cfg.dpi;
    let fmt = cfg.image_format.clone();
    let quality = cfg.quality;

    // pdfium-render is synchronous; run it in a blocking thread.
    let result = tokio::task::spawn_blocking(move || {
        render_pdf_pages(&input_path, &output_dir, &lib_path, dpi, &fmt, quality, cancel)
    })
    .await
    .map_err(|e| ConversionError::Other(format!("PDF render task panicked: {e}")))?;

    let (pages_rendered, bytes_in, bytes_out) = result?;

    sink.send(1.0, Some(format!("{pages_rendered} pages rendered")), None);
    info!(pages = pages_rendered, "PDF → images complete");

    Ok(ConversionOutput {
        output_path: spec.output_path,
        bytes_in,
        bytes_out,
        output_is_dir: true,
    })
}

// ---------------------------------------------------------------------------
// PDF → PDF merge  (Fase 12)
// ---------------------------------------------------------------------------

/// Merge multiple PDF files into one by rendering each page to a raster image
/// and assembling them into a new PDF with the pure-Rust writer.
///
/// All input PDFs (primary + `extra_inputs`) are processed in order. Page
/// quality is controlled by the `dpi` field (default 150 dpi) and `quality`
/// (JPEG quality, default 90).
///
/// Note: re-rendering preserves visual fidelity but produces a larger file
/// than a structural merge. Text PDFs should use a high DPI (300+) to keep
/// content readable. This approach requires no external dependencies beyond
/// the bundled pdfium library.
async fn merge_pdfs(
    spec: JobSpec,
    sink: ProgressSink,
    cancel: CancellationToken,
    cfg: PdfPresetConfig,
    handle: &AppHandle,
) -> Result<ConversionOutput, ConversionError> {
    let lib_path = find_pdfium_library(handle)?;

    // Collect all inputs: primary first, then extras.
    let mut inputs: Vec<PathBuf> = vec![spec.input_path.clone()];
    inputs.extend_from_slice(&spec.extra_inputs);

    let dpi = cfg.dpi;
    let quality = cfg.quality;
    let page_size = cfg.page_size.clone();
    let bytes_in: u64 = inputs.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();

    let output_path = spec.output_path.clone();
    let result = tokio::task::spawn_blocking(move || {
        render_all_pdf_pages_for_merge(&inputs, &lib_path, dpi, quality, &page_size, cancel, sink)
    })
    .await
    .map_err(|e| ConversionError::Other(format!("PDF merge task panicked: {e}")))?;

    let pdf_bytes = result?;
    let bytes_out = pdf_bytes.len() as u64;

    atomic_write(&output_path, &pdf_bytes)?;

    Ok(ConversionOutput {
        output_path,
        bytes_in,
        bytes_out,
        output_is_dir: false,
    })
}

/// Render every page from every input PDF, re-encode as JPEG, then assemble
/// them into a single PDF using the minimal PDF 1.4 writer.
fn render_all_pdf_pages_for_merge(
    inputs: &[PathBuf],
    lib: &Path,
    dpi: f32,
    quality: u8,
    page_size: &str,
    cancel: CancellationToken,
    sink: ProgressSink,
) -> Result<Vec<u8>, ConversionError> {
    use pdfium_render::prelude::*;

    let pdfium = Pdfium::new(
        Pdfium::bind_to_library(lib)
            .map_err(|_| ConversionError::ToolMissing { tool: "pdfium" })?,
    );

    // Count total pages for progress reporting.
    let total_pages: usize = inputs.iter().map(|p| {
        pdfium.load_pdf_from_file(p, None).map(|d| d.pages().len() as usize).unwrap_or(0)
    }).sum();

    let mut pages: Vec<EncodedPage> = Vec::with_capacity(total_pages);
    let mut done = 0usize;

    for pdf_path in inputs {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }

        let doc = pdfium
            .load_pdf_from_file(pdf_path, None)
            .map_err(|e| ConversionError::Other(format!("Open {}: {e}", pdf_path.display())))?;

        for (i, page) in doc.pages().iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(ConversionError::Cancelled);
            }

            let px_w = (((page.width().value) / 72.0) * dpi) as u32;
            let px_h = (((page.height().value) / 72.0) * dpi) as u32;
            let px_w = px_w.max(1);
            let px_h = px_h.max(1);

            let render = page
                .render_with_config(
                    &PdfRenderConfig::new()
                        .set_target_width(px_w as i32)
                        .set_target_height(px_h as i32),
                )
                .map_err(|e| ConversionError::Other(format!("Render page {}: {e}", i + 1)))?
                .as_image()
                .map_err(|e| ConversionError::Other(format!("Page {} to image: {e}", i + 1)))?;

            let rgb = render.to_rgb8();
            let mut jpeg_buf = Vec::new();
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, quality);
            enc.encode_image(&rgb)
                .map_err(|e| ConversionError::Other(format!("JPEG encode page {}: {e}", i + 1)))?;

            pages.push(EncodedPage {
                data: jpeg_buf,
                is_jpeg: true,
                width: px_w,
                height: px_h,
                components: 3,
            });

            done += 1;
            let frac = (done as f64 / total_pages.max(1) as f64 * 0.9).clamp(0.05, 0.9);
            sink.send(frac, Some(format!("Merging page {done}/{total_pages}")), None);
        }
    }

    sink.send(0.92, Some("Writing merged PDF…".into()), None);
    let pdf = build_pdf(&pages, page_size)?;
    sink.send(1.0, Some("Done".into()), None);
    Ok(pdf)
}

// ---------------------------------------------------------------------------
// PDF → Plain text  (pdf-extract, pure Rust — no pdfium required)
// ---------------------------------------------------------------------------

/// Extract all text from a PDF and write it to a `.txt` file.
///
/// Uses the `pdf-extract` crate (pure Rust, no external libraries needed).
/// Works well for text-based PDFs. Scanned/image-only PDFs produce no text
/// (OCR is out of scope).
async fn convert_pdf_to_text(
    spec: JobSpec,
    sink: ProgressSink,
    cancel: CancellationToken,
) -> Result<ConversionOutput, ConversionError> {
    let input_path = spec.input_path.clone();
    let output_path = spec.output_path.clone();

    let result = tokio::task::spawn_blocking(move || {
        extract_pdf_text_pure(&input_path, &output_path, cancel)
    })
    .await
    .map_err(|e| ConversionError::Other(format!("PDF text task panicked: {e}")))??;

    sink.send(1.0, Some("Done".into()), None);
    info!("PDF → text complete");
    Ok(result)
}

fn extract_pdf_text_pure(
    input: &Path,
    output: &Path,
    cancel: CancellationToken,
) -> Result<ConversionOutput, ConversionError> {
    let bytes_in = input.metadata().map(|m| m.len()).unwrap_or(0);

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    let text = pdf_extract::extract_text(input)
        .map_err(|e| ConversionError::Other(format!("PDF text extraction failed: {e}")))?;

    if cancel.is_cancelled() {
        return Err(ConversionError::Cancelled);
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::util::atomic_write::atomic_write(output, text.as_bytes())?;

    let bytes_out = text.len() as u64;
    Ok(ConversionOutput {
        output_path: output.to_path_buf(),
        bytes_in,
        bytes_out,
        output_is_dir: false,
    })
}

fn find_pdfium_library(handle: &AppHandle) -> Result<PathBuf, ConversionError> {
    // Try: resource dir (where we place the pdfium library bundle),
    // then the same directory as the executable.
    let candidates: Vec<PathBuf> = {
        let mut v = Vec::new();
        if let Ok(res_dir) = handle.path().resource_dir() {
            #[cfg(target_os = "windows")]
            v.push(res_dir.join("pdfium.dll"));
            #[cfg(target_os = "macos")]
            v.push(res_dir.join("libpdfium.dylib"));
            #[cfg(target_os = "linux")]
            v.push(res_dir.join("libpdfium.so"));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                #[cfg(target_os = "windows")]
                v.push(dir.join("pdfium.dll"));
                #[cfg(target_os = "macos")]
                v.push(dir.join("libpdfium.dylib"));
                #[cfg(target_os = "linux")]
                v.push(dir.join("libpdfium.so"));
            }
        }
        v
    };

    for p in &candidates {
        if p.exists() {
            return Ok(p.clone());
        }
    }

    warn!("pdfium library not found; searched {:?}", candidates);
    Err(ConversionError::ToolMissing { tool: "pdfium" })
}

fn render_pdf_pages(
    input: &Path,
    output_dir: &Path,
    lib: &Path,
    dpi: f32,
    fmt: &str,
    quality: u8,
    cancel: CancellationToken,
) -> Result<(usize, u64, u64), ConversionError> {
    use pdfium_render::prelude::*;

    let bytes_in = input.metadata().map(|m| m.len()).unwrap_or(0);
    std::fs::create_dir_all(output_dir)?;

    let pdfium = Pdfium::new(
        Pdfium::bind_to_library(lib)
            .map_err(|_e| ConversionError::ToolMissing { tool: "pdfium" })?,
    );

    let document = pdfium
        .load_pdf_from_file(input, None)
        .map_err(|e| ConversionError::Other(format!("Could not open PDF: {e}")))?;

    let page_count = document.pages().len();
    let mut bytes_out: u64 = 0;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("page");

    // Width for ~150dpi rendering.
    let _render_width = (8.27 * dpi) as u32; // A4 width approx; will be per-page below

    for (i, page) in document.pages().iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(ConversionError::Cancelled);
        }

        let page_w_pts = page.width().value;
        let page_h_pts = page.height().value;
        // Points per inch: 72.  Pixel = (pts / 72) * dpi
        let px_w = ((page_w_pts / 72.0) * dpi) as u32;
        let px_h = ((page_h_pts / 72.0) * dpi) as u32;
        let px_w = px_w.max(1);
        let px_h = px_h.max(1);

        let render = page
            .render_with_config(
                &PdfRenderConfig::new()
                    .set_target_width(px_w as i32)
                    .set_target_height(px_h as i32),
            )
            .map_err(|e| ConversionError::Other(format!("Render page {}: {e}", i + 1)))?
            .as_image()
            .map_err(|e| ConversionError::Other(format!("Page {} to image: {e}", i + 1)))?;

        let file_name = format!("{stem}_{:04}.{fmt}", i + 1);
        let out_path = output_dir.join(&file_name);

        let img = render;
        let encoded = encode_output_image(&img, fmt, quality)?;
        std::fs::write(&out_path, &encoded)?;
        bytes_out += encoded.len() as u64;
    }

    Ok((page_count as usize, bytes_in, bytes_out))
}

fn encode_output_image(img: &image::DynamicImage, fmt: &str, quality: u8) -> Result<Vec<u8>, ConversionError> {
    let mut buf = Vec::new();
    match fmt {
        "jpg" | "jpeg" => {
            let rgb = img.to_rgb8();
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
            enc.encode_image(&rgb)
                .map_err(|e| ConversionError::Other(format!("JPEG encode: {e}")))?;
        }
        _ => {
            img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .map_err(|e| ConversionError::Other(format!("PNG encode: {e}")))?;
        }
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_pts_a4() {
        let (w, h) = page_pts("a4", 100, 100);
        assert!((w - 595.276).abs() < 0.01);
        assert!((h - 841.890).abs() < 0.01);
    }

    #[test]
    fn page_pts_letter() {
        let (w, h) = page_pts("letter", 100, 100);
        assert!((w - 612.0).abs() < 0.01);
        assert!((h - 792.0).abs() < 0.01);
    }

    #[test]
    fn page_pts_fit_uses_image_size() {
        let (w, _) = page_pts("fit", 960, 540);
        // 960 * 72/96 = 720 pts
        assert!((w - 720.0).abs() < 0.01);
    }

    #[test]
    fn build_pdf_single_page_produces_valid_header() {
        let pg = EncodedPage {
            data: b"\xff\xd8\xff\xe0test\xff\xd9".to_vec(),
            is_jpeg: true,
            width: 100,
            height: 100,
            components: 3,
        };
        let pdf = build_pdf(&[pg], "a4").unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
    }
}
