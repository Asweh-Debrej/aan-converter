import { describe, expect, it } from 'vitest';

import {
  cn,
  enrichPandocError,
  formatBytes,
  formatDuration,
  getPresetFormatHint,
  getPresetsForKind,
  isArchiveCompressPreset,
  isLatexPreset,
  kindMatchesPreset,
} from '../lib/utils';
import type { PresetRow } from '../lib/types';

// Helper to build a minimal PresetRow for tests
function makePreset(overrides: Partial<PresetRow> & { kind: string; config_json: string }): PresetRow {
  return {
    id: 'test-id',
    name: 'Test',
    is_builtin: false,
    created_at: '2024-01-01T00:00:00Z',
    ...overrides,
  } as unknown as PresetRow;
}

describe('cn', () => {
  it('merges duplicate utility classes deterministically', () => {
    expect(cn('p-2', 'p-4')).toBe('p-4');
    expect(cn('hidden', null, undefined, ['block'])).toBe('block');
  });
});

describe('formatBytes', () => {
  it('returns em-dash for null and zero', () => {
    expect(formatBytes(null)).toBe('—');
    expect(formatBytes(0)).toBe('—');
  });
  it('formats common sizes', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024 * 1024 * 5)).toBe('5.0 MB');
  });
});

describe('formatDuration', () => {
  it('returns em-dash for null', () => {
    expect(formatDuration(null)).toBe('—');
  });
  it('formats seconds, minutes, and hours', () => {
    expect(formatDuration(900)).toBe('1s');
    expect(formatDuration(62_000)).toBe('1m 2s');
    expect(formatDuration(3_661_000)).toBe('1h 1m');
  });
});

describe('isLatexPreset', () => {
  it('returns true for document presets targeting pdf', () => {
    const p = makePreset({ kind: 'document', config_json: '{"to_format":"pdf"}' });
    expect(isLatexPreset(p)).toBe(true);
  });

  it('returns false for document presets targeting other formats', () => {
    const p = makePreset({ kind: 'document', config_json: '{"to_format":"html"}' });
    expect(isLatexPreset(p)).toBe(false);
  });

  it('returns false for non-document presets', () => {
    const p = makePreset({ kind: 'image', config_json: '{"format":"png"}' });
    expect(isLatexPreset(p)).toBe(false);
  });

  it('returns false for malformed config_json', () => {
    const p = makePreset({ kind: 'document', config_json: 'not valid json' });
    expect(isLatexPreset(p)).toBe(false);
  });
});

describe('isArchiveCompressPreset', () => {
  it('returns true for archive-compress presets', () => {
    const p = makePreset({ kind: 'archive', config_json: '{"operation":"compress","format":"zip"}' });
    expect(isArchiveCompressPreset(p)).toBe(true);
  });

  it('returns false for archive-extract presets', () => {
    const p = makePreset({ kind: 'archive', config_json: '{"operation":"extract"}' });
    expect(isArchiveCompressPreset(p)).toBe(false);
  });

  it('returns false for non-archive presets', () => {
    const p = makePreset({ kind: 'image', config_json: '{"format":"png"}' });
    expect(isArchiveCompressPreset(p)).toBe(false);
  });

  it('returns false for null', () => {
    expect(isArchiveCompressPreset(null)).toBe(false);
  });
});

describe('getPresetFormatHint', () => {
  it('returns a prompt when no preset is selected', () => {
    expect(getPresetFormatHint(null)).toContain('Select a preset');
  });

  it('returns hint for image kind', () => {
    const p = makePreset({ kind: 'image', config_json: '{"format":"png"}' });
    expect(getPresetFormatHint(p)).toContain('PNG');
  });

  it('returns archive-compress hint when operation is compress', () => {
    const p = makePreset({ kind: 'archive', config_json: '{"operation":"compress"}' });
    expect(getPresetFormatHint(p)).toContain('Drop any files');
  });

  it('returns archive-extract hint when operation is extract', () => {
    const p = makePreset({ kind: 'archive', config_json: '{"operation":"extract"}' });
    expect(getPresetFormatHint(p)).toContain('ZIP');
  });

  it('returns pdf hint for pdf-to-images direction', () => {
    const p = makePreset({ kind: 'pdf', config_json: '{"direction":"to_images"}' });
    expect(getPresetFormatHint(p)).toContain('PDF');
  });
});

