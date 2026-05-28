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
  type ImagePresetConfig,
  type FfmpegPresetConfig,
  type PdfPresetConfig,
  type ArchivePresetConfig,
  type FontPresetConfig,
  type SpreadsheetPresetConfig,
  type DocumentPresetConfig,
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
    </div>
  );
}

// ---------- FfmpegConfigForm ------------------------------------------------

function FfmpegConfigForm({
  config,
  onChange,
}: {
  config: Partial<FfmpegPresetConfig>;
  onChange: (c: Partial<FfmpegPresetConfig>) => void;
}) {
  const set = <K extends keyof FfmpegPresetConfig>(key: K, val: FfmpegPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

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

  const mode = config.mode ?? 'images-to-pdf';
  const isPdfToImages = mode === 'pdf-to-images';

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <Label htmlFor="pdf-mode">Mode</Label>
        <NativeSelect
          id="pdf-mode"
          value={mode}
          onChange={(v) => set('mode', v as PdfPresetConfig['mode'])}
        >
          <option value="images-to-pdf">Images to PDF</option>
          <option value="pdf-to-images">PDF to images</option>
        </NativeSelect>
      </div>

      {isPdfToImages ? (
        <>
          <div className="flex flex-col gap-1">
            <Label htmlFor="pdf-fmt">Output format</Label>
            <NativeSelect
              id="pdf-fmt"
              value={config.output_format ?? 'png'}
              onChange={(v) => set('output_format', v as PdfPresetConfig['output_format'])}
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
          {(config.output_format ?? 'png') === 'jpg' && (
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
      ) : (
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
          <option value="woff">WOFF1</option>
          <option value="ttf">TTF</option>
          <option value="otf">OTF</option>
        </NativeSelect>
        <p className="text-xs text-muted-foreground">
          WOFF2 requires an external tool and is not supported natively.
        </p>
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
        </NativeSelect>
      </div>
    </div>
  );
}

// ---------- DocumentConfigForm ----------------------------------------------

function DocumentConfigForm({
  config,
  onChange,
}: {
  config: Partial<DocumentPresetConfig>;
  onChange: (c: Partial<DocumentPresetConfig>) => void;
}) {
  const set = <K extends keyof DocumentPresetConfig>(key: K, val: DocumentPresetConfig[K]) =>
    onChange({ ...config, [key]: val });

  const to = config.to_format ?? 'html';
  const isPdf = to === 'pdf';

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1">
          <Label htmlFor="doc-from">From format</Label>
          <Input
            id="doc-from"
            placeholder="markdown"
            value={config.from_format ?? ''}
            onChange={(e) => set('from_format', e.target.value)}
          />
        </div>
        <div className="flex flex-col gap-1">
          <Label htmlFor="doc-to">To format</Label>
          <Input
            id="doc-to"
            placeholder="html"
            value={config.to_format ?? ''}
            onChange={(e) => set('to_format', e.target.value)}
          />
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
      default: return <FfmpegConfigForm config={ffmpegConfig} onChange={setFfmpegConfig} />;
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
