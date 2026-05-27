import { describe, expect, it } from 'vitest';

import { imagePresetSchema, ffmpegPresetSchema, newPresetSchema } from '../lib/schemas';

describe('imagePresetSchema', () => {
  it('applies sensible defaults', () => {
    const result = imagePresetSchema.parse({});
    expect(result.quality).toBe(82);
    expect(result.png_level).toBe(4);
    expect(result.keep_metadata).toBe(false);
  });

  it('rejects out-of-range quality', () => {
    expect(() => imagePresetSchema.parse({ quality: 101 })).toThrow();
    expect(() => imagePresetSchema.parse({ quality: 0 })).toThrow();
  });

  it('accepts known formats only', () => {
    expect(() => imagePresetSchema.parse({ format: 'pdf' })).toThrow();
    expect(imagePresetSchema.parse({ format: 'webp' }).format).toBe('webp');
  });
});

describe('ffmpegPresetSchema', () => {
  it('defaults extra_args to empty array', () => {
    expect(ffmpegPresetSchema.parse({}).extra_args).toEqual([]);
  });
  it('caps audio channels at 8', () => {
    expect(() => ffmpegPresetSchema.parse({ channels: 16 })).toThrow();
  });
});

describe('newPresetSchema', () => {
  it('trims and rejects empty names', () => {
    expect(() => newPresetSchema.parse({ name: '   ', kind: 'image', config: {} })).toThrow();
    expect(newPresetSchema.parse({ name: '  Hi ', kind: 'image', config: {} }).name).toBe('Hi');
  });
});
