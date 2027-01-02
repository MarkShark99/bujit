import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

const wasmPkgDir = fileURLToPath(new URL('../shared/budget-wasm/pkg', import.meta.url));
const wasmEntry = fileURLToPath(
  new URL('../shared/budget-wasm/pkg/budget_wasm.js', import.meta.url),
);

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  resolve: {
    alias: {
      'budget-wasm': wasmEntry,
    },
  },
  optimizeDeps: {
    exclude: ['budget-wasm'],
  },
  worker: {
    format: 'es',
  },
  server: {
    fs: {
      allow: ['.', wasmPkgDir],
    },
    proxy: {
      '/api': process.env.VITE_API_TARGET ?? 'http://127.0.0.1:8080',
    },
  },
});
