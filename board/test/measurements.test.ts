import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileNumberLabels, measurementsOf, mergeMeasurements, newestFirst, numberByFile, parseOf } from '../src/measurements.ts';
import type { Measurement, MeasuredNumber } from '../src/types.ts';

function number(label: string, value: number, unit = '', bad = false): MeasuredNumber {
  return { label, value, unit, bad };
}

function measured(of: string, measured_at: string, numbers: MeasuredNumber[], title = 'Run'): Measurement {
  return { of, title, measured_at, numbers, source: 'reports/run.json' };
}

test('what a measurement is of splits on the first colon', () => {
  assert.deepEqual(parseOf('module:matching'), { kind: 'module', id: 'matching' });
  assert.deepEqual(parseOf('file:app/a.py'), { kind: 'file', id: 'app/a.py' });
  assert.deepEqual(parseOf('file:C:/code/a.py'), { kind: 'file', id: 'C:/code/a.py' });
  assert.deepEqual(parseOf('pin:a:b'), { kind: 'pin', id: 'a:b' });
});

test('a kind the board does not know, or no id, is of nothing', () => {
  for (const text of ['', 'module', 'module:', ':matching', 'folder:app', 'File:app/a.py']) assert.equal(parseOf(text), null, text);
});

test('the host app\'s measurements come after the document\'s', () => {
  const merged = mergeMeasurements([measured('pin:mail', '2026-01-01', [])], [measured('pin:mail', '2026-01-02', [])]);
  assert.deepEqual(merged.map((m) => m.measured_at), ['2026-01-01', '2026-01-02']);
});

test('merging fills in what a host app left out, and drops what is no measurement', () => {
  const host = [
    { of: 'file:app/a.py', numbers: [{ label: 'requests', value: 4 }, { label: 'broken', value: 'many' }, { value: 1 }] },
    { of: 'nothing:x', title: 'Unknown kind', measured_at: '', numbers: [] },
    { of: 'file:app/a.py', title: 'No numbers' },
    null,
  ] as unknown as Measurement[];
  assert.deepEqual(mergeMeasurements([], host), [
    { of: 'file:app/a.py', title: '', measured_at: '', numbers: [{ label: 'requests', value: 4, unit: '', bad: false }], source: '' },
  ]);
});

test('the measurements of one thing keep the order they were written in', () => {
  const all = [measured('pin:mail', '2', [], 'B'), measured('module:mail', '1', [], 'M'), measured('pin:mail', '1', [], 'A'), measured('pin:model', '1', [])];
  assert.deepEqual(measurementsOf(all, 'pin', 'mail').map((m) => m.title), ['B', 'A']);
});

test('a building is asked for by all its files', () => {
  const all = [measured('file:routes/a/route.tsx', '1', [], 'main'), measured('file:routes/a/-part.tsx', '1', [], 'part'), measured('file:routes/b/route.tsx', '1', [], 'other')];
  assert.deepEqual(measurementsOf(all, 'file', 'routes/a/route.tsx', 'routes/a/-part.tsx').map((m) => m.title), ['main', 'part']);
});

test('newest first compares the time as text, and the later in the list wins a tie', () => {
  const all = [measured('pin:a', '2026-11-26T17:36', [], 'first'), measured('pin:a', '2026-11-27T08:00', [], 'newest'), measured('pin:a', '2026-11-26T17:36', [], 'second')];
  assert.deepEqual(newestFirst(all).map((m) => m.title), ['newest', 'second', 'first']);
});

test('the numbers on offer are those measured of files, each label once', () => {
  const all = [
    measured('file:a.py', '1', [number('coverage', 80, '%'), number('tests', 4)]),
    measured('file:b.py', '1', [number('coverage', 20, '%')]),
    measured('module:repos', '1', [number('failing', 2)]),
  ];
  assert.deepEqual(fileNumberLabels(all), ['coverage', 'tests']);
});

test('each file has the number from its newest measurement that has that label', () => {
  const all = [
    measured('file:a.py', '2026-12-01', [number('coverage', 80, '%')]),
    measured('file:a.py', '2026-11-24', [number('coverage', 12, '%')]),
    measured('file:a.py', '2026-12-02', [number('tests', 4)]),
    measured('file:b.py', '2026-12-01', [number('coverage', 30, '%')]),
    measured('file:b.py', '2026-12-01', [number('coverage', 31, '%')]),
    measured('module:a.py', '2026-12-03', [number('coverage', 99, '%')]),
  ];
  const coverage = numberByFile(all, 'coverage');
  assert.deepEqual([...coverage].map(([path, n]) => [path, n.value]).sort(), [['a.py', 80], ['b.py', 31]]);
  assert.equal(numberByFile(all, 'tests').get('a.py')?.value, 4);
  assert.equal(numberByFile(all, 'tests').has('b.py'), false);
});
