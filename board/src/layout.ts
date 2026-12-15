// Turns a result document into positions on the board: districts from the map, buildings
// packed inside them, traces routed between them. No three.js in here.

import { filesOf, isUnplaced, unplacedLabel, unplacedZone } from './model.ts';
import { chamfer, routeAll, type Bounds, type Point, type Rect } from './router.ts';
import type { BoardEdge, FileRow, GraphNode, ModuleRow, PinRow, PipelineRow, ResultDocument } from './types.ts';

// Nameplates sit on the south edge: the camera looks north, so a district's own buildings can't hide its name.
export const NAMEPLATE = 2.6;
export const NOTE_SIZE = 1.4;
const INSET = 0.35;
const GAP = 0.18;
const MIN_SIDE = 0.12;
const MAX_SCALE = 1.7;
export const PIN_TEXT = 1.15;
const PIN_HEIGHT = 2.1;
const PIN_CLEARANCE = 0.9; // between a zone's frame and its pins
const PIN_SPACING = 0.6;

export interface District {
  id: string;
  label: string;
  zone: string;
  node: GraphNode | null; // null for the unplaced parts area, which isn't in the map
  rect: Rect;
  row: ModuleRow | null;
  pipeline: PipelineRow | null; // the pipeline whose district this is: it holds all of its stages, and no other pipeline's
}

export interface Zone {
  label: string;
  rect: Rect;
}

export interface Building {
  file: FileRow;
  x: number;
  y: number;
  side: number;
}

export interface Trace {
  edge: BoardEdge;
  points: Point[];
}

export interface Note {
  text: string;
  at: Point;
  to: Point | null;
}

/** A pin as drawn: a pad beyond its zone's edge, and a lead from its district to the pad. */
export interface PinPad {
  pin: PinRow;
  rect: Rect;
  lead: [Point, Point]; // from the district's edge to the pad's
}

export interface BoardLayout {
  mapName: string;
  zones: Zone[];
  notes: Note[];
  districts: District[];
  buildings: Building[];
  buildingByPath: Map<string, Building>;
  traces: Trace[];
  wires: BoardEdge[]; // deviations: drawn above the board instead of routed on it
  pipelines: PipelineRow[];
  pins: PinPad[];
  bounds: Bounds;
  imports: ImportGraph;
}

export interface ImportGraph {
  out: Map<string, string[]>;
  in: Map<string, string[]>;
  moduleOf: Map<string, string>;
  entries: Set<string>;
  together: Map<string, string[]>; // a file -> every file of its building
}

function importGraph(result: ResultDocument): ImportGraph {
  const graph: ImportGraph = {
    out: new Map(),
    in: new Map(),
    moduleOf: new Map(result.files.flatMap((f) => filesOf(f).map((path) => [path, f.module] as const))),
    entries: new Set(result.logical.nodes.filter((n) => n.entry).map((n) => n.id)),
    together: new Map(result.files.flatMap((f) => filesOf(f).map((path) => [path, filesOf(f)] as const))),
  };
  for (const [source, target] of result.file_imports) {
    graph.out.set(source, [...(graph.out.get(source) ?? []), target]);
    graph.in.set(target, [...(graph.in.get(target) ?? []), source]);
  }
  return graph;
}

/**
 * The imports on a building's path through the code, as `source>target`: what it reaches, and what
 * reaches it. A path stops at an entry district, whose barrel re-exports everything behind it,
 * unless the building is in that district itself.
 */
export function importPath(graph: ImportGraph, start: string): Set<string> {
  const path = new Set<string>();
  const building = graph.together.get(start) ?? [start];
  const home = graph.moduleOf.get(start);
  const walk = (next: Map<string, string[]>, key: (file: string, other: string) => string) => {
    const seen = new Set(building);
    const stack = [...building];
    while (stack.length) {
      const file = stack.pop()!;
      const module = graph.moduleOf.get(file)!;
      if (!building.includes(file) && module !== home && graph.entries.has(module)) continue;
      for (const other of next.get(file) ?? []) {
        path.add(key(file, other));
        if (!seen.has(other)) {
          seen.add(other);
          stack.push(other);
        }
      }
    }
  };
  walk(graph.out, (file, other) => `${file}>${other}`);
  walk(graph.in, (file, other) => `${other}>${file}`);
  return path;
}

