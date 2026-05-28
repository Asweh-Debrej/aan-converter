/**
 * Multi-file staging zone for archive-compress jobs.
 *
 * When the selected preset is an archive-compress preset (operation: compress),
 * this component replaces the standard DropZone and lets the user build up a
 * list of files and/or folders before kicking off a single archive job.
 *
 * Behaviour:
 * - Files/folders can be added via drag-and-drop, a file picker, or a folder
 *   picker.
 * - Each staged item can be individually removed.
 * - The first item maps to `input_path`; subsequent items become
 *   `additional_inputs` on the job submission.
 * - The "Create archive" button is disabled when the staging list is empty.
 */
import { useCallback, useEffect, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import { Archive, FolderOpen, Plus, X } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { ScrollArea } from '@/components/ui/scroll-area';
import { cn } from '@/lib/utils';
import { useQueueStore } from '@/stores/queue-store';

interface ArchiveStagingZoneProps {
  presetId: string;
  presetName: string;
}

/** Returns the last path component (file name / folder name) for display. */
function basename(p: string): string {
  return p.split(/[/\\]/).filter(Boolean).pop() ?? p;
}

export function ArchiveStagingZone({ presetId, presetName }: ArchiveStagingZoneProps) {
  const submit = useQueueStore((s) => s.submit);
  const [stagedPaths, setStagedPaths] = useState<string[]>([]);
  const [isOver, setIsOver] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  /** Add paths, deduplicating against already-staged items. */
  const addPaths = useCallback((incoming: string[]) => {
    setStagedPaths((prev) => {
      const existing = new Set(prev);
      const deduped = incoming.filter((p) => !existing.has(p));
      return [...prev, ...deduped];
    });
  }, []);

  const removePath = useCallback((path: string) => {
    setStagedPaths((prev) => prev.filter((p) => p !== path));
  }, []);

  // Subscribe to native drag-and-drop events from the Tauri webview.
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
            addPaths(event.payload.paths);
          } else {
            setIsOver(false);
          }
        });
      } catch {
        // Not running inside Tauri (tests / web preview). Ignore.
      }
    })();
    return () => {
      if (unlisten) unlisten();
    };
  }, [addPaths]);

  const browseFiles = useCallback(async () => {
    const result = await open({ multiple: true, directory: false });
    if (!result) return;
    addPaths(Array.isArray(result) ? result : [result]);
  }, [addPaths]);

  const browseFolder = useCallback(async () => {
    const result = await open({ multiple: false, directory: true });
    if (!result) return;
    addPaths(Array.isArray(result) ? result : [result]);
  }, [addPaths]);

  const handleCreate = useCallback(async () => {
    if (stagedPaths.length === 0) {
      toast.error('Add at least one file or folder first');
      return;
    }
    setSubmitting(true);
    try {
      const [first, ...rest] = stagedPaths as [string, ...string[]];
      await submit({
        input_path: first,
        preset_id: presetId,
        additional_inputs: rest,
      });
      toast.success('Archive job queued');
      setStagedPaths([]);
    } catch (e) {
      toast.error(String(e));
    } finally {
      setSubmitting(false);
    }
  }, [stagedPaths, presetId, submit]);

  return (
    <div
      className={cn(
        'flex h-full flex-col border-2 border-dashed border-border bg-card/50 transition-colors',
        isOver && 'border-primary bg-accent/40'
      )}
      role="region"
      aria-label="Archive staging zone"
    >
      {/* Header */}
      <div className="flex items-center gap-2 border-b px-4 py-2">
        <Archive className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        <span className="text-sm font-medium">{presetName}</span>
        <span className="ml-auto text-xs text-muted-foreground">
          {stagedPaths.length} item{stagedPaths.length === 1 ? '' : 's'} staged
        </span>
      </div>

      {/* Staged list */}
      <ScrollArea className="flex-1">
        {stagedPaths.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 p-8 text-center text-sm text-muted-foreground">
            <p className="font-medium">Drop files or folders anywhere in this window</p>
            <p>or use the buttons below to add items</p>
          </div>
        ) : (
          <ul className="flex flex-col gap-0.5 p-2" aria-label="Staged items">
            {stagedPaths.map((p) => (
              <li
                key={p}
                className="group flex items-center gap-2 rounded-md px-3 py-1.5 hover:bg-accent"
              >
                <span
                  className="min-w-0 flex-1 truncate text-sm"
                  title={p}
                >
                  {basename(p)}
                </span>
                <span className="hidden truncate text-xs text-muted-foreground group-hover:block max-w-[40%]">
                  {p}
                </span>
                <button
                  type="button"
                  aria-label={`Remove ${basename(p)}`}
                  onClick={() => removePath(p)}
                  className="ml-1 shrink-0 rounded p-0.5 text-muted-foreground opacity-0 transition-opacity hover:text-destructive group-hover:opacity-100"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </li>
            ))}
          </ul>
        )}
      </ScrollArea>

      {/* Footer actions */}
      <div className="flex flex-col gap-2 border-t p-3">
        <div className="flex gap-2">
          <Button
            variant="outline"
            size="sm"
            className="flex-1"
            onClick={() => void browseFiles()}
          >
            <Plus className="mr-1.5 h-3.5 w-3.5" />
            Add files
          </Button>
          <Button
            variant="outline"
            size="sm"
            className="flex-1"
            onClick={() => void browseFolder()}
          >
            <FolderOpen className="mr-1.5 h-3.5 w-3.5" />
            Add folder
          </Button>
        </div>
        <Button
          size="sm"
          disabled={stagedPaths.length === 0 || submitting}
          onClick={() => void handleCreate()}
          className="w-full"
        >
          {submitting ? 'Queuing...' : 'Create archive'}
        </Button>
      </div>
    </div>
  );
}
