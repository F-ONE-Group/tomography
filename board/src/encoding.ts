// What a building's height and colour stand for: a number the scan counted, or one the project measured.

import { fileNumberLabels, numberByFile } from './measurements.ts';
import { filesOf } from './model.ts';
import { rampOf, type Theme } from './theme.ts';
import type { FileRow, Measurement } from './types.ts';

const MAX_HEIGHT = 5.5;
const MIN_HEIGHT = 0.18;
const MEASURED = 'measured:';

const COUNTED_HEIGHTS = {
  sloc: 'Lines of code',
  complexity: 'Total complexity',
  functions: 'Functions',
} as const;

const COUNTED_COLORS = {
  conformance: 'Conformance',
  max_complexity: 'Worst function complexity',
  fan_in: 'Imported by (fan-in)',
  fan_out: 'Imports (fan-out)',
  sloc: 'Lines of code',
} as const;

/** A number measured of files, by its label. */
export type MeasuredMetric = `measured:${string}`;
export type HeightMetric = keyof typeof COUNTED_HEIGHTS | MeasuredMetric;
export type ColorMetric = keyof typeof COUNTED_COLORS | MeasuredMetric;
type NumberMetric = Exclude<HeightMetric | ColorMetric, 'conformance'>;

export interface Encoding {
  height: HeightMetric;
  color: ColorMetric;
}

export const DEFAULT_ENCODING: Encoding = { height: 'sloc', color: 'conformance' };

function isMeasured(metric: string): metric is MeasuredMetric {
  return metric.startsWith(MEASURED);
}

function measuredMetrics(measurements: Measurement[]): [MeasuredMetric, string][] {
  return fileNumberLabels(measurements).map((label) => [`${MEASURED}${label}`, `${label} (measured)`]);
}

/** The heights on offer, each with its name: what the scan counted, then every number measured of a file. */
export function heightMetrics(measurements: Measurement[]): [HeightMetric, string][] {
  return [...(Object.entries(COUNTED_HEIGHTS) as [HeightMetric, string][]), ...measuredMetrics(measurements)];
}

export function colorMetrics(measurements: Measurement[]): [ColorMetric, string][] {
  return [...(Object.entries(COUNTED_COLORS) as [ColorMetric, string][]), ...measuredMetrics(measurements)];
}

/** The encoding to draw: the one asked for, with the default in place of a number no file has any more. */
export function validEncoding(encoding: Encoding, measurements: Measurement[]): Encoding {
  const offered = (metrics: [string, string][], metric: string) => metrics.some(([value]) => value === metric);
  return {
    height: offered(heightMetrics(measurements), encoding.height) ? encoding.height : DEFAULT_ENCODING.height,
    color: offered(colorMetrics(measurements), encoding.color) ? encoding.color : DEFAULT_ENCODING.color,
  };
}

/** One metric over the buildings of a board. */
export interface Scale {
  name: string;
  measured: boolean;
  max: number;
  unit: string;
  /** A building's value, or null where it is a measured number the building doesn't have. */
  of(file: FileRow): number | null;
}

export function scaleOf(metric: NumberMetric, files: FileRow[], measurements: Measurement[]): Scale {
  const name = [...heightMetrics(measurements), ...colorMetrics(measurements)].find(([value]) => value === metric)?.[1] ?? metric;
  if (!isMeasured(metric)) {
    return { name, measured: false, max: files.reduce((m, f) => Math.max(m, f[metric]), 0), unit: '', of: (file) => file[metric] };
  }
  const numbers = numberByFile(measurements, metric.slice(MEASURED.length));
  // A building of several files has the number of its main file, or of the first part that has one.
  const numberOf = (file: FileRow) => filesOf(file).flatMap((path) => numbers.get(path) ?? [])[0];
  const found = files.flatMap((file) => numberOf(file) ?? []);
  return {
    name,
    measured: true,
    max: found.reduce((m, n) => Math.max(m, n.value), 0),
    unit: found[0]?.unit ?? '',
    of: (file) => numberOf(file)?.value ?? null,
  };
}

/** Where a value sits between nothing and the most. Square root, so that one giant file doesn't flatten the rest. */
export function rampPosition(value: number, max: number): number {
  return Math.sqrt(Math.max(0, value) / (max > 0 ? max : 1));
}

export function heightOf(file: FileRow, scale: Scale): number {
  const value = scale.of(file);
  return value === null ? MIN_HEIGHT : MIN_HEIGHT + MAX_HEIGHT * rampPosition(value, scale.max);
}

function rampColor(ramp: string[], t: number): string {
  const clamped = Math.max(0, Math.min(1, t));
  return ramp[Math.min(ramp.length - 1, Math.round(clamped * (ramp.length - 1)))];
}

/** A building's colour: how it stands with the rules when `scale` is null, and its place on the ramp otherwise. */
export function encodedColor(file: FileRow, scale: Scale | null, theme: Theme): string {
  if (!scale) {
    if (file.worst === 'error') return theme.critical;
    if (file.worst === 'warning') return theme.warning;
    return file.exceptions ? theme.excepted : theme.clean;
  }
  const value = scale.of(file);
  return value === null ? theme.unmeasured : rampColor(rampOf(theme), rampPosition(value, scale.max));
}
