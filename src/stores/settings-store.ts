import { create } from 'zustand';

import { tauri } from '@/lib/tauri';
import { applyTheme, readStoredTheme, type Theme } from '@/lib/theme';

interface SettingsState {
  theme: Theme;
  defaultOutputDir: string | null;
  onboarded: boolean;
  /** Whether to show a desktop notification when a batch of jobs completes. */
  notificationsEnabled: boolean;
  /** Maximum parallel conversion jobs. Effective on next app restart. */
  maxConcurrency: number;

  hydrate: () => Promise<void>;
  setTheme: (t: Theme) => Promise<void>;
  setDefaultOutputDir: (path: string | null) => Promise<void>;
  setOnboarded: (v: boolean) => Promise<void>;
  setNotificationsEnabled: (v: boolean) => Promise<void>;
  setMaxConcurrency: (n: number) => Promise<void>;
}

async function readKey(key: string): Promise<string | null> {
  try {
    return await tauri.getSetting(key);
  } catch {
    return null;
  }
}

const DEFAULT_CONCURRENCY = 4;

export const useSettingsStore = create<SettingsState>((set) => ({
  theme: 'system',
  defaultOutputDir: null,
  onboarded: false,
  notificationsEnabled: false,
  maxConcurrency: DEFAULT_CONCURRENCY,

  async hydrate() {
    const theme = (await readKey('theme')) ?? readStoredTheme();
    const outDir = await readKey('default_output_dir');
    const onboarded = (await readKey('onboarded')) === '1';
    const notifRaw = await readKey('notifications_enabled');
    const concRaw = await readKey('max_concurrency');
    applyTheme(theme as Theme);
    set({
      theme: theme as Theme,
      defaultOutputDir: outDir,
      onboarded,
      notificationsEnabled: notifRaw === '1',
      maxConcurrency: concRaw ? parseInt(concRaw, 10) || DEFAULT_CONCURRENCY : DEFAULT_CONCURRENCY,
    });
  },

  async setTheme(t) {
    applyTheme(t);
    await tauri.setSetting('theme', t).catch(() => undefined);
    set({ theme: t });
  },

  async setDefaultOutputDir(path) {
    await tauri.setSetting('default_output_dir', path ?? '').catch(() => undefined);
    set({ defaultOutputDir: path });
  },

  async setOnboarded(v) {
    await tauri.setSetting('onboarded', v ? '1' : '0').catch(() => undefined);
    set({ onboarded: v });
  },

  async setNotificationsEnabled(v) {
    await tauri.setSetting('notifications_enabled', v ? '1' : '0').catch(() => undefined);
    set({ notificationsEnabled: v });
  },

  async setMaxConcurrency(n) {
    const clamped = Math.max(1, Math.min(32, Math.round(n)));
    await tauri.setSetting('max_concurrency', String(clamped)).catch(() => undefined);
    set({ maxConcurrency: clamped });
  },
}));
