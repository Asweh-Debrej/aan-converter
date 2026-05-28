import { useCallback, useEffect, useState } from 'react';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { readTextFile, writeTextFile } from '@tauri-apps/plugin-fs';
import {
  Archive,
  ChevronDown,
  ChevronRight,
  Download,
  FileSpreadsheet,
  FileText,
  Folder,
  Image as ImageIcon,
  MoreHorizontal,
  Music,
  Pencil,
  Plus,
  Search,
  Trash2,
  TriangleAlert,
  Type,
  Upload,
  Video,
  X,
  BookOpen,
  MonitorPlay,
  Spline,
} from 'lucide-react';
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
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { ScrollArea } from '@/components/ui/scroll-area';
import { tauri } from '@/lib/tauri';
import type { JobKind, PresetRow } from '@/lib/types';
import { cn, isLatexPreset } from '@/lib/utils';
import { usePresetsStore } from '@/stores/presets-store';
import { useUiStore } from '@/stores/ui-store';
import { PresetEditorDialog } from './PresetEditorDialog';

const ICONS: Record<JobKind, React.ReactNode> = {
  image: <ImageIcon className="h-4 w-4" />,
  video: <Video className="h-4 w-4" />,
  audio: <Music className="h-4 w-4" />,
  document: <FileText className="h-4 w-4" />,
  pdf: <Folder className="h-4 w-4" />,
  archive: <Archive className="h-4 w-4" />,
  font: <Type className="h-4 w-4" />,
  spreadsheet: <FileSpreadsheet className="h-4 w-4" />,
  presentation: <MonitorPlay className="h-4 w-4" />,
  ebook: <BookOpen className="h-4 w-4" />,
  vector: <Spline className="h-4 w-4" />,
};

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

const COLLAPSED_STORAGE_KEY = 'preset-groups-collapsed';

function loadCollapsed(): Set<string> {
  try {
    const raw = localStorage.getItem(COLLAPSED_STORAGE_KEY);
    return new Set(raw ? (JSON.parse(raw) as string[]) : []);
  } catch {
    return new Set();
  }
}

function saveCollapsed(s: Set<string>): void {
  try {
    localStorage.setItem(COLLAPSED_STORAGE_KEY, JSON.stringify([...s]));
  } catch {
    // localStorage unavailable (unlikely in Tauri but guard anyway)
  }
}

