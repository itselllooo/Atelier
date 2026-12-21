import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [react()],
  // Keep Rust's messages on screen.
  clearScreen: false,
  server: {
    // Must match "devUrl" in src-tauri/tauri.conf.json.
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/design/**'] },
  },
  build: {
    // Only index.html is built: gallery.html exists for development.
    target: 'chrome120',
    modulePreload: { polyfill: false },
  },
});
