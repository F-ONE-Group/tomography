// Puts the built `tomography` command inside the extension, so it works in a project that installed nothing.
//
// The command is built for one platform, so the extension that holds it is for that platform too:
// `vsce package --target <platform>` after this. Without a built command the extension is still
// packaged, and then needs the project to have the command.

import { copyFileSync, existsSync, mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('..', import.meta.url));
const name = process.platform === 'win32' ? 'tomography.exe' : 'tomography';
// TOMOGRAPHY_BINARY names a command built elsewhere, as a release build for another platform is.
const built = process.env.TOMOGRAPHY_BINARY ?? join(here, '..', 'target', 'release', name);
const bin = join(here, 'bin');

// The licence travels with the extension: the marketplace shows it, and `vsce` asks for it.
copyFileSync(join(here, '..', 'LICENSE'), join(here, 'LICENSE'));

rmSync(bin, { recursive: true, force: true });
if (existsSync(built)) {
  mkdirSync(bin);
  copyFileSync(built, join(bin, process.env.TOMOGRAPHY_BINARY_NAME ?? name));
  console.log(`Bundled ${built}`);
} else {
  console.warn(`No command at ${built}: this extension will need the project to have one. Build it with \`cargo build --release\`.`);
}
