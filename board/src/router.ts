// Routes traces between districts along the corridors of the board, PCB style.
//
// Two districts that face each other across a free line get a straight trace: a map
// can be laid out so that its flows don't bend. The rest are found on a coarse lattice,
// with shared corridor segments made cheaper so that traces gather into bundles. A last
// pass spreads each bundle into parallel lanes, using left-edge channel assignment:
// runs on the same corridor line only take different lanes where they actually overlap.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface RouteRequest {
  id: string;
  from: string;
  to: string;
}

export type Point = [number, number];

export interface Bounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

const DIRS: Point[] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
const TURN_COST = 5;
const SHARED_COST = 0.75;
const BUNDLE_LIMIT = 7;
const LANE_SPACING = 0.2;
const MARGIN = 3;

interface Port {
  ring: Point; // lattice node just outside the district
  edge: Point; // where the trace lands on the district's boundary
  outward: number; // index into DIRS
}

function portsOf(r: Rect): Port[] {
  const ports: Port[] = [];
  for (let x = r.x + 1; x < r.x + r.w; x++) {
    ports.push({ ring: [x, r.y - 1], edge: [x, r.y], outward: 3 });
    ports.push({ ring: [x, r.y + r.h + 1], edge: [x, r.y + r.h], outward: 1 });
  }
  for (let y = r.y + 1; y < r.y + r.h; y++) {
    ports.push({ ring: [r.x - 1, y], edge: [r.x, y], outward: 2 });
    ports.push({ ring: [r.x + r.w + 1, y], edge: [r.x + r.w, y], outward: 0 });
  }
  return ports;
}

class MinHeap {
  private items: { key: number; value: number }[] = [];

  get size(): number {
    return this.items.length;
  }

  push(key: number, value: number): void {
    const a = this.items;
    a.push({ key, value });
    let i = a.length - 1;
    while (i > 0) {
      const parent = (i - 1) >> 1;
      if (a[parent].key <= a[i].key) break;
      [a[parent], a[i]] = [a[i], a[parent]];
      i = parent;
    }
  }

  pop(): { key: number; value: number } {
    const a = this.items;
    const top = a[0];
    const last = a.pop()!;
    if (a.length) {
      a[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1;
        const r = l + 1;
        let m = i;
        if (l < a.length && a[l].key < a[m].key) m = l;
        if (r < a.length && a[r].key < a[m].key) m = r;
        if (m === i) break;
        [a[m], a[i]] = [a[i], a[m]];
        i = m;
      }
    }
    return top;
  }
}

class Lattice {
  readonly w: number;
  readonly h: number;
  readonly x0: number;
  readonly y0: number;
  readonly blocked: Uint8Array;
  readonly used: Uint16Array; // per node and axis: traces already running through

  constructor(bounds: Bounds, rects: Iterable<Rect>) {
    this.x0 = bounds.minX - MARGIN;
    this.y0 = bounds.minY - MARGIN;
    this.w = bounds.maxX - bounds.minX + 2 * MARGIN + 1;
    this.h = bounds.maxY - bounds.minY + 2 * MARGIN + 1;
    this.blocked = new Uint8Array(this.w * this.h);
    this.used = new Uint16Array(this.w * this.h * 2);
    for (const r of rects) {
      for (let y = r.y; y <= r.y + r.h; y++) {
        for (let x = r.x; x <= r.x + r.w; x++) {
          if (this.inside(x, y)) this.blocked[this.at(x, y)] = 1;
        }
      }
    }
  }

  inside(x: number, y: number): boolean {
    return x >= this.x0 && y >= this.y0 && x < this.x0 + this.w && y < this.y0 + this.h;
  }

  at(x: number, y: number): number {
    return (y - this.y0) * this.w + (x - this.x0);
  }
}

