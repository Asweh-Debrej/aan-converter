import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';

import { useQueueStore } from '../stores/queue-store';

const SAMPLE = {
  id: 'job-1',
  kind: 'image',
  input_path: '/in/a.png',
  output_path: '/out/a.webp',
  preset_id: 'img-webp-web',
  status: 'success',
  progress: 1,
  error: null,
  bytes_in: 100,
  bytes_out: 50,
  duration_ms: 200,
  created_at: '2024-01-01T00:00:00.000Z',
  started_at: '2024-01-01T00:00:00.100Z',
  finished_at: '2024-01-01T00:00:00.300Z',
};

describe('useQueueStore', () => {
  beforeEach(() => {
    clearMocks();
    useQueueStore.setState({ jobs: {}, loading: false, unsubscribers: [] });
  });

  it('hydrate loads jobs from list_jobs', async () => {
    mockIPC((cmd) => {
      if (cmd === 'list_jobs') return [SAMPLE];
      return null;
    });
    await useQueueStore.getState().hydrate();
    const jobs = useQueueStore.getState().jobs;
    expect(Object.keys(jobs)).toHaveLength(1);
    expect(jobs['job-1']?.status).toBe('success');
  });

  it('submit posts to submit_job and refreshes', async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      if (cmd === 'submit_job') return { job_id: 'job-2', output_path: '/out/b.webp' };
      if (cmd === 'list_jobs') return [];
      return null;
    });
    await useQueueStore.getState().submit({ input_path: '/in/b.png', preset_id: 'p1' });
    expect(calls).toContain('submit_job');
    expect(calls).toContain('list_jobs');
  });

  it('cancel forwards to backend', async () => {
    const spy = vi.fn(() => true);
    mockIPC((cmd) => {
      if (cmd === 'cancel_job') return spy();
      return null;
    });
    await useQueueStore.getState().cancel('job-1');
    expect(spy).toHaveBeenCalledOnce();
  });
});
