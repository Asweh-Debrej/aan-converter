import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import path from 'node:path';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./vitest.setup.ts'],
    css: false,
    // Tauri Rust tests live elsewhere; ignore them in the frontend run.
    exclude: ['node_modules', 'dist', 'src-tauri/**', '.git'],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html', 'lcov'],
      include: ['src/**/*.{ts,tsx}'],
      exclude: [
        'src/**/*.test.{ts,tsx}',
        'src/**/__tests__/**',
        'src/main.tsx',
        'src/types/**',
        'src/components/ui/**', // copied shadcn primitives
      ],
      thresholds: {
        // Phase 1a baseline; raise after features stabilize.
        lines: 50,
        functions: 50,
        branches: 50,
        statements: 50,
      },
    },
  },
});
