import { useMemo, useState } from 'react';
import {
  Archive,
  ChevronDown,
  ChevronRight,
  ClipboardCopy,
  ExternalLink,
  FileSpreadsheet,
  FileText,
  Folder,
  Image as ImageIcon,
  Music,
  RefreshCw,
  Search,
  Trash2,
  Type,
  Video,
  X,
  BookOpen,
  MonitorPlay,
  Spline,
} from 'lucide-react';
import { toast } from 'sonner';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Progress } from '@/components/ui/progress';
import { ScrollArea } from '@/components/ui/scroll-area';
import { tauri } from '@/lib/tauri';
import type { JobKind, JobRow, JobStatus } from '@/lib/types';
import { enrichPandocError, formatBytes, formatDuration } from '@/lib/utils';
import { usePresetsStore } from '@/stores/presets-store';
import { useQueueStore } from '@/stores/queue-store';

type FilterKey = 'all' | 'active' | 'done' | 'failed';

const FILTER_LABELS: Record<FilterKey, string> = {
  all: 'All',
  active: 'Active',
  done: 'Done',
  failed: 'Failed',
};

const STATUS_VARIANT: Record<JobStatus, 'default' | 'secondary' | 'destructive' | 'success' | 'warning'> = {
  queued: 'secondary',
  running: 'warning',
  success: 'success',
  failed: 'destructive',
  cancelled: 'secondary',
};

/** Small icon keyed by job kind for visual identification in the queue. */
const KIND_ICONS: Record<JobKind, React.ReactNode> = {
  image: <ImageIcon className="h-3 w-3" />,
  video: <Video className="h-3 w-3" />,
  audio: <Music className="h-3 w-3" />,
  document: <FileText className="h-3 w-3" />,
  pdf: <FileText className="h-3 w-3" />,
  archive: <Archive className="h-3 w-3" />,
  font: <Type className="h-3 w-3" />,
  spreadsheet: <FileSpreadsheet className="h-3 w-3" />,
  presentation: <MonitorPlay className="h-3 w-3" />,
  ebook: <BookOpen className="h-3 w-3" />,
  vector: <Spline className="h-3 w-3" />,
};

function matchesFilter(job: JobRow, filter: FilterKey): boolean {
  if (filter === 'all') return true;
  if (filter === 'active') return job.status === 'queued' || job.status === 'running';
  if (filter === 'done') return job.status === 'success' || job.status === 'cancelled';
  if (filter === 'failed') return job.status === 'failed';
  return true;
}

/** Compression delta as a percentage string (e.g. "-42%" or "+5%"). */
function compressionLabel(bytesIn: number | null, bytesOut: number | null): string | null {
  if (!bytesIn || !bytesOut || bytesIn === 0) return null;
  const pct = Math.round(((bytesOut - bytesIn) / bytesIn) * 100);
  return pct <= 0 ? `${pct}%` : `+${pct}%`;
}

