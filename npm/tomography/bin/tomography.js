#!/usr/bin/env node
// Runs the `tomography` command built for this platform, which npm installed as one of this package's optional dependencies.

const { spawnSync } = require('node:child_process');

const name = `@f-one/tomography-${process.platform}-${process.arch}`;
let command;
try {
  command = require.resolve(`${name}/bin/tomography${process.platform === 'win32' ? '.exe' : ''}`);
} catch {
  console.error(`tomography: there is no build for ${process.platform} ${process.arch}, or npm left out the optional package ${name}.`);
  process.exit(2);
}
const ran = spawnSync(command, process.argv.slice(2), { stdio: 'inherit' });
if (ran.error) {
  console.error(`tomography: ${ran.error.message}`);
  process.exit(2);
}
process.exit(ran.status ?? 2);
