/**
 * Zod schemas for validating preset configs at the boundary. Errors are
 * surfaced through `safeParse` and shown as inline form messages.
 */
import { z } from 'zod';

export const imagePresetSchema = z.object({
  /** Output format. Defaults to the output file extension when omitted. */
  format: z.enum(['png', 'jpg', 'jpeg', 'webp', 'avif', 'gif', 'bmp', 'tiff', 'ico']).optional(),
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
  kind: z.enum(['image', 'video', 'audio', 'document']),
  config: z.unknown(),
});

export type ImagePresetConfig = z.infer<typeof imagePresetSchema>;
export type FfmpegPresetConfig = z.infer<typeof ffmpegPresetSchema>;
export type NewPresetInput = z.infer<typeof newPresetSchema>;