export function PresetList() {
  const { presets, loading, loadPresets } = usePresetsStore();
  const selectedId = useUiStore((s) => s.selectedPresetId);
  const setSelected = useUiStore((s) => s.setSelectedPresetId);

  // Editor dialog state
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingPreset, setEditingPreset] = useState<PresetRow | undefined>(undefined);

  // Delete confirmation state
  const [deleteTarget, setDeleteTarget] = useState<PresetRow | null>(null);
  const [deleting, setDeleting] = useState(false);

  // Collapsible group state, persisted to localStorage
  const [collapsed, setCollapsed] = useState<Set<string>>(loadCollapsed);

  // Phase 13: search
  const [search, setSearch] = useState('');
  const searchTrimmed = search.trim().toLowerCase();

  const reload = useCallback(() => {
    void loadPresets();
  }, [loadPresets]);

  useEffect(() => {
    reload();
  }, [reload]);

  function toggleGroup(kind: string) {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(kind)) {
        next.delete(kind);
      } else {
        next.add(kind);
      }
      saveCollapsed(next);
      return next;
    });
  }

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

  // Phase 17: export user presets to a JSON file
  async function handleExport() {
    const userPresets = presets.filter((p) => !p.is_builtin);
    if (userPresets.length === 0) {
      toast.error('No user presets to export');
      return;
    }
    try {
      const exportData = userPresets.map((p) => ({
        name: p.name,
        kind: p.kind,
        // config_json is stored as a string; parse it so the exported file is
        // human-readable JSON rather than a doubly-escaped string.
        config_json: JSON.parse(p.config_json) as unknown,
      }));
      const path = await saveDialog({
        filters: [{ name: 'JSON', extensions: ['json'] }],
        defaultPath: `aan-presets-${Date.now()}.json`,
      });
      if (!path) return;
      await writeTextFile(path, JSON.stringify(exportData, null, 2));
      toast.success(`Exported ${userPresets.length} preset${userPresets.length === 1 ? '' : 's'}`);
    } catch (e) {
      toast.error(`Export failed: ${String(e)}`);
    }
  }

  // Phase 17: import presets from a JSON file
  async function handleImport() {
    try {
      const path = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      });
      if (!path) return;
      const text = await readTextFile(typeof path === 'string' ? path : path[0]);
      const raw = JSON.parse(text) as Array<{ name: string; kind: string; config_json: unknown }>;
      if (!Array.isArray(raw) || raw.length === 0) {
        toast.error('The file contains no presets');
        return;
      }
      const ids = await tauri.importPresets(
        raw.map((r) => ({ name: r.name, kind: r.kind, configJson: r.config_json }))
      );
      toast.success(`Imported ${ids.length} preset${ids.length === 1 ? '' : 's'}`);
      reload();
    } catch (e) {
      toast.error(`Import failed: ${String(e)}`);
    }
  }

  // When search is active, filter across all presets regardless of group collapse.
  // Otherwise, group and respect the collapsed state.
  const grouped = presets.reduce<Record<JobKind, PresetRow[]>>(
    (acc, p) => {
      const k = p.kind;
      (acc[k] ??= []).push(p);
      return acc;
    },
    { image: [], video: [], audio: [], document: [], pdf: [], archive: [], font: [], spreadsheet: [], presentation: [], ebook: [], vector: [] }
  );

  // Filtered presets for search mode
  const searchResults = searchTrimmed
    ? presets.filter((p) => p.name.toLowerCase().includes(searchTrimmed))
    : null;

  return (
    <>
      <div className="flex h-full flex-col">
        {/* Header */}
        <div className="flex items-center justify-between border-b px-4 py-3">
          <div>
            <h2 className="text-sm font-semibold">Presets</h2>
            <p className="text-xs text-muted-foreground">Pick what to convert to.</p>
          </div>
          <div className="flex items-center gap-0.5">
            <Button
              size="icon"
              variant="ghost"
              aria-label="Create new preset"
              title="New preset"
              onClick={openCreate}
            >
              <Plus className="h-4 w-4" />
            </Button>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button size="icon" variant="ghost" aria-label="More preset options">
                  <MoreHorizontal className="h-4 w-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem
                  onClick={() => void handleExport()}
                  disabled={!presets.some((p) => !p.is_builtin)}
                >
                  <Download className="mr-2 h-3.5 w-3.5" />
                  Export user presets
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => void handleImport()}>
                  <Upload className="mr-2 h-3.5 w-3.5" />
                  Import presets...
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>

        {/* Phase 13: Search box */}
        <div className="relative border-b px-3 py-2">
          <Search
            className="pointer-events-none absolute left-5 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground"
            aria-hidden="true"
          />
          <input
            type="search"
            placeholder="Search presets..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            aria-label="Search presets"
            className="h-7 w-full rounded-md border border-input bg-transparent py-1 pl-7 pr-6 text-xs focus:outline-none focus-visible:ring-1 focus-visible:ring-ring"
          />
          {search && (
            <button
              type="button"
              onClick={() => setSearch('')}
              aria-label="Clear search"
              className="absolute right-5 top-1/2 -translate-y-1/2 text-muted-foreground transition-colors hover:text-foreground"
            >
              <X className="h-3 w-3" />
            </button>
          )}
        </div>

        <ScrollArea className="flex-1">
          {loading ? (
            <div className="p-4 text-sm text-muted-foreground">Loading...</div>
          ) : searchResults !== null ? (
            /* Search results: flat list, no group headers */
            searchResults.length === 0 ? (
              <div className="p-4 text-center text-sm text-muted-foreground">
                No presets match &quot;{search.trim()}&quot;
              </div>
            ) : (
              <ul className="flex flex-col gap-0.5 p-2" role="listbox" aria-label="Search results">
                {searchResults.map((p) => (
                  <PresetItem
                    key={p.id}
                    preset={p}
                    selected={p.id === selectedId}
                    onSelect={() => setSelected(p.id === selectedId ? null : p.id)}
                    onEdit={() => openEdit(p)}
                    onDelete={() => setDeleteTarget(p)}
                  />
                ))}
              </ul>
            )
          ) : presets.length === 0 ? (
            <div className="p-4 text-sm text-muted-foreground">No presets available.</div>
          ) : (
            <ul className="flex flex-col gap-1 p-2" role="listbox" aria-label="Presets">
              {(Object.keys(grouped) as JobKind[]).map((kind) =>
                grouped[kind].length === 0 ? null : (
                  <li key={kind}>
                    {/* Collapsible group header */}
                    <button
                      type="button"
                      onClick={() => toggleGroup(kind)}
                      aria-expanded={!collapsed.has(kind)}
                      className="flex w-full items-center gap-1 px-2 pb-0.5 pt-2 text-[10px] font-semibold uppercase tracking-wide text-muted-foreground transition-colors hover:text-foreground"
                    >
                      {collapsed.has(kind) ? (
                        <ChevronRight className="h-3 w-3 shrink-0" aria-hidden="true" />
                      ) : (
                        <ChevronDown className="h-3 w-3 shrink-0" aria-hidden="true" />
                      )}
                      {KIND_LABELS[kind]}
                      <span className="ml-1 opacity-60">({grouped[kind].length})</span>
                    </button>
                    {/* Preset items */}
                    {!collapsed.has(kind) && (
                      <ul>
                        {grouped[kind].map((p) => (
                          <PresetItem
                            key={p.id}
                            preset={p}
                            selected={p.id === selectedId}
                            onSelect={() => setSelected(p.id === selectedId ? null : p.id)}
                            onEdit={() => openEdit(p)}
                            onDelete={() => setDeleteTarget(p)}
                          />
                        ))}
                      </ul>
                    )}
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
              {deleting ? 'Deleting...' : 'Delete'}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

/** A single preset row with kind icon, LaTeX badge, and edit/delete actions. */
function PresetItem({
  preset: p,
  selected,
  onSelect,
  onEdit,
  onDelete,
}: {
  preset: PresetRow;
  selected: boolean;
  onSelect: () => void;
  onEdit: () => void;
  onDelete: () => void;
}) {
  const isUser = !p.is_builtin;
  const needsLatex = isLatexPreset(p);
  return (
    <li className="group flex items-center gap-0.5">
      <button
        type="button"
        role="option"
        aria-selected={selected}
        onClick={onSelect}
        className={cn(
          'flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors',
          selected
            ? 'bg-primary text-primary-foreground'
            : 'hover:bg-accent hover:text-accent-foreground'
        )}
      >
        <span aria-hidden="true">{ICONS[p.kind]}</span>
        <span className="truncate">{p.name}</span>
        {needsLatex && (
          <span
            title="Requires a LaTeX distribution (TeX Live or MiKTeX)"
            aria-label="Requires LaTeX"
            className={cn('ml-auto shrink-0', selected ? 'text-amber-200' : 'text-amber-500')}
          >
            <TriangleAlert className="h-3 w-3" aria-hidden="true" />
          </span>
        )}
      </button>
      {isUser && (
        <div className="flex shrink-0 opacity-0 transition-opacity group-hover:opacity-100">
          <Button
            size="icon"
            variant="ghost"
            className="h-7 w-7"
            aria-label={`Edit "${p.name}"`}
            title="Edit preset"
            onClick={onEdit}
          >
            <Pencil className="h-3 w-3" />
          </Button>
          <Button
            size="icon"
            variant="ghost"
            className="h-7 w-7 text-destructive hover:text-destructive"
            aria-label={`Delete "${p.name}"`}
            title="Delete preset"
            onClick={onDelete}
          >
            <Trash2 className="h-3 w-3" />
          </Button>
        </div>
      )}
    </li>
  );
}
