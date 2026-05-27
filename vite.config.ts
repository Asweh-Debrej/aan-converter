import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'node:path';

// https://vitejs.dev/config/
// Tauri expects a fixed port and disables HMR on the default LAN host so the
// dev server is reachable from the webview running in the desktop shell.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig(async () => ({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  // Prevent Vite from masking Rust errors during `tauri dev`.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // Tauri rebuilds when Rust changes; don't double-trigger.
      ignored: ['**/src-tauri/**'],
    },
  },
  // Produce a frontend bundle the Tauri bundler can pick up.
  build: {
    target: ['es2022', 'chrome105', 'safari13'],
    outDir: 'dist',
    emptyOutDir: true,
    sourcemap: !!process.env.TAURI_DEBUG,
    minify: !process.env.TAURI_DEBUG ? 'esbuild' : false,
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
}));
