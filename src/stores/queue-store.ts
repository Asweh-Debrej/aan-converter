/**
 * Job queue mirror in the renderer.
 *
 * - `hydrate()`: load history from backend
 * - subscribes to `job://progress` and `job://status` events
 * - holds an `unsubscribe` so HMR / tests can clean up
 */
import { create } from 'zustand';

import { onJobProgress, onJobStatus, tauri } from '@/lib/tauri';
import type { JobRow } from '@/lib/types';

interface QueueState {
  jobs: Record<string, JobRow>;
  /** Live ETA seconds per running job (cleared on completion). */
  etaMap: Record<string, number | null>;
  /** Live detail label per running job (cleared on completion). */
  detailMap: Record<string, string | null>;
  loading: boolean;
  unsubscribers: Array<() => void>;

  hydrate: () => Promise<void>;
  subscribe: () => Promise<void>;
  unsubscribe: () => void;

  submit: (input: { input_path: string; preset_id: string; output_dir?: string; additional_inputs?: string[] }) => Promise<void>;
  cancel: (id: string) => Promise<void>;
  retry: (id: string) => Promise<void>;
  clearCompleted: () => Promise<number>;
  retryAllFailed: () => Promise<void>;
}

export const useQueueStore = create<QueueState>((set, get) => ({
  jobs: {},
  etaMap: {},
  detailMap: {},
  loading: false,
  unsubscribers: [],

  async hydrate() {
    set({ loading: true });
    try {
      const list = await tauri.listJobs(200);
      const map: Record<string, JobRow> = {};
      for (const j of list) map[j.id] = j;
      set({ jobs: map });
    } finally {
      set({ loading: false });
    }
  },

  async subscribe() {
    const offProgress = await onJobProgress((p) => {
      set((s) => {
        const existing = s.jobs[p.job_id];
        if (!existing) return s;
        return {
          jobs: { ...s.jobs, [p.job_id]: { ...existing, progress: p.fraction } },
          etaMap: { ...s.etaMap, [p.job_id]: p.eta_seconds },
          detailMap: { ...s.detailMap, [p.job_id]: p.detail },
        };
      });
    });
    const offStatus = await onJobStatus((e) => {
      set((s) => {
        const existing = s.jobs[e.job_id];
        if (!existing) return s;
        const isDone = e.status === 'success' || e.status === 'failed' || e.status === 'cancelled';
        let newEtaMap = s.etaMap;
        let newDetailMap = s.detailMap;
        if (isDone) {
          newEtaMap = { ...s.etaMap };
          newDetailMap = { ...s.detailMap };
          delete newEtaMap[e.job_id];
          delete newDetailMap[e.job_id];
        }
        return {
          jobs: { ...s.jobs, [e.job_id]: { ...existing, status: e.status, error: e.error } },
          etaMap: newEtaMap,
          detailMap: newDetailMap,
        };
      });
      // Refresh the row to pull updated sizes/timestamps after completion.
      if (e.status === 'success' || e.status === 'failed' || e.status === 'cancelled') {
        void get().hydrate();
      }
    });
    set({ unsubscribers: [offProgress, offStatus] });
  },

  unsubscribe() {
    for (const u of get().unsubscribers) u();
    set({ unsubscribers: [] });
  },

  async submit(input) {
    await tauri.submitJob({
      input_path: input.input_path,
      preset_id: input.preset_id,
      output_dir: input.output_dir,
      additional_inputs: input.additional_inputs ?? null,
    });
    await get().hydrate();
  },

  async cancel(id) {
    await tauri.cancelJob(id);
  },

  async retry(id) {
    await tauri.retryJob(id);
    await get().hydrate();
  },

  async clearCompleted() {
    const n = await tauri.clearHistory();
    await get().hydrate();
    return n;
  },

  async retryAllFailed() {
    const failed = Object.values(get().jobs).filter((j) => j.status === 'failed');
    await Promise.allSettled(failed.map((j) => tauri.retryJob(j.id)));
    await get().hydrate();
  },
}));
