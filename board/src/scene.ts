// The three.js board: a solder-mask plane with silkscreen, flat traces for what the map
// permits, buildings for files, and bodge wires for what the map doesn't permit.

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { DEFAULT_ENCODING, encodedColor, heightOf, scaleOf, type Encoding } from './encoding.ts';
import { NAMEPLATE, NOTE_SIZE, PIN_TEXT, importPath, type BoardLayout, type Building, type District, type PinPad, type Trace } from './layout.ts';
import { pipelineHeadline, stageNumbers } from './measurements.ts';
import { isUnplaced, pipelineFiles, pipelinesOf, shownNumber } from './model.ts';
import type { Point, Rect } from './router.ts';
import { luminance, opaque, withAlpha, zonesOf, type Theme } from './theme.ts';
import type { BoardEdge, BoardSelection, EdgeState, FileRow, Measurement, PinRow } from './types.ts';

const BOARD_MARGIN = 5;
const MAX_BOARD_PIXELS = 4096 * 4096;
const MAX_FILE_WIRES = 150;
const DRAG_THRESHOLD = 4;
const FLOW_VERTEX = /* glsl */ `
  varying float vAlong;
  uniform float uScale;
  void main() {
    vAlong = uv.x * uScale;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }`;
const FLOW_FRAGMENT = /* glsl */ `
  uniform vec3 uColor;
  uniform float uTime, uPulse, uDash, uOpacity, uDim, uGain, uGlow;
  varying float vAlong;
  void main() {
    if (uDash > 0.5 && fract(vAlong / 0.8) > 0.5) discard;
    float glow = 0.0;
    if (uPulse > 0.0) {
      float f = fract(vAlong / uPulse - uTime * 0.45);
      glow = smoothstep(0.0, 0.1, f) * smoothstep(0.32, 0.1, f);
    }
    gl_FragColor = vec4(uColor * (uGain + glow * uGlow), uOpacity * uDim);
  }`;

export interface Hover {
  kind: 'file' | 'module' | 'edge' | 'pin';
  file?: FileRow;
  pin?: PinRow;
  district?: District;
  edge?: BoardEdge;
}

export interface SceneEvents {
  onHover(hover: Hover | null, clientX: number, clientY: number): void;
  onSelect(selection: BoardSelection): void;
  onOpen(path: string): void;
}

interface FlowObject {
  edge: BoardEdge;
  source?: string;
  target?: string;
  points?: Point[];
  mesh: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
  hit: THREE.Mesh;
}

const STATE_STYLE: Record<EdgeState, { color: 'used' | 'permitted' | 'unobservable' | 'critical'; dash: boolean; pulse: number; gain: number; opacity: number }> = {
  convergence: { color: 'used', dash: false, pulse: 3.2, gain: 1, opacity: 1 },
  absence: { color: 'permitted', dash: true, pulse: 0, gain: 1, opacity: 1 },
  unscanned: { color: 'unobservable', dash: false, pulse: 0, gain: 1, opacity: 1 },
  divergence: { color: 'critical', dash: false, pulse: 1.6, gain: 1, opacity: 1 },
  unmapped: { color: 'critical', dash: false, pulse: 1.8, gain: 0.85, opacity: 0.8 },
};
// A pulse is the trace's colour pushed away from the board's: lighter on a dark board, darker on a light one.
const PULSE_GLOW = { dark: 0.45, light: -0.35 };
const ARROW_LENGTH = 0.9;