function naturalSide(f: FileRow): number {
  return 0.55 + 0.22 * Math.sqrt(f.classes + f.functions);
}

/** Shelf-packs into `w`x`h` at `scale`. Returns null when it doesn't fit. */
function shelfPack(files: FileRow[], w: number, h: number, scale: number): { x: number; y: number; side: number }[] | null {
  const placed: { x: number; y: number; side: number }[] = [];
  let x = 0;
  let y = 0;
  let shelf = 0;
  for (const f of files) {
    const side = Math.max(MIN_SIDE, naturalSide(f) * scale);
    if (x + side > w && x > 0) {
      x = 0;
      y += shelf + GAP * scale;
      shelf = 0;
    }
    if (side > w || y + side > h) return null;
    placed.push({ x: x + side / 2, y: y + side / 2, side });
    x += side + GAP * scale;
    shelf = Math.max(shelf, side);
  }
  return placed;
}

function packDistrict(district: District, files: FileRow[]): Building[] {
  // A pipeline's district reads as its chain: the stages first, in the order they run.
  const stages = new Map((district.pipeline?.stages ?? []).map((s, i) => [s.file, i]));
  const rank = (f: FileRow) => stages.get(f.path) ?? stages.size;
  const sorted = [...files].sort((a, b) => rank(a) - rank(b) || naturalSide(b) - naturalSide(a) || a.path.localeCompare(b.path));
  const w = district.rect.w - 2 * INSET;
  const h = district.rect.h - NAMEPLATE - INSET;
  let placed = shelfPack(sorted, w, h, MAX_SCALE);
  if (!placed) {
    // Shrink only as far as it takes to fit, so that buildings fill their district.
    let low = 0.02;
    let high = MAX_SCALE;
    placed = shelfPack(sorted, w, h, low) ?? [];
    for (let i = 0; i < 12; i++) {
      const mid = (low + high) / 2;
      const attempt = shelfPack(sorted, w, h, mid);
      if (attempt) {
        placed = attempt;
        low = mid;
      } else {
        high = mid;
      }
    }
  }
  // A pinned district is a connector: its buildings in one row, evenly apart, so that each has room for its pin beside it.
  // A pipeline's district stands the same way, so that each stage has room for its sign.
  if ((district.node?.pinned || district.pipeline) && placed.every((p) => p.y === p.side / 2)) {
    const y = district.rect.y + INSET + h / 2;
    return placed.map((p, i) => ({ file: sorted[i], x: district.rect.x + INSET + ((i + 0.5) * w) / placed!.length, y, side: p.side }));
  }
  const usedW = Math.max(0, ...placed.map((p) => p.x + p.side / 2));
  const usedH = Math.max(0, ...placed.map((p) => p.y + p.side / 2));
  const ox = district.rect.x + INSET + (w - usedW) / 2;
  const oy = district.rect.y + INSET + (h - usedH) / 2;
  return placed.map((p, i) => ({ file: sorted[i], x: ox + p.x, y: oy + p.y, side: p.side }));
}

function unionBounds(rects: Rect[]): Bounds {
  return {
    minX: Math.min(...rects.map((r) => r.x)),
    minY: Math.min(...rects.map((r) => r.y)),
    maxX: Math.max(...rects.map((r) => r.x + r.w)),
    maxY: Math.max(...rects.map((r) => r.y + r.h)),
  };
}

