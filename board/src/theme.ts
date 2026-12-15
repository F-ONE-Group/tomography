// The board's colours and fonts. Each is a CSS custom property, `--tomography-…`, that a page sets on the
// element or above it. This table holds the names and the built-in dark and light values, and is the only
// place a colour is written down: the stylesheet and the scene both read from it.

export type Scheme = 'dark' | 'light';

// [dark, light]. The dark values are the Nord palette. Its frost tones sit close together on purpose, so
// edge states also differ in shape: solid, dashed or arcing over the board.
const COLORS = {
  surfacePage: ['#242933', '#DDE2EB'],
  surface1: ['#2E3440', '#ECEFF4'],
  surface2: ['#3B4252', '#E0E5ED'],
  surface3: ['#434C5E', '#D0D7E2'],
  border: ['rgba(216, 222, 233, 0.14)', 'rgba(46, 52, 64, 0.18)'],
  inkPrimary: ['#ECEFF4', '#2E3440'],
  inkSecondary: ['#D8DEE9', '#3B4252'],
  inkMuted: ['#A3ADBF', '#5A6477'],
  inkInverse: ['#2E3440', '#FFFFFF'],
  accent: ['#88C0D0', '#2A6C8C'],
  accentHover: ['#8FBCBB', '#225A76'],
  clean: ['#8FAE7C', '#5E9150'],
  excepted: ['#B48EAD', '#8E5EA6'],
  warning: ['#EBCB8B', '#C79100'],
  critical: ['#BF616A', '#C2414F'],
  criticalText: ['#E3A5AB', '#A32D3B'],
  pipeline: ['#D08770', '#C8612A'],
  board: ['#2E3440', '#E9EDF3'],
  boardEdge: ['#3B4252', '#BCC4D1'],
  silk: ['#D8DEE9', '#2E3440'],
  frame: ['#9AA5B8', '#6B7689'],
  district: ['rgba(255, 255, 255, 0.05)', 'rgba(46, 52, 64, 0.05)'],
  pad: ['#434C5E', '#D3DAE5'],
  hole: ['#4C566A', '#AEB7C6'],
  used: ['#88C0D0', '#2B8CA3'],
  permitted: ['#81A1C1', '#5E81AC'],
  unobservable: ['#7B88A1', '#7E8798'],
  zone1: ['#88C0D0', '#2B8CA3'],
  zone2: ['#B48EAD', '#8E5EA6'],
  zone3: ['#81A1C1', '#5E81AC'],
  // One hue, from little of a metric to much of it: towards light on a dark board, towards dark on a light one.
  ramp1: ['#4A6488', '#B9CADF'],
  ramp2: ['#5E81AC', '#98B2D2'],
  ramp3: ['#81A1C1', '#7799C4'],
  ramp4: ['#9DB7D1', '#587FB3'],
  ramp5: ['#BBCCDF', '#406699'],
  ramp6: ['#D8DEE9', '#2B4A75'],
  unmeasured: ['#74777D', '#B5B2AB'],
  selection: ['#ECEFF4', '#1F2430'],
} as const satisfies Record<string, readonly [string, string]>;

const FONTS = {
  font: ['system-ui, -apple-system, "Segoe UI", sans-serif', 'system-ui, -apple-system, "Segoe UI", sans-serif'],
  fontMono: ['ui-monospace, "Cascadia Code", Consolas, monospace', 'ui-monospace, "Cascadia Code", Consolas, monospace'],
} as const satisfies Record<string, readonly [string, string]>;

export type ColorToken = keyof typeof COLORS;
export type FontToken = keyof typeof FONTS;
export type Token = ColorToken | FontToken;
export type Theme = Record<Token, string>;

const TOKENS: Record<Token, readonly [string, string]> = { ...COLORS, ...FONTS };
export const TOKEN_NAMES = Object.keys(TOKENS) as Token[];

function isFont(token: Token): token is FontToken {
  return token in FONTS;
}