export function QueueView() {
  const jobs = useQueueStore((s) => s.jobs);
  const etaMap = useQueueStore((s) => s.etaMap);
  const detailMap = useQueueStore((s) => s.detailMap);
  const cancel = useQueueStore((s) => s.cancel);
  const retry = useQueueStore((s) => s.retry);
  const retryAllFailed = useQueueStore((s) => s.retryAllFailed);
  const clearCompleted = useQueueStore((s) => s.clearCompleted);

  // Phase 16: preset name map for expanded detail view
  const presets = usePresetsStore((s) => s.presets);
  const presetsMap = useMemo(() => {
    const m: Record<string, string> = {};
    for (const p of presets) m[p.id] = p.name;
    return m;
  }, [presets]);

  const [filter, setFilter] = useState<FilterKey>('all');
  // Phase 16: search query and single-job expansion
  const [search, setSearch] = useState('');
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const sorted = useMemo(
    () => Object.values(jobs).sort((a, b) => b.created_at.localeCompare(a.created_at)),
    [jobs]
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return sorted.filter((j) => {
      if (!matchesFilter(j, filter)) return false;
      if (q) {
        const inputName = j.input_path.toLowerCase();
        const outputName = j.output_path.toLowerCase();
        return inputName.includes(q) || outputName.includes(q);
      }
      return true;
    });
  }, [sorted, filter, search]);

  const counts = useMemo(() => {
    const c = { all: sorted.length, active: 0, done: 0, failed: 0 };
    for (const j of sorted) {
      if (j.status === 'queued' || j.status === 'running') c.active++;
      else if (j.status === 'success' || j.status === 'cancelled') c.done++;
      else if (j.status === 'failed') c.failed++;
    }
    return c;
  }, [sorted]);

  const hasFinished = sorted.some(
    (j) => j.status === 'success' || j.status === 'failed' || j.status === 'cancelled'
  );
  const hasFailed = sorted.some((j) => j.status === 'failed');

  const stats = useMemo(() => {
    const done = sorted.filter((j) => j.status === 'success');
    const totalIn = done.reduce((s, j) => s + (j.bytes_in ?? 0), 0);
    const totalOut = done.reduce((s, j) => s + (j.bytes_out ?? 0), 0);
    return { count: done.length, totalIn, totalOut };
  }, [sorted]);

  function toggleExpanded(id: string) {
    setExpandedId((prev) => (prev === id ? null : id));
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-col gap-1.5 border-b px-4 py-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <h2 className="text-sm font-semibold">Jobs</h2>
            {/* Filter tabs */}
            <div className="flex gap-0.5" role="tablist" aria-label="Filter jobs">
              {(Object.keys(FILTER_LABELS) as FilterKey[]).map((k) => (
                <button
                  key={k}
                  role="tab"
                  aria-selected={filter === k}
                  onClick={() => setFilter(k)}
                  className={`rounded px-2 py-0.5 text-xs transition-colors ${
                    filter === k
                      ? 'bg-primary text-primary-foreground'
                      : 'text-muted-foreground hover:bg-accent hover:text-accent-foreground'
                  }`}
                >
                  {FILTER_LABELS[k]}{' '}
                  <span className="opacity-70">({counts[k]})</span>
                </button>
              ))}
            </div>
          </div>
          <div className="flex gap-1">
            {hasFailed && (
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  void (async () => {
                    await retryAllFailed();
                    toast.success('Retrying all failed jobs');
                  })();
                }}
              >
                <RefreshCw className="mr-1.5 h-3 w-3" /> Retry failed
              </Button>
            )}
            <Button
              variant="ghost"
              size="sm"
              disabled={!hasFinished}
              onClick={() => {
                void (async () => {
                  const n = await clearCompleted();
                  toast.success(`Cleared ${n ?? ''} finished job${n === 1 ? '' : 's'}`);
                })();
              }}
            >
              <Trash2 className="mr-1.5 h-3 w-3" /> Clear finished
            </Button>
          </div>
        </div>
        {/* Phase 16: search box -- only shown when there are jobs to search */}
        {sorted.length > 0 && (
          <div className="relative">
            <Search
              className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <input
              type="search"
              placeholder="Filter by filename..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              aria-label="Filter jobs by filename"
              className="h-7 w-full rounded-md border border-input bg-transparent py-1 pl-7 pr-7 text-xs focus:outline-none focus-visible:ring-1 focus-visible:ring-ring"
            />
            {search && (
              <button
                type="button"
                onClick={() => setSearch('')}
                aria-label="Clear search"
                className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground transition-colors hover:text-foreground"
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>
        )}
        {/* Stats bar: only shown when there are completed jobs with size info */}
        {stats.count > 0 && stats.totalIn > 0 && (
          <div className="flex flex-wrap gap-x-3 gap-y-0.5 pt-1 text-xs text-muted-foreground" aria-label="Conversion statistics">
            <span>{stats.count} completed</span>
            <span>{formatBytes(stats.totalIn)} in</span>
            <span>{formatBytes(stats.totalOut)} out</span>
            {stats.totalOut < stats.totalIn && (
              <span className="text-green-600 dark:text-green-400">
                -{((1 - stats.totalOut / stats.totalIn) * 100).toFixed(1)}% size
              </span>
            )}
          </div>
        )}
      </div>
      <ScrollArea className="flex-1">
        {filtered.length === 0 ? (
          <div className="p-6 text-center text-sm text-muted-foreground">
            {sorted.length === 0
              ? 'No jobs yet. Drop files above to get started.'
              : search
              ? `No jobs match "${search}".`
              : `No ${filter === 'all' ? '' : filter + ' '}jobs.`}
          </div>
        ) : (
          <ul className="flex flex-col divide-y">
            {filtered.map((job) => (
              <JobCard
                key={job.id}
                job={job}
                eta={etaMap[job.id] ?? null}
                detail={detailMap[job.id] ?? null}
                expanded={expandedId === job.id}
                onToggleExpand={() => toggleExpanded(job.id)}
                onCancel={cancel}
                onRetry={retry}
                presetName={presetsMap[job.preset_id ?? ''] ?? null}
              />
            ))}
          </ul>
        )}
      </ScrollArea>
    </div>
  );
}

