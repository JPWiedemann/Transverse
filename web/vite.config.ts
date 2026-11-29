import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// the fonts are those of the desktop app; their licence has to ship with them
const fontLicence = (): Plugin => ({
  name: 'font-licence',
  apply: 'build',
  generateBundle() {
    const source = readFileSync(new URL('../crates/transverse-gui/assets/fonts/Inter-LICENSE.txt', import.meta.url));
    this.emitFile({ type: 'asset', fileName: 'Inter-LICENSE.txt', source });
  },
});

export default defineConfig({
  plugins: [svelte(), fontLicence()],
  server: { fs: { allow: ['.', '../crates/transverse-gui/assets'] } },
  // relative asset paths: the site works from any folder of a static host
  base: './',
  worker: { format: 'es' },
  build: { target: 'es2022' },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
});