/** What a note covers, in whole grid units so that the router can use it as bounds. */
function noteRects(note: Note): Rect[] {
  const halfWidth = Math.ceil(note.text.length * NOTE_SIZE * 0.32);
  const [x, y] = note.at;
  const label = { x: Math.floor(x) - halfWidth, y: Math.floor(y) - 1, w: 2 * halfWidth + 1, h: 3 };
  if (!note.to) return [label];
  const line = { x: Math.floor(Math.min(x, note.to[0])), y: Math.floor(Math.min(y, note.to[1])), w: Math.ceil(Math.abs(x - note.to[0])), h: Math.ceil(Math.abs(y - note.to[1])) };
  return note.text ? [label, line] : [line];
}

/** Puts each pin beyond the edge of its zone, in line with its building, or with its district when it is a whole module's. Pins that would overlap move apart. */
function placePins(result: ResultDocument, districts: District[], zones: Zone[], buildings: Building[]): PinPad[] {
  type Wanted = { pin: PinRow; district: District; frame: Rect; at: Point; along: number; span: number; width: number };
  const groups = new Map<string, Wanted[]>();
  for (const pin of result.pins) {
    const district = districts.find((d) => d.id === pin.module);
    const building = pin.file ? buildings.find((b) => filesOf(b.file).includes(pin.file!)) : undefined;
    if (!district || (pin.file && !building)) continue;
    const at: Point = building ? [building.x, building.y] : [district.rect.x + district.rect.w / 2, district.rect.y + district.rect.h / 2];
    const frame = zones.find((z) => z.label === district.zone)?.rect ?? district.rect;
    const upright = pin.side === 'top' || pin.side === 'bottom';
    const width = Math.max(3.2, pin.label.length * PIN_TEXT * 0.58 + 1.4);
    const key = `${district.zone}/${pin.side}`;
    groups.set(key, [...(groups.get(key) ?? []), { pin, district, frame, at, along: upright ? at[0] : at[1], span: upright ? width : PIN_HEIGHT, width }]);
  }
  const pads: PinPad[] = [];
  for (const group of groups.values()) {
    group.sort((a, b) => a.along - b.along);
    // Pushed apart from the first on, then moved back together by half of what that cost, so the row stays over its buildings.
    const wanted = group.map((g) => g.along);
    group.forEach((g, i) => {
      if (i > 0) g.along = Math.max(g.along, group[i - 1].along + (group[i - 1].span + g.span) / 2 + PIN_SPACING);
    });
    const drift = group.reduce((sum, g, i) => sum + g.along - wanted[i], 0) / group.length;
    for (const g of group) {
      const along = g.along - drift;
      const { frame, district: d, width } = g;
      const side = g.pin.side;
      const rect: Rect =
        side === 'top' ? { x: along - width / 2, y: frame.y - PIN_CLEARANCE - PIN_HEIGHT, w: width, h: PIN_HEIGHT }
        : side === 'bottom' ? { x: along - width / 2, y: frame.y + frame.h + PIN_CLEARANCE, w: width, h: PIN_HEIGHT }
        : side === 'left' ? { x: frame.x - PIN_CLEARANCE - width, y: along - PIN_HEIGHT / 2, w: width, h: PIN_HEIGHT }
        : { x: frame.x + frame.w + PIN_CLEARANCE, y: along - PIN_HEIGHT / 2, w: width, h: PIN_HEIGHT };
      const lead: [Point, Point] =
        side === 'top' ? [[g.at[0], d.rect.y], [along, rect.y + rect.h]]
        : side === 'bottom' ? [[g.at[0], d.rect.y + d.rect.h], [along, rect.y]]
        : side === 'left' ? [[d.rect.x, g.at[1]], [rect.x + rect.w, along]]
        : [[d.rect.x + d.rect.w, g.at[1]], [rect.x, along]];
      pads.push({ pin: g.pin, rect, lead });
    }
  }
  return pads;
}

