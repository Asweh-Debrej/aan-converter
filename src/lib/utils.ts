import { type ClassValue, clsx } from 'clsx';
import { twMerge } from 'tailwind-merge';

import type { JobKind, PresetRow } from './types';

/** Merge Tailwind class names safely. */
export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null || bytes === 0) return '—';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value.toFixed(value >= 10 || i === 0 ? 0 : 1)} ${units[i]}`;
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return '—';
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  const r = s % 60;
  if (m < 60) return `${m}m ${r}s`;
  const h = Math.floor(m / 60);
  return `${h}h ${m % 60}m`;
}

// ---------------------------------------------------------------------------
// Preset helpers
// ---------------------------------------------------------------------------

/** Safely parse a config_json string; returns an empty object on failure. */
function parseConfig(configJson: string): Record<string, unknown> {
  try {
    return JSON.parse(configJson) as Record<string, unknown>;
  } catch {
    return {};
  }
}

/**
 * Returns true when the given document preset targets PDF output, which
 * requires an external LaTeX distribution to be installed.
 */
export function isLatexPreset(preset: PresetRow): boolean {
  if (preset.kind !== 'document') return false;
  const cfg = parseConfig(preset.config_json);
  return cfg['to_format'] === 'pdf';
}

/**
 * Returns a human-readable hint describing what file types a preset accepts,
 * based on the preset kind (and operation for archive/pdf presets).
 */
export function getPresetFormatHint(preset: PresetRow | null): string {
  if (!preset) return 'Select a preset on the left first.';

  const cfg = parseConfig(preset.config_json);

  switch (preset.kind) {
    case 'image':
      return 'Accepts: PNG, JPEG, WebP, AVIF, GIF, BMP, TIFF, ICO, SVG, HEIC, JXL, RAW (CR2, NEF, ARW, DNG, CR3, PEF, SRW, and more), PSD, and more';
    case 'video':
      return 'Accepts: MP4, MOV, MKV, WebM, AVI, M4V, WMV, TS, and most video formats';
    case 'audio':
      return 'Accepts: MP3, AAC, M4A, FLAC, WAV, OGG, Opus, WMA, and more';
    case 'document':
      return 'Accepts: Markdown (.md), HTML, DOCX, ODT, RST, and other text-based formats supported by Pandoc';
    case 'pdf': {
      const direction = (cfg['direction'] as string | undefined) ?? 'to_images';
      if (direction === 'to_pdf') return 'Accepts: PNG, JPEG, WebP, BMP, TIFF images -- merges them into a PDF';
      return 'Accepts: PDF files -- renders each page as an image';
    }
    case 'archive': {
      const op = (cfg['operation'] as string | undefined) ?? 'extract';
      if (op === 'compress') return 'Drop any files or folders to add them to the archive';
      return 'Accepts: ZIP, 7Z, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, RAR, LZH, CAB, ISO archives';
    }
    case 'font':
      return 'Accepts: TTF, OTF, WOFF, WOFF2, EOT font files';
    case 'spreadsheet':
      return 'Accepts: XLSX, XLSM, XLS, ODS, CSV, TSV spreadsheet files';
    case 'presentation':
      return 'Accepts: PPTX, PPT, PPTM, ODP, KEY, PPS, PPSX and other presentation formats (requires LibreOffice)';
    case 'ebook':
      return 'Accepts: EPUB, MOBI, AZW, AZW3, FB2, LIT, CHM, CBR, CBZ, DJVU and other ebook formats (requires Calibre)';
    case 'vector':
      return 'Accepts: SVG, SVGZ, AI, EPS, EMF, WMF vector files (requires Inkscape)';
    default:
      return 'Drop files to convert them.';
  }
}

/**
 * Returns true when the preset expects archive-compress mode,
 * which uses a multi-file staging UI instead of a single file drop.
 */
export function isArchiveCompressPreset(preset: PresetRow | null): boolean {
  if (!preset || preset.kind !== 'archive') return false;
  const cfg = parseConfig(preset.config_json);
  return (cfg['operation'] as string | undefined) === 'compress';
}

/**
 * Returns true when the preset expects multiple PDF inputs (PDF merge).
 * The queue drop zone uses this to allow multiple file selections.
 */
export function isPdfMergePreset(preset: PresetRow | null): boolean {
  if (!preset || preset.kind !== 'pdf') return false;
  const cfg = parseConfig(preset.config_json);
  return (cfg['direction'] as string | undefined) === 'merge_pdf';
}

/**
 * Returns true when a preset supports multiple input files.
 * Covers both archive compress and PDF merge modes.
 */
export function isMultiInputPreset(preset: PresetRow | null): boolean {
  return isArchiveCompressPreset(preset) || isPdfMergePreset(preset);
}

// ---------------------------------------------------------------------------
// Error enrichment
// ---------------------------------------------------------------------------

/**
 * Enriches Pandoc error messages with actionable installation advice when a
 * LaTeX-related failure is detected (pdflatex / xelatex not found, etc.).
 */
export function enrichPandocError(error: string | null): string | null {
  if (!error) return null;
  if (/pdflatex|xelatex|lualatex|latex.*not found|command not found.*latex/i.test(error)) {
    return (
      'LaTeX is required for PDF output but was not found. ' +
      'Install TeX Live (Linux/macOS) or MiKTeX (Windows), then retry.\n\n' +
      'Original error: ' +
      error
    );
  }
  return error;
}

// ---------------------------------------------------------------------------
// File-kind validation
// ---------------------------------------------------------------------------

/**
 * Returns true when a file of `fileKind` is likely compatible with `preset`.
 *
 * This is a best-effort check used to warn the user when a dropped file looks
 * wrong for the selected preset. False positives are acceptable (we warn but
 * still submit). False negatives are not harmful (no warning, backend rejects).
 *
 * PDF preset direction matters:
 * - direction="to_images": preset takes a PDF and renders pages -- accepts `pdf` files.
 * - direction="to_pdf":    preset merges images into a PDF -- accepts `image` files.
 */
export function kindMatchesPreset(fileKind: JobKind | null, preset: PresetRow | null): boolean {
  if (!fileKind || !preset) return true; // cannot determine -- allow
  if (preset.kind === 'pdf') {
    const cfg = parseConfig(preset.config_json);
    const direction = (cfg['direction'] as string | undefined) ?? 'to_images';
    return direction === 'to_pdf' ? fileKind === 'image' : fileKind === 'pdf';
  }
  return fileKind === preset.kind;
}

/**
 * Returns the subset of `presets` that can process a file of `fileKind`.
 * Useful for suggesting alternatives when a mismatch is detected.
 *
 * Mirrors the PDF-direction logic from {@link kindMatchesPreset}.
 */
export function getPresetsForKind(presets: PresetRow[], fileKind: JobKind): PresetRow[] {
  return presets.filter((p) => {
    if (p.kind === 'pdf') {
      const cfg = parseConfig(p.config_json);
      const direction = (cfg['direction'] as string | undefined) ?? 'to_images';
      return direction === 'to_pdf' ? fileKind === 'image' : fileKind === 'pdf';
    }
    return p.kind === fileKind;
  });
}

