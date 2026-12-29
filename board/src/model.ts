// Small readings of the result document that the scene and the panels share.

import type { BoardSelection, FileRow, MeasuredNumber } from './types.ts';

/** One building's files. */
export function filesOf(file: FileRow): string[] {
  return [file.path, ...file.parts.map((p) => p.path)];
}

const UNMAPPED = '__unmapped__';

export function isUnplaced(id: string): boolean {
  return id === UNMAPPED || id.startsWith(`${UNMAPPED}:`);
}

export function unplacedZone(id: string): string {
  return id.slice(UNMAPPED.length + 1);
}

export function unplacedLabel(id: string): string {
  const zone = unplacedZone(id);
  return zone ? `Unplaced ${zone} parts` : 'Unplaced parts';
}

export function shownNumber(n: MeasuredNumber): string {
  return `${n.value.toLocaleString()}${n.unit}`;
}

export function sameSelection(a: BoardSelection, b: BoardSelection): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
