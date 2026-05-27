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
import { imagePresetSchema, ffmpegPresetSchema, type ImagePresetConfig, type FfmpegPresetConfig } from '@/lib/schemas';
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

const IMAGE_FORMATS = ['png', 'jpg', 'webp', 'avif', 'gif', 'bmp', 'tiff', 'ico'] as const;
const KIND_LABELS: Record<JobKind, string> = {
  image: 'Image',
  video: 'Video',
  audio: 'Audio',
  document: 'Document',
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

      {!isPng && (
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
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Populate fields when editing an existing preset.
  useEffect(() => {
    if (existing) {
      setName(existing.name);
      setKind(existing.kind);
      const raw = parseConfig(existing);
      if (existing.kind === 'image') {
        const parsed = imagePresetSchema.safeParse(raw);
        setImageConfig(parsed.success ? parsed.data : raw);
      } else {
        const parsed = ffmpegPresetSchema.safeParse(raw);
        setFfmpegConfig(parsed.success ? parsed.data : raw);
      }
    } else {
      setName('');
      setKind('image');
      setImageConfig({});
      setFfmpegConfig({});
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
    if (kind === 'image') {
      const result = imagePresetSchema.safeParse(imageConfig);
      if (!result.success) {
        setError(result.error.issues[0]?.message ?? 'Invalid image config');
        return;
      }
      config = result.data;
    } else {
      const result = ffmpegPresetSchema.safeParse(ffmpegConfig);
      if (!result.success) {
        setError(result.error.issues[0]?.message ?? 'Invalid FFmpeg config');
        return;
      }
      config = result.data;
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
              <div className="flex gap-1" role="radiogroup" aria-label="Preset kind">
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
            <p className="text-sm font-medium">
              {kind === 'image' ? 'Image settings' : 'FFmpeg settings'}
            </p>
            {kind === 'image' ? (
              <ImageConfigForm config={imageConfig} onChange={setImageConfig} />
            ) : (
              <FfmpegConfigForm config={ffmpegConfig} onChange={setFfmpegConfig} />
            )}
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
            {saving ? 'Saving…' : isEdit ? 'Save changes' : 'Create preset'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