function JobCard({
  job,
  eta,
  detail,
  expanded,
  onToggleExpand,
  onCancel,
  onRetry,
  presetName,
}: {
  job: JobRow;
  eta: number | null;
  detail: string | null;
  expanded: boolean;
  onToggleExpand: () => void;
  onCancel: (id: string) => Promise<void>;
  onRetry: (id: string) => Promise<void>;
  presetName: string | null;
}) {
  const variant = STATUS_VARIANT[job.status];
  const inputName = job.input_path.split(/[/\\]/).pop();
  const outputName = job.output_path.split(/[/\\]/).pop();
  const ratio = compressionLabel(job.bytes_in, job.bytes_out);
  const kindIcon = job.kind ? KIND_ICONS[job.kind] : null;
  const displayError = enrichPandocError(job.error);

  return (
    <li className="px-4 py-3">
      {/* Clickable header row -- toggles detail expansion */}
      <div
        className="flex cursor-pointer items-start justify-between gap-3"
        onClick={onToggleExpand}
        role="button"
        tabIndex={0}
        aria-expanded={expanded}
        aria-label={`${expanded ? 'Collapse' : 'Expand'} job details for ${inputName ?? job.id}`}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onToggleExpand();
          }
        }}
      >
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            {/* Expand chevron */}
            <span className="shrink-0 text-muted-foreground" aria-hidden="true">
              {expanded ? (
                <ChevronDown className="h-3 w-3" />
              ) : (
                <ChevronRight className="h-3 w-3" />
              )}
            </span>
            <Badge variant={variant} aria-label={`Status: ${job.status}`}>
              {job.status}
            </Badge>
            {kindIcon && (
              <span className="shrink-0 text-muted-foreground" aria-hidden="true">
                {kindIcon}
              </span>
            )}
            <span className="truncate text-sm font-medium" title={inputName ?? job.input_path}>
              {inputName ?? job.input_path}
            </span>
          </div>
          <div className="mt-1 truncate text-xs text-muted-foreground" title={outputName ?? job.output_path}>
            &rarr; {outputName ?? job.output_path}
          </div>

          {/* Progress detail / ETA for running jobs */}
          {job.status === 'running' && (detail || eta !== null) && (
            <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
              {detail && <span className="truncate">{detail}</span>}
              {eta !== null && eta > 0 && (
                <span className="shrink-0">
                  ETA {eta < 60 ? `${Math.round(eta)}s` : `${Math.floor(eta / 60)}m ${Math.round(eta % 60)}s`}
                </span>
              )}
            </div>
          )}

          {/* Error with copy button */}
          {displayError ? (
            <div className="mt-1 flex items-start gap-1">
              <p className="flex-1 whitespace-pre-wrap text-xs text-destructive" role="alert">
                {displayError}
              </p>
              <button
                type="button"
                aria-label="Copy error"
                title="Copy error message"
                onClick={(e) => {
                  e.stopPropagation();
                  void navigator.clipboard.writeText(job.error ?? '').then(() =>
                    toast.success('Error copied')
                  );
                }}
                className="shrink-0 text-muted-foreground hover:text-foreground"
              >
                <ClipboardCopy className="h-3 w-3" />
              </button>
            </div>
          ) : null}
        </div>

        {/* Action buttons -- stopPropagation prevents the card expand toggle */}
        <div className="flex shrink-0 gap-1">
          {(job.status === 'queued' || job.status === 'running') && (
            <Button
              size="icon"
              variant="ghost"
              aria-label="Cancel job"
              onClick={(e) => {
                e.stopPropagation();
                void onCancel(job.id);
              }}
            >
              <X className="h-4 w-4" />
            </Button>
          )}
          {(job.status === 'failed' || job.status === 'cancelled') && (
            <Button
              size="icon"
              variant="ghost"
              aria-label="Retry job"
              onClick={(e) => {
                e.stopPropagation();
                void onRetry(job.id);
              }}
            >
              <RefreshCw className="h-4 w-4" />
            </Button>
          )}
          {job.status === 'success' && (
            <>
              <Button
                size="icon"
                variant="ghost"
                aria-label="Re-run job"
                title="Re-run with the same settings"
                onClick={(e) => {
                  e.stopPropagation();
                  void onRetry(job.id);
                }}
              >
                <RefreshCw className="h-4 w-4" />
              </Button>
              {!job.output_is_dir && (
                <Button
                  size="icon"
                  variant="ghost"
                  aria-label="Open output file"
                  title="Open with default app"
                  onClick={(e) => {
                    e.stopPropagation();
                    void (async () => {
                      try {
                        await tauri.openFile(job.output_path);
                      } catch (err) {
                        toast.error(String(err));
                      }
                    })();
                  }}
                >
                  <ExternalLink className="h-4 w-4" />
                </Button>
              )}
              <Button
                size="icon"
                variant="ghost"
                aria-label={job.output_is_dir ? 'Open output folder' : 'Reveal in file explorer'}
                title={job.output_is_dir ? 'Open output folder' : 'Reveal in Explorer'}
                onClick={(e) => {
                  e.stopPropagation();
                  void (async () => {
                    try {
                      await tauri.revealInExplorer(job.output_path);
                    } catch (err) {
                      toast.error(String(err));
                    }
                  })();
                }}
              >
                <Folder className="h-4 w-4" />
              </Button>
            </>
          )}
        </div>
      </div>

      {/* Progress bar */}
      {(job.status === 'running' || job.status === 'queued') && (
        <div className="mt-2 flex items-center gap-2">
          <Progress className="flex-1" value={Math.round(job.progress * 100)} />
          {job.status === 'running' && (
            <span className="w-9 shrink-0 text-right text-xs text-muted-foreground">
              {Math.round(job.progress * 100)}%
            </span>
          )}
        </div>
      )}

      {/* Success summary */}
      {job.status === 'success' && (
        <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
          {job.output_is_dir ? (
            <span>Output: folder</span>
          ) : (
            <>
              <span>{formatBytes(job.bytes_in)} &rarr; {formatBytes(job.bytes_out)}</span>
              {ratio && (
                <span className={ratio.startsWith('+') ? 'text-warning' : 'text-success'}>{ratio}</span>
              )}
            </>
          )}
          <span>&middot;</span>
          <span>{formatDuration(job.duration_ms)}</span>
        </div>
      )}

      {/* Phase 16: Expandable detail panel */}
      {expanded && (
        <div className="mt-2 rounded-md border border-border bg-card/60 p-3 text-xs">
          <dl className="space-y-1.5">
            <div className="flex gap-2">
              <dt className="w-20 shrink-0 font-medium text-muted-foreground">Input</dt>
              <dd className="flex min-w-0 flex-1 items-center gap-1 break-all">
                <span className="flex-1">{job.input_path}</span>
                <button
                  type="button"
                  aria-label="Copy input path"
                  title="Copy input path"
                  onClick={() => void navigator.clipboard.writeText(job.input_path).then(() => toast.success('Copied'))}
                  className="shrink-0 text-muted-foreground transition-colors hover:text-foreground"
                >
                  <ClipboardCopy className="h-3 w-3" />
                </button>
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="w-20 shrink-0 font-medium text-muted-foreground">Output</dt>
              <dd className="flex min-w-0 flex-1 items-center gap-1 break-all">
                <span className="flex-1">{job.output_path}</span>
                <button
                  type="button"
                  aria-label="Copy output path"
                  title="Copy output path"
                  onClick={() => void navigator.clipboard.writeText(job.output_path).then(() => toast.success('Copied'))}
                  className="shrink-0 text-muted-foreground transition-colors hover:text-foreground"
                >
                  <ClipboardCopy className="h-3 w-3" />
                </button>
              </dd>
            </div>
            {presetName && (
              <div className="flex gap-2">
                <dt className="w-20 shrink-0 font-medium text-muted-foreground">Preset</dt>
                <dd>{presetName}</dd>
              </div>
            )}
            <div className="flex gap-2">
              <dt className="w-20 shrink-0 font-medium text-muted-foreground">Created</dt>
              <dd>{new Date(job.created_at).toLocaleString()}</dd>
            </div>
            {job.started_at && (
              <div className="flex gap-2">
                <dt className="w-20 shrink-0 font-medium text-muted-foreground">Started</dt>
                <dd>{new Date(job.started_at).toLocaleString()}</dd>
              </div>
            )}
            {job.finished_at && (
              <div className="flex gap-2">
                <dt className="w-20 shrink-0 font-medium text-muted-foreground">Finished</dt>
                <dd>{new Date(job.finished_at).toLocaleString()}</dd>
              </div>
            )}
          </dl>
        </div>
      )}
    </li>
  );
}
