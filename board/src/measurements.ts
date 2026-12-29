// The numbers a project measured, and which of them the board shows where.

import type { Measurement, MeasuredNumber } from './types.ts';

const KINDS = ['file', 'module', 'pin'] as const;
export type MeasuredKind = (typeof KINDS)[number];

/** What a measurement is of: its `of` is `kind:id`, split on the first colon. Null when it names no kind the board knows. */
export function parseOf(of: string): { kind: MeasuredKind; id: string } | null {
  const colon = of.indexOf(':');
  const kind = KINDS.find((k) => k === of.slice(0, colon));
  const id = of.slice(colon + 1);
  return colon > 0 && kind && id ? { kind, id } : null;
}

/** A measurement in the document's shape, or null when it isn't one. A host app writes these by hand, so what it left out is filled in. */
function wellFormed(raw: Partial<Measurement> | null | undefined): Measurement | null {
  if (typeof raw?.of !== 'string' || !parseOf(raw.of) || !Array.isArray(raw.numbers)) return null;
  const numbers = raw.numbers.filter((n) => typeof n?.label === 'string' && Number.isFinite(n.value));
  return {
    of: raw.of,
    title: String(raw.title ?? ''),
    measured_at: String(raw.measured_at ?? ''),
    numbers: numbers.map((n) => ({ label: n.label, value: n.value, unit: String(n.unit ?? ''), bad: Boolean(n.bad) })),
    source: String(raw.source ?? ''),
  };
}

/** The document's measurements, then the host app's. What isn't a measurement is left out. */
export function mergeMeasurements(document: Measurement[], runtime: Measurement[]): Measurement[] {
  return [...document, ...runtime].flatMap((m) => wellFormed(m) ?? []);
}

/** The measurements of one thing, in the order they were written. A building is asked for by all its files. */
export function measurementsOf(all: Measurement[], kind: MeasuredKind, ...ids: string[]): Measurement[] {
  return all.filter((m) => {
    const of = parseOf(m.of);
    return of?.kind === kind && ids.includes(of.id);
  });
}

/** Newest first, comparing `measured_at` as text. Of two measured at the same time, the later in the list is the newer. */
export function newestFirst(measurements: Measurement[]): Measurement[] {
  return measurements
    .map((m, at) => ({ m, at }))
    .sort((a, b) => (a.m.measured_at < b.m.measured_at ? 1 : a.m.measured_at > b.m.measured_at ? -1 : b.at - a.at))
    .map(({ m }) => m);
}

/** The labels of every number measured of a file, in the order they first appear. */
export function fileNumberLabels(all: Measurement[]): string[] {
  const numbers = all.filter((m) => parseOf(m.of)?.kind === 'file').flatMap((m) => m.numbers);
  return [...new Set(numbers.map((n) => n.label))];
}

/** One number for each file that has it, by path: from the newest measurement of that file with a number of that label. */
export function numberByFile(all: Measurement[], label: string): Map<string, MeasuredNumber> {
  const byFile = new Map<string, MeasuredNumber>();
  for (const m of newestFirst(all).reverse()) {
    const of = parseOf(m.of);
    const number = m.numbers.find((n) => n.label === label);
    if (of?.kind === 'file' && number) byFile.set(of.id, number);
  }
  return byFile;
}
