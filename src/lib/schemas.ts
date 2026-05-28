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
});

export const newPresetSchema = z.object({
  name: z.string().trim().min(1, 'Name is required').max(80),
  kind: z.enum(['image', 'video', 'audio', 'document', 'pdf', 'archive', 'font', 'spreadsheet']),
  config: z.unknown(),
});

export const pdfPresetSchema = z.object({
  /** 'images-to-pdf' | 'pdf-to-images' */
  mode: z.enum(['images-to-pdf', 'pdf-to-images']).default('images-to-pdf'),
  /** Output image format when extracting pages. */
  output_format: z.enum(['png', 'jpg']).default('png'),
  /** DPI for PDF-to-image rendering. */
  dpi: z.number().int().min(72).max(600).default(150),
  /** JPEG quality when output_format is jpg. */
  quality: z.number().int().min(1).max(100).default(85),
  /** Paper size for images-to-pdf. */
  page_size: z.enum(['a4', 'letter', 'fit']).default('a4'),
});

export const archivePresetSchema = z.object({
  /** 'compress' | 'extract' */
  mode: z.enum(['compress', 'extract']).default('extract'),
  /** Output format for compression. */
  format: z.enum(['zip', 'tar.gz', 'tar.zst']).default('zip'),
  /** Compression level (1-9, format-dependent). */
  level: z.number().int().min(1).max(9).default(6),
});

export const fontPresetSchema = z.object({
  /** Target font format. */
  target_format: z.enum(['woff', 'ttf', 'otf']).default('woff'),
});

export const spreadsheetPresetSchema = z.object({
  /** Target format. */
  target_format: z.enum(['xlsx', 'csv', 'tsv']).default('csv'),
  /** Delimiter for CSV/TSV output (auto-set from format when unset). */
  delimiter: z.string().max(1).optional(),
});

export const documentPresetSchema = z.object({
  /** Pandoc input format string (e.g. 'markdown', 'docx', 'html'). */
  from_format: z.string().min(1).default('markdown'),
  /** Pandoc output format string (e.g. 'html', 'docx', 'epub'). */
  to_format: z.string().min(1).default('html'),
  /** Extra Pandoc CLI arguments. */
  extra_args: z.array(z.string()).default([]),
});

export type PdfPresetConfig = z.infer<typeof pdfPresetSchema>;
export type ArchivePresetConfig = z.infer<typeof archivePresetSchema>;
export type FontPresetConfig = z.infer<typeof fontPresetSchema>;
export type SpreadsheetPresetConfig = z.infer<typeof spreadsheetPresetSchema>;
export type DocumentPresetConfig = z.infer<typeof documentPresetSchema>;

export type ImagePresetConfig = z.infer<typeof imagePresetSchema>;
export type FfmpegPresetConfig = z.infer<typeof ffmpegPresetSchema>;
export type NewPresetInput = z.infer<typeof newPresetSchema>;
