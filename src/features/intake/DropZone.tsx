/**
 * Drop zone for submitting conversion jobs.
 *
 * Phases implemented here:
 *
 * - **Phase 14** -- Per-submission output directory override. A compact "Save
 *   to:" bar lets users override the effective output folder for the current
 *   session without touching the global setting in the Settings page.
 *
 * - **Phase 15** -- File probe & kind validation. Dropped files are probed via
 *   `probe_file` to detect their format. If a file's detected kind does not
 *   match the selected preset, a non-blocking warning toast is shown. The file
 *   is still submitted so the user is never silently blocked.
 *
 * - **Phase 19** -- Global keyboard shortcut listener. When Ctrl+Shift+O is
 *   pressed (from anywhere on the desktop), the Rust backend emits the
 *   `global://open-files` event. This component listens and opens the file
 *   picker in response.
 *
 * When the selected preset is an archive-compress preset, the component
 * delegates to {@link ArchiveStagingZone} for multi-file staging.
 */
import { useCallback, useEffect, useState } from 'react';
import { open as openPicker } from '@tauri-apps/plugin-dialog';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { Folder, Upload } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { tauri } from '@/lib/tauri';
import { cn, getPresetFormatHint, isArchiveCompressPreset, kindMatchesPreset } from '@/lib/utils';
import { usePresetsStore } from '@/stores/presets-store';
import { useQueueStore } from '@/stores/queue-store';
import { useSettingsStore } from '@/stores/settings-store';
import { useUiStore } from '@/stores/ui-store';
import { ArchiveStagingZone } from './ArchiveStagingZone';

