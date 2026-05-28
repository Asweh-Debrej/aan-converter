/**
 * Typed wrappers over Tauri's `invoke` and `listen`. All backend interaction
 * goes through here so we have a single audit point.
 *
 * Why wrappers: Tauri's `invoke` is untyped (`Promise<unknown>`); these
 * helpers add compile-time safety and a place to mock in tests.
 */
import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open as shellOpen } from '@tauri-apps/plugin-shell';

import type {
  FileProbe,
  JobRow,
  PresetRow,
  ProgressEvent,
  SettingRow,
  StatusEvent,
  SubmitJobInput,
  SubmitJobOutput,
  SystemToolStatus,
} from './types';

export const tauri = {
  submitJob: (input: SubmitJobInput) => tauriInvoke<SubmitJobOutput>('submit_job', { input }),
  cancelJob: (jobId: string) => tauriInvoke<boolean>('cancel_job', { jobId }),
  retryJob: (jobId: string) => tauriInvoke<string>('retry_job', { jobId }),
  listJobs: (limit?: number) => tauriInvoke<JobRow[]>('list_jobs', { limit }),
  clearHistory: () => tauriInvoke<number>('clear_history'),

  listPresets: () => tauriInvoke<PresetRow[]>('list_presets'),
  createPreset: (input: { name: string; kind: string; configJson: unknown }) =>
    tauriInvoke<string>('create_preset', {
      input: { name: input.name, kind: input.kind, config_json: input.configJson },
    }),
  updatePreset: (input: { id: string; name: string; configJson: unknown }) =>
    tauriInvoke<boolean>('update_preset', {
      input: { id: input.id, name: input.name, config_json: input.configJson },
    }),
  deletePreset: (id: string) => tauriInvoke<boolean>('delete_preset', { id }),

  getSetting: (key: string) => tauriInvoke<string | null>('get_setting', { key }),
  setSetting: (key: string, value: string) => tauriInvoke<void>('set_setting', { key, value }),
  getAllSettings: () => tauriInvoke<SettingRow[]>('get_all_settings'),

  revealInExplorer: (path: string) => tauriInvoke<void>('reveal_in_explorer', { path }),
  openFile: (path: string) => shellOpen(path),
  probeFile: (path: string) => tauriInvoke<FileProbe>('probe_file', { path }),
  checkFfmpegVersion: () => tauriInvoke<string>('check_ffmpeg_version'),
  checkPandocVersion: () => tauriInvoke<string>('check_pandoc_version'),
  checkSystemTools: () => tauriInvoke<SystemToolStatus[]>('check_system_tools'),

  /**
   * Import an array of preset definitions (exported via the UI) into the
   * database as new user presets. Returns the generated IDs.
   */
  importPresets: (rows: Array<{ name: string; kind: string; configJson: unknown }>) =>
    tauriInvoke<string[]>('import_presets', {
      rows: rows.map((r) => ({ name: r.name, kind: r.kind, config_json: r.configJson })),
    }),

  /**
   * Delete finished jobs older than `maxAgeDays` days.
   * Pass null or 0 to keep all history. Returns the count of deleted rows.
   */
  pruneHistory: (maxAgeDays: number | null) =>
    tauriInvoke<number>('prune_history', { maxAgeDays }),
};

export function onJobProgress(handler: (e: ProgressEvent) => void): Promise<UnlistenFn> {
  return listen<ProgressEvent>('job://progress', (event) => handler(event.payload));
}

export function onJobStatus(handler: (e: StatusEvent) => void): Promise<UnlistenFn> {
  return listen<StatusEvent>('job://status', (event) => handler(event.payload));
}
