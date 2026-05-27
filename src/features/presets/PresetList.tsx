import { useCallback, useEffect, useState } from 'react';
import { Image as ImageIcon, Music, FileText, Pencil, Plus, Trash2, Video } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { ScrollArea } from '@/components/ui/scroll-area';
import { tauri } from '@/lib/tauri';
import type { JobKind, PresetRow } from '@/lib/types';
import { cn } from '@/lib/utils';
import { useUiStore } from '@/stores/ui-store';
import { PresetEditorDialog } from './PresetEditorDialog';

const ICONS: Record<JobKind, React.ReactNode> = {
  image: <ImageIcon className="h-4 w-4" />,
  video: <Video className="h-4 w-4" />,
  audio: <Music className="h-4 w-4" />,
  document: <FileText className="h-4 w-4" />,
};

export function PresetList() {
  const [presets, setPresets] = useState<PresetRow[]>([]);
  const [loading, setLoading] = useState(true);
  const selectedId = useUiStore((s) => s.selectedPresetId);
  const setSelected = useUiStore((s) => s.setSelectedPresetId);

  // Editor dialog state
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingPreset, setEditingPreset] = useState<PresetRow | undefined>(undefined);

  // Delete confirmation state
  const [deleteTarget, setDeleteTarget] = useState<PresetRow | null>(null);
  const [deleting, setDeleting] = useState(false);

  const reload = useCallback(() => {
    let cancelled = false;
    setLoading(true);
    void tauri
      .listPresets()
      .then((rows) => {
        if (!cancelled) setPresets(rows);
      })
      .catch(() => {
        if (!cancelled) setPresets([]);
      })
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    return reload();
  }, [reload]);

  function openCreate() {
    setEditingPreset(undefined);
    setEditorOpen(true);
  }

  function openEdit(preset: PresetRow) {
    setEditingPreset(preset);
    setEditorOpen(true);
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      const ok = await tauri.deletePreset(deleteTarget.id);
      if (ok) {
        toast.success(`Deleted "${deleteTarget.name}"`);
        if (selectedId === deleteTarget.id) setSelected(null);
        reload();
      } else {
        toast.error('Could not delete preset (built-ins are protected)');
      }
    } catch (e) {
      toast.error(String(e));
    } finally {
      setDeleting(false);
      setDeleteTarget(null);
    }
  }

  const grouped = presets.reduce<Record<JobKind, PresetRow[]>>(
    (acc, p) => {
      const k = p.kind;
      (acc[k] ??= []).push(p);
      return acc;
    },
    { image: [], video: [], audio: [], document: [] }
  );

  return (
    <>
      <div className="flex h-full flex-col">
        <div className="flex items-center justify-between border-b px-4 py-3">
          <div>
            <h2 className="text-sm font-semibold">Presets</h2>
            <p className="text-xs text-muted-foreground">Pick what to convert to.</p>
          </div>
          <Button
            size="icon"
            variant="ghost"
            aria-label="Create new preset"
            title="New preset"
            onClick={openCreate}
          >
            <Plus className="h-4 w-4" />
          </Button>
        </div>
        <ScrollArea className="flex-1">
          {loading ? (
            <div className="p-4 text-sm text-muted-foreground">Loading…</div>
          ) : presets.length === 0 ? (
            <div className="p-4 text-sm text-muted-foreground">No presets available.</div>
          ) : (
            <ul className="flex flex-col gap-1 p-2" role="listbox" aria-label="Presets">
              {(Object.keys(grouped) as JobKind[]).map((kind) =>
                grouped[kind].length === 0 ? null : (
                  <li key={kind}>
                    <div className="px-2 pt-2 text-[10px] font-semibold uppercase tracking-wide text-muted-foreground">
                      {kind}
                    </div>
                    <ul>
                      {grouped[kind].map((p) => {
                        const selected = p.id === selectedId;
                        const isUser = !p.is_builtin;
                        return (
                          <li key={p.id} className="group flex items-center gap-0.5">
                            <button
                              type="button"
                              role="option"
                              aria-selected={selected}
                              onClick={() => setSelected(selected ? null : p.id)}
                              className={cn(
                                'flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors',
                                selected
                                  ? 'bg-primary text-primary-foreground'
                                  : 'hover:bg-accent hover:text-accent-foreground'
                              )}
                            >
                              <span aria-hidden="true">{ICONS[p.kind]}</span>
                              <span className="truncate">{p.name}</span>
                            </button>
                            {isUser && (
                              <div className="flex shrink-0 opacity-0 transition-opacity group-hover:opacity-100">
                                <Button
                                  size="icon"
                                  variant="ghost"
                                  className="h-7 w-7"
                                  aria-label={`Edit "${p.name}"`}
                                  title="Edit preset"
                                  onClick={() => openEdit(p)}
                                >
                                  <Pencil className="h-3 w-3" />
                                </Button>
                                <Button
                                  size="icon"
                                  variant="ghost"
                                  className="h-7 w-7 text-destructive hover:text-destructive"
                                  aria-label={`Delete "${p.name}"`}
                                  title="Delete preset"
                                  onClick={() => setDeleteTarget(p)}
                                >
                                  <Trash2 className="h-3 w-3" />
                                </Button>
                              </div>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  </li>
                )
              )}
            </ul>
          )}
        </ScrollArea>
      </div>

      {/* Create / edit dialog */}
      <PresetEditorDialog
        existing={editingPreset}
        open={editorOpen}
        onOpenChange={setEditorOpen}
        onSaved={reload}
      />

      {/* Delete confirmation dialog */}
      <Dialog open={!!deleteTarget} onOpenChange={(v) => !v && setDeleteTarget(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Delete preset</DialogTitle>
            <DialogDescription>
              Delete <strong>{deleteTarget?.name}</strong>? This cannot be undone.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeleteTarget(null)}>
              Cancel
            </Button>
            <Button variant="destructive" disabled={deleting} onClick={() => void confirmDelete()}>
              {deleting ? 'Deleting…' : 'Delete'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