/** Cheapest lattice path between any port of `from` and any port of `to`. */
function search(lat: Lattice, from: Port[], to: Port[]): { cells: Point[]; start: Port; end: Port } | null {
  const stateCount = lat.w * lat.h * 4;
  const cost = new Float32Array(stateCount).fill(Infinity);
  const prev = new Int32Array(stateCount).fill(-1);
  const startPort = new Map<number, Port>();
  const heap = new MinHeap();
  const goals = new Map<number, Port>();
  for (const port of to) {
    if (lat.inside(...port.ring) && !lat.blocked[lat.at(...port.ring)]) goals.set(lat.at(...port.ring), port);
  }
  for (const port of from) {
    if (!lat.inside(...port.ring) || lat.blocked[lat.at(...port.ring)]) continue;
    const state = lat.at(...port.ring) * 4 + port.outward;
    if (cost[state] > 0) {
      cost[state] = 0;
      startPort.set(state, port);
      heap.push(0, state);
    }
  }

  let best: { state: number; cost: number; port: Port } | null = null;
  while (heap.size) {
    const { key, value: state } = heap.pop();
    if (key > cost[state]) continue;
    if (best && key >= best.cost) break;
    const node = state >> 2;
    const dir = state & 3;
    const goal = goals.get(node);
    if (goal) {
      const landing = key + (dir === (goal.outward + 2) % 4 ? 0 : TURN_COST);
      if (!best || landing < best.cost) best = { state, cost: landing, port: goal };
    }
    const x = (node % lat.w) + lat.x0;
    const y = Math.floor(node / lat.w) + lat.y0;
    for (let d = 0; d < 4; d++) {
      if ((d + 2) % 4 === dir) continue;
      const nx = x + DIRS[d][0];
      const ny = y + DIRS[d][1];
      if (!lat.inside(nx, ny)) continue;
      const next = lat.at(nx, ny);
      if (lat.blocked[next]) continue;
      const axis = d % 2;
      const load = lat.used[node * 2 + axis];
      const step = load > 0 && load < BUNDLE_LIMIT ? SHARED_COST : 1;
      const total = key + step + (d === dir ? 0 : TURN_COST);
      const nextState = next * 4 + d;
      if (total < cost[nextState]) {
        cost[nextState] = total;
        prev[nextState] = state;
        heap.push(total, nextState);
      }
    }
  }
  if (!best) return null;

  const cells: Point[] = [];
  let state = best.state;
  let first = state;
  while (state !== -1) {
    const node = state >> 2;
    cells.push([(node % lat.w) + lat.x0, Math.floor(node / lat.w) + lat.y0]);
    first = state;
    state = prev[state];
  }
  cells.reverse();
  return { cells, start: startPort.get(first)!, end: best.port };
}

interface Straight {
  cells: Point[];
  start: Point;
  end: Point;
}

/** Every free straight line between facing sides of two districts, most central first. */
function straightLines(lat: Lattice, from: Rect, to: Rect): Straight[] {
  const lines: Straight[] = [];
  for (const horizontal of [true, false]) {
    const main = (r: Rect) => (horizontal ? [r.x, r.w] : [r.y, r.h]);
    const cross = (r: Rect) => (horizontal ? [r.y, r.h] : [r.x, r.w]);
    const point = (along: number, across: number): Point => (horizontal ? [along, across] : [across, along]);
    const [a, aLength] = main(from);
    const [b, bLength] = main(to);
    const forward = a + aLength < b;
    if (!forward && b + bLength >= a) continue;
    const first = forward ? a + aLength : a;
    const last = forward ? b : b + bLength;
    const step = forward ? 1 : -1;
    const [p, pLength] = cross(from);
    const [q, qLength] = cross(to);
    const low = Math.max(p, q) + 1;
    const high = Math.min(p + pLength, q + qLength) - 1;
    const middle = (low + high) / 2;
    const found: Straight[] = [];
    for (let across = low; across <= high; across++) {
      const cells: Point[] = [];
      for (let along = first + step; along !== last; along += step) cells.push(point(along, across));
      if (cells.every(([x, y]) => lat.inside(x, y) && !lat.blocked[lat.at(x, y)])) {
        found.push({ cells, start: point(first, across), end: point(last, across) });
      }
    }
    const offCentre = (line: Straight) => Math.abs((horizontal ? line.start[1] : line.start[0]) - middle);
    lines.push(...found.sort((l, m) => offCentre(l) - offCentre(m)));
  }
  return lines;
}

function markUsed(lat: Lattice, cells: Point[]): void {
  for (let i = 1; i < cells.length; i++) {
    const [ax, ay] = cells[i - 1];
    const [bx, by] = cells[i];
    lat.used[lat.at(ax, ay) * 2 + (ax === bx ? 1 : 0)]++;
    lat.used[lat.at(bx, by) * 2 + (ax === bx ? 1 : 0)]++;
  }
}

interface Run {
  route: number;
  horizontal: boolean;
  line: number; // the fixed coordinate
  a: number;
  b: number;
  lane: number;
}

function toRuns(route: number, points: Point[]): Run[] {
  const runs: Run[] = [];
  for (let i = 1; i < points.length; i++) {
    const [ax, ay] = points[i - 1];
    const [bx, by] = points[i];
    if (ax === bx && ay === by) continue;
    const horizontal = ay === by;
    const last = runs[runs.length - 1];
    if (last && last.horizontal === horizontal) {
      last.b = horizontal ? bx : by;
    } else {
      runs.push({ route, horizontal, line: horizontal ? ay : ax, a: horizontal ? ax : ay, b: horizontal ? bx : by, lane: 0 });
    }
  }
  return runs;
}

