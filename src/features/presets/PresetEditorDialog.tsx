/**
 * Modal dialog for creating and editing user presets.
 *
 * - Creating: name + kind selector + config form.
 * - Editing: name + config form (kind is immutable after creation).
 *
 * Validates with the same Zod schemas used on the backend so errors surface
 * immediately without a round trip.
 */
import { useEffect, useState } from 'react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { tauri } from '@/lib/tauri';
import type { JobKind, PresetRow } from '@/lib/types';
import {
  imagePresetSchema,
  ffmpegPresetSchema,
  pdfPresetSchema,
  archivePresetSchema,
  fontPresetSchema,
  spreadsheetPresetSchema,
  documentPresetSchema,
  presentationPresetSchema,
  ebookPresetSchema,
  vectorPresetSchema,
  type ImagePresetConfig,
  type FfmpegPresetConfig,
  type PdfPresetConfig,
  type ArchivePresetConfig,
  type FontPresetConfig,
  type SpreadsheetPresetConfig,
  type DocumentPresetConfig,
  type PresentationPresetConfig,
  type EbookPresetConfig,
  type VectorPresetConfig,
} from '@/lib/schemas';
import { cn } from '@/lib/utils';

// ---------- helpers ---------------------------------------------------------

function parseConfig(row: PresetRow): Record<string, unknown> {
  try {
    return JSON.parse(row.config_json) as Record<string, unknown>;
  } catch {
    return {};
  }
}

// ---------- sub-forms -------------------------------------------------------

const IMAGE_FORMATS = ['png', 'jpg', 'webp', 'avif', 'gif', 'bmp', 'tiff', 'ico', 'icns', 'eps'] as const;
const KIND_LABELS: Record<JobKind, string> = {
  image: 'Image',
  video: 'Video',
  audio: 'Audio',
  document: 'Document',
  pdf: 'PDF',
  archive: 'Archive',
  font: 'Font',
  spreadsheet: 'Spreadsheet',
  presentation: 'Presentation',
  ebook: 'Ebook',
  vector: 'Vector',
};

function NativeSelect({
  value,
  onChange,
  children,
  className,
  id,
}: {
  value: string;
  onChange: (v: string) => void;
  children: React.ReactNode;
  className?: string;
  id?: string;
}) {
  return (
    <select
      id={id}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className={cn(
        'h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-sm shadow-sm',
        'focus:outline-none focus:ring-1 focus:ring-ring',
        className
      )}
    >
      {children}
    </select>
  );
}

function RangeField({
  id,
  label,
  value,
  min,
  max,
  onChange,
}: {
  id: string;
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (v: number) => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between">
        <Label htmlFor={id}>{label}</Label>
        <span className="text-xs text-muted-foreground">{value}</span>
      </div>
      <input
        id={id}
        type="range"
        min={min}
        max={max}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="h-2 w-full cursor-pointer accent-primary"
      />
    </div>
  );
}

function NumberOptField({
  id,
  label,
  placeholder,
  value,
  onChange,
}: {
  id: string;
  label: string;
  placeholder?: string;
  value: number | undefined;
  onChange: (v: number | undefined) => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type="number"
        min={1}
        placeholder={placeholder}
        value={value ?? ''}
        onChange={(e) => {
          const n = parseInt(e.target.value, 10);
          onChange(isNaN(n) ? undefined : n);
        }}
      />
    </div>
  );
}

function ToggleField({
  id,
  label,
  value,
  onChange,
}: {
  id: string;
  label: string;
  value: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between">
      <Label htmlFor={id}>{label}</Label>
      <Switch id={id} checked={value} onCheckedChange={onChange} />
    </div>
  );
}

// ---------- ImageConfigForm -------------------------------------------------

