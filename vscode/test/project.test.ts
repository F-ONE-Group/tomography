import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { bundledCommand, byFile, chooseCommand, findCommand, insideRoot, projectArguments, scoreText, type Report, type Violation } from '../src/project.ts';

function project(...files: string[]): string {
  const root = mkdtempSync(join(tmpdir(), 'tomography-'));
  for (const file of files) {
    mkdirSync(join(root, file, '..'), { recursive: true });
    writeFileSync(join(root, file), '');
  }
  return root;
}

test('finds the command in the project, or one folder down', () => {
  const direct = project('.venv/bin/tomography');
  assert.equal(findCommand(direct), join(direct, '.venv/bin/tomography'));
  const below = project('backend/.venv/Scripts/tomography.exe');
  assert.equal(findCommand(below), join(below, 'backend/.venv/Scripts/tomography.exe'));
});

test('the project own command comes before one further down', () => {
  const root = project('.venv/bin/tomography', 'backend/.venv/bin/tomography');
  assert.equal(findCommand(root), join(root, '.venv/bin/tomography'));
});

test('finds no command deeper down or in a dependency', () => {
  assert.equal(findCommand(project('a/b/.venv/bin/tomography', 'node_modules/.venv/bin/tomography')), undefined);
});

test('the board can only open files in the project', () => {
  const root = project();
  assert.equal(insideRoot(root, 'backend/a.py'), join(root, 'backend/a.py'));
  for (const path of ['../outside.py', 'a/../../outside.py', join(root, '../outside.py'), '', '.', null, 7]) {
    assert.equal(insideRoot(root, path), undefined, String(path));
  }
});

const violation = (file: string | null): Violation => ({ rule: 'naming', severity: 'warning', message: 'm', file, line: null });

test('violations with no file go on the map', () => {
  const found = byFile('/root', '/root/tomography.yaml', [violation('a.py'), violation(null), violation('a.py')]);
  assert.equal(found.get(join('/root', 'a.py'))?.length, 2);
  assert.equal(found.get('/root/tomography.yaml')?.length, 1);
});

test('the score rounds down, so 100% means every file', () => {
  const report = (conformance: number | null): Report => ({ violations: [], summary: { errors: 0, warnings: 0, exceptions: 0, conformance } });
  assert.equal(scoreText(report(0.999)), 'Tomography 99%');
  assert.equal(scoreText(report(1)), 'Tomography 100%');
  assert.equal(scoreText(report(null)), 'Tomography');
});

test('finds a command installed with npm', () => {
  const root = project('node_modules/.bin/tomography', 'node_modules/.bin/tomography.cmd');
  assert.equal(findCommand(root), join(root, 'node_modules/.bin/tomography.cmd'));
  const below = project('frontend/node_modules/.bin/tomography');
  assert.equal(findCommand(below), join(below, 'frontend/node_modules/.bin/tomography'));
});

test('the extension has a command of its own where its build put one', () => {
  const extension = project('bin/tomography', 'bin/tomography.exe');
  assert.equal(bundledCommand(extension, 'linux'), join(extension, 'bin/tomography'));
  assert.equal(bundledCommand(extension, 'win32'), join(extension, 'bin/tomography.exe'));
  assert.equal(bundledCommand(project(), 'linux'), undefined);
});

test('the setting comes first, then the project own command, then the extension', () => {
  const root = project('.venv/bin/tomography');
  const choices = { setting: '/chosen', root, bundled: '/bundled', trusted: true };
  assert.equal(chooseCommand(choices), '/chosen');
  assert.equal(chooseCommand({ ...choices, setting: '' }), join(root, '.venv/bin/tomography'));
  assert.equal(chooseCommand({ ...choices, setting: undefined, root: project() }), '/bundled');
  assert.equal(chooseCommand({ ...choices, setting: undefined, root: project(), bundled: undefined }), undefined);
});

test('a workspace that is not trusted only gets the extension own command', () => {
  const root = project('.venv/bin/tomography');
  assert.equal(chooseCommand({ setting: '/chosen', root, bundled: '/bundled', trusted: false }), '/bundled');
  assert.equal(chooseCommand({ setting: '/chosen', root, bundled: undefined, trusted: false }), undefined);
});

test('every command about a project names its map and its root', () => {
  assert.deepEqual(projectArguments({ map: '/p/tomography.yaml', root: '/p' }), ['--map', '/p/tomography.yaml', '--root', '/p']);
});
