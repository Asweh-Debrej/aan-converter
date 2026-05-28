import { describe, expect, it } from 'vitest';

import { documentPresetSchema, ffmpegPresetSchema, imagePresetSchema, newPresetSchema } from '../lib/schemas';

describe('imagePresetSchema', () => {
  it('applies sensible defaults', () => {
    const result = imagePresetSchema.parse({});
    expect(result.quality).toBe(82);
    expect(result.png_level).toBe(4);
    expect(result.keep_metadata).toBe(false);
    expect(result.resize_mode).toBe('contain');
  });

  it('rejects out-of-range quality', () => {
    expect(() => imagePresetSchema.parse({ quality: 101 })).toThrow();
    expect(() => imagePresetSchema.parse({ quality: 0 })).toThrow();
  });

  it('accepts known formats only', () => {
    expect(() => imagePresetSchema.parse({ format: 'pdf' })).toThrow();
    expect(imagePresetSchema.parse({ format: 'webp' }).format).toBe('webp');
  });

  it('accepts all resize modes', () => {
    for (const mode of ['contain', 'cover', 'pad', 'stretch'] as const) {
      expect(imagePresetSchema.parse({ resize_mode: mode }).resize_mode).toBe(mode);
    }
  });

  it('rejects unknown resize mode', () => {
    expect(() => imagePresetSchema.parse({ resize_mode: 'crop' })).toThrow();
  });

  it('accepts optional background_color', () => {
    const r = imagePresetSchema.parse({ resize_mode: 'pad', background_color: '#ff0000' });
    expect(r.background_color).toBe('#ff0000');
  });
});

describe('ffmpegPresetSchema', () => {
  it('defaults extra_args to empty array', () => {
    expect(ffmpegPresetSchema.parse({}).extra_args).toEqual([]);
  });

  it('caps audio channels at 8', () => {
    expect(() => ffmpegPresetSchema.parse({ channels: 16 })).toThrow();
  });

  it('defaults normalize_audio and gif_palette to false', () => {
    const r = ffmpegPresetSchema.parse({});
    expect(r.normalize_audio).toBe(false);
    expect(r.gif_palette).toBe(false);
  });

  it('accepts trim fields', () => {
    const r = ffmpegPresetSchema.parse({ trim_start_sec: 5.5, trim_duration_sec: 30 });
    expect(r.trim_start_sec).toBe(5.5);
    expect(r.trim_duration_sec).toBe(30);
  });

  it('rejects negative trim_start_sec', () => {
    expect(() => ffmpegPresetSchema.parse({ trim_start_sec: -1 })).toThrow();
  });
});

describe('documentPresetSchema', () => {
  it('defaults toc and number_sections to false', () => {
    const r = documentPresetSchema.parse({ from_format: 'markdown', to_format: 'html' });
    expect(r.toc).toBe(false);
    expect(r.number_sections).toBe(false);
  });

  it('accepts toc_depth when toc is true', () => {
    const r = documentPresetSchema.parse({ from_format: 'md', to_format: 'html', toc: true, toc_depth: 3 });
    expect(r.toc_depth).toBe(3);
  });

  it('rejects toc_depth outside 1-6', () => {
    expect(() => documentPresetSchema.parse({ from_format: 'md', to_format: 'html', toc_depth: 0 })).toThrow();
    expect(() => documentPresetSchema.parse({ from_format: 'md', to_format: 'html', toc_depth: 7 })).toThrow();
  });
});

describe('newPresetSchema', () => {
  it('trims and rejects empty names', () => {
    expect(() => newPresetSchema.parse({ name: '   ', kind: 'image', config: {} })).toThrow();
    expect(newPresetSchema.parse({ name: '  Hi ', kind: 'image', config: {} }).name).toBe('Hi');
  });
});
