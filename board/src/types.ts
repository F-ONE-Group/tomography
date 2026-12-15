// The result document, schema 1: what the engine writes and the board reads. Types only.

export type EdgeState = 'convergence' | 'divergence' | 'absence' | 'unscanned' | 'unmapped';
export type Severity = 'error' | 'warning' | 'info';

/** What a project's own tools keep on the map. The board shows it and never reads meaning into it. */
export type Meta = Record<string, unknown>;

export interface ImportRow {
  source: string;
  target: string;
  line: number;
  type_only: boolean;
  deferred: boolean;
}

export interface BoardEdge {
  source: string;
  target: string;
  state: EdgeState;
  weight: number;
  imports: ImportRow[];
}

export interface Member {
  kind: 'class' | 'function';
  name: string;
  file: string;
  line: number;
  lines: number;
  exported: boolean;
  complexity: number;
  methods?: number;
}

/** One building. The row's numbers already include its parts. */
export interface FileRow {
  path: string;
  lang: string;
  module: string;
  sloc: number;
  lines: number;
  classes: number;
  functions: number;
  complexity: number;
  max_complexity: number;
  fan_in: number;
  fan_out: number;
  violations: number;
  worst: Severity | null;
  exceptions: number;
  parse_error: string | null;
  members: Member[];
  parts: { path: string; sloc: number }[];
}

export interface ModuleRow {
  id: string;
  analyzed: boolean;
  files: number;
  sloc: number;
  classes: number;
  functions: number;
  max_complexity: number;
  afferent: number;
  efferent: number;
  instability: number | null;
  errors: number;
  warnings: number;
  exceptions: number;
}

export interface Violation {
  rule: string;
  severity: Severity;
  message: string;
  module: string;
  file: string | null;
  line: number | null;
  target: string | null;
}

export interface Excepted extends Violation {
  file: string;
  reason: string;
  comment_line: number;
}

export interface Summary {
  files: number;
  sloc: number;
  classes: number;
  functions: number;
  convergences: number;
  divergences: number;
  absences: number;
  unscanned_edges: number;
  unmapped_files: number;
  errors: number;
  warnings: number;
  exceptions: number;
  conformance: number | null;
}

export interface GraphNode {
  id: string;
  kind: string;
  label: string;
  parent: string | null;
  lang?: string;
  analyzed?: boolean;
  folder?: string;
  at?: [number, number];
  size?: [number, number];
  zone?: string;
  entry?: boolean;
  pinned?: boolean; // every file of it is a pin's, so its buildings stand in a row, each over its pin
  meta?: Meta; // on a module
  component?: string;
  pattern?: string;
  text?: string;
  to?: [number, number] | null;
}

export interface LogicalGraph {
  nodes: GraphNode[];
  edges: { source: string; target: string; kind: string }[];
}

/** Where the code meets the outside: a way in is what an outside system calls, a way out is what calls one. */
export interface PinRow {
  id: string;
  label: string;
  way: 'in' | 'out';
  side: 'top' | 'bottom' | 'left' | 'right'; // the side of its zone it is drawn beyond
  file: string | null; // null for a pin on a whole module
  module: string | null; // null when its file is not on the map
  meta: Meta;
}

export interface Stage {
  id: string;
  file: string;
  meta: Meta;
}

/** A pipeline from the map: a chain of stages, each one file. */
export interface PipelineRow {
  id: string;
  label: string;
  input: string | null; // the pin what it processes comes in by
  asks: { pin: string; files: string[] }[]; // the ways out its stages or runner import
  stages: Stage[];
  runner: string | null;
  files: Record<string, string[]>; // the other files it is made of, by a role name its project chose
  missing: string[];
  meta: Meta;
}

export interface MeasuredNumber {
  label: string;
  value: number;
  unit: string;
  bad: boolean; // a count of what went wrong
}

/** One way something was measured, as its project wrote it. */
export interface Measurement {
  of: string; // `kind:id`, with kind one of file, module, pin, pipeline and stage. A file's id is its path.
  title: string;
  measured_at: string;
  numbers: MeasuredNumber[];
  source: string; // the file it was read from
}

export interface ResultDocument {
  schema: number;
  map: string;
  meta: Meta;
  logical: LogicalGraph;
  edges: BoardEdge[];
  modules: ModuleRow[];
  files: FileRow[];
  pins: PinRow[];
  pipelines: PipelineRow[];
  measurements: Measurement[];
  file_imports: [string, string][];
  violations: Violation[];
  exceptions: Excepted[];
  summary: Summary;
}

/** What is selected on a board, or null for nothing. */
export type BoardSelection =
  | { kind: 'file'; path: string }
  | { kind: 'module'; id: string }
  | { kind: 'edge'; source: string; target: string }
  | { kind: 'pipeline'; id: string }
  | { kind: 'pin'; id: string }
  | null;