function ImageConfigForm({
  config,
  onChange,
}: {
  config: Partial<ImagePresetConfig>;
  onChange: (c: Partial<ImagePresetConfig>) => void;
}) {
  const set = <K extends keyof ImagePresetConfig>(key: K, val: ImagePresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const format = config.format ?? 'webp';
  const isPng = format === 'png';
  const isAvif = format === 'avif';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="img-format">Output format</Label>
        <NativeSelect
          id="img-format"
          value={format}
          onChange={(v) => set('format', v as ImagePresetConfig['format'])}
        >
          {IMAGE_FORMATS.map((f) => (
            <option key={f} value={f}>
              {f.toUpperCase()}
            </option>
          ))}
        </NativeSelect>
      </div>

      {!isPng && format !== 'icns' && format !== 'eps' && (
        <RangeField
          id="img-quality"
          label="Quality"
          value={config.quality ?? 82}
          min={1}
          max={100}
          onChange={(v) => set('quality', v)}
        />
      )}

      {isPng && (
        <RangeField
          id="img-png-level"
          label="PNG compression level"
          value={config.png_level ?? 4}
          min={0}
          max={6}
          onChange={(v) => set('png_level', v)}
        />
      )}

      {isAvif && (
        <RangeField
          id="img-avif-speed"
          label="AVIF encode speed (1 slow = smaller)"
          value={config.avif_speed ?? 6}
          min={1}
          max={10}
          onChange={(v) => set('avif_speed', v)}
        />
      )}

      <div className="grid grid-cols-2 gap-3">
        <NumberOptField
          id="img-max-width"
          label="Max width (px)"
          placeholder="none"
          value={config.max_width}
          onChange={(v) => set('max_width', v)}
        />
        <NumberOptField
          id="img-max-height"
          label="Max height (px)"
          placeholder="none"
          value={config.max_height}
          onChange={(v) => set('max_height', v)}
        />
      </div>

      <div className="flex flex-col gap-3 rounded-md border p-3">
        <p className="text-xs font-medium text-muted-foreground">Advanced</p>
        <ToggleField
          id="img-keep-meta"
          label="Keep EXIF metadata"
          value={config.keep_metadata ?? false}
          onChange={(v) => set('keep_metadata', v)}
        />
        <ToggleField
          id="img-lossless"
          label="Lossless (WebP / AVIF)"
          value={config.lossless ?? false}
          onChange={(v) => set('lossless', v)}
        />
        <NumberOptField
          id="img-svg-dpi"
          label="SVG render DPI"
          placeholder="96"
          value={config.svg_dpi}
          onChange={(v) => set('svg_dpi', v ?? 96)}
        />
      </div>

      <div className="flex flex-col gap-3 rounded-md border p-3">
        <p className="text-xs font-medium text-muted-foreground">Resize</p>
        <div className="flex flex-col gap-1">
          <Label htmlFor="img-resize-mode">Resize mode</Label>
          <NativeSelect
            id="img-resize-mode"
            value={config.resize_mode ?? 'contain'}
            onChange={(v) => set('resize_mode', v as ImagePresetConfig['resize_mode'])}
          >
            <option value="contain">Contain (shrink only, keep ratio)</option>
            <option value="cover">Cover (fill & crop center)</option>
            <option value="pad">Pad (letterbox with background)</option>
            <option value="stretch">Stretch (ignore ratio)</option>
          </NativeSelect>
        </div>
        {(config.resize_mode ?? 'contain') === 'pad' && (
          <div className="flex flex-col gap-1">
            <Label htmlFor="img-bg-color">Background color</Label>
            <div className="flex items-center gap-2">
              <input
                id="img-bg-color"
                type="color"
                value={config.background_color ?? '#000000'}
                onChange={(e) => set('background_color', e.target.value)}
                className="h-9 w-14 cursor-pointer rounded-md border border-input bg-background p-1"
              />
              <Input
                placeholder="#000000"
                value={config.background_color ?? ''}
                onChange={(e) => set('background_color', e.target.value || undefined)}
              />
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

// ---------- FfmpegConfigForm ------------------------------------------------

function FfmpegConfigForm({
  config,
  onChange,
  kind,
}: {
  config: Partial<FfmpegPresetConfig>;
  onChange: (c: Partial<FfmpegPresetConfig>) => void;
  kind?: string;
}) {
  const set = <K extends keyof FfmpegPresetConfig>(key: K, val: FfmpegPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const isAudio = kind === 'audio';
  const isVideo = !isAudio;

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <Label htmlFor="ff-vc">Video codec</Label>
          <Input
            id="ff-vc"
            placeholder="e.g. libx264"
            value={config.video_codec ?? ''}
            onChange={(e) => set('video_codec', e.target.value || undefined)}
          />
        </div>
        <div className="flex flex-col gap-1">
          <Label htmlFor="ff-ac">Audio codec</Label>
          <Input
            id="ff-ac"
            placeholder="e.g. aac"
            value={config.audio_codec ?? ''}
            onChange={(e) => set('audio_codec', e.target.value || undefined)}
          />
        </div>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <Label htmlFor="ff-vb">Video bitrate</Label>
          <Input
            id="ff-vb"
            placeholder="e.g. 2M"
            value={config.video_bitrate ?? ''}
            onChange={(e) => set('video_bitrate', e.target.value || undefined)}
          />
        </div>
        <div className="flex flex-col gap-1">
          <Label htmlFor="ff-ab">Audio bitrate</Label>
          <Input
            id="ff-ab"
            placeholder="e.g. 128k"
            value={config.audio_bitrate ?? ''}
            onChange={(e) => set('audio_bitrate', e.target.value || undefined)}
          />
        </div>
      </div>

      {config.video_codec && (
        <RangeField
          id="ff-crf"
          label="CRF (quality, lower = better)"
          value={config.crf ?? 23}
          min={0}
          max={63}
          onChange={(v) => set('crf', v)}
        />
      )}

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <Label htmlFor="ff-preset">Encoder preset</Label>
          <Input
            id="ff-preset"
            placeholder="e.g. medium"
            value={config.preset ?? ''}
            onChange={(e) => set('preset', e.target.value || undefined)}
          />
        </div>
        <NumberOptField
          id="ff-max-h"
          label="Max height (px)"
          placeholder="none"
          value={config.max_height}
          onChange={(v) => set('max_height', v)}
        />
      </div>

      <div className="flex flex-col gap-1">
        <Label htmlFor="ff-extra">Extra args (one per line)</Label>
        <textarea
          id="ff-extra"
          rows={3}
          placeholder={'-vf\nscale=1280:-2'}
          value={(config.extra_args ?? []).join('\n')}
          onChange={(e) => set('extra_args', e.target.value ? e.target.value.split('\n') : [])}
          className="w-full rounded-md border border-input bg-background px-3 py-2 text-sm shadow-sm focus:outline-none focus:ring-1 focus:ring-ring"
        />
        <p className="text-xs text-muted-foreground">One argument per line, in order.</p>
      </div>

      <div className="flex flex-col gap-3 rounded-md border p-3">
        <p className="text-xs font-medium text-muted-foreground">Trim</p>
        <div className="grid grid-cols-2 gap-3">
          <div className="flex flex-col gap-1">
            <Label htmlFor="ff-trim-start">Start offset (sec)</Label>
            <Input
              id="ff-trim-start"
              type="number"
              min={0}
              step={0.1}
              placeholder="0"
              value={config.trim_start_sec ?? ''}
              onChange={(e) => {
                const v = parseFloat(e.target.value);
                set('trim_start_sec', isNaN(v) ? undefined : v);
              }}
            />
          </div>
          <div className="flex flex-col gap-1">
            <Label htmlFor="ff-trim-dur">Duration (sec)</Label>
            <Input
              id="ff-trim-dur"
              type="number"
              min={0.1}
              step={0.1}
              placeholder="none"
              value={config.trim_duration_sec ?? ''}
              onChange={(e) => {
                const v = parseFloat(e.target.value);
                set('trim_duration_sec', isNaN(v) ? undefined : v);
              }}
            />
          </div>
        </div>
      </div>

      {isAudio && (
        <ToggleField
          id="ff-normalize"
          label="Normalize audio (EBU R128)"
          value={config.normalize_audio ?? false}
          onChange={(v) => set('normalize_audio', v)}
        />
      )}

      {isVideo && (
        <div className="flex flex-col gap-3 rounded-md border p-3">
          <p className="text-xs font-medium text-muted-foreground">GIF output</p>
          <ToggleField
            id="ff-gif-palette"
            label="Use 2-pass palette (high quality)"
            value={config.gif_palette ?? false}
            onChange={(v) => set('gif_palette', v)}
          />
          {config.gif_palette && (
            <NumberOptField
              id="ff-gif-fps"
              label="GIF frame rate"
              placeholder="10"
              value={config.gif_fps}
              onChange={(v) => set('gif_fps', v)}
            />
          )}
        </div>
      )}
    </div>
  );
}

// ---------- PdfConfigForm ---------------------------------------------------

function PdfConfigForm({
  config,
  onChange,
}: {
  config: Partial<PdfPresetConfig>;
  onChange: (c: Partial<PdfPresetConfig>) => void;
}) {
  const set = <K extends keyof PdfPresetConfig>(key: K, val: PdfPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const direction = config.direction ?? 'to_images';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="pdf-direction">Mode</Label>
        <NativeSelect
          id="pdf-direction"
          value={direction}
          onChange={(v) => set('direction', v as PdfPresetConfig['direction'])}
        >
          <option value="to_pdf">Images → PDF</option>
          <option value="to_images">PDF → Images (pages)</option>
          <option value="to_text">PDF → Plain text</option>
          <option value="merge_pdf">Merge PDFs into one</option>
        </NativeSelect>
      </div>

      {direction === 'to_images' && (
        <>
          <div className="flex flex-col gap-1">
            <Label htmlFor="pdf-img-fmt">Output format</Label>
            <NativeSelect
              id="pdf-img-fmt"
              value={config.image_format ?? 'png'}
              onChange={(v) => set('image_format', v as PdfPresetConfig['image_format'])}
            >
              <option value="png">PNG</option>
              <option value="jpg">JPEG</option>
            </NativeSelect>
          </div>
          <RangeField
            id="pdf-dpi"
            label="DPI"
            value={config.dpi ?? 150}
            min={72}
            max={600}
            onChange={(v) => set('dpi', v)}
          />
          {(config.image_format ?? 'png') === 'jpg' && (
            <RangeField
              id="pdf-quality"
              label="JPEG quality"
              value={config.quality ?? 85}
              min={1}
              max={100}
              onChange={(v) => set('quality', v)}
            />
          )}
        </>
      )}

      {direction === 'to_pdf' && (
        <div className="flex flex-col gap-1">
          <Label htmlFor="pdf-page-size">Page size</Label>
          <NativeSelect
            id="pdf-page-size"
            value={config.page_size ?? 'a4'}
            onChange={(v) => set('page_size', v as PdfPresetConfig['page_size'])}
          >
            <option value="a4">A4</option>
            <option value="letter">Letter</option>
            <option value="fit">Fit to image</option>
          </NativeSelect>
        </div>
      )}

      {direction === 'to_text' && (
        <p className="rounded-md border border-blue-300 bg-blue-50 px-3 py-2 text-xs text-blue-800 dark:border-blue-700 dark:bg-blue-950 dark:text-blue-300">
          Extracts the text layer from a PDF. Works well for text-based PDFs.
          Scanned/image-only PDFs will produce empty or minimal output (no OCR).
        </p>
      )}
    </div>
  );
}

// ---------- ArchiveConfigForm -----------------------------------------------

function ArchiveConfigForm({
  config,
  onChange,
}: {
  config: Partial<ArchivePresetConfig>;
  onChange: (c: Partial<ArchivePresetConfig>) => void;
}) {
  const set = <K extends keyof ArchivePresetConfig>(key: K, val: ArchivePresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const mode = config.mode ?? 'extract';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="arc-mode">Mode</Label>
        <NativeSelect
          id="arc-mode"
          value={mode}
          onChange={(v) => set('mode', v as ArchivePresetConfig['mode'])}
        >
          <option value="extract">Extract</option>
          <option value="compress">Compress</option>
        </NativeSelect>
      </div>

      {mode === 'compress' && (
        <>
          <div className="flex flex-col gap-1">
            <Label htmlFor="arc-fmt">Archive format</Label>
            <NativeSelect
              id="arc-fmt"
              value={config.format ?? 'zip'}
              onChange={(v) => set('format', v as ArchivePresetConfig['format'])}
            >
              <option value="zip">ZIP</option>
              <option value="tar.gz">TAR.GZ</option>
              <option value="tar.zst">TAR.ZST (Zstandard)</option>
              <option value="7z">7Z (solid, high compression)</option>
            </NativeSelect>
          </div>
          <RangeField
            id="arc-level"
            label="Compression level"
            value={config.level ?? 6}
            min={1}
            max={9}
            onChange={(v) => set('level', v)}
          />
        </>
      )}
    </div>
  );
}

// ---------- FontConfigForm --------------------------------------------------

function FontConfigForm({
  config,
  onChange,
}: {
  config: Partial<FontPresetConfig>;
  onChange: (c: Partial<FontPresetConfig>) => void;
}) {
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="font-fmt">Target format</Label>
        <NativeSelect
          id="font-fmt"
          value={config.target_format ?? 'woff'}
          onChange={(v) =>
            onChange({ ...config, target_format: v as FontPresetConfig['target_format'] })
          }
        >
          <option value="woff">WOFF1 (web, legacy)</option>
          <option value="woff2">WOFF2 (web, modern)</option>
          <option value="ttf">TTF (desktop)</option>
          <option value="otf">OTF (desktop)</option>
          <option value="eot">EOT (legacy IE)</option>
        </NativeSelect>
        {(config.target_format ?? 'woff') === 'woff2' && (
          <p className="text-xs text-muted-foreground">
            WOFF2 decoding only supports files without glyph table transformation. If conversion
            fails, convert the WOFF2 back to TTF using an external tool first.
          </p>
        )}
      </div>
    </div>
  );
}

// ---------- SpreadsheetConfigForm -------------------------------------------

function SpreadsheetConfigForm({
  config,
  onChange,
}: {
  config: Partial<SpreadsheetPresetConfig>;
  onChange: (c: Partial<SpreadsheetPresetConfig>) => void;
}) {
  const fmt = config.target_format ?? 'csv';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="ss-fmt">Target format</Label>
        <NativeSelect
          id="ss-fmt"
          value={fmt}
          onChange={(v) =>
            onChange({ ...config, target_format: v as SpreadsheetPresetConfig['target_format'] })
          }
        >
          <option value="xlsx">XLSX (Excel)</option>
          <option value="csv">CSV</option>
          <option value="tsv">TSV</option>
          <option value="ods">ODS (LibreOffice)</option>
        </NativeSelect>
      </div>
    </div>
  );
}

// ---------- DocumentConfigForm ----------------------------------------------

const DOC_FROM_OPTIONS = [
  { value: '', label: '(auto-detect from file extension)' },
  { value: 'markdown', label: 'Markdown' },
  { value: 'docx', label: 'DOCX (Word)' },
  { value: 'odt', label: 'ODT (LibreOffice Writer)' },
  { value: 'html', label: 'HTML' },
  { value: 'rst', label: 'reStructuredText' },
  { value: 'latex', label: 'LaTeX' },
  { value: 'org', label: 'Org-mode' },
  { value: 'asciidoc', label: 'AsciiDoc' },
  { value: 'ipynb', label: 'Jupyter Notebook' },
  { value: 'textile', label: 'Textile' },
  { value: 'mediawiki', label: 'MediaWiki' },
  { value: 'epub', label: 'EPUB' },
  { value: 'txt', label: 'Plain text / TXT' },
] as const;

const DOC_TO_OPTIONS = [
  { value: 'html', label: 'HTML' },
  { value: 'plain', label: 'Plain text (.txt)' },
  { value: 'docx', label: 'DOCX (Word)' },
  { value: 'odt', label: 'ODT (LibreOffice Writer)' },
  { value: 'markdown', label: 'Markdown' },
  { value: 'rst', label: 'reStructuredText' },
  { value: 'latex', label: 'LaTeX' },
  { value: 'epub', label: 'EPUB' },
  { value: 'pdf', label: 'PDF (requires LaTeX)' },
  { value: 'asciidoc', label: 'AsciiDoc' },
  { value: 'man', label: 'Man page' },
  { value: 'docbook5', label: 'DocBook XML' },
  { value: 'mediawiki', label: 'MediaWiki markup' },
  { value: 'ipynb', label: 'Jupyter Notebook' },
] as const;

const KNOWN_FROM_VALUES = new Set(DOC_FROM_OPTIONS.map((o) => o.value));
const KNOWN_TO_VALUES = new Set(DOC_TO_OPTIONS.map((o) => o.value));

function DocumentConfigForm({
  config,
  onChange,
}: {
  config: Partial<DocumentPresetConfig>;
  onChange: (c: Partial<DocumentPresetConfig>) => void;
}) {
  const set = <K extends keyof DocumentPresetConfig>(key: K, val: DocumentPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const from = config.from_format ?? '';
  const to = config.to_format ?? 'html';
  const isPdf = to === 'pdf';

  // Allow freeform custom values not in the dropdown list
  const isCustomFrom = from !== '' && !(KNOWN_FROM_VALUES as Set<string>).has(from);
  const isCustomTo = !(KNOWN_TO_VALUES as Set<string>).has(to);

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <Label htmlFor="doc-from">From format</Label>
          <NativeSelect
            id="doc-from"
            value={isCustomFrom ? '__custom__' : from}
            onChange={(v) => {
              if (v === '__custom__') return; // user must type in the input below
              set('from_format', v);
            }}
          >
            {DOC_FROM_OPTIONS.map((o) => (
              <option key={o.value} value={o.value}>{o.label}</option>
            ))}
            <option value="__custom__">Custom…</option>
          </NativeSelect>
          {isCustomFrom && (
            <Input
              placeholder="pandoc format string"
              value={from}
              onChange={(e) => set('from_format', e.target.value)}
              className="mt-1"
            />
          )}
          {from === '' && (
            <p className="text-xs text-muted-foreground">
              Pandoc will infer the format from the file extension.
            </p>
          )}
        </div>
        <div className="flex flex-col gap-1">
          <Label htmlFor="doc-to">To format</Label>
          <NativeSelect
            id="doc-to"
            value={isCustomTo ? '__custom__' : to}
            onChange={(v) => {
              if (v === '__custom__') return;
              set('to_format', v);
            }}
          >
            {DOC_TO_OPTIONS.map((o) => (
              <option key={o.value} value={o.value}>{o.label}</option>
            ))}
            <option value="__custom__">Custom…</option>
          </NativeSelect>
          {isCustomTo && (
            <Input
              placeholder="pandoc format string"
              value={to}
              onChange={(e) => set('to_format', e.target.value)}
              className="mt-1"
            />
          )}
        </div>
      </div>
      {isPdf && (
        <p className="rounded-md border border-amber-300 bg-amber-50 px-3 py-2 text-xs text-amber-800 dark:border-amber-700 dark:bg-amber-950 dark:text-amber-300">
          PDF output requires a LaTeX distribution (e.g. TeX Live) to be installed.
        </p>
      )}
      <div className="flex flex-col gap-1">
        <Label htmlFor="doc-extra">Extra Pandoc args (one per line)</Label>
        <textarea
          id="doc-extra"
          rows={3}
          placeholder={'--standalone\n--toc'}
          value={(config.extra_args ?? []).join('\n')}
          onChange={(e) =>
            set('extra_args', e.target.value ? e.target.value.split('\n') : [])
          }
          className="w-full rounded-md border border-input bg-background px-3 py-2 text-sm shadow-sm focus:outline-none focus:ring-1 focus:ring-ring"
        />
        <p className="text-xs text-muted-foreground">
          Pandoc CLI arguments, one per line. Requires Pandoc to be installed.
        </p>
      </div>

      <div className="flex flex-col gap-3 rounded-md border p-3">
        <p className="text-xs font-medium text-muted-foreground">Structure</p>
        <ToggleField
          id="doc-toc"
          label="Table of contents"
          value={config.toc ?? false}
          onChange={(v) => set('toc', v)}
        />
        {config.toc && (
          <div className="flex flex-col gap-1">
            <Label htmlFor="doc-toc-depth">TOC depth (heading levels)</Label>
            <Input
              id="doc-toc-depth"
              type="number"
              min={1}
              max={6}
              placeholder="3"
              value={config.toc_depth ?? ''}
              onChange={(e) => {
                const n = parseInt(e.target.value, 10);
                set('toc_depth', isNaN(n) ? undefined : n);
              }}
            />
          </div>
        )}
        <ToggleField
          id="doc-number-sections"
          label="Number sections"
          value={config.number_sections ?? false}
          onChange={(v) => set('number_sections', v)}
        />
      </div>
    </div>
  );
}

// ---------- PresentationConfigForm -----------------------------------------

function PresentationConfigForm({
  config,
  onChange,
}: {
  config: Partial<PresentationPresetConfig>;
  onChange: (c: Partial<PresentationPresetConfig>) => void;
}) {
  const fmt = config.target_format ?? 'pdf';
  const isImage = fmt === 'png' || fmt === 'jpg';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="pres-fmt">Target format</Label>
        <NativeSelect
          id="pres-fmt"
          value={fmt}
          onChange={(v) =>
            onChange({ ...config, target_format: v as PresentationPresetConfig['target_format'] })
          }
        >
          <option value="pdf">PDF (universal)</option>
          <option value="pptx">PPTX (PowerPoint)</option>
          <option value="odp">ODP (LibreOffice Impress)</option>
          <option value="png">PNG slides (one image per slide)</option>
          <option value="jpg">JPEG slides (one image per slide)</option>
        </NativeSelect>
      </div>
      {isImage && (
        <p className="rounded-md border border-blue-300 bg-blue-50 px-3 py-2 text-xs text-blue-800 dark:border-blue-700 dark:bg-blue-950 dark:text-blue-300">
          Image export produces one file per slide in an output folder. Requires LibreOffice.
        </p>
      )}
      <p className="text-xs text-muted-foreground">
        Requires LibreOffice. Install from{' '}
        <span className="font-mono">https://www.libreoffice.org/download/</span>
      </p>
    </div>
  );
}

// ---------- EbookConfigForm -------------------------------------------------

function EbookConfigForm({
  config,
  onChange,
}: {
  config: Partial<EbookPresetConfig>;
  onChange: (c: Partial<EbookPresetConfig>) => void;
}) {
  const set = <K extends keyof EbookPresetConfig>(key: K, val: EbookPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="ebook-fmt">Target format</Label>
        <NativeSelect
          id="ebook-fmt"
          value={config.target_format ?? 'epub'}
          onChange={(v) => set('target_format', v as EbookPresetConfig['target_format'])}
        >
          <option value="epub">EPUB (standard ebook)</option>
          <option value="mobi">MOBI (Kindle legacy)</option>
          <option value="azw3">AZW3 (Kindle modern)</option>
          <option value="pdf">PDF</option>
          <option value="txt">Plain text</option>
          <option value="rtf">RTF</option>
          <option value="htmlz">HTMLZ (zipped HTML)</option>
          <option value="fb2">FB2 (FictionBook)</option>
        </NativeSelect>
      </div>
      <ToggleField
        id="ebook-embed-fonts"
        label="Embed all fonts"
        value={config.embed_fonts ?? false}
        onChange={(v) => set('embed_fonts', v)}
      />
      <p className="text-xs text-muted-foreground">
        Requires Calibre. Install from{' '}
        <span className="font-mono">https://calibre-ebook.com/download</span>
      </p>
    </div>
  );
}

// ---------- VectorConfigForm ------------------------------------------------

function VectorConfigForm({
  config,
  onChange,
}: {
  config: Partial<VectorPresetConfig>;
  onChange: (c: Partial<VectorPresetConfig>) => void;
}) {
  const set = <K extends keyof VectorPresetConfig>(key: K, val: VectorPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const fmt = config.target_format ?? 'svg';
  const isPng = fmt === 'png';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="vec-fmt">Target format</Label>
        <NativeSelect
          id="vec-fmt"
          value={fmt}
          onChange={(v) => set('target_format', v as VectorPresetConfig['target_format'])}
        >
          <option value="svg">SVG (vector, universal)</option>
          <option value="png">PNG (raster)</option>
          <option value="pdf">PDF</option>
          <option value="eps">EPS (PostScript)</option>
        </NativeSelect>
      </div>
      {isPng && (
        <RangeField
          id="vec-dpi"
          label="DPI (raster resolution)"
          value={config.dpi ?? 96}
          min={36}
          max={1200}
          onChange={(v) => set('dpi', v)}
        />
      )}
      <p className="text-xs text-muted-foreground">
        Requires Inkscape. Install from{' '}
        <span className="font-mono">https://inkscape.org/release/</span>
      </p>
    </div>
  );
}

// ---------- PresetEditorDialog ----------------------------------------------

export interface PresetEditorDialogProps {
  /** When provided the dialog is in edit mode; otherwise create mode. */
  existing?: PresetRow;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Called after a successful create or update so the list can reload. */
  onSaved: () => void;
}

export function PresetEditorDialog({
  existing,
  open,
  onOpenChange,
  onSaved,
}: PresetEditorDialogProps) {
  const isEdit = !!existing;

  const [name, setName] = useState('');
  const [kind, setKind] = useState<JobKind>('image');
  const [imageConfig, setImageConfig] = useState<Partial<ImagePresetConfig>>({});
  const [ffmpegConfig, setFfmpegConfig] = useState<Partial<FfmpegPresetConfig>>({});
  const [pdfConfig, setPdfConfig] = useState<Partial<PdfPresetConfig>>({});
  const [archiveConfig, setArchiveConfig] = useState<Partial<ArchivePresetConfig>>({});
  const [fontConfig, setFontConfig] = useState<Partial<FontPresetConfig>>({});
  const [spreadsheetConfig, setSpreadsheetConfig] = useState<Partial<SpreadsheetPresetConfig>>({});
  const [documentConfig, setDocumentConfig] = useState<Partial<DocumentPresetConfig>>({});
  const [presentationConfig, setPresentationConfig] = useState<Partial<PresentationPresetConfig>>({});
  const [ebookConfig, setEbookConfig] = useState<Partial<EbookPresetConfig>>({});
  const [vectorConfig, setVectorConfig] = useState<Partial<VectorPresetConfig>>({});
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Populate fields when editing an existing preset.
  useEffect(() => {
    if (existing) {
      setName(existing.name);
      setKind(existing.kind);
      const raw = parseConfig(existing);
      switch (existing.kind) {
        case 'image': {
          const p = imagePresetSchema.safeParse(raw);
          setImageConfig(p.success ? p.data : raw);
          break;
        }
        case 'pdf': {
          const p = pdfPresetSchema.safeParse(raw);
          setPdfConfig(p.success ? p.data : raw);
          break;
        }
        case 'archive': {
          const p = archivePresetSchema.safeParse(raw);
          setArchiveConfig(p.success ? p.data : raw);
          break;
        }
        case 'font': {
          const p = fontPresetSchema.safeParse(raw);
          setFontConfig(p.success ? p.data : raw);
          break;
        }
        case 'spreadsheet': {
          const p = spreadsheetPresetSchema.safeParse(raw);
          setSpreadsheetConfig(p.success ? p.data : raw);
          break;
        }
        case 'document': {
          const p = documentPresetSchema.safeParse(raw);
          setDocumentConfig(p.success ? p.data : raw);
          break;
        }
        case 'presentation': {
          const p = presentationPresetSchema.safeParse(raw);
          setPresentationConfig(p.success ? p.data : raw);
          break;
        }
        case 'ebook': {
          const p = ebookPresetSchema.safeParse(raw);
          setEbookConfig(p.success ? p.data : raw);
          break;
        }
        case 'vector': {
          const p = vectorPresetSchema.safeParse(raw);
          setVectorConfig(p.success ? p.data : raw);
          break;
        }
        default: {
          const p = ffmpegPresetSchema.safeParse(raw);
          setFfmpegConfig(p.success ? p.data : raw);
        }
      }
    } else {
      setName('');
      setKind('image');
      setImageConfig({});
      setFfmpegConfig({});
      setPdfConfig({});
      setArchiveConfig({});
      setFontConfig({});
      setSpreadsheetConfig({});
      setDocumentConfig({});
      setPresentationConfig({});
      setEbookConfig({});
      setVectorConfig({});
    }
    setError(null);
  }, [existing, open]);

  async function handleSave() {
    const trimmed = name.trim();
    if (!trimmed) {
      setError('Preset name is required.');
      return;
    }

    let config: unknown;
    switch (kind) {
      case 'image': {
        const r = imagePresetSchema.safeParse(imageConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'pdf': {
        const r = pdfPresetSchema.safeParse(pdfConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'archive': {
        const r = archivePresetSchema.safeParse(archiveConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'font': {
        const r = fontPresetSchema.safeParse(fontConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'spreadsheet': {
        const r = spreadsheetPresetSchema.safeParse(spreadsheetConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'document': {
        const r = documentPresetSchema.safeParse(documentConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'presentation': {
        const r = presentationPresetSchema.safeParse(presentationConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'ebook': {
        const r = ebookPresetSchema.safeParse(ebookConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      case 'vector': {
        const r = vectorPresetSchema.safeParse(vectorConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid config'); return; }
        config = r.data;
        break;
      }
      default: {
        const r = ffmpegPresetSchema.safeParse(ffmpegConfig);
        if (!r.success) { setError(r.error.issues[0]?.message ?? 'Invalid FFmpeg config'); return; }
        config = r.data;
      }
    }

    setSaving(true);
    setError(null);
    try {
      if (isEdit && existing) {
        const updated = await tauri.updatePreset({ id: existing.id, name: trimmed, configJson: config });
        if (!updated) throw new Error('Preset not found or is a built-in');
        toast.success('Preset updated');
      } else {
        await tauri.createPreset({ name: trimmed, kind, configJson: config });
        toast.success('Preset created');
      }
      onSaved();
      onOpenChange(false);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  function renderConfigForm() {
    switch (kind) {
      case 'image': return <ImageConfigForm config={imageConfig} onChange={setImageConfig} />;
      case 'pdf': return <PdfConfigForm config={pdfConfig} onChange={setPdfConfig} />;
      case 'archive': return <ArchiveConfigForm config={archiveConfig} onChange={setArchiveConfig} />;
      case 'font': return <FontConfigForm config={fontConfig} onChange={setFontConfig} />;
      case 'spreadsheet': return <SpreadsheetConfigForm config={spreadsheetConfig} onChange={setSpreadsheetConfig} />;
      case 'document': return <DocumentConfigForm config={documentConfig} onChange={setDocumentConfig} />;
      case 'presentation': return <PresentationConfigForm config={presentationConfig} onChange={setPresentationConfig} />;
      case 'ebook': return <EbookConfigForm config={ebookConfig} onChange={setEbookConfig} />;
      case 'vector': return <VectorConfigForm config={vectorConfig} onChange={setVectorConfig} />;
      default: return <FfmpegConfigForm config={ffmpegConfig} onChange={setFfmpegConfig} kind={kind} />;
    }
  }

  const configLabel: Record<JobKind, string> = {
    image: 'Image settings',
    video: 'FFmpeg settings',
    audio: 'FFmpeg settings',
    document: 'Pandoc settings',
    pdf: 'PDF settings',
    archive: 'Archive settings',
    font: 'Font settings',
    spreadsheet: 'Spreadsheet settings',
    presentation: 'Presentation settings',
    ebook: 'Ebook settings',
    vector: 'Vector settings',
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{isEdit ? 'Edit preset' : 'New preset'}</DialogTitle>
        </DialogHeader>

        <div className="flex flex-col gap-5 py-2">
          {/* Name */}
          <div className="flex flex-col gap-1">
            <Label htmlFor="preset-name">Name</Label>
            <Input
              id="preset-name"
              placeholder="e.g. Instagram JPEG"
              maxLength={80}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>

          {/* Kind (only for new presets) */}
          {!isEdit && (
            <div className="flex flex-col gap-1">
              <Label>Kind</Label>
              <div className="flex flex-wrap gap-1" role="radiogroup" aria-label="Preset kind">
                {(Object.keys(KIND_LABELS) as JobKind[]).map((k) => (
                  <Button
                    key={k}
                    size="sm"
                    variant={kind === k ? 'default' : 'outline'}
                    role="radio"
                    aria-checked={kind === k}
                    onClick={() => setKind(k)}
                  >
                    {KIND_LABELS[k]}
                  </Button>
                ))}
              </div>
            </div>
          )}

          {/* Config */}
          <div className="flex flex-col gap-1">
            <p className="text-sm font-medium">{configLabel[kind]}</p>
            {renderConfigForm()}
          </div>

          {error && (
            <p className="rounded-md bg-destructive/10 px-3 py-2 text-sm text-destructive" role="alert">
              {error}
            </p>
          )}
        </div>

        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button onClick={() => void handleSave()} disabled={saving}>
            {saving ? 'Saving...' : isEdit ? 'Save changes' : 'Create preset'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
