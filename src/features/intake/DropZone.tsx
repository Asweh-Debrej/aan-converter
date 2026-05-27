import { useCallback, useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { Upload } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { tauri } from '@/lib/tauri';
import { cn } from '@/lib/utils';
import { useQueueStore } from '@/stores/queue-store';
import { useUiStore } from '@/stores/ui-store';

/**
 * Drop zone. Accepts files via:
 *   - browse button (Tauri dialog)
 *   - native drag-and-drop on the whole window
 *
 * Submits one job per file using the currently selected preset.
 */
export function DropZone() {
  const submit = useQueueStore((s) => s.submit);
  const selectedPresetId = useUiStore((s) => s.selectedPresetId);
  const [isOver, setIsOver] = useState(false);

  const handleFiles = useCallback(
    async (paths: string[]) => {
      if (!selectedPresetId) {
        toast.error('Select a preset first');
        return;
      }
      if (paths.length === 0) return;
      let ok = 0;
      let failed = 0;
      for (const p of paths) {
        try {
          await submit({ input_path: p, preset_id: selectedPresetId });
          ok += 1;
        } catch (e) {
          failed += 1;
          console.error('submit failed', e);
        }
      }
      if (ok > 0) toast.success(`Queued ${ok} file${ok === 1 ? '' : 's'}`);
      if (failed > 0) toast.error(`${failed} file${failed === 1 ? '' : 's'} could not be queued`);
    },
    [selectedPresetId, submit]
  );

  // Subscribe to native file-drop events on the window. These work even when
  // the cursor is outside our visual drop zone, which matches user expectation.
  useEffect(() => {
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
  }, [handleFiles]);

  const browse = useCallback(async () => {
    const result = await open({ multiple: true, directory: false });
    if (!result) return;
    const paths = Array.isArray(result) ? result : [result];
    await handleFiles(paths);
  }, [handleFiles]);

  // Also expose a hidden async ping for tests.
  void tauri;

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
        <p className="text-sm text-muted-foreground">
          {selectedPresetId
            ? 'They will be queued using the selected preset.'
            : 'Select a preset on the left first.'}
        </p>
      </div>
      <Button onClick={() => void browse()} disabled={!selectedPresetId}>
        Browse files…
      </Button>
    </div>
  );
}