/** A flat strip along `points`, ending in an arrowhead if `arrow` is its half width. */
function ribbon(line: Point[], width: number, y: number, arrow = 0): THREE.BufferGeometry {
  const tip = line[line.length - 1];
  const neck = line[line.length - 2];
  const reach = Math.hypot(tip[0] - neck[0], tip[1] - neck[1]) || 1;
  const headX = (tip[0] - neck[0]) / reach;
  const headZ = (tip[1] - neck[1]) / reach;
  const head = arrow ? Math.min(ARROW_LENGTH, reach / 2) : 0;
  const base: Point = [tip[0] - headX * head, tip[1] - headZ * head];
  const points = arrow ? [...line.slice(0, -1), base] : line;
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  let along = 0;
  for (let i = 0; i < points.length; i++) {
    const prev = points[Math.max(0, i - 1)];
    const next = points[Math.min(points.length - 1, i + 1)];
    let dx = next[0] - prev[0];
    let dz = next[1] - prev[1];
    const length = Math.hypot(dx, dz) || 1;
    dx /= length;
    dz /= length;
    if (i > 0) along += Math.hypot(points[i][0] - prev[0], points[i][1] - prev[1]);
    const half = width / 2;
    positions.push(points[i][0] - dz * half, y, points[i][1] + dx * half, points[i][0] + dz * half, y, points[i][1] - dx * half);
    uvs.push(along, 0, along, 1);
    if (i > 0) {
      const a = (i - 1) * 2;
      indices.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }
  }
  if (arrow) {
    const a = positions.length / 3;
    positions.push(base[0] - headZ * arrow, y, base[1] + headX * arrow, base[0] + headZ * arrow, y, base[1] - headX * arrow, tip[0], y, tip[1]);
    uvs.push(0, 0, 0, 1, 0, 0.5); // at the start of the dash pattern, so a dashed trace keeps its head
    indices.push(a, a + 1, a + 2);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setIndex(indices);
  return geometry;
}

export class BoardScene {
  private renderer: THREE.WebGLRenderer;
  private composer: EffectComposer;
  private scene = new THREE.Scene();
  private camera = new THREE.PerspectiveCamera(38, 1, 0.5, 900);
  private controls: OrbitControls;
  private root = new THREE.Group();
  private sun: THREE.DirectionalLight;
  private time = { value: 0 };
  private lastFrame = performance.now();
  private raycaster = new THREE.Raycaster();
  private pointer = new THREE.Vector2();
  private pointerDirty = false;
  private lastClient = { x: 0, y: 0 };
  private downAt: { x: number; y: number } | null = null;

  private layout: BoardLayout | null = null;
  private encoding: Encoding = DEFAULT_ENCODING;
  private measurements: Measurement[] = [];
  private selection: BoardSelection = null;
  private offset = new THREE.Vector2();
  private boardTexture: THREE.CanvasTexture | null = null;
  private boardCanvas = document.createElement('canvas');

  private buildings: THREE.InstancedMesh | null = null;
  private heights = new Float32Array(0);
  private beaconsError: THREE.InstancedMesh | null = null;
  private traces: FlowObject[] = [];
  private wires: FlowObject[] = [];
  private wireGroup = new THREE.Group();
  private pipelineGroup = new THREE.Group();
  private pipelineBoxes = new THREE.Group();
  private pads: THREE.InstancedMesh | null = null;
  private districtHits = new Map<THREE.Object3D, District>();
  private pinHits = new Map<THREE.Object3D, PinPad>();
  private outlineMaterial: THREE.LineBasicMaterial;
  private selectionBox: THREE.LineSegments;
  private selectionRect: THREE.LineLoop;
  private resizes: ResizeObserver;
  private listening = new AbortController();

  private tool: 'select' | 'hand' = 'select';
  private spaceHeld = false;
  private flight: { fromPos: THREE.Vector3; fromTarget: THREE.Vector3; toPos: THREE.Vector3; toTarget: THREE.Vector3; t: number } | null = null;
  private framedKey = '';
  // The view the camera is still in, so that it can fit the board again when the canvas changes size. Moving the camera clears it.
  private framedPreset: 'iso' | 'top' | null = null;

  /** Throws when the browser has no WebGL to give. */
  constructor(private canvas: HTMLCanvasElement, private theme: Theme, private events: SceneEvents) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.scene.background = new THREE.Color(opaque(theme.surfacePage));

    const target = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, samples: 4 });
    this.composer = new EffectComposer(this.renderer, target);
    this.composer.addPass(new RenderPass(this.scene, this.camera));
    this.composer.addPass(new OutputPass());

    // The lights are the same whatever the theme: it colours what they fall on.
    this.scene.add(new THREE.HemisphereLight('#D8DEE9', '#2E3440', 1.1));
    this.sun = new THREE.DirectionalLight('#ECEFF4', 1.6);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(2048, 2048);
    this.sun.shadow.bias = -0.0005;
    this.scene.add(this.sun, this.sun.target, this.root);

    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.maxPolarAngle = Math.PI * 0.48;
    this.controls.screenSpacePanning = false;
    this.controls.minDistance = 3;
    this.syncControls();

    this.outlineMaterial = new THREE.LineBasicMaterial({ color: opaque(theme.selection) });
    const box = new THREE.BoxGeometry(1, 1, 1);
    box.translate(0, 0.5, 0);
    this.selectionBox = new THREE.LineSegments(new THREE.EdgesGeometry(box), this.outlineMaterial);
    box.dispose();
    this.selectionBox.visible = false;
    this.selectionRect = new THREE.LineLoop(new THREE.BufferGeometry(), this.outlineMaterial);
    this.selectionRect.visible = false;
    this.scene.add(this.selectionBox, this.selectionRect, this.pipelineBoxes);

    const signal = this.listening.signal;
    canvas.addEventListener('pointermove', this.handlePointerMove, { signal });
    canvas.addEventListener('pointerdown', this.handlePointerDown, { signal });
    canvas.addEventListener('pointerup', this.handlePointerUp, { signal });
    canvas.addEventListener('dblclick', this.handleDoubleClick, { signal });
    this.controls.addEventListener('start', () => { this.framedPreset = null; });
    canvas.addEventListener('pointerleave', () => this.events.onHover(null, 0, 0), { signal });
    // Capturing, so that it runs instead of the zoom OrbitControls binds to the wheel.
    canvas.addEventListener('wheel', this.handleWheel, { capture: true, passive: false, signal });
    this.resizes = new ResizeObserver(() => this.resize());
    this.resizes.observe(canvas.parentElement!);
    this.resize();
    this.renderer.setAnimationLoop(this.tick);
  }

  // Public API

  /** Stops drawing and gives back everything the scene holds: the WebGL context, its listeners and its observer. The canvas can't be drawn on again. */
  dispose(): void {
    this.renderer.setAnimationLoop(null);
    this.listening.abort();
    this.resizes.disconnect();
    this.controls.dispose();
    this.clearRoot();
    this.pipelineBoxes.clear();
    this.boardTexture?.dispose();
    this.selectionBox.geometry.dispose();
    this.selectionRect.geometry.dispose();
    this.outlineMaterial.dispose();
    for (const pass of this.composer.passes) pass.dispose();
    this.composer.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }

  /** Draws a layout, or clears the board when there is none. */
  setLayout(layout: BoardLayout | null, encoding: Encoding, measurements: Measurement[]): void {
    this.layout = layout;
    this.encoding = encoding;
    this.measurements = measurements;
    if (!layout) {
      this.clearRoot();
      this.applySelection();
      this.framedKey = '';
      return;
    }
    const b = layout.bounds;
    this.offset.set((b.minX + b.maxX) / 2, (b.minY + b.maxY) / 2);
    this.rebuild();
    // Only reframe when the board's extent changes, so a rescan doesn't yank the camera.
    const key = `${b.minX},${b.minY},${b.maxX},${b.maxY}`;
    if (key !== this.framedKey) {
      this.framedKey = key;
      this.frame('iso', false);
    }
  }

  setEncoding(encoding: Encoding): void {
    this.encoding = encoding;
    this.applyEncoding();
  }

  /** The numbers changed and the layout did not: the nameplates, the stage signs and whatever is encoded are drawn again. */
  setMeasurements(measurements: Measurement[], encoding: Encoding): void {
    this.measurements = measurements;
    this.encoding = encoding;
    this.drawBoard();
    this.applyEncoding();
  }

  setTheme(theme: Theme): void {
    this.theme = theme;
    this.scene.background = new THREE.Color(opaque(theme.surfacePage));
    this.outlineMaterial.color.set(opaque(theme.selection));
    this.rebuild();
  }

  setSelection(selection: BoardSelection): void {
    this.selection = selection;
    this.applySelection();
  }

  setTool(tool: 'select' | 'hand'): void {
    this.tool = tool;
    this.syncControls();
  }

  setSpaceHeld(held: boolean): void {
    this.spaceHeld = held;
    this.syncControls();
  }

  private get panning(): boolean {
    return this.tool === 'hand' || this.spaceHeld;
  }

  private syncControls(): void {
    this.controls.mouseButtons = { LEFT: this.panning ? THREE.MOUSE.PAN : null, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.ROTATE };
    this.canvas.style.cursor = this.panning ? 'grab' : '';
  }

  private fitDistance(): number {
    const b = this.layout!.bounds;
    const w = b.maxX - b.minX + 2 * BOARD_MARGIN;
    const h = b.maxY - b.minY + 2 * BOARD_MARGIN;
    const aspect = Math.max(0.5, this.camera.aspect);
    return (Math.max(h, w / aspect) / 2) / Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2));
  }

  frame(preset: 'iso' | 'top', animate = true): void {
    if (!this.layout) return;
    const fit = this.fitDistance();
    const target = new THREE.Vector3(0, 0, 0);
    const position = preset === 'top'
      ? new THREE.Vector3(0, fit * 1.14, 0.01)
      : new THREE.Vector3(0, fit * 0.92, fit * 0.52);
    this.flyTo(position, target, animate);
    this.controls.maxDistance = fit * 2.5;
    this.framedPreset = preset;
  }

  /** Shows the whole board from wherever the camera is looking. */
  fit(): void {
    if (!this.layout) return;
    const direction = this.camera.position.clone().sub(this.controls.target).normalize();
    this.flyTo(direction.multiplyScalar(this.fitDistance() * 1.1), new THREE.Vector3(0, 0, 0), true);
  }

  /** Below 1 zooms in. Keeps the point in the middle of the view where it is. */
  zoomBy(factor: number): void {
    this.flight = null;
    this.framedPreset = null;
    this.zoomAbout(this.controls.target.clone(), factor);
  }

  private zoomAbout(point: THREE.Vector3, factor: number): void {
    const distance = this.camera.position.distanceTo(this.controls.target);
    const clamped = THREE.MathUtils.clamp(distance * factor, this.controls.minDistance, this.controls.maxDistance) / distance;
    this.camera.position.sub(point).multiplyScalar(clamped).add(point);
    this.controls.target.sub(point).multiplyScalar(clamped).add(point);
  }

  private panBy(dx: number, dy: number): void {
    const unitsPerPixel = (2 * this.camera.position.distanceTo(this.controls.target) * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2))) / (this.canvas.clientHeight || 1);
    const right = new THREE.Vector3().setFromMatrixColumn(this.camera.matrix, 0).setY(0).normalize();
    const forward = this.camera.getWorldDirection(new THREE.Vector3()).setY(0).normalize();
    const move = right.multiplyScalar(dx * unitsPerPixel).addScaledVector(forward, -dy * unitsPerPixel);
    this.camera.position.add(move);
    this.controls.target.add(move);
  }

  focusFile(path: string): void {
    const building = this.layout?.buildingByPath.get(path);
    if (!building) return;
    const world = this.toWorld(building.x, building.y);
    this.focusAt(world.x, world.y, 13);
  }

  focusModule(id: string): void {
    const district = this.layout?.districts.find((d) => d.id === id);
    if (!district) return;
    const r = district.rect;
    const world = this.toWorld(r.x + r.w / 2, r.y + r.h / 2);
    this.focusAt(world.x, world.y, Math.max(r.w, r.h) * 1.9 + 6);
  }

  focusPin(id: string): void {
    const pad = this.layout?.pins.find((p) => p.pin.id === id);
    if (!pad) return;
    const world = this.toWorld(pad.rect.x + pad.rect.w / 2, pad.rect.y + pad.rect.h / 2);
    this.focusAt(world.x, world.y, 80);
  }

  focusPipeline(id: string): void {
    const pipeline = this.layout?.pipelines.find((p) => p.id === id);
    const stages = (pipeline?.stages ?? []).flatMap((s) => this.layout!.buildingByPath.get(s.file) ?? []).map((b) => this.toWorld(b.x, b.y));
    if (!pipeline || !stages.length) return;
    // With the pins at its ends, so the whole path is in view.
    const ends = [pipeline.input, ...pipeline.asks.map((a) => a.pin)];
    const pads = this.layout!.pins.filter((p) => ends.includes(p.pin.id)).map((p) => this.toWorld(p.rect.x + p.rect.w / 2, p.rect.y + p.rect.h / 2));
    const box = new THREE.Box2().setFromPoints([...stages, ...pads]);
    const center = box.getCenter(new THREE.Vector2());
    const size = box.getSize(new THREE.Vector2());
    this.focusAt(center.x, center.y, Math.max(size.x, size.y) * 1.75 + 16);
  }

  focusEdge(source: string, target: string): void {
    const a = this.layout?.districts.find((d) => d.id === source);
    const b = this.layout?.districts.find((d) => d.id === target);
    if (!a || !b) return;
    const ca = this.toWorld(a.rect.x + a.rect.w / 2, a.rect.y + a.rect.h / 2);
    const cb = this.toWorld(b.rect.x + b.rect.w / 2, b.rect.y + b.rect.h / 2);
    this.focusAt((ca.x + cb.x) / 2, (ca.y + cb.y) / 2, Math.hypot(ca.x - cb.x, ca.y - cb.y) * 1.25 + 12);
  }

  /** What is drawn, counted. Lets a browser test check that the render loop has real geometry. */
  stats() {
    return {
      buildings: this.buildings?.count ?? 0,
      traces: this.traces.length,
      wires: this.wires.length,
      calls: this.renderer.info.render.calls,
    };
  }

  // Coordinates

  private toWorld(x: number, y: number): THREE.Vector2 {
    return new THREE.Vector2(x - this.offset.x, y - this.offset.y);
  }

  private toWorldPoints(points: Point[]): Point[] {
    return points.map(([x, y]) => [x - this.offset.x, y - this.offset.y]);
  }

  // Building the scene

  private disposeGroup(group: THREE.Object3D): void {
    group.traverse((object) => {
      if (object instanceof THREE.InstancedMesh) object.dispose();
      const mesh = object as THREE.Mesh<THREE.BufferGeometry, (THREE.Material & { map?: THREE.Texture | null }) | THREE.Material[]>;
      mesh.geometry?.dispose();
      for (const material of [mesh.material ?? []].flat()) {
        if ('map' in material && material.map !== this.boardTexture) material.map?.dispose();
        material.dispose();
      }
    });
    group.clear();
  }

  private clearRoot(): void {
    this.disposeGroup(this.root);
    this.wireGroup = new THREE.Group();
    this.pipelineGroup = new THREE.Group();
    this.traces = [];
    this.wires = [];
    this.districtHits.clear();
    this.pinHits.clear();
    this.buildings = null;
    this.beaconsError = null;
    this.pads = null;
  }

  private rebuild(): void {
    if (!this.layout) return;
    this.clearRoot();
    this.buildBoard();
    this.buildDistricts();
    this.buildTraces();
    this.buildBuildings();
    this.root.add(this.wireGroup, this.pipelineGroup);
    this.applyEncoding();
    this.applySelection();
    const b = this.layout.bounds;
    const reach = Math.max(b.maxX - b.minX, b.maxY - b.minY) * 0.75 + BOARD_MARGIN;
    this.sun.position.set(-reach * 0.5, reach * 0.9, reach * 0.35);
    const shadow = this.sun.shadow.camera;
    shadow.left = shadow.bottom = -reach;
    shadow.right = shadow.top = reach;
    shadow.far = reach * 3;
    shadow.updateProjectionMatrix();
  }

  private boardSize() {
    const b = this.layout!.bounds;
    return { w: b.maxX - b.minX + 2 * BOARD_MARGIN, h: b.maxY - b.minY + 2 * BOARD_MARGIN };
  }

  private buildBoard(): void {
    const { w, h } = this.boardSize();
    this.boardTexture?.dispose();
    this.boardTexture = new THREE.CanvasTexture(this.boardCanvas);
    this.boardTexture.colorSpace = THREE.SRGBColorSpace;
    this.boardTexture.anisotropy = this.renderer.capabilities.getMaxAnisotropy();
    this.drawBoard();

    const board = new THREE.Mesh(
      new THREE.PlaneGeometry(w, h).rotateX(-Math.PI / 2),
      // Self-lit, so silkscreen stays legible wherever the shadows fall.
      new THREE.MeshStandardMaterial({ map: this.boardTexture, emissive: '#ffffff', emissiveMap: this.boardTexture, emissiveIntensity: 0.35, roughness: 0.9, metalness: 0 }),
    );
    board.receiveShadow = true;
    this.root.add(board);

    const edge = new THREE.Mesh(
      new THREE.BoxGeometry(w, 0.3, h),
      new THREE.MeshStandardMaterial({ color: opaque(this.theme.boardEdge), roughness: 0.8 }),
    );
    edge.position.y = -0.16;
    this.root.add(edge);
  }

  private drawBoard(): void {
    if (!this.layout || !this.boardTexture) return;
    const { w, h } = this.boardSize();
    const b = this.layout.bounds;
    // A fixed pixel budget, so that a long thin board stays as sharp as a square one.
    const ppu = Math.min(64, Math.sqrt(MAX_BOARD_PIXELS / (w * h)), this.renderer.capabilities.maxTextureSize / Math.max(w, h));
    const canvas = this.boardCanvas;
    canvas.width = Math.round(w * ppu);
    canvas.height = Math.round(h * ppu);
    const ctx = canvas.getContext('2d')!;
    const X = (x: number) => (x - b.minX + BOARD_MARGIN) * ppu;
    const Y = (y: number) => (y - b.minY + BOARD_MARGIN) * ppu;
    const theme = this.theme;
    const silk = (alpha: number) => withAlpha(theme.silk, alpha);
    const font = (units: number, weight = 400, family = theme.font) => `${weight} ${units * ppu}px ${family}`;

    ctx.fillStyle = opaque(theme.board);
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    // Prototyping-board via field.
    ctx.fillStyle = silk(0.05);
    for (let gy = Math.floor(b.minY - BOARD_MARGIN); gy <= b.maxY + BOARD_MARGIN; gy += 1) {
      for (let gx = Math.floor(b.minX - BOARD_MARGIN); gx <= b.maxX + BOARD_MARGIN; gx += 1) {
        ctx.beginPath();
        ctx.arc(X(gx), Y(gy), 0.035 * ppu, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    // Mounting holes.
    for (const [cx, cy] of [[1.6, 1.6], [w - 1.6, 1.6], [1.6, h - 1.6], [w - 1.6, h - 1.6]]) {
      ctx.beginPath();
      ctx.arc(cx * ppu, cy * ppu, 0.62 * ppu, 0, Math.PI * 2);
      ctx.fillStyle = theme.hole;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(cx * ppu, cy * ppu, 0.36 * ppu, 0, Math.PI * 2);
      ctx.fillStyle = opaque(theme.surfacePage);
      ctx.fill();
    }

    // Zones: one hue each, in the map's order, so each side of the board reads as a block.
    const zoneColors = zonesOf(theme);
    this.layout.zones.forEach((zone, i) => {
      const r = zone.rect;
      ctx.strokeStyle = ctx.fillStyle = zoneColors[i % zoneColors.length];
      ctx.globalAlpha = 0.08;
      ctx.fillRect(X(r.x), Y(r.y), r.w * ppu, r.h * ppu);
      ctx.globalAlpha = 0.9;
      ctx.lineWidth = 0.18 * ppu;
      ctx.strokeRect(X(r.x), Y(r.y), r.w * ppu, r.h * ppu);
      ctx.globalAlpha = 1;
      ctx.font = font(1.9, 700);
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.letterSpacing = `${0.32 * ppu}px`;
      ctx.fillText(zone.label.toUpperCase(), X(r.x + r.w / 2), Y(r.y + 2));
      ctx.letterSpacing = '0px';
    });

    // Notes.
    for (const note of this.layout.notes) {
      const [x, y] = note.at;
      if (note.to) {
        ctx.strokeStyle = silk(0.45);
        ctx.lineWidth = 0.07 * ppu;
        ctx.setLineDash([0.6 * ppu, 0.4 * ppu]);
        ctx.beginPath();
        ctx.moveTo(X(x), Y(y));
        ctx.lineTo(X(note.to[0]), Y(note.to[1]));
        ctx.stroke();
        ctx.setLineDash([]);
      }
      if (!note.text) continue;
      ctx.font = font(NOTE_SIZE, 600);
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      const width = ctx.measureText(note.text).width;
      ctx.fillStyle = opaque(theme.board);
      ctx.fillRect(X(x) - width / 2 - 0.2 * ppu, Y(y) - NOTE_SIZE * 0.7 * ppu, width + 0.4 * ppu, NOTE_SIZE * 1.4 * ppu);
      ctx.fillStyle = silk(0.78);
      ctx.fillText(note.text, X(x), Y(y));
    }

    // Districts.
    for (const d of this.layout.districts) {
      const r = d.rect;
      const unplaced = isUnplaced(d.id);
      const dark = d.node !== null && d.node.analyzed === false;
      ctx.fillStyle = dark ? withAlpha(theme.district, 0.36) : theme.district;
      ctx.fillRect(X(r.x), Y(r.y), r.w * ppu, r.h * ppu);

      if (dark) {
        // Hatching says there's nothing to read here, not that it's empty.
        ctx.save();
        ctx.beginPath();
        ctx.rect(X(r.x), Y(r.y), r.w * ppu, (r.h - NAMEPLATE) * ppu);
        ctx.clip();
        ctx.strokeStyle = silk(0.09);
        ctx.lineWidth = 0.04 * ppu;
        for (let k = -r.h; k < r.w + r.h; k += 0.55) {
          ctx.beginPath();
          ctx.moveTo(X(r.x + k), Y(r.y + r.h));
          ctx.lineTo(X(r.x + k + r.h), Y(r.y));
          ctx.stroke();
        }
        ctx.restore();
      }

      ctx.strokeStyle = unplaced ? theme.critical : dark ? withAlpha(theme.frame, 0.5) : theme.frame;
      ctx.lineWidth = 0.07 * ppu;
      if (unplaced) ctx.setLineDash([0.4 * ppu, 0.26 * ppu]);
      ctx.strokeRect(X(r.x), Y(r.y), r.w * ppu, r.h * ppu);
      ctx.setLineDash([]);

      // Pin 1 notch, as on an IC package.
      ctx.beginPath();
      ctx.moveTo(X(r.x), Y(r.y));
      ctx.lineTo(X(r.x + 0.5), Y(r.y));
      ctx.lineTo(X(r.x), Y(r.y + 0.5));
      ctx.closePath();
      ctx.fillStyle = ctx.strokeStyle as string;
      ctx.fill();

      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
      ctx.fillStyle = dark ? silk(0.72) : theme.silk;
      ctx.font = font(1.3, 650);
      ctx.fillText(d.label, X(r.x + 0.6), Y(r.y + r.h - 1.15), (r.w - 1) * ppu);
      ctx.font = font(0.58, 400, theme.fontMono);
      ctx.fillStyle = silk(0.75);
      ctx.fillText(this.subtitle(d), X(r.x + 0.6), Y(r.y + r.h - 0.4), (r.w - 1) * ppu);
      if (d.pipeline) {
        // A pipeline's district says how it does beside its name: its numbers are what it is on the board for.
        ctx.textAlign = 'right';
        ctx.font = font(1, 500);
        let right = X(r.x + r.w - 0.6);
        for (const n of pipelineHeadline(this.measurements, d.pipeline.id).reverse()) {
          const said = `${shownNumber(n)} ${n.label}`;
          ctx.fillStyle = n.bad && n.value ? theme.criticalText : theme.silk;
          ctx.fillText(said, right, Y(r.y + r.h - 1.15));
          right -= ctx.measureText(said).width + 0.9 * ppu;
        }
      }
    }

    // Pins: a pad beyond the zone's edge, and a lead between it and its district, with a head that says which way it goes.
    for (const pad of this.layout.pins) {
      const r = pad.rect;
      const [inner, outer] = pad.lead;
      const [tail, tip] = pad.pin.way === 'in' ? [outer, inner] : [inner, outer];
      const reach = Math.hypot(tip[0] - tail[0], tip[1] - tail[1]) || 1;
      const ux = (tip[0] - tail[0]) / reach;
      const uy = (tip[1] - tail[1]) / reach;
      const color = pipelinesOf(this.layout.pipelines, pad.pin.id).length ? theme.pipeline : theme.frame;
      ctx.strokeStyle = ctx.fillStyle = color;
      ctx.lineWidth = 0.1 * ppu;
      ctx.beginPath();
      ctx.moveTo(X(tail[0]), Y(tail[1]));
      ctx.lineTo(X(tip[0] - ux * 0.4), Y(tip[1] - uy * 0.4));
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(X(tip[0]), Y(tip[1]));
      ctx.lineTo(X(tip[0] - ux * 0.6 - uy * 0.3), Y(tip[1] - uy * 0.6 + ux * 0.3));
      ctx.lineTo(X(tip[0] - ux * 0.6 + uy * 0.3), Y(tip[1] - uy * 0.6 - ux * 0.3));
      ctx.closePath();
      ctx.fill();

      ctx.fillStyle = theme.pad;
      ctx.beginPath();
      ctx.roundRect(X(r.x), Y(r.y), r.w * ppu, r.h * ppu, 0.3 * ppu);
      ctx.fill();
      ctx.stroke();
      ctx.font = font(PIN_TEXT, 600);
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillStyle = theme.silk;
      ctx.fillText(pad.pin.label, X(r.x + r.w / 2), Y(r.y + r.h / 2), (r.w - 0.6) * ppu);
    }

    // Title block.
    ctx.textAlign = 'right';
    ctx.textBaseline = 'alphabetic';
    ctx.fillStyle = silk(0.62);
    ctx.font = font(0.5, 400, theme.fontMono);
    ctx.fillText(`${this.layout.mapName}  /  TOMOGRAPHY REV A`, canvas.width - 3 * ppu, canvas.height - 1.2 * ppu);

    this.boardTexture.needsUpdate = true;
    this.boardTexture.dispose(); // canvas size may have changed; forces a fresh upload
  }

  private subtitle(d: District): string {
    if (isUnplaced(d.id)) return `${d.row?.files ?? 0} files not on the map`;
    if (d.node?.analyzed === false) return `${d.node.lang}: not scanned`;
    const row = d.row;
    if (!row) return '';
    const parts = [`${row.files} files`, `${row.sloc.toLocaleString()} loc`];
    if (row.errors) parts.push(`${row.errors} err`);
    if (row.warnings) parts.push(`${row.warnings} warn`);
    return parts.join(' / ');
  }

  private buildDistricts(): void {
    for (const d of this.layout!.districts) {
      const { x, y } = this.toWorld(d.rect.x + d.rect.w / 2, d.rect.y + d.rect.h / 2);
      const hit = new THREE.Mesh(
        new THREE.PlaneGeometry(d.rect.w, d.rect.h).rotateX(-Math.PI / 2),
        new THREE.MeshBasicMaterial({ visible: false }),
      );
      hit.position.set(x, 0.02, y);
      this.root.add(hit);
      this.districtHits.set(hit, d);
    }
    for (const pad of this.layout!.pins) {
      const { x, y } = this.toWorld(pad.rect.x + pad.rect.w / 2, pad.rect.y + pad.rect.h / 2);
      const hit = new THREE.Mesh(
        new THREE.PlaneGeometry(pad.rect.w, pad.rect.h).rotateX(-Math.PI / 2),
        new THREE.MeshBasicMaterial({ visible: false }),
      );
      hit.position.set(x, 0.02, y);
      this.root.add(hit);
      this.pinHits.set(hit, pad);
    }
  }

  private buildTraces(): void {
    for (const trace of this.layout!.traces) this.traces.push(this.makeTrace(trace));
    const starts = this.layout!.traces.map((t) => t.points[0]);
    const pad = new THREE.CylinderGeometry(0.2, 0.2, 0.05, 16);
    this.pads = new THREE.InstancedMesh(pad, new THREE.MeshStandardMaterial({ color: opaque(this.theme.permitted), roughness: 0.7 }), starts.length);
    const m = new THREE.Matrix4();
    starts.forEach((p, i) => {
      const w = this.toWorld(p[0], p[1]);
      m.makeTranslation(w.x, 0.03, w.y);
      this.pads!.setMatrixAt(i, m);
    });
    this.root.add(this.pads);
  }

  private makeTrace(trace: Trace): FlowObject {
    const points = this.toWorldPoints(trace.points);
    const { state, weight } = trace.edge;
    const width = state === 'convergence' ? Math.min(0.5, 0.24 + 0.05 * Math.log2(1 + weight)) : 0.2;
    const mesh = new THREE.Mesh(ribbon(points, width, 0.03, Math.max(0.42, width)), this.flowMaterial(state, 1));
    mesh.renderOrder = 1;
    const hit = new THREE.Mesh(ribbon(points, 0.8, 0.03), new THREE.MeshBasicMaterial({ visible: false, side: THREE.DoubleSide }));
    this.root.add(mesh, hit);
    return { edge: trace.edge, points, mesh, hit };
  }

  private flowMaterial(state: EdgeState, scale: number): THREE.ShaderMaterial {
    const style = STATE_STYLE[state];
    return new THREE.ShaderMaterial({
      vertexShader: FLOW_VERTEX,
      fragmentShader: FLOW_FRAGMENT,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms: {
        uColor: { value: new THREE.Color(opaque(this.theme[style.color])) },
        uTime: this.time,
        uPulse: { value: style.pulse },
        uDash: { value: style.dash ? 1 : 0 },
        uOpacity: { value: style.opacity },
        uGain: { value: style.gain },
        uGlow: { value: luminance(this.theme.board) > 0.4 ? PULSE_GLOW.light : PULSE_GLOW.dark },
        uDim: { value: 1 },
        uScale: { value: scale },
      },
    });
  }

  private buildBuildings(): void {
    const buildings = this.layout!.buildings;
    if (!buildings.length) return;
    const geometry = new THREE.BoxGeometry(1, 1, 1).translate(0, 0.5, 0);
    const material = new THREE.MeshStandardMaterial({ roughness: 0.55, metalness: 0.1 });
    material.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nvarying float vStoreyY;\nvarying float vRoof;')
        .replace('#include <begin_vertex>', `#include <begin_vertex>
          vStoreyY = position.y * length(instanceMatrix[1].xyz);
          vRoof = normal.y > 0.5 ? 1.0 : 0.0;`);
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', '#include <common>\nvarying float vStoreyY;\nvarying float vRoof;')
        .replace('#include <color_fragment>', `#include <color_fragment>
          float seam = step(0.8, fract(vStoreyY / 0.3)) * (1.0 - vRoof);
          diffuseColor.rgb *= 1.0 - seam * 0.5;`)
        .replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>
          totalEmissiveRadiance += diffuseColor.rgb * (0.05 + vRoof * 0.15);`);
    };
    this.buildings = new THREE.InstancedMesh(geometry, material, buildings.length);
    this.buildings.castShadow = true;
    this.buildings.receiveShadow = true;
    this.buildings.frustumCulled = false;
    // setColorAt allocates the attribute the shader's USE_INSTANCING_COLOR depends on.
    this.buildings.setColorAt(0, new THREE.Color());
    this.heights = new Float32Array(buildings.length);
    this.root.add(this.buildings);

    // Color says it in the conformance view. A marker keeps errors visible when color shows a metric.
    this.beaconsError = new THREE.InstancedMesh(
      new THREE.OctahedronGeometry(0.27),
      new THREE.MeshBasicMaterial({ color: opaque(this.theme.critical) }),
      buildings.filter((b) => b.file.worst === 'error').length,
    );
    this.beaconsError.frustumCulled = false;
    this.root.add(this.beaconsError);
  }

  private applyEncoding(): void {
    if (!this.layout) return;
    const buildings = this.layout.buildings;
    const files = buildings.map((b) => b.file);
    if (this.buildings) {
      const heights = scaleOf(this.encoding.height, files, this.measurements);
      const colors = this.encoding.color === 'conformance' ? null : scaleOf(this.encoding.color, files, this.measurements);
      const matrix = new THREE.Matrix4();
      const color = new THREE.Color();
      let errors = 0;
      const bm = new THREE.Matrix4();
      buildings.forEach((b, i) => {
        const height = heightOf(b.file, heights);
        this.heights[i] = height;
        const w = this.toWorld(b.x, b.y);
        matrix.makeScale(b.side, height, b.side).setPosition(w.x, 0, w.y);
        this.buildings!.setMatrixAt(i, matrix);
        this.buildings!.setColorAt(i, color.set(opaque(encodedColor(b.file, colors, this.theme))));
        if (b.file.worst === 'error') {
          bm.makeTranslation(w.x, height + 0.6, w.y);
          this.beaconsError!.setMatrixAt(errors++, bm);
        }
      });
      this.buildings.instanceMatrix.needsUpdate = true;
      this.buildings.instanceColor!.needsUpdate = true;
      this.buildings.computeBoundingSphere();
      if (this.beaconsError) this.beaconsError.instanceMatrix.needsUpdate = true;
    }
    this.buildWires();
    this.buildPipelines();
    this.applySelection();
  }

  /** A cap on each stage's roof, and an arc from the pin a pipeline's input comes in by, through its stages in order, to the ways out they ask: a pipeline reads as a chain across the city. */
  private buildPipelines(): void {
    this.disposeGroup(this.pipelineGroup);
    const layout = this.layout!;
    const material = () => new THREE.MeshBasicMaterial({ color: opaque(this.theme.pipeline) });
    const roofOf = (path: string, lift = 0): THREE.Vector3 | null => {
      const b = layout.buildingByPath.get(path);
      if (!b) return null;
      const w = this.toWorld(b.x, b.y);
      return new THREE.Vector3(w.x, this.heights[layout.buildings.indexOf(b)] + lift, w.y);
    };
    const padOf = (id: string | null): THREE.Vector3 | null => {
      const pad = layout.pins.find((p) => p.pin.id === id);
      if (!pad) return null;
      const w = this.toWorld(pad.rect.x + pad.rect.w / 2, pad.rect.y + pad.rect.h / 2);
      return new THREE.Vector3(w.x, 0.06, w.y);
    };
    const arc = (group: THREE.Group, from: THREE.Vector3 | null, to: THREE.Vector3 | null) => {
      if (!from || !to) return;
      const distance = from.distanceTo(to);
      const lift = Math.max(from.y, to.y) + 0.8 + distance * 0.12;
      const curve = new THREE.CubicBezierCurve3(
        from,
        new THREE.Vector3().lerpVectors(from, to, 0.25).setY(lift),
        new THREE.Vector3().lerpVectors(from, to, 0.75).setY(lift),
        to,
      );
      group.add(new THREE.Mesh(new THREE.TubeGeometry(curve, Math.max(32, Math.round(distance * 2)), 0.07, 6), material()));
      // The head says which way the chain runs.
      const head = new THREE.Mesh(new THREE.ConeGeometry(0.2, 0.5, 8).rotateX(Math.PI / 2), material());
      head.position.copy(curve.getPoint(1 - Math.min(0.06, 0.6 / (distance || 1))));
      head.lookAt(to);
      group.add(head);
    };
    for (const pipeline of layout.pipelines) {
      // One group for each pipeline, so that selecting one hides the others.
      const group = new THREE.Group();
      group.name = pipeline.id;
      this.pipelineGroup.add(group);
      const roofs = pipeline.stages.flatMap((stage) => {
        const b = layout.buildingByPath.get(stage.file);
        const roof = roofOf(stage.file, 0.14);
        if (!b || !roof) return [];
        const cap = new THREE.Mesh(new THREE.BoxGeometry(b.side + 0.16, 0.14, b.side + 0.16), material());
        cap.position.set(roof.x, roof.y - 0.07, roof.z);
        group.add(cap);
        const said = stageNumbers(this.measurements, stage.id)[0];
        if (said) {
          group.add(this.stageSign(`${shownNumber(said)} ${said.label}`, roof));
        }
        return [roof];
      });
      arc(group, padOf(pipeline.input), roofs[0] ?? null);
      roofs.slice(1).forEach((to, i) => arc(group, roofs[i], to));
      const stageFiles = new Set(pipeline.stages.map((s) => s.file));
      for (const asked of pipeline.asks) {
        // From the stages that ask it. The runner only passes the client on, so it stands in when no stage imports it.
        const stages = asked.files.filter((f) => stageFiles.has(f));
        for (const file of stages.length ? stages : asked.files) arc(group, roofOf(file, stageFiles.has(file) ? 0.14 : 0), padOf(asked.pin));
      }
    }
  }

  /** Shows the stage signs of the pipeline selected, and no other: a pipeline's district says its headline, and its stages say theirs once it is looked at. Stages often stand side by side: a sign that would cover another steps north of it instead. */
  private placeStageSigns(shown: string | undefined): void {
    const signs: THREE.Sprite[] = [];
    for (const group of this.pipelineGroup.children) {
      for (const child of group.children) {
        if (!(child instanceof THREE.Sprite)) continue;
        child.visible = group.name === shown;
        if (child.visible) signs.push(child);
      }
    }
    const rows: THREE.Sprite[][] = [];
    for (const sign of signs.sort((a, b) => a.position.x - b.position.x)) {
      const roof: THREE.Vector3 = sign.userData.roof;
      const free = (row: THREE.Sprite[]) => row.every((other) => Math.abs(other.userData.roof.x - roof.x) > (other.scale.x + sign.scale.x) / 2 + 0.2 || Math.abs(other.userData.roof.z - roof.z) > 3);
      let level = rows.findIndex(free);
      if (level < 0) level = rows.push([]) - 1;
      rows[level].push(sign);
      sign.position.z = roof.z - 1.2 - level * (sign.scale.y + 0.25);
    }
  }

  /** A stage's first number, on a sign over its roof that always faces the camera. */
  private stageSign(text: string, roof: THREE.Vector3): THREE.Sprite {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d')!;
    const size = 44;
    ctx.font = `600 ${size}px ${this.theme.font}`;
    canvas.width = Math.ceil(ctx.measureText(text).width) + 36;
    canvas.height = size + 28;
    ctx.fillStyle = withAlpha(opaque(this.theme.board), 0.92);
    ctx.beginPath();
    ctx.roundRect(0, 0, canvas.width, canvas.height, 14);
    ctx.fill();
    ctx.strokeStyle = this.theme.pipeline;
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.font = `600 ${size}px ${this.theme.font}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = this.theme.inkPrimary;
    ctx.fillText(text, canvas.width / 2, canvas.height / 2 + 2);
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    const sign = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, depthTest: false }));
    const height = 1.2;
    sign.scale.set((height * canvas.width) / canvas.height, height, 1);
    sign.position.set(roof.x, roof.y + 1.6, roof.z);
    sign.userData.roof = roof;
    sign.renderOrder = 3;
    return sign;
  }

  /** Divergences as wires between roofs. Too many to read? Fall back to one per module pair. */
  private buildWires(): void {
    for (const wire of this.wires) {
      wire.mesh.geometry.dispose();
      wire.mesh.material.dispose();
      wire.hit.geometry.dispose();
    }
    this.wireGroup.clear();
    this.wires = [];
    const layout = this.layout!;
    const roofIndex = new Map(layout.buildings.map((b, i) => [b, i]));
    const roof = (b: Building) => this.heights[roofIndex.get(b)!];

    type Span = { edge: BoardEdge; source?: string; target?: string; from: THREE.Vector3; to: THREE.Vector3 };
    const fileSpans: Span[] = [];
    for (const edge of layout.wires) {
      const seen = new Set<string>();
      for (const imp of edge.imports) {
        const key = `${imp.source}>${imp.target}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const a = layout.buildingByPath.get(imp.source);
        const b = layout.buildingByPath.get(imp.target);
        if (!a || !b) continue;
        const wa = this.toWorld(a.x, a.y);
        const wb = this.toWorld(b.x, b.y);
        fileSpans.push({
          edge,
          source: imp.source,
          target: imp.target,
          from: new THREE.Vector3(wa.x, roof(a), wa.y),
          to: new THREE.Vector3(wb.x, roof(b), wb.y),
        });
      }
    }
    let spans = fileSpans;
    if (fileSpans.length > MAX_FILE_WIRES) {
      const center = (id: string) => {
        const d = layout.districts.find((candidate) => candidate.id === id)!;
        const w = this.toWorld(d.rect.x + d.rect.w / 2, d.rect.y + d.rect.h / 2);
        return new THREE.Vector3(w.x, 1, w.y);
      };
      spans = layout.wires.map((edge) => ({ edge, from: center(edge.source), to: center(edge.target) }));
    }

    for (const span of spans) {
      const distance = span.from.distanceTo(span.to);
      const lift = Math.max(span.from.y, span.to.y) + 1.2 + distance * 0.1;
      const curve = new THREE.CubicBezierCurve3(
        span.from,
        new THREE.Vector3().lerpVectors(span.from, span.to, 0.2).setY(lift),
        new THREE.Vector3().lerpVectors(span.from, span.to, 0.8).setY(lift),
        span.to,
      );
      const length = curve.getLength();
      const radius = span.source ? 0.06 : 0.08 + 0.02 * Math.log2(1 + span.edge.weight);
      const mesh = new THREE.Mesh(
        new THREE.TubeGeometry(curve, Math.max(24, Math.round(length * 1.5)), radius, 6),
        this.flowMaterial(span.edge.state, length),
      );
      mesh.material.depthWrite = true;
      const hit = new THREE.Mesh(
        new THREE.TubeGeometry(curve, 24, 0.28, 4),
        new THREE.MeshBasicMaterial({ visible: false }),
      );
      this.wireGroup.add(mesh, hit);
      this.wires.push({ edge: span.edge, source: span.source, target: span.target, mesh, hit });
    }
  }

  private applySelection(): void {
    const selection = this.selection;
    const pad = selection?.kind === 'pin' ? this.layout?.pins.find((p) => p.pin.id === selection.id) : undefined;
    // A pin on a file lights what a selected file does: the wires on that file's import path.
    const file = selection?.kind === 'file' ? selection.path : pad?.pin.file ?? null;
    const path = file && this.layout ? importPath(this.layout.imports, file) : null;
    const touches = (flow: FlowObject): boolean => {
      if (!selection) return true;
      if (selection.kind === 'module') return flow.edge.source === selection.id || flow.edge.target === selection.id;
      if (selection.kind === 'edge') return flow.edge.source === selection.source && flow.edge.target === selection.target;
      if (selection.kind === 'pipeline' || !path) return false;
      if (flow.source) return path.has(`${flow.source}>${flow.target}`);
      return flow.edge.imports.some((imp) => path.has(`${imp.source}>${imp.target}`));
    };
    for (const flow of [...this.traces, ...this.wires]) {
      flow.mesh.material.uniforms.uDim.value = touches(flow) ? 1 : 0.16;
    }

    this.selectionBox.visible = false;
    this.selectionRect.visible = false;
    this.pipelineBoxes.clear();
    const pipeline = selection?.kind === 'pipeline' ? this.layout?.pipelines.find((p) => p.id === selection.id) : undefined;
    for (const group of this.pipelineGroup.children) group.visible = !pipeline || group.name === pipeline.id;
    this.placeStageSigns(pipeline?.id);
    for (const path of pipeline ? pipelineFiles(pipeline).keys() : []) {
      const b = this.layout!.buildingByPath.get(path);
      if (!b) continue;
      const w = this.toWorld(b.x, b.y);
      const box = new THREE.LineSegments(this.selectionBox.geometry, this.selectionBox.material);
      box.position.set(w.x, 0, w.y);
      box.scale.set(b.side + 0.1, (this.heights[this.layout!.buildings.indexOf(b)] ?? 1) + 0.08, b.side + 0.1);
      this.pipelineBoxes.add(box);
    }
    if (pad) {
      this.outline(this.selectionRect, pad.rect);
      this.selectionRect.visible = true;
    }
    if (file && this.layout && this.buildings) {
      const b = this.layout.buildingByPath.get(file);
      if (b) {
        const w = this.toWorld(b.x, b.y);
        const height = this.heights[this.layout.buildings.indexOf(b)] ?? 1;
        this.selectionBox.position.set(w.x, 0, w.y);
        this.selectionBox.scale.set(b.side + 0.1, height + 0.08, b.side + 0.1);
        this.selectionBox.visible = true;
      }
    }
    if (selection?.kind === 'module' && this.layout) {
      const d = this.layout.districts.find((candidate) => candidate.id === selection.id);
      if (d) {
        this.outline(this.selectionRect, d.rect);
        this.selectionRect.visible = true;
      }
    }
  }

  private outline(line: THREE.LineLoop, r: Rect): void {
    const a = this.toWorld(r.x, r.y);
    const b = this.toWorld(r.x + r.w, r.y + r.h);
    line.geometry.dispose();
    line.geometry = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(a.x, 0.07, a.y),
      new THREE.Vector3(b.x, 0.07, a.y),
      new THREE.Vector3(b.x, 0.07, b.y),
      new THREE.Vector3(a.x, 0.07, b.y),
    ]);
  }

  // Interaction

  private setRay(clientX: number, clientY: number): void {
    const rect = this.canvas.getBoundingClientRect();
    this.pointer.set(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1);
    this.raycaster.setFromCamera(this.pointer, this.camera);
  }

  private pick(clientX: number, clientY: number): Hover | null {
    if (!this.layout) return null;
    this.setRay(clientX, clientY);
    const targets: THREE.Object3D[] = [...this.districtHits.keys(), ...this.pinHits.keys(), ...this.traces.map((t) => t.hit), ...this.wires.map((w) => w.hit)];
    if (this.buildings) targets.push(this.buildings);
    const hits = this.raycaster.intersectObjects(targets, false);
    const first = hits[0];
    if (!first) return null;
    if (first.object === this.buildings && first.instanceId !== undefined) {
      return { kind: 'file', file: this.layout.buildings[first.instanceId].file };
    }
    const flow = [...this.traces, ...this.wires].find((f) => f.hit === first.object);
    if (flow) return { kind: 'edge', edge: flow.edge };
    const pin = this.pinHits.get(first.object);
    if (pin) return { kind: 'pin', pin: pin.pin };
    const district = this.districtHits.get(first.object);
    return district ? { kind: 'module', district } : null;
  }

  private groundHit(clientX: number, clientY: number): THREE.Vector3 | null {
    this.setRay(clientX, clientY);
    return this.raycaster.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), 0), new THREE.Vector3());
  }

  private handleWheel = (event: WheelEvent): void => {
    event.preventDefault();
    event.stopImmediatePropagation();
    this.flight = null;
    this.framedPreset = null;
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    const dx = event.deltaX * unit;
    const dy = event.deltaY * unit;
    if (event.ctrlKey || event.metaKey) {
      const point = this.groundHit(event.clientX, event.clientY) ?? this.controls.target.clone();
      this.zoomAbout(point, Math.exp(THREE.MathUtils.clamp(dy, -50, 50) * 0.005));
    } else if (event.shiftKey) {
      this.panBy(dx + dy, 0);
    } else {
      this.panBy(dx, dy);
    }
  };

  private handlePointerMove = (event: PointerEvent): void => {
    this.lastClient = { x: event.clientX, y: event.clientY };
    this.pointerDirty = true;
  };

  private handlePointerDown = (event: PointerEvent): void => {
    this.downAt = { x: event.clientX, y: event.clientY };
    this.flight = null;
    if (this.panning) this.canvas.style.cursor = 'grabbing';
  };

  private handlePointerUp = (event: PointerEvent): void => {
    this.canvas.style.cursor = this.panning ? 'grab' : '';
    const down = this.downAt;
    this.downAt = null;
    if (!down || this.panning || Math.hypot(event.clientX - down.x, event.clientY - down.y) > DRAG_THRESHOLD || event.button !== 0) return;
    const hit = this.pick(event.clientX, event.clientY);
    if (!hit) this.events.onSelect(null);
    else if (hit.kind === 'file') this.events.onSelect({ kind: 'file', path: hit.file!.path });
    else if (hit.kind === 'edge') this.events.onSelect({ kind: 'edge', source: hit.edge!.source, target: hit.edge!.target });
    else if (hit.kind === 'pin') this.events.onSelect({ kind: 'pin', id: hit.pin!.id });
    else this.events.onSelect({ kind: 'module', id: hit.district!.id });
  };

  private handleDoubleClick = (event: MouseEvent): void => {
    const hit = this.pick(event.clientX, event.clientY);
    if (hit?.kind === 'file') this.events.onOpen(hit.file!.path);
  };

  // Camera flights

  private focusAt(x: number, z: number, distance: number): void {
    const direction = this.camera.position.clone().sub(this.controls.target).normalize();
    const target = new THREE.Vector3(x, 0, z);
    this.flyTo(target.clone().addScaledVector(direction, distance), target, true);
  }

  private flyTo(position: THREE.Vector3, target: THREE.Vector3, animate: boolean): void {
    this.framedPreset = null;
    if (!animate) {
      this.camera.position.copy(position);
      this.controls.target.copy(target);
      this.flight = null;
      return;
    }
    this.flight = {
      fromPos: this.camera.position.clone(),
      fromTarget: this.controls.target.clone(),
      toPos: position,
      toTarget: target,
      t: 0,
    };
  }

  // Loop

  private resize(): void {
    const parent = this.canvas.parentElement!;
    const { clientWidth: w, clientHeight: h } = parent;
    if (!w || !h) return;
    this.renderer.setSize(w, h, false);
    this.composer.setPixelRatio(this.renderer.getPixelRatio());
    this.composer.setSize(w, h);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    if (this.framedPreset) this.frame(this.framedPreset, false);
  }

  private tick = (): void => {
    const now = performance.now();
    const delta = Math.min((now - this.lastFrame) / 1000, 0.1);
    this.lastFrame = now;
    this.time.value += delta;
    if (this.flight) {
      const flight = this.flight;
      flight.t = Math.min(1, flight.t + delta / 0.7);
      const e = flight.t * flight.t * (3 - 2 * flight.t);
      this.camera.position.lerpVectors(flight.fromPos, flight.toPos, e);
      this.controls.target.lerpVectors(flight.fromTarget, flight.toTarget, e);
      if (flight.t >= 1) this.flight = null;
    }
    this.controls.update();
    // The board's layers lie a hair apart. From far away a fixed near plane can't tell them apart, and they flicker through each other.
    this.camera.near = Math.max(0.5, this.camera.position.distanceTo(this.controls.target) * 0.1);
    this.camera.updateProjectionMatrix();
    if (this.pointerDirty) {
      this.pointerDirty = false;
      const hover = this.pick(this.lastClient.x, this.lastClient.y);
      this.events.onHover(hover, this.lastClient.x, this.lastClient.y);
      if (!this.panning && !this.downAt) this.canvas.style.cursor = hover ? 'pointer' : '';
    }
    this.composer.render(delta);
  };
}

