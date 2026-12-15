// Builds what the board ships as: the live page in dist/app, the library in dist/lib, and the standalone
// page, one file that needs no network, in dist/standalone.html. And the theme file a project starts from.

import { execSync } from 'node:child_process';
import { copyFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));
const at = (...parts) => join(root, ...parts);

/** One file with three.js and the stylesheet inside it. Without `outDir` nothing is written, and the code is handed back. */
async function bundle(entry, name, outDir) {
  const built = await build({
    root,
    configFile: false,
    logLevel: 'warn',
    build: {
      // The library is left readable, for the bundler of whoever uses it. The standalone page's script is made small.
      ...(outDir
        ? { lib: { entry: at(entry), formats: ['es'], fileName: name }, outDir, emptyOutDir: true }
        : { rollupOptions: { input: at(entry) }, write: false, modulePreload: false }),
      chunkSizeWarningLimit: 1500,
    },
  });
  const output = [built].flat().flatMap((result) => result.output);
  if (output.length !== 1) throw new Error(`${entry} should build to one file, and built to ${output.map((o) => o.fileName).join(', ')}`);
  return output[0].code;
}

/** The library's types in one file: the result document's, then the element's. */
function declarations() {
  const emitted = at('dist', '.types');
  execSync('tsc -p tsconfig.types.json', { cwd: root, stdio: 'inherit' });
  const read = (name) => readFileSync(join(emitted, name), 'utf-8');
  const own = /^(import|export) .* from '\.\/types\.ts';\r?\n/gm;
  const text = `${read('types.d.ts').trimEnd()}\n\n${read('tomography-board.d.ts').replace(own, '').trimStart()}`;
  const stray = /from '\.{1,2}\//.exec(text);
  if (stray) throw new Error(`the library's types still import another file near: ${text.slice(stray.index - 80, stray.index + 40)}`);
  writeFileSync(at('dist', 'lib', 'tomography-board.d.ts'), text);
  rmSync(emitted, { recursive: true });
}

/** The standalone page: its template with the styles and the script written into it. */
async function standalone() {
  const script = await bundle('src/standalone.ts', 'standalone');
  // Inside a script tag, either of these would end the script or hide the rest of it.
  if (script.includes('<!--')) throw new Error('the standalone script contains "<!--", which an inline script must not');
  const filled = readFileSync(at('standalone.html'), 'utf-8')
    .replace('/* page.css */', () => readFileSync(at('src', 'page.css'), 'utf-8'))
    .replace('/* standalone.js */', () => script.replaceAll('</script', '<\\/script'));
  for (const tag of ['<script id="tomography-data" type="application/json">null</script>', '<style id="tomography-theme"></style>']) {
    if (filled.split(tag).length !== 2) throw new Error(`the standalone page must hold ${tag} exactly once`);
  }
  writeFileSync(at('dist', 'standalone.html'), filled);
}

await build({ root, logLevel: 'warn' });
await bundle('src/tomography-board.ts', 'tomography-board', at('dist', 'lib'));
declarations();
await standalone();
// The theme file a project starts from, which the command writes beside a map when asked.
writeFileSync(at('dist', 'theme.css'), (await import('../src/theme.ts')).starterTheme());
// The licence travels with the package.
copyFileSync(at('..', 'LICENSE'), at('LICENSE'));
console.log('Built dist/app, dist/lib, dist/standalone.html and dist/theme.css');
