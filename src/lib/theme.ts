/**
 * Theme handling: read OS preference, allow override via Zustand store. The
 * root `<html>` element receives `data-theme="light|dark"`.
 */
export type Theme = 'light' | 'dark' | 'system';

const STORAGE_KEY = 'aan.theme';

function osPrefersDark(): boolean {
  return typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches;
}

function resolve(theme: Theme): 'light' | 'dark' {
  return theme === 'system' ? (osPrefersDark() ? 'dark' : 'light') : theme;
}

export function applyTheme(theme: Theme): void {
  const resolved = resolve(theme);
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.classList.toggle('dark', resolved === 'dark');
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // ignore quota / privacy mode
  }
}

export function readStoredTheme(): Theme {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    if (v === 'light' || v === 'dark' || v === 'system') return v;
  } catch {
    // ignore
  }
  return 'system';
}

export function initTheme(): void {
  if (typeof window === 'undefined') return;
  const theme = readStoredTheme();
  applyTheme(theme);
  if (theme === 'system' && window.matchMedia) {
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (readStoredTheme() === 'system') applyTheme('system');
    });
  }
}
