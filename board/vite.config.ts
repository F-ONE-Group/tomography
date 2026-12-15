import { defineConfig, type Plugin } from 'vite';

const SERVER = 'http://127.0.0.1:8765';

// The project's theme file comes after the page's own styles, so that what it sets wins. The server answers
// for it, and a project that has none gets an empty one.
const themeLink: Plugin = {
  name: 'tomography-theme-link',
  transformIndexHtml: () => [{ tag: 'link', attrs: { rel: 'stylesheet', href: '/theme.css' }, injectTo: 'head' }],
};

// The live page. `scripts/build.mjs` builds the library and the standalone page beside it.
export default defineConfig({
  plugins: [themeLink],
  build: { outDir: 'dist/app', emptyOutDir: true, chunkSizeWarningLimit: 1500 },
  server: { proxy: { '/api': SERVER, '/theme.css': SERVER } },
});
