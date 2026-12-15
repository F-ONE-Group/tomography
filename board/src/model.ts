// Small readings of the result document that the scene and the panels share.

import type { BoardSelection, FileRow, MeasuredNumber, PipelineRow } from './types.ts';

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

/** A pipeline's files on the board, with what each is to it: a stage, the runner, or a role its project named. */
export function pipelineFiles(pipeline: PipelineRow): Map<string, string> {
  const files = new Map<string, string>();
  for (const [role, paths] of Object.entries(pipeline.files)) {
    for (const path of paths) files.set(path, role);
  }
  if (pipeline.runner) files.set(pipeline.runner, 'runner');
  for (const stage of pipeline.stages) files.set(stage.file, 'stage');
  return files;
}

/** The pipelines a pin is part of: those it feeds, or those that ask it. */
export function pipelinesOf(pipelines: PipelineRow[], pin: string): PipelineRow[] {
  return pipelines.filter((p) => p.input === pin || p.asks.some((a) => a.pin === pin));
}

export function capitalized(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** What a file is to a pipeline, in words. A file can be several pipelines', so there may be more than one. */
export function pipelineRoles(pipelines: PipelineRow[], path: string): { pipeline: PipelineRow; text: string }[] {
  return pipelines.flatMap((pipeline) => {
    const role = pipelineFiles(pipeline).get(path);
    if (!role) return [];
    const at = pipeline.stages.findIndex((s) => s.file === path);
    const text =
      role === 'stage' && at >= 0 ? `Stage ${at + 1} of ${pipeline.stages.length} in ${pipeline.label}`
      : role === 'runner' && path === pipeline.runner ? `Runs the stages of ${pipeline.label}`
      : `${capitalized(role)} in ${pipeline.label}`;
    return [{ pipeline, text }];
  });
}
