/**
 * Zod schemas for validating preset configs at the boundary. Errors are
 * surfaced through `safeParse` and shown as inline form messages.
 */
import { z } from 'zod';

export const imagePresetSchema = z.object({
  /** Output format. Defaults to the output file extension when omitted. */
  format: z.enum(['png', 'jpg', 'jpeg', 'webp', 'avif', 'gif', 'bmp', 'tiff', 'ico', 'icns', 'eps']).optional(),
  quality: z.number().int().min(1).max(100).default(82),
  max_width: z.number().int().positive().optional(),
  max_height: z.number().int().positive().optional(),
  png_level: z.number().int().min(0).max(6).default(4),
  avif_speed: z.number().int().min(1).max(10).default(6),
  keep_metadata: z.boolean().default(false),
  lossless: z.boolean().default(false),
  /** SVG render DPI (only relevant for SVG input). Defaults to 96. */
  svg_dpi: z.number().positive().default(96),
  /** How to fit the image into max_width x max_height. */
  resize_mode: z.enum(['contain', 'cover', 'pad', 'stretch']).default('contain'),
  /** Background fill color for pad mode (hex string, e.g. "#000000"). */
  background_color: z.string().optional(),
});

export const ffmpegPresetSchema = z.object({
  video_codec: z.string().optional(),
  audio_codec: z.string().optional(),
  video_bitrate: z.string().optional(),
  crf: z.number().int().min(0).max(63).optional(),
  preset: z.string().optional(),
  audio_bitrate: z.string().optional(),
  max_width: z.number().int().positive().optional(),
  max_height: z.number().int().positive().optional(),
  sample_rate: z.number().int().positive().optional(),
  channels: z.number().int().positive().max(8).optional(),
  extra_args: z.array(z.string()).default([]),
  /** Trim start offset in seconds. */
  trim_start_sec: z.number().nonnegative().optional(),
  /** Trim duration in seconds. */
  trim_duration_sec: z.number().positive().optional(),
  /** Apply EBU R128 loudness normalization. */
  normalize_audio: z.boolean().default(false),
  /** Use 2-pass palette for GIF output. */
  gif_palette: z.boolean().default(false),
  /** GIF output frame rate (used with gif_palette). */
  gif_fps: z.number().int().min(1).max(60).optional(),
  /** Extract only this many video frames (1 = thumbnail). */
  vframes: z.number().int().positive().optional(),
});

export const newPresetSchema = z.object({
  name: z.string().trim().min(1, 'Name is required').max(80),
  kind: z.enum([
    'image', 'video', 'audio', 'document', 'pdf',
    'archive', 'font', 'spreadsheet',
    'presentation', 'ebook', 'vector',
  ]),
  config: z.unknown(),
});

export const pdfPresetSchema = z.object({
  /** Conversion direction matching the Rust PdfPresetConfig.direction field. */
  direction: z.enum(['to_pdf', 'to_images', 'merge_pdf', 'to_text']).default('to_images'),
  /** Output image format when direction is to_images. */
  image_format: z.enum(['png', 'jpg']).default('png'),
  /** DPI for PDF-to-image rendering. */
  dpi: z.number().int().min(72).max(600).default(150),
  /** JPEG quality when image_format is jpg. */
  quality: z.number().int().min(1).max(100).default(85),
  /** Paper size for to_pdf direction. */
  page_size: z.enum(['a4', 'letter', 'fit']).default('a4'),
});

export const archivePresetSchema = z.object({
  /** 'compress' | 'extract' */
  mode: z.enum(['compress', 'extract']).default('extract'),
  /** Output format for compression. */
  format: z.enum(['zip', 'tar.gz', 'tar.zst', '7z']).default('zip'),
  /** Compression level (1-9, format-dependent). */
  level: z.number().int().min(1).max(9).default(6),
});

export const fontPresetSchema = z.object({
  /** Target font format. */
  target_format: z.enum(['woff', 'woff2', 'ttf', 'otf', 'eot']).default('woff'),
});

export const spreadsheetPresetSchema = z.object({
  /** Target format. */
  target_format: z.enum(['xlsx', 'csv', 'tsv', 'ods']).default('csv'),
  /** Delimiter for CSV/TSV output (auto-set from format when unset). */
  delimiter: z.string().max(1).optional(),
});

export const documentPresetSchema = z.object({
  /** Pandoc input format string (e.g. 'markdown', 'docx', 'html').
   *  Empty string means "auto-detect from file extension" (omits --from flag). */
  from_format: z.string().default(''),
  /** Pandoc output format string (e.g. 'html', 'docx', 'epub'). */
  to_format: z.string().min(1).default('html'),
  /** Extra Pandoc CLI arguments. */
  extra_args: z.array(z.string()).default([]),
  /** Include a table of contents. */
  toc: z.boolean().default(false),
  /** TOC depth (1-6), only used when toc is true. */
  toc_depth: z.number().int().min(1).max(6).optional(),
  /** Number section headings. */
  number_sections: z.boolean().default(false),
  /** Path to a bibliography file (BibTeX, CSL JSON, etc.). */
  bibliography: z.string().optional(),
});

export type PdfPresetConfig = z.infer<typeof pdfPresetSchema>;
export type ArchivePresetConfig = z.infer<typeof archivePresetSchema>;
export type FontPresetConfig = z.infer<typeof fontPresetSchema>;
export type SpreadsheetPresetConfig = z.infer<typeof spreadsheetPresetSchema>;
export type DocumentPresetConfig = z.infer<typeof documentPresetSchema>;

export type ImagePresetConfig = z.infer<typeof imagePresetSchema>;
export type FfmpegPresetConfig = z.infer<typeof ffmpegPresetSchema>;
export type NewPresetInput = z.infer<typeof newPresetSchema>;

// ---------------------------------------------------------------------------
// Schemas for system-tool-based converters (phases 19-21)
// ---------------------------------------------------------------------------

/** Presentation converter config (LibreOffice). */
export const presentationPresetSchema = z.object({
  /** Target format: "pdf", "pptx", "odp", "png", "jpg". */
  target_format: z.enum(['pdf', 'pptx', 'odp', 'png', 'jpg']).default('pdf'),
});

/** Ebook converter config (Calibre). */
export const ebookPresetSchema = z.object({
  /** Target format. */
  target_format: z.enum(['epub', 'mobi', 'azw3', 'pdf', 'txt', 'rtf', 'htmlz', 'fb2']).default('epub'),
  /** Embed all fonts in the output file. */
  embed_fonts: z.boolean().default(false),
});

/** Vector graphics converter config (Inkscape). */
export const vectorPresetSchema = z.object({
  /** Target format: "svg", "png", "pdf", "eps". */
  target_format: z.enum(['svg', 'png', 'pdf', 'eps']).default('svg'),
  /** DPI for raster export (PNG). Defaults to 96. */
  dpi: z.number().int().min(36).max(1200).default(96),
});

export type PresentationPresetConfig = z.infer<typeof presentationPresetSchema>;
export type EbookPresetConfig = z.infer<typeof ebookPresetSchema>;
export type VectorPresetConfig = z.infer<typeof vectorPresetSchema>;
