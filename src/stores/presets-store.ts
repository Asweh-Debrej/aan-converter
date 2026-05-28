/**
 * Shared Zustand store for the preset list.
 *
 * Both the PresetList sidebar and the DropZone (for format-hint derivation and
 * archive-staging mode) rely on knowing the full list of available presets.
 * Centralizing that here avoids duplicate fetches and keeps state in sync.
 */
import { create } from 'zustand';

import { tauri } from '@/lib/tauri';
import type { PresetRow } from '@/lib/types';

interface PresetsState {
  presets: PresetRow[];
  loading: boolean;
  /** Fetch all presets from the backend and replace the local cache. */
  loadPresets: () => Promise<void>;
}

export const usePresetsStore = create<PresetsState>((set) => ({
  presets: [],
  loading: false,

  async loadPresets() {
    set({ loading: true });
    try {
      const rows = await tauri.listPresets();
      set({ presets: rows });
    } catch {
      set({ presets: [] });
    } finally {
      set({ loading: false });
    }
  },
}));