export function buildLayout(result: ResultDocument): BoardLayout {
  const rows = new Map(result.modules.map((m) => [m.id, m]));
  const districts: District[] = result.logical.nodes.filter((n) => n.kind === 'module').map((node) => ({
    id: node.id,
    label: node.label,
    zone: node.zone ?? '',
    node,
    rect: { x: node.at![0], y: node.at![1], w: node.size![0], h: node.size![1] },
    row: rows.get(node.id) ?? null,
    pipeline: null,
  }));
  const zones: Zone[] = result.logical.nodes.filter((n) => n.kind === 'zone' && n.at).map((n) => ({
    label: n.label,
    rect: { x: n.at![0], y: n.at![1], w: n.size![0], h: n.size![1] },
  }));

  const byModule = new Map<string, FileRow[]>();
  for (const f of result.files) {
    if (!byModule.has(f.module)) byModule.set(f.module, []);
    byModule.get(f.module)!.push(f);
  }

  // Parts that aren't on the map sit off to the side of their zone, like unplaced parts in a CAD tool.
  const placed = unionBounds([...districts.map((d) => d.rect), ...zones.map((z) => z.rect)]);
  const topOf = (id: string) => {
    const rects = districts.filter((d) => d.zone === unplacedZone(id)).map((d) => d.rect);
    return rects.length ? unionBounds(rects).minY : placed.minY;
  };
  let nextY = placed.minY;
  for (const id of [...byModule.keys()].filter(isUnplaced).sort((a, b) => topOf(a) - topOf(b))) {
    const area = byModule.get(id)!.reduce((sum, f) => sum + (naturalSide(f) + GAP) ** 2, 0);
    const side = Math.max(9, Math.ceil(Math.sqrt(area * 1.7)));
    const y = Math.max(topOf(id), nextY);
    const h = side + Math.ceil(NAMEPLATE);
    districts.push({
      id,
      label: unplacedLabel(id),
      zone: '',
      node: null,
      rect: { x: placed.maxX + 5, y, w: side, h },
      row: rows.get(id) ?? null,
      pipeline: null,
    });
    nextY = y + h + 3;
  }

  const moduleOf = new Map(result.files.map((f) => [f.path, f.module]));
  const stageModules = (p: PipelineRow) => new Set(p.stages.map((s) => moduleOf.get(s.file)));
  for (const d of districts) {
    const here = result.pipelines.filter((p) => stageModules(p).has(d.id));
    if (here.length === 1 && stageModules(here[0]).size === 1) d.pipeline = here[0];
  }

  const buildings = districts.flatMap((d) => packDistrict(d, byModule.get(d.id) ?? []));
  const notes: Note[] = result.logical.nodes.filter((n) => n.kind === 'note').map((n) => ({ text: n.text ?? '', at: n.at!, to: n.to ?? null }));
  const pins = placePins(result, districts, zones, buildings);
  const padRects = pins.map((p) => ({ x: Math.floor(p.rect.x), y: Math.floor(p.rect.y), w: Math.ceil(p.rect.w) + 1, h: Math.ceil(p.rect.h) + 1 }));
  const bounds = unionBounds([...districts.map((d) => d.rect), ...zones.map((z) => z.rect), ...notes.flatMap(noteRects), ...padRects]);

  const routed = result.edges.filter((e) => e.state !== 'divergence' && e.state !== 'unmapped');
  const rects = new Map(districts.map((d) => [d.id, d.rect]));
  const routes = routeAll(
    rects,
    routed.map((e) => ({ id: `${e.source}>${e.target}`, from: e.source, to: e.target })),
    bounds,
  );
  const traces = routed.flatMap((edge) => {
    const points = routes.get(`${edge.source}>${edge.target}`);
    return points ? [{ edge, points: chamfer(points) }] : [];
  });

  return {
    mapName: result.map,
    zones,
    notes,
    districts,
    buildings,
    buildingByPath: new Map(buildings.flatMap((b) => filesOf(b.file).map((path) => [path, b] as const))),
    traces,
    wires: result.edges.filter((e) => e.state === 'divergence' || e.state === 'unmapped'),
    pipelines: result.pipelines,
    pins,
    bounds,
    imports: importGraph(result),
  };
}