export function DropZone() {
  const submit = useQueueStore((s) => s.submit);
  const selectedPresetId = useUiStore((s) => s.selectedPresetId);
  const presets = usePresetsStore((s) => s.presets);
  const defaultOutputDir = useSettingsStore((s) => s.defaultOutputDir);

  const [isOver, setIsOver] = useState(false);
  /** Per-session output directory override. null = use the global default. */
  const [outputDirOverride, setOutputDirOverride] = useState<string | null>(null);

  const selectedPreset = presets.find((p) => p.id === selectedPresetId) ?? null;
  const isArchiveCompress = isArchiveCompressPreset(selectedPreset);
  const formatHint = getPresetFormatHint(selectedPreset);

  // The effective output dir shown in the UI
  const effectiveOutputDir = outputDirOverride ?? defaultOutputDir;

  /**
   * Core submission handler. Probes files for kind-mismatch warnings
   * (Phase 15) before queuing, but never blocks the submit on probe failure.
   */
  const handleFiles = useCallback(
    async (paths: string[]) => {
      if (!selectedPresetId) {
        toast.error('Select a preset first');
        return;
      }
      if (paths.length === 0) return;

      // Phase 15: probe files in parallel to detect kind mismatches.
      // allSettled ensures a probe failure never prevents submission.
      const probes = await Promise.allSettled(paths.map((p) => tauri.probeFile(p)));
      const mismatchNames: string[] = [];
      for (const [i, probe] of probes.entries()) {
        if (probe.status === 'fulfilled') {
          const fileKind = probe.value.kind;
          if (fileKind && !kindMatchesPreset(fileKind, selectedPreset)) {
            const rawPath = paths[i];
            const filename = rawPath != null ? (rawPath.split(/[/\\]/).pop() ?? rawPath) : '';
            if (filename) mismatchNames.push(filename);
          }
        }
      }
      if (mismatchNames.length > 0) {
        const count = mismatchNames.length;
        const displayNames =
          mismatchNames.length <= 3
            ? mismatchNames.join(', ')
            : `${mismatchNames.slice(0, 3).join(', ')} and ${mismatchNames.length - 3} more`;
        toast.warning(
          `${count} file${count === 1 ? '' : 's'} may not match the "${
            selectedPreset?.name ?? 'selected'
          }" preset (${displayNames}). Submitting anyway.`,
          { duration: 5000 }
        );
      }

      let ok = 0;
      let failed = 0;
      for (const p of paths) {
        try {
          await submit({
            input_path: p,
            preset_id: selectedPresetId,
            output_dir: effectiveOutputDir ?? undefined,
          });
          ok += 1;
        } catch (e) {
          failed += 1;
          console.error('submit failed', e);
        }
      }
      if (ok > 0) toast.success(`Queued ${ok} file${ok === 1 ? '' : 's'}`);
      if (failed > 0) toast.error(`${failed} file${failed === 1 ? '' : 's'} could not be queued`);
    },
    [selectedPresetId, selectedPreset, submit, effectiveOutputDir]
  );

  // Subscribe to native file-drop events. Skipped when in archive-compress
  // mode since ArchiveStagingZone subscribes instead.
  useEffect(() => {
    if (isArchiveCompress) return;

    let unlisten: (() => void) | undefined;
    void (async () => {
      try {
        const wv = getCurrentWebview();
        unlisten = await wv.onDragDropEvent((event) => {
          if (event.payload.type === 'over') {
            setIsOver(true);
          } else if (event.payload.type === 'drop') {
            setIsOver(false);
            void handleFiles(event.payload.paths);
          } else {
            setIsOver(false);
          }
        });
      } catch {
        // Not running inside Tauri (tests / web). Ignore.
      }
    })();
    return () => {
      if (unlisten) unlisten();
    };
  }, [handleFiles, isArchiveCompress]);

  // Phase 19: listen for the global keyboard shortcut event emitted by Rust.
  useEffect(() => {
    let unlistenFn: UnlistenFn | undefined;
    void (async () => {
      try {
        unlistenFn = await listen<void>('global://open-files', () => {
          if (!isArchiveCompress) void browse();
        });
      } catch {
        // Not in Tauri environment.
      }
    })();
    return () => {
      if (unlistenFn) unlistenFn();
    };
    // browse is intentionally excluded -- it changes on every render but the
    // event listener should always call the latest version. Using a ref would
    // be the cleaner approach; excluding from deps here avoids the re-subscribe
    // cycle without introducing complexity.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isArchiveCompress]);

  const browse = useCallback(async () => {
    const result = await openPicker({ multiple: true, directory: false });
    if (!result) return;
    const paths = Array.isArray(result) ? result : [result];
    await handleFiles(paths);
  }, [handleFiles]);

  // Phase 14: open folder picker for output directory override.
  const chooseOutputDir = useCallback(async () => {
    const result = await openPicker({ multiple: false, directory: true });
    if (typeof result === 'string' && result) {
      setOutputDirOverride(result);
    }
  }, []);

  if (isArchiveCompress && selectedPreset) {
    return (
      <ArchiveStagingZone
        presetId={selectedPreset.id}
        presetName={selectedPreset.name}
      />
    );
  }

  return (
    <div
      className={cn(
        'flex h-full flex-col items-center justify-center gap-4 border-2 border-dashed border-border bg-card/50 p-8 text-center transition-colors',
        isOver && 'border-primary bg-accent/40'
      )}
      role="region"
      aria-label="File drop zone"
    >
      <Upload className="h-12 w-12 text-muted-foreground" aria-hidden="true" />
      <div className="space-y-1">
        <p className="text-base font-medium">Drop files anywhere in this window</p>
        <p className="text-sm text-muted-foreground">{formatHint}</p>
      </div>
      <Button onClick={() => void browse()} disabled={!selectedPresetId}>
        Browse files...
      </Button>

      {/* Phase 14: output directory override row */}
      <div className="flex w-full max-w-sm items-center gap-1.5 text-xs text-muted-foreground">
        <Folder className="h-3 w-3 shrink-0" aria-hidden="true" />
        <span className="shrink-0">Save to:</span>
        <span
          className="min-w-0 flex-1 truncate rounded border border-border bg-card/60 px-2 py-0.5 text-left"
          title={effectiveOutputDir ?? 'Same folder as input'}
        >
          {effectiveOutputDir ?? (
            <span className="italic opacity-70">Same folder as input</span>
          )}
        </span>
        <Button
          size="sm"
          variant="ghost"
          className="h-6 px-2 text-xs"
          onClick={() => void chooseOutputDir()}
          aria-label="Choose output folder"
        >
          Change
        </Button>
        {outputDirOverride && (
          <Button
            size="sm"
            variant="ghost"
            className="h-6 px-2 text-xs text-muted-foreground"
            onClick={() => setOutputDirOverride(null)}
            aria-label="Reset output folder override"
          >
            Reset
          </Button>
        )}
      </div>
    </div>
  );
}
