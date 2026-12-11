import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

// https://vite.dev/config/
export default defineConfig({
  plugins: [svelte()],
  // Tauri expects a fixed dev server address (devUrl and devCsp in tauri.conf.json).
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      // Rust changes are rebuilt by the Tauri CLI, not by Vite.
      ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**'],
    },
  },
});
