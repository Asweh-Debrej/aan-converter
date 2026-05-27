import { useMemo, useState } from 'react';
import { ClipboardCopy, ExternalLink, Folder, RefreshCw, Trash2, X } from 'lucide-react';
import { toast } from 'sonner';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Progress } from '@/components/ui/progress';
import { ScrollArea } from '@/components/ui/scroll-area';
import { tauri } from '@/lib/tauri';
import type { JobRow, JobStatus } from '@/lib/types';
import { formatBytes, formatDuration } from '@/lib/utils';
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

  const [filter, setFilter] = useState<FilterKey>('all');

  const sorted = useMemo(
    () => Object.values(jobs).sort((a, b) => b.created_at.localeCompare(a.created_at)),
    [jobs]
  );

  const filtered = useMemo(() => sorted.filter((j) => matchesFilter(j, filter)), [sorted, filter]);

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

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center justify-between border-b px-4 py-3">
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
      <ScrollArea className="flex-1">
        {filtered.length === 0 ? (
          <div className="p-6 text-center text-sm text-muted-foreground">
            {sorted.length === 0
              ? 'No jobs yet. Drop files above to get started.'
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
                onCancel={cancel}
                onRetry={retry}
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
  onCancel,
  onRetry,
}: {
  job: JobRow;
  eta: number | null;
  detail: string | null;
  onCancel: (id: string) => Promise<void>;
  onRetry: (id: string) => Promise<void>;
}) {
  const variant = STATUS_VARIANT[job.status];
  const inputName = job.input_path.split(/[/\\]/).pop();
  const outputName = job.output_path.split(/[/\\]/).pop();
  const ratio = compressionLabel(job.bytes_in, job.bytes_out);

  return (
    <li className="px-4 py-3">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <Badge variant={variant} aria-label={`Status: ${job.status}`}>
              {job.status}
            </Badge>
            <span className="truncate text-sm font-medium" title={inputName ?? job.input_path}>
              {inputName ?? job.input_path}
            </span>
          </div>
          <div className="mt-1 truncate text-xs text-muted-foreground" title={outputName ?? job.output_path}>
            → {outputName ?? job.output_path}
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
          {job.error ? (
            <div className="mt-1 flex items-start gap-1">
              <p className="flex-1 text-xs text-destructive" role="alert">
                {job.error}
              </p>
              <button
                type="button"
                aria-label="Copy error"
                title="Copy error message"
                onClick={() => {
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

        {/* Action buttons */}
        <div className="flex shrink-0 gap-1">
          {(job.status === 'queued' || job.status === 'running') && (
            <Button size="icon" variant="ghost" aria-label="Cancel job" onClick={() => void onCancel(job.id)}>
              <X className="h-4 w-4" />
            </Button>
          )}
          {(job.status === 'failed' || job.status === 'cancelled') && (
            <Button size="icon" variant="ghost" aria-label="Retry job" onClick={() => void onRetry(job.id)}>
              <RefreshCw className="h-4 w-4" />
            </Button>
          )}
          {job.status === 'success' && (
            <>
              <Button
                size="icon"
                variant="ghost"
                aria-label="Open output file"
                title="Open with default app"
                onClick={() => {
                  void (async () => {
                    try {
                      await tauri.openFile(job.output_path);
                    } catch (e) {
                      toast.error(String(e));
                    }
                  })();
                }}
              >
                <ExternalLink className="h-4 w-4" />
              </Button>
              <Button
                size="icon"
                variant="ghost"
                aria-label="Reveal in file explorer"
                title="Reveal in Explorer"
                onClick={() => {
                  void (async () => {
                    try {
                      await tauri.revealInExplorer(job.output_path);
                    } catch (e) {
                      toast.error(String(e));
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
          <span>{formatBytes(job.bytes_in)} → {formatBytes(job.bytes_out)}</span>
          {ratio && (
            <span className={ratio.startsWith('+') ? 'text-warning' : 'text-success'}>{ratio}</span>
          )}
          <span>·</span>
          <span>{formatDuration(job.duration_ms)}</span>
        </div>
      )}
    </li>
  );
}
