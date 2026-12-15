import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { TOKEN_NAMES, cssColor, cssName, defaultOf, luminance, opaque, parseColor, rampOf, schemeOf, starterTheme, themeCss, themeFrom, withAlpha } from '../src/theme.ts';

test('a colour is read in the forms a browser computes one in', () => {
  assert.deepEqual(parseColor('#2E3440'), { r: 46, g: 52, b: 64, a: 1 });
  assert.deepEqual(parseColor('#abc'), { r: 170, g: 187, b: 204, a: 1 });
  assert.deepEqual(parseColor('#2E344080'), { r: 46, g: 52, b: 64, a: 128 / 255 });
  assert.deepEqual(parseColor('rgb(46, 52, 64)'), { r: 46, g: 52, b: 64, a: 1 });
  assert.deepEqual(parseColor('rgba(216, 222, 233, 0.14)'), { r: 216, g: 222, b: 233, a: 0.14 });
  assert.deepEqual(parseColor('rgb(46 52 64 / 50%)'), { r: 46, g: 52, b: 64, a: 0.5 });
  assert.deepEqual(parseColor('  RGB(255, 0, 0)  '), { r: 255, g: 0, b: 0, a: 1 });
  assert.deepEqual(parseColor('color(srgb 1 0.5 0 / 0.25)'), { r: 255, g: 128, b: 0, a: 0.25 });
});

test('anything else is not a colour', () => {
  for (const text of ['', 'banana', '#12', '#xyzxyz', 'rgb(1, 2)', 'rgb(a, b, c)', 'oklch(0.8 0.15 150)', 'color(display-p3 1 0 0)', 'var(--x)']) assert.equal(parseColor(text), null, text);
});

test('a colour is written as hex, or as rgba when it lets through what is behind it', () => {
  assert.equal(cssColor({ r: 46, g: 52, b: 64, a: 1 }), '#2E3440');
  assert.equal(cssColor({ r: 255, g: 255, b: 255, a: 0.05 }), 'rgba(255, 255, 255, 0.05)');
  assert.equal(withAlpha('#D8DEE9', 0.45), 'rgba(216, 222, 233, 0.45)');
  assert.equal(withAlpha('rgba(255, 255, 255, 0.05)', 0.36), 'rgba(255, 255, 255, 0.018)');
  assert.equal(opaque('rgba(46, 52, 64, 0.5)'), '#2E3440');
});

test('white is light and black is dark', () => {
  assert.equal(luminance('#FFFFFF'), 1);
  assert.equal(luminance('#000000'), 0);
  assert.ok(luminance(defaultOf('board', 'dark')) < 0.4);
  assert.ok(luminance(defaultOf('board', 'light')) > 0.4);
});

test('a token is spelled in CSS with a dash before each capital and each number', () => {
  assert.equal(cssName('surfacePage'), 'surface-page');
  assert.equal(cssName('surface1'), 'surface-1');
  assert.equal(cssName('ramp6'), 'ramp-6');
  assert.equal(cssName('fontMono'), 'font-mono');
  assert.equal(cssName('board'), 'board');
});

test('the theme is dark unless it is light, or follows a system that is', () => {
  assert.equal(schemeOf(null, true), 'dark');
  assert.equal(schemeOf('dark', true), 'dark');
  assert.equal(schemeOf('light', false), 'light');
  assert.equal(schemeOf('auto', true), 'light');
  assert.equal(schemeOf('auto', false), 'dark');
  assert.equal(schemeOf('neon', true), 'dark');
});

test('a theme takes what the page gives and falls back to the built-in value for the rest', () => {
  const given: Record<string, string> = { board: 'rgb(27, 43, 36)', silk: 'banana', district: 'rgba(0, 0, 0, 0.1)', accent: '', font: 'Georgia, serif', fontMono: '  ' };
  const theme = themeFrom((token) => given[token], 'dark');
  assert.equal(theme.board, '#1B2B24');
  assert.equal(theme.silk, defaultOf('silk', 'dark'));
  assert.equal(theme.district, 'rgba(0, 0, 0, 0.1)');
  assert.equal(theme.accent, defaultOf('accent', 'dark'));
  assert.equal(theme.clean, defaultOf('clean', 'dark'));
  assert.equal(theme.font, 'Georgia, serif');
  assert.equal(theme.fontMono, defaultOf('fontMono', 'dark'));
});

test('the fallback is the light value under a light theme', () => {
  const theme = themeFrom(() => null, 'light');
  assert.equal(theme.board, defaultOf('board', 'light'));
  assert.deepEqual(rampOf(theme), ['ramp1', 'ramp2', 'ramp3', 'ramp4', 'ramp5', 'ramp6'].map((t) => defaultOf(t as 'ramp1', 'light')));
});

test('every built-in colour is one the board can read', () => {
  for (const token of TOKEN_NAMES.filter((t) => !t.startsWith('font'))) {
    for (const scheme of ['dark', 'light'] as const) assert.notEqual(parseColor(defaultOf(token, scheme)), null, `${token} ${scheme}`);
  }
});

test('the stylesheet gives every token the page\'s value, or else the built-in one for the theme', () => {
  const css = themeCss();
  assert.match(css, /^:host \{\n  color-scheme: dark;/);
  assert.ok(css.includes('--tb-board: var(--tomography-board, #2E3440);'));
  assert.ok(css.includes(`:host([theme="light"]) {\n  color-scheme: light;`));
  assert.ok(css.includes(`--tb-board: var(--tomography-board, ${defaultOf('board', 'light')});`));
  assert.ok(css.includes('@media (prefers-color-scheme: light) {\n:host([theme="auto"]) {'));
  assert.ok(css.includes('--tb-font: var(--tomography-font, system-ui, -apple-system, "Segoe UI", sans-serif);'));
  assert.equal(css.split('--tb-ramp-3:').length - 1, 3);
});

test('the README lists every token with both its built-in values', () => {
  const readme = readFileSync(new URL('../README.md', import.meta.url), 'utf-8');
  const rows = new Map([...readme.matchAll(/^\| `(--tomography-[a-z0-9-]+)` \|.*\| `(.+)` \| `(.+)` \|$/gm)].map((m) => [m[1], [m[2], m[3]]]));
  for (const token of TOKEN_NAMES) {
    assert.deepEqual(rows.get(`--tomography-${cssName(token)}`), [defaultOf(token, 'dark'), defaultOf(token, 'light')], token);
  }
  assert.equal(rows.size, TOKEN_NAMES.length);
});

test('the starter theme names every property and changes nothing until a line is taken out of its comment', () => {
  const css = starterTheme();
  for (const token of TOKEN_NAMES) assert.ok(css.includes(`--tomography-${cssName(token)}: ${defaultOf(token, 'dark')};`), token);
  const uncommented = css.replace(/\/\*[\s\S]*?\*\//g, '');
  assert.equal(uncommented.replace(/\s+/g, ' ').trim(), 'tomography-board { }');
});