/** A token as CSS spells it: `surfacePage` is `surface-page`, and `ramp1` is `ramp-1`. */
export function cssName(token: Token): string {
  return token.replace(/[A-Z]|\d+/g, (part) => `-${part.toLowerCase()}`);
}

export function defaultOf(token: Token, scheme: Scheme): string {
  return TOKENS[token][scheme === 'dark' ? 0 : 1];
}

/** The property the stylesheet and the scene read: the page's `--tomography-…` if it set one, and the built-in value if not. */
export function resolvedVar(token: Token): string {
  return `--tb-${cssName(token)}`;
}

export function schemeOf(theme: string | null, prefersLight: boolean): Scheme {
  return theme === 'light' || (theme === 'auto' && prefersLight) ? 'light' : 'dark';
}

/** The rules that give every token its built-in value, for the element's own stylesheet. */
export function themeCss(): string {
  const values = (scheme: Scheme) =>
    [`color-scheme: ${scheme};`, ...TOKEN_NAMES.map((t) => `${resolvedVar(t)}: var(--tomography-${cssName(t)}, ${defaultOf(t, scheme)});`)].join('\n  ');
  return [
    `:host {\n  ${values('dark')}\n}`,
    `:host([theme="light"]) {\n  ${values('light')}\n}`,
    `@media (prefers-color-scheme: light) {\n:host([theme="auto"]) {\n  ${values('light')}\n}\n}`,
  ].join('\n');
}

/**
 * A theme file for a project to start from: every property with its built-in values, each in a comment.
 * Taking a line out of its comment and changing its value changes that colour or font.
 */
export function starterTheme(): string {
  const width = Math.max(...TOKEN_NAMES.map((t) => `--tomography-${cssName(t)}: ${defaultOf(t, 'dark')};`.length));
  const lines = TOKEN_NAMES.map((t) => {
    const dark = `--tomography-${cssName(t)}: ${defaultOf(t, 'dark')};`;
    const light = defaultOf(t, 'light');
    return `  /* ${dark.padEnd(width)} ${light === defaultOf(t, 'dark') ? '' : `light: ${light} `}*/`;
  });
  return [
    '/* The colours and fonts of this project\'s Tomography board.',
    ' *',
    ' * Each line below is one property, with the value the dark theme gives it and, where it differs,',
    ' * the light theme\'s. To change one, take its line out of the comment and give it your value.',
    ' * The state colours carry meaning: clean, excepted, warning, critical and pipeline should stay',
    ' * easy to tell apart. `tomography serve`, `tomography export --html` and the editor read this file.',
    ' */',
    'tomography-board {',
    ...lines,
    '}',
    '',
  ].join('\n');
}

// Colours

export interface Rgba {
  r: number; // red, green and blue from 0 to 255
  g: number;
  b: number;
  a: number; // from 0 to 1
}

function channel(text: string, whole: number): number {
  const value = text.endsWith('%') ? (parseFloat(text) / 100) * whole : parseFloat(text);
  return Math.max(0, Math.min(whole, value));
}