function assignLanes(runs: Run[]): void {
  const lines = new Map<string, Run[]>();
  for (const run of runs) {
    const key = `${run.horizontal ? 'h' : 'v'}${run.line}`;
    if (!lines.has(key)) lines.set(key, []);
    lines.get(key)!.push(run);
  }
  for (const group of lines.values()) {
    group.sort((p, q) => Math.min(p.a, p.b) - Math.min(q.a, q.b));
    const laneEnds: number[] = [];
    for (const run of group) {
      const low = Math.min(run.a, run.b);
      const high = Math.max(run.a, run.b);
      let lane = laneEnds.findIndex((end) => end < low);
      if (lane === -1) lane = laneEnds.length;
      laneEnds[lane] = high;
      // 0, +1, -1, +2, -2: keeps a bundle centered on its corridor line.
      run.lane = (lane % 2 ? (lane + 1) / 2 : -lane / 2) * LANE_SPACING;
    }
  }
}

/** Replaces each lattice route with its final polyline, with lanes applied. */
function placeOnLanes(runs: Run[]): Point[] {
  const points: Point[] = [];
  const pos = (run: Run) => run.line + run.lane;
  const first = runs[0];
  points.push(first.horizontal ? [first.a, pos(first)] : [pos(first), first.a]);
  for (let i = 1; i < runs.length; i++) {
    const h = runs[i].horizontal ? runs[i] : runs[i - 1];
    const v = runs[i].horizontal ? runs[i - 1] : runs[i];
    points.push([pos(v), pos(h)]);
  }
  const last = runs[runs.length - 1];
  points.push(last.horizontal ? [last.b, pos(last)] : [pos(last), last.b]);
  return points;
}

/**
 * Routes every request. Straight traces go first, the most constrained taking its line before
 * the others can. The rest follow shortest first, so short links get the direct corridors.
 */
export function routeAll(rects: Map<string, Rect>, requests: RouteRequest[], bounds: Bounds): Map<string, Point[]> {
  const lat = new Lattice(bounds, rects.values());
  const center = (r: Rect): Point => [r.x + r.w / 2, r.y + r.h / 2];
  const distance = (q: RouteRequest) => {
    const [ax, ay] = center(rects.get(q.from)!);
    const [bx, by] = center(rects.get(q.to)!);
    return Math.abs(ax - bx) + Math.abs(ay - by);
  };
  const ordered = requests.filter((q) => rects.has(q.from) && rects.has(q.to)).sort((p, q) => distance(p) - distance(q));

  const routes: { id: string; runs: Run[] }[] = [];
  const direct = new Map<string, Point[]>();

  const candidates = ordered.map((request) => ({ request, lines: straightLines(lat, rects.get(request.from)!, rects.get(request.to)!) }));
  const straight = candidates.filter((c) => c.lines.length).sort((p, q) => p.lines.length - q.lines.length);
  for (const { request, lines } of straight) {
    const free = (line: Straight) => line.cells.every(([x, y]) => !lat.used[lat.at(x, y) * 2] && !lat.used[lat.at(x, y) * 2 + 1]);
    const line = lines.find(free) ?? lines[0];
    markUsed(lat, line.cells);
    routes.push({ id: request.id, runs: toRuns(routes.length, [line.start, ...line.cells, line.end]) });
  }

  for (const { request } of candidates.filter((c) => !c.lines.length)) {
    const from = rects.get(request.from)!;
    const to = rects.get(request.to)!;
    const found = search(lat, portsOf(from), portsOf(to));
    if (!found) {
      // Districts packed too tightly to route around: fall back to a straight link.
      direct.set(request.id, [center(from), center(to)]);
      continue;
    }
    const { cells, start, end } = found;
    markUsed(lat, cells);
    routes.push({ id: request.id, runs: toRuns(routes.length, [start.edge, ...cells, end.edge]) });
  }

  assignLanes(routes.flatMap((r) => r.runs));
  const result = new Map<string, Point[]>(direct);
  for (const route of routes) {
    if (route.runs.length) result.set(route.id, placeOnLanes(route.runs));
  }
  return result;
}

/** Cuts each corner at 45 degrees, like a PCB trace. */
export function chamfer(points: Point[], cut = 0.35): Point[] {
  if (points.length < 3) return points;
  const out: Point[] = [points[0]];
  for (let i = 1; i < points.length - 1; i++) {
    const [px, py] = points[i - 1];
    const [x, y] = points[i];
    const [nx, ny] = points[i + 1];
    const inLength = Math.hypot(x - px, y - py);
    const outLength = Math.hypot(nx - x, ny - y);
    const d = Math.min(cut, inLength * 0.45, outLength * 0.45);
    if (d < 1e-3) {
      out.push(points[i]);
      continue;
    }
    out.push([x - ((x - px) / inLength) * d, y - ((y - py) / inLength) * d]);
    out.push([x + ((nx - x) / outLength) * d, y + ((ny - y) / outLength) * d]);
  }
  out.push(points[points.length - 1]);
  return out;
}
