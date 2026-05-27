import { create } from 'zustand';

interface UiState {
  selectedPresetId: string | null;
  setSelectedPresetId: (id: string | null) => void;

  intakeOpen: boolean;
  setIntakeOpen: (v: boolean) => void;

  sidebarSize: number;
  setSidebarSize: (n: number) => void;
}

export const useUiStore = create<UiState>((set) => ({
  selectedPresetId: null,
  setSelectedPresetId: (id) => set({ selectedPresetId: id }),

  intakeOpen: false,
  setIntakeOpen: (v) => set({ intakeOpen: v }),

  sidebarSize: 30,
  setSidebarSize: (n) => set({ sidebarSize: n }),
}));