function parseHex(hex: string): Rgba | null {
  if (!/^([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(hex)) return null;
  const full = hex.length < 6 ? [...hex].map((c) => c + c).join('') : hex;
  const at = (i: number) => parseInt(full.slice(i, i + 2), 16);
  return { r: at(0), g: at(2), b: at(4), a: full.length === 8 ? at(6) / 255 : 1 };
}

/**
 * Reads a colour as a browser computes one: `#hex`, `rgb()` and `rgba()` with commas or spaces, and
 * `color(srgb …)`. Null for anything else.
 */
export function parseColor(text: string): Rgba | null {
  const value = text.trim().toLowerCase();
  if (value.startsWith('#')) return parseHex(value.slice(1));
  const call = /^(rgba?|color)\(\s*(.*?)\s*\)$/.exec(value);
  if (!call) return null;
  const srgb = call[1] === 'color';
  const parts = call[2].split(/[\s,/]+/).filter(Boolean);
  if (srgb && parts.shift() !== 'srgb') return null;
  if (parts.length < 3 || parts.length > 4 || parts.some((p) => !/^-?(\d+\.?\d*|\.\d+)(e-?\d+)?%?$/.test(p))) return null;
  const [r, g, b] = parts.slice(0, 3).map((p) => (srgb ? Math.round(channel(p, 1) * 255) : Math.round(channel(p, 255))));
  return { r, g, b, a: parts.length === 4 ? channel(parts[3], 1) : 1 };
}

/** A colour as both a canvas and three.js take it: `#rrggbb`, or `rgba()` when it lets what's behind it through. */
export function cssColor({ r, g, b, a }: Rgba): string {
  if (a < 1) return `rgba(${r}, ${g}, ${b}, ${Math.round(a * 1000) / 1000})`;
  return `#${[r, g, b].map((c) => c.toString(16).padStart(2, '0')).join('')}`.toUpperCase();
}

/** The colour let through that much more: `alpha` multiplies what it has. */
export function withAlpha(color: string, alpha: number): string {
  const parsed = parseColor(color);
  return parsed ? cssColor({ ...parsed, a: parsed.a * alpha }) : color;
}

/** The colour with nothing behind it showing, which is how three.js reads one. */
export function opaque(color: string): string {
  const parsed = parseColor(color);
  return parsed ? cssColor({ ...parsed, a: 1 }) : color;
}

/** How light a colour is, from 0 for black to 1 for white, as WCAG weighs it. */
export function luminance(color: string): number {
  const parsed = parseColor(color);
  if (!parsed) return 0;
  const linear = (c: number) => (c / 255 <= 0.03928 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4);
  return 0.2126 * linear(parsed.r) + 0.7152 * linear(parsed.g) + 0.0722 * linear(parsed.b);
}

/** The theme in force: each token as `value` gives it, and the built-in value wherever that isn't a colour, or is no font at all. */
export function themeFrom(value: (token: Token) => string | null | undefined, scheme: Scheme): Theme {
  const theme = {} as Theme;
  for (const token of TOKEN_NAMES) {
    const given = (value(token) ?? '').trim();
    const parsed = isFont(token) ? null : parseColor(given);
    theme[token] = isFont(token) ? given || defaultOf(token, scheme) : cssColor(parsed ?? parseColor(defaultOf(token, scheme))!);
  }
  return theme;
}

/** The ramp's steps, from little of a metric to much of it. */
export const RAMP: ColorToken[] = ['ramp1', 'ramp2', 'ramp3', 'ramp4', 'ramp5', 'ramp6'];

export function rampOf(theme: Theme): string[] {
  return RAMP.map((token) => theme[token]);
}

export function zonesOf(theme: Theme): string[] {
  return [theme.zone1, theme.zone2, theme.zone3];
}

// Reading the theme off an element. Only this part needs a browser.

/** A colour the browser computed in a form `parseColor` can't read, such as `oklch()`, painted and read back. */
function painted(color: string): string {
  const context = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  if (!context) return '';
  context.fillStyle = color;
  context.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
  return cssColor({ r, g, b, a: a / 255 });
}

/**
 * The theme as the page styled `host`. `probe` is an element inside it that the browser computes each colour
 * on, so a page can write a colour any way CSS allows.
 */
export function readTheme(host: HTMLElement, probe: HTMLElement, scheme: Scheme): Theme {
  const style = getComputedStyle(host);
  return themeFrom((token) => {
    const raw = style.getPropertyValue(resolvedVar(token)).trim();
    if (isFont(token)) return CSS.supports('font-family', raw) ? raw : '';
    if (!CSS.supports('color', raw)) return '';
    probe.style.color = raw;
    const computed = getComputedStyle(probe).color;
    return parseColor(computed) ? computed : painted(computed);
  }, scheme);
}
