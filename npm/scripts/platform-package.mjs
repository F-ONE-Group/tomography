// Makes the npm package that holds the `tomography` command for one platform.
//
//   node npm/scripts/platform-package.mjs <command> <platform> [out]
//
// `platform` is as Node names it, with its architecture: win32-x64, linux-arm64, darwin-arm64.
// The package is written to npm/dist/tomography-<platform>, ready for `npm publish`.

import { chmodSync, copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const [command, platform, out] = process.argv.slice(2);
if (!command || !platform) {
  console.error('usage: platform-package.mjs <command> <platform> [out]');
  process.exit(2);
}
const here = fileURLToPath(new URL('..', import.meta.url));
const main = JSON.parse(readFileSync(join(here, 'tomography', 'package.json'), 'utf-8'));
const [os, cpu] = platform.split('-');
const folderName = `tomography-${platform}`;
const name = `@f-one/${folderName}`;
if (!(name in main.optionalDependencies)) {
  console.error(`${name} is not one of the platforms the tomography package lists`);
  process.exit(2);
}
const folder = out ?? join(here, 'dist', folderName);
rmSync(folder, { recursive: true, force: true });
mkdirSync(join(folder, 'bin'), { recursive: true });
const file = join(folder, 'bin', os === 'win32' ? 'tomography.exe' : 'tomography');
copyFileSync(command, file);
chmodSync(file, 0o755);
copyFileSync(join(here, '..', 'LICENSE'), join(folder, 'LICENSE'));
writeFileSync(join(folder, 'package.json'), `${JSON.stringify({
  name,
  version: main.version,
  description: `The tomography command for ${os} ${cpu}. Install \`@f-one/tomography\`, which picks this up.`,
  license: main.license,
  author: main.author,
  repository: main.repository,
  os: [os],
  cpu: [cpu],
  files: ['bin', 'LICENSE'],
  publishConfig: { access: 'public' },
}, null, 2)}\n`);
console.log(`Wrote ${folder}`);
