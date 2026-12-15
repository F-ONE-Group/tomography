// Gives every part of Tomography the same version: the command, its npm packages, the board
// and the extension. A release is a tag `v<version>` on a commit where they all agree.
//
//   node scripts/set-version.mjs 0.3.0
//
// Run `cargo check` and `npm install` afterwards, so both lock files follow.

import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) {
  console.error('usage: set-version.mjs <major.minor.patch>');
  process.exit(2);
}
const at = (path) => fileURLToPath(new URL(`../${path}`, import.meta.url));

for (const path of ['board/package.json', 'vscode/package.json', 'npm/tomography/package.json']) {
  const manifest = JSON.parse(readFileSync(at(path), 'utf-8'));
  manifest.version = version;
  // The npm package names the command for each platform at exactly its own version.
  for (const name of Object.keys(manifest.optionalDependencies ?? {})) manifest.optionalDependencies[name] = version;
  writeFileSync(at(path), `${JSON.stringify(manifest, null, 2)}\n`);
  console.log(`${path}: ${version}`);
}

const crate = 'crates/tomography/Cargo.toml';
const text = readFileSync(at(crate), 'utf-8');
const changed = text.replace(/^version = ".*"$/m, `version = "${version}"`);
if (changed === text && !text.includes(`version = "${version}"`)) {
  console.error(`${crate}: no version line found`);
  process.exit(1);
}
writeFileSync(at(crate), changed);
console.log(`${crate}: ${version}`);
