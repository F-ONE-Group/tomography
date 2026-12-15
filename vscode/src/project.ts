// Where a project keeps its map and which `tomography` command runs for it, and what `tomography check --format json` says about it.
// Doesn't touch the editor, so it runs in tests.

import { existsSync, readdirSync } from 'node:fs';
import { isAbsolute, join, relative, resolve } from 'node:path';

export interface Violation {
  rule: string;
  severity: 'error' | 'warning';
  message: string;
  file: string | null;
  line: number | null;
}

export interface Report {
  violations: Violation[];
  summary: { errors: number; warnings: number; exceptions: number; conformance: number | null };
}

export const MAP_NAME = 'tomography.yaml';

const SKIPPED_FOLDERS = new Set(['node_modules', '.git', '.venv']);

/** Where a project's own dependencies put the command: a Python environment or node_modules. */
function commandIn(folder: string): string | undefined {
  return [
    join(folder, '.venv', 'Scripts', 'tomography.exe'),
    join(folder, '.venv', 'bin', 'tomography'),
    join(folder, 'node_modules', '.bin', 'tomography.cmd'),
    join(folder, 'node_modules', '.bin', 'tomography'),
  ].find((path) => existsSync(path));
}

/** The command a project installed for itself, in its folder or one folder down. It is the one its CI runs, so the editor agrees with it. */
export function findCommand(root: string): string | undefined {
  const below = readdirSync(root, { withFileTypes: true }).filter((entry) => entry.isDirectory() && !SKIPPED_FOLDERS.has(entry.name));
  return commandIn(root) ?? below.map((entry) => commandIn(join(root, entry.name))).find(Boolean);
}

/** The command that comes with the extension, where this build of it has one. */
export function bundledCommand(extensionFolder: string, platform: string = process.platform): string | undefined {
  const path = join(extensionFolder, 'bin', platform === 'win32' ? 'tomography.exe' : 'tomography');
  return existsSync(path) ? path : undefined;
}

/**
 * Which command runs: the one the settings name, then the project's own, then the extension's.
 * A workspace that isn't trusted only ever gets the extension's, which reads code and never runs it.
 */
export function chooseCommand(choices: { setting: string | undefined; root: string; bundled: string | undefined; trusted: boolean }): string | undefined {
  if (!choices.trusted) return choices.bundled;
  return choices.setting || findCommand(choices.root) || choices.bundled;
}

/** The absolute path of a file the board asked for, as long as it's in the project. */
export function insideRoot(root: string, path: unknown): string | undefined {
  if (typeof path !== 'string' || isAbsolute(path)) return undefined;
  const target = resolve(root, path);
  const rel = relative(root, target);
  return rel && !rel.startsWith('..') && !isAbsolute(rel) ? target : undefined;
}

/** Violations by the file to show them on. Those about no file in particular, such as a folder's, go on the map. */
export function byFile(root: string, map: string, violations: Violation[]): Map<string, Violation[]> {
  const files = new Map<string, Violation[]>();
  for (const violation of violations) {
    const path = violation.file ? join(root, violation.file) : map;
    files.set(path, [...(files.get(path) ?? []), violation]);
  }
  return files;
}

export function scoreText(report: Report): string {
  const { conformance } = report.summary;
  // Rounds down like the board, so that 100% means every file.
  return conformance === null ? 'Tomography' : `Tomography ${Math.floor(conformance * 100)}%`;
}

/** The arguments every command about one project starts with. */
export function projectArguments(project: { map: string; root: string }): string[] {
  return ['--map', project.map, '--root', project.root];
}
