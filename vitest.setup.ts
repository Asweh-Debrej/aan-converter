// Vitest setup file. Runs once before each test file.
// - Registers jest-dom matchers
// - Mocks browser APIs that jsdom does not implement
// - Provides a default no-op Tauri IPC mock so components that call `invoke`
//   without explicit setup don't blow up. Individual tests can call
//   `mockIPC` to override per-command behavior.

import '@testing-library/jest-dom/vitest';
import { afterEach, beforeAll, vi } from 'vitest';
import { cleanup } from '@testing-library/react';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';

beforeAll(() => {
  // jsdom doesn't implement matchMedia; theme module uses it.
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });

  // ResizeObserver is used by react-resizable-panels and some Radix primitives.
  class ResizeObserverStub {
    observe(): void {}
    unobserve(): void {}
    disconnect(): void {}
  }
  // eslint config relaxes no-explicit-any here.
  (globalThis as any).ResizeObserver = ResizeObserverStub;

  // Default no-op IPC: returns null for any command. Tests that need real
  // responses should call `mockIPC` themselves in beforeEach.
  mockIPC(() => null);
});

afterEach(() => {
  cleanup();
  clearMocks();
});