describe('enrichPandocError', () => {
  it('returns null for null input', () => {
    expect(enrichPandocError(null)).toBeNull();
  });

  it('enriches pdflatex-not-found errors', () => {
    const raw = 'pdflatex not found in PATH';
    const enriched = enrichPandocError(raw);
    expect(enriched).toContain('LaTeX is required');
    expect(enriched).toContain(raw);
  });

  it('enriches xelatex errors', () => {
    expect(enrichPandocError('xelatex: command not found')).toContain('LaTeX is required');
  });

  it('passes through unrelated errors unchanged', () => {
    const err = 'File not found: input.md';
    expect(enrichPandocError(err)).toBe(err);
  });
});

// ---------------------------------------------------------------------------
// kindMatchesPreset
// ---------------------------------------------------------------------------

describe('kindMatchesPreset', () => {
  it('returns true when file kind matches preset kind', () => {
    const p = makePreset({ kind: 'image', config_json: '{"format":"png"}' });
    expect(kindMatchesPreset('image', p)).toBe(true);
  });

  it('returns false when file kind differs from preset kind', () => {
    const p = makePreset({ kind: 'image', config_json: '{"format":"png"}' });
    expect(kindMatchesPreset('audio', p)).toBe(false);
    expect(kindMatchesPreset('video', p)).toBe(false);
  });

  it('returns true for image dropped on pdf-to_pdf preset', () => {
    const p = makePreset({ kind: 'pdf', config_json: '{"direction":"to_pdf"}' });
    expect(kindMatchesPreset('image', p)).toBe(true);
  });

  it('returns false for audio dropped on pdf-to_pdf preset', () => {
    const p = makePreset({ kind: 'pdf', config_json: '{"direction":"to_pdf"}' });
    expect(kindMatchesPreset('audio', p)).toBe(false);
  });

  it('returns false for image dropped on pdf-to_images preset', () => {
    const p = makePreset({ kind: 'pdf', config_json: '{"direction":"to_images"}' });
    expect(kindMatchesPreset('image', p)).toBe(false);
  });

  it('returns true when fileKind is null (cannot determine)', () => {
    const p = makePreset({ kind: 'image', config_json: '{}' });
    expect(kindMatchesPreset(null, p)).toBe(true);
  });

  it('returns true when preset is null', () => {
    expect(kindMatchesPreset('audio', null)).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// getPresetsForKind
// ---------------------------------------------------------------------------

describe('getPresetsForKind', () => {
  const imagePreset = makePreset({ kind: 'image', config_json: '{"format":"webp"}' });
  const videoPreset = makePreset({ kind: 'video', config_json: '{"container":"mp4"}' });
  const pdfToImages = makePreset({ kind: 'pdf', config_json: '{"direction":"to_images"}' });
  const pdfToPdf = makePreset({ kind: 'pdf', config_json: '{"direction":"to_pdf"}' });

  it('returns presets whose kind matches fileKind', () => {
    const result = getPresetsForKind([imagePreset, videoPreset, pdfToImages, pdfToPdf], 'image');
    expect(result).toContain(imagePreset);
    expect(result).toContain(pdfToPdf);
    expect(result).not.toContain(videoPreset);
    expect(result).not.toContain(pdfToImages);
  });

  it('returns pdf-to_images preset for pdf kind', () => {
    const result = getPresetsForKind([pdfToImages, pdfToPdf], 'pdf');
    expect(result).toContain(pdfToImages);
    expect(result).not.toContain(pdfToPdf);
  });

  it('returns empty array when nothing matches', () => {
    const result = getPresetsForKind([imagePreset, videoPreset], 'audio');
    expect(result).toHaveLength(0);
  });
});
