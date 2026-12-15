import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEFAULT_ENCODING, colorMetrics, encodedColor, heightMetrics, heightOf, rampPosition, scaleOf, validEncoding } from '../src/encoding.ts';
import { rampOf, themeFrom } from '../src/theme.ts';
import type { FileRow, Measurement } from '../src/types.ts';

const theme = themeFrom(() => null, 'dark');

function file(path: string, over: Partial<FileRow> = {}): FileRow {
  return { path, lang: 'python', module: 'repos', sloc: 10, lines: 12, classes: 1, functions: 2, complexity: 3, max_complexity: 2, fan_in: 0, fan_out: 0, violations: 0, worst: null, exceptions: 0, parse_error: null, members: [], parts: [], ...over };
}

function coverage(path: string, value: number, measured_at = '2026-12-01'): Measurement {
  return { of: `file:${path}`, title: 'Unit tests', measured_at, numbers: [{ label: 'coverage', value, unit: '%', bad: false }], source: '' };
}

const measurements = [coverage('a.py', 80), coverage('a.py', 12, '2026-11-24'), coverage('b.py', 20), { ...coverage('repos', 99), of: 'module:repos' }];

test('every number measured of a file is offered for height and for colour, after what the scan counted', () => {
  assert.deepEqual(heightMetrics(measurements), [['sloc', 'Lines of code'], ['complexity', 'Total complexity'], ['functions', 'Functions'], ['measured:coverage', 'coverage (measured)']]);
  assert.deepEqual(colorMetrics(measurements).at(-1), ['measured:coverage', 'coverage (measured)']);
  assert.equal(colorMetrics([]).length, 5);
});

test('an encoding by a number no file has any more goes back to the default', () => {
  const asked = { height: 'measured:coverage', color: 'measured:latency' } as const;
  assert.deepEqual(validEncoding(asked, measurements), { height: 'measured:coverage', color: DEFAULT_ENCODING.color });
  assert.deepEqual(validEncoding(asked, []), DEFAULT_ENCODING);
  assert.deepEqual(validEncoding({ height: 'functions', color: 'fan_in' }, []), { height: 'functions', color: 'fan_in' });
});

test('a counted metric reads the file row', () => {
  const files = [file('a.py', { sloc: 100 }), file('b.py', { sloc: 25 })];
  const scale = scaleOf('sloc', files, []);
  assert.deepEqual([scale.name, scale.measured, scale.max, scale.of(files[1])], ['Lines of code', false, 100, 25]);
  assert.equal(heightOf(files[0], scale), 0.18 + 5.5);
  assert.equal(heightOf(files[1], scale), 0.18 + 5.5 * 0.5);
});

test('a measured metric reads each file\'s newest number, and has none for a file never measured', () => {
  const files = [file('a.py'), file('b.py'), file('c.py')];
  const scale = scaleOf('measured:coverage', files, measurements);
  assert.deepEqual([scale.name, scale.measured, scale.max, scale.unit], ['coverage (measured)', true, 80, '%']);
  assert.deepEqual(files.map(scale.of), [80, 20, null]);
});

test('a building of several files has the number of its main file, or of the first part that has one', () => {
  const building = file('routes/a/route.tsx', { parts: [{ path: 'routes/a/-list.tsx', sloc: 5 }, { path: 'routes/a/-form.tsx', sloc: 5 }] });
  const parts = [coverage('routes/a/-form.tsx', 40), coverage('routes/a/-list.tsx', 70)];
  assert.equal(scaleOf('measured:coverage', [building], parts).of(building), 70);
  assert.equal(scaleOf('measured:coverage', [building], [...parts, coverage('routes/a/route.tsx', 10)]).of(building), 10);
});

test('a file without the number stands at the lowest height and in the neutral tone', () => {
  const files = [file('a.py'), file('c.py')];
  const scale = scaleOf('measured:coverage', files, measurements);
  assert.equal(heightOf(files[1], scale), 0.18);
  assert.equal(encodedColor(files[1], scale, theme), theme.unmeasured);
  assert.equal(encodedColor(files[0], scale, theme), rampOf(theme)[5]);
});

test('the ramp runs from nothing to the most, by the square root', () => {
  assert.equal(rampPosition(25, 100), 0.5);
  assert.equal(rampPosition(0, 0), 0);
  assert.equal(rampPosition(-4, 100), 0);
  assert.equal(rampPosition(0.25, 0.5), Math.sqrt(0.5));
  const files = [file('a.py', { fan_in: 16 }), file('b.py', { fan_in: 1 }), file('c.py', { fan_in: 0 })];
  const scale = scaleOf('fan_in', files, []);
  assert.deepEqual(files.map((f) => rampOf(theme).indexOf(encodedColor(f, scale, theme))), [5, 1, 0]);
});

test('with no scale a building\'s colour says how it stands with the rules', () => {
  assert.equal(encodedColor(file('a.py', { worst: 'error', exceptions: 1 }), null, theme), theme.critical);
  assert.equal(encodedColor(file('a.py', { worst: 'warning' }), null, theme), theme.warning);
  assert.equal(encodedColor(file('a.py', { exceptions: 1 }), null, theme), theme.excepted);
  assert.equal(encodedColor(file('a.py'), null, theme), theme.clean);
});
