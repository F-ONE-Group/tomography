// <tomography-board>: the board as an element any page can use. It draws a result document, and tells the
// page what was selected and which code was asked for. It never fetches anything but its `src`, and never navigates.

import { DEFAULT_ENCODING, validEncoding, type Encoding } from './encoding.ts';
import { buildLayout, type BoardLayout } from './layout.ts';
import { mergeMeasurements } from './measurements.ts';
import { sameSelection } from './model.ts';
import { h, InfoPanel, renderLegend, Toolbar, tooltipContent } from './panels.ts';
import { BoardScene, type Hover } from './scene.ts';
import css from './style.css?inline';
import { readTheme, schemeOf, themeCss, type Theme } from './theme.ts';
import type { BoardSelection, Measurement, ResultDocument } from './types.ts';

export type * from './types.ts';

/** The code a person asked to see. `line` is null for a whole file. */
export interface OpenDetail {
  path: string;
  line: number | null;
}

/** Sent when what is selected changes by anything but the page setting it. Its detail is the selection, or null for none. */
export type TomographySelectEvent = CustomEvent<BoardSelection>;
/** Sent when a person double-clicks a building or clicks a place in the code in the inspector. */
export type TomographyOpenEvent = CustomEvent<OpenDetail>;

declare global {
  interface HTMLElementTagNameMap {
    'tomography-board': TomographyBoard;
  }
  // Both events bubble, so a page can listen for them on anything above the board.
  interface GlobalEventHandlersEventMap {
    'tomography-select': TomographySelectEvent;
    'tomography-open': TomographyOpenEvent;
  }
}

const SCHEMA = 1;

// Keys and gestures follow Excalidraw.
const SHORTCUTS: [string, string][] = [
  ['Space + drag, or H', 'Pan'],
  ['V or 1', 'Back to selecting'],
  ['Scroll', 'Pan up and down'],
  ['Shift + scroll', 'Pan sideways'],
  ['Ctrl + scroll, or pinch', 'Zoom'],
  ['Ctrl + = / Ctrl + -', 'Zoom in / out'],
  ['Ctrl + 0, or Shift + 1', 'Fit the board'],
  ['Shift + 2', 'Zoom to the selection'],
  ['Right-drag', 'Orbit'],
  ['Esc', 'Clear the selection'],
];

let sheet: CSSStyleSheet | null = null;

/** One stylesheet for every board on the page. */
function styles(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet();
    sheet.replaceSync(`${themeCss()}\n${css}`);
  }
  return sheet;
}

function isTyping(event: Event): boolean {
  const target = event.composedPath()[0];
  return target instanceof HTMLElement && (target.matches('input, textarea, select, button') || target.isContentEditable);
}

export class TomographyBoard extends HTMLElement {
  static observedAttributes = ['src', 'theme', 'chrome'];

  private data: ResultDocument | null = null;
  private hostMeasurements: Measurement[] = [];
  private measured: Measurement[] = []; // the document's measurements and the host's together
  private layout: BoardLayout | null = null;
  private selected: BoardSelection = null;
  private encoding: Encoding = DEFAULT_ENCODING;
  private note: { text: string; error: boolean } | null = null;
  private loads = 0;
  private hovered = false;

  private scene: BoardScene | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private connection: AbortController | null = null;
  private theme: Theme | null = null;

  private root = this.attachShadow({ mode: 'open' });
  private probe = h('i', { hidden: true });
  private stage = h('section', { class: 'stage' });
  private legend = h('div', { class: 'legend' });
  private tooltip = h('div', { class: 'tooltip', hidden: true });
  private message = h('p', { class: 'message', role: 'status' });
  private shortcuts = h('div', { class: 'shortcuts', hidden: true }, h('table', {}, ...SHORTCUTS.map(([keys, what]) => h('tr', {}, h('td', { class: 'mono' }, keys), h('td', {}, what)))));
  private toolbar = new Toolbar({
    onEncoding: (encoding) => {
      this.encoding = encoding;
      this.scene?.setEncoding(encoding);
      this.renderLegend();
    },
    onCamera: (preset) => this.scene?.frame(preset),
  });
  private info = new InfoPanel({
    onSelect: (selection) => this.choose(selection, true),
    onOpen: (path, line) => this.send('tomography-open', { path, line }),
  });

  constructor() {
    super();
    this.root.adoptedStyleSheets = [styles()];
    const help = h('button', { type: 'button', class: 'shortcuts-button', title: 'Keyboard shortcuts (?)', onclick: () => { this.shortcuts.hidden = !this.shortcuts.hidden; } }, '?');
    this.stage.append(this.legend, this.tooltip, this.message, this.shortcuts, help);
    this.root.append(h('div', { class: 'frame' }, this.toolbar.root, h('main', { class: 'workspace' }, this.stage, this.info.root), this.probe));
    this.toolbar.setEncoding(this.encoding, []);
    this.renderNote();
  }

  // Lifecycle

  connectedCallback(): void {
    // A page may set these before the element is defined. They are then plain properties, which would hide the ones below.
    const own = this as unknown as Record<string, unknown>;
    for (const name of ['result', 'measurements', 'selection']) {
      if (!Object.hasOwn(this, name)) continue;
      const value = own[name];
      delete own[name];
      own[name] = value;
    }
    this.connection = new AbortController();
    const signal = this.connection.signal;
    window.addEventListener('keydown', this.handleKeyDown, { signal });
    window.addEventListener('keyup', (event) => { if (event.code === 'Space') this.scene?.setSpaceHeld(false); }, { signal });
    window.addEventListener('blur', () => this.scene?.setSpaceHeld(false), { signal });
    this.addEventListener('pointerenter', () => { this.hovered = true; }, { signal });
    this.addEventListener('pointerleave', () => { this.hovered = false; }, { signal });
    matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => { if (this.getAttribute('theme') === 'auto') this.refreshTheme(); }, { signal });
    this.mount();
  }

  disconnectedCallback(): void {
    this.connection?.abort();
    this.connection = null;
    this.scene?.dispose();
    this.scene = null;
    this.canvas?.remove();
    this.canvas = null;
    this.tooltip.hidden = true;
    this.hovered = false;
  }

  attributeChangedCallback(name: string, before: string | null, now: string | null): void {
    if (before === now) return;
    if (name === 'src' && now) void this.load(now);
    if (name === 'theme' && this.isConnected) this.refreshTheme();
    if (name === 'chrome') this.renderChrome();
  }

  /** A fresh canvas and scene each time the element joins a page: a WebGL context given back can't be had again. */
  private mount(): void {
    this.canvas = h('canvas', { tabIndex: 0, 'aria-label': 'Circuit board view of the architecture and code city' });
    this.stage.prepend(this.canvas);
    // A button left focused by a click would otherwise take the space bar.
    this.canvas.addEventListener('pointerenter', () => {
      const focused = this.root.activeElement ?? (this.contains(document.activeElement) ? document.activeElement : null);
      if (focused instanceof HTMLButtonElement) focused.blur();
    });
    this.theme = this.readTheme();
    try {
      this.scene = new BoardScene(this.canvas, this.theme, {
        onHover: (hover, x, y) => this.showTooltip(hover, x, y),
        onSelect: (selection) => this.choose(selection, false),
        onOpen: (path) => this.send('tomography-open', { path, line: null }),
      });
    } catch {
      this.say('This browser can’t draw the board: WebGL is not available.', true);
      return;
    }
    this.scene.setSelection(this.selected);
    this.scene.setLayout(this.layout, this.encoding, this.measured);
  }

  // Public API

  /** The result document on the board, or null. Setting one draws it, and keeps the selection when what was selected is still there. */
  get result(): ResultDocument | null {
    return this.data;
  }

  set result(result: ResultDocument | null) {
    this.loads++; // a document set by hand is newer than one still on its way from `src`
    this.show(result);
  }

  /** Numbers from the host app at run time, in the shape of the document's `measurements`. They are shown together with the document's. */
  get measurements(): Measurement[] {
    return this.hostMeasurements;
  }

  set measurements(measurements: Measurement[]) {
    this.hostMeasurements = Array.isArray(measurements) ? measurements : [];
    this.measured = mergeMeasurements(this.data?.measurements ?? [], this.hostMeasurements);
    this.encoding = validEncoding(this.encoding, this.measured);
    this.scene?.setMeasurements(this.measured, this.encoding);
    this.renderChrome();
  }

  /** What is selected, or null. Setting it sends no event. Something that is not on the board selects nothing. */
  get selection(): BoardSelection {
    return this.selected;
  }

  set selection(selection: BoardSelection) {
    this.select(this.has(selection) ? selection : null);
  }

  /** Shows the whole board from wherever the camera is looking. */
  fit(): void {
    this.scene?.fit();
  }

  /**
   * Given a selection, selects it and flies the camera to it. Given nothing, or what `HTMLElement.focus` takes,
   * gives the board the keyboard, as `focus` does on any element.
   */
  override focus(target?: BoardSelection | FocusOptions): void {
    if (target && 'kind' in target) {
      this.selection = target;
      this.flyToSelection();
    } else {
      this.canvas?.focus(target ?? undefined);
    }
  }

  /** Reads the `--tomography-…` properties again and redraws. For a page that changes its stylesheet while the board is up. */
  refreshTheme(): void {
    this.theme = this.readTheme();
    this.scene?.setTheme(this.theme);
  }

  /** What is drawn, counted. For a page's own tests. */
  stats(): { buildings: number; traces: number; wires: number; calls: number } {
    return this.scene?.stats() ?? { buildings: 0, traces: 0, wires: 0, calls: 0 };
  }

  // Data

  private async load(url: string): Promise<void> {
    const id = ++this.loads;
    this.say('Loading…');
    try {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`the server answered ${response.status}`);
      const result = (await response.json()) as ResultDocument;
      if (id === this.loads) this.show(result);
    } catch (error) {
      // The last good board stays up.
      if (id === this.loads) this.say(`Can’t load ${url}: ${(error as Error).message}`, true);
    }
  }

  private show(result: ResultDocument | null): void {
    if (result && result.schema !== SCHEMA) {
      this.say(`This board reads schema ${SCHEMA} of the result document, and this one is schema ${result.schema}.`, true);
      return;
    }
    this.note = null;
    this.data = result;
    this.layout = result ? buildLayout(result) : null;
    this.measured = mergeMeasurements(result?.measurements ?? [], this.hostMeasurements);
    this.encoding = validEncoding(this.encoding, this.measured);
    const kept = this.has(this.selected) ? this.selected : null;
    const dropped = !sameSelection(kept, this.selected);
    this.selected = kept;
    this.scene?.setSelection(kept);
    this.scene?.setLayout(this.layout, this.encoding, this.measured);
    this.renderChrome();
    this.renderNote();
    if (dropped) this.send('tomography-select', null);
  }

  /** Whether something is on the board to be selected. */
  private has(selection: BoardSelection): boolean {
    const layout = this.layout;
    if (!selection || !layout || !this.data) return false;
    if (selection.kind === 'file') return layout.buildingByPath.has(selection.path);
    if (selection.kind === 'module') return layout.districts.some((d) => d.id === selection.id);
    if (selection.kind === 'pipeline') return this.data.pipelines.some((p) => p.id === selection.id);
    if (selection.kind === 'pin') return layout.pins.some((p) => p.pin.id === selection.id);
    return [...layout.traces.map((t) => t.edge), ...layout.wires].some((e) => e.source === selection.source && e.target === selection.target);
  }

  // Selection

  private select(selection: BoardSelection): void {
    this.selected = selection;
    this.scene?.setSelection(selection);
    if (!this.chromeless) this.info.renderSelection(selection);
  }

  /** A selection a person made, on the board or in the inspector. */
  private choose(selection: BoardSelection, fly: boolean): void {
    const changed = !sameSelection(selection, this.selected);
    this.select(selection);
    if (fly) this.flyToSelection();
    if (changed) this.send('tomography-select', selection);
  }

  private flyToSelection(): void {
    const selection = this.selected;
    if (!selection || !this.scene) return;
    if (selection.kind === 'file') this.scene.focusFile(selection.path);
    else if (selection.kind === 'module') this.scene.focusModule(selection.id);
    else if (selection.kind === 'pipeline') this.scene.focusPipeline(selection.id);
    else if (selection.kind === 'pin') this.scene.focusPin(selection.id);
    else this.scene.focusEdge(selection.source, selection.target);
  }

  private send(type: 'tomography-select' | 'tomography-open', detail: BoardSelection | OpenDetail): void {
    this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true, composed: true }));
  }

  // What is around the canvas

  private get chromeless(): boolean {
    return this.getAttribute('chrome') === 'none';
  }

  /** The toolbar's choices, the inspector and the legend. With no chrome none of them is shown, so none is drawn. */
  private renderChrome(): void {
    if (this.chromeless) return;
    this.toolbar.setEncoding(this.encoding, this.measured);
    if (this.data) this.info.render(this.data, this.measured, this.selected);
    else this.info.clear();
    this.renderLegend();
  }

  private renderLegend(): void {
    if (this.data) renderLegend(this.legend, this.data, this.measured, this.encoding);
    else this.legend.replaceChildren();
  }

  private say(text: string, error = false): void {
    this.note = { text, error };
    this.renderNote();
  }

  /** Something that went wrong is said over whatever is drawn. Anything else is said only while there is nothing to draw. */
  private renderNote(): void {
    const text = this.note?.error || !this.data ? this.note?.text ?? 'No data' : '';
    this.message.replaceChildren(text ? h('span', {}, text) : '');
    this.message.classList.toggle('error', Boolean(this.note?.error));
    this.message.hidden = !text;
  }

  private showTooltip(hover: Hover | null, x: number, y: number): void {
    if (!hover || !this.data || !this.layout) {
      this.tooltip.hidden = true;
      return;
    }
    this.tooltip.replaceChildren(...tooltipContent(hover, this.data, this.layout));
    this.tooltip.hidden = false;
    const stage = this.stage.getBoundingClientRect();
    const left = Math.min(x - stage.left + 14, stage.width - this.tooltip.offsetWidth - 8);
    const top = Math.min(y - stage.top + 14, stage.height - this.tooltip.offsetHeight - 8);
    this.tooltip.style.transform = `translate(${Math.max(8, left)}px, ${Math.max(8, top)}px)`;
  }

  // Theme

  private readTheme(): Theme {
    const scheme = schemeOf(this.getAttribute('theme'), matchMedia('(prefers-color-scheme: light)').matches);
    const theme = readTheme(this, this.probe, scheme);
    // The board's labels are painted once, so a font that arrives after them has to be painted again.
    const late = [`600 16px ${theme.font}`, `16px ${theme.fontMono}`].filter((font) => !document.fonts.check(font));
    if (late.length) {
      void Promise.all(late.map((font) => document.fonts.load(font))).then(() => {
        if (this.theme === theme) this.scene?.setTheme(theme);
      });
    }
    return theme;
  }

  // Keys. They are the window's, so that a board under the pointer has them without a click. A board that
  // neither has the focus nor is under the pointer leaves every key to the page.

  private handleKeyDown = (event: KeyboardEvent): void => {
    const scene = this.scene;
    if (!scene || isTyping(event) || !(this.hovered || this.matches(':focus-within'))) return;
    const key = event.key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      const actions: Record<string, () => void> = {
        '=': () => scene.zoomBy(0.8),
        '+': () => scene.zoomBy(0.8),
        '-': () => scene.zoomBy(1.25),
        '0': () => scene.fit(),
      };
      if (actions[key]) {
        event.preventDefault();
        actions[key]();
      }
      return;
    }
    if (event.code === 'Space') {
      event.preventDefault();
      scene.setSpaceHeld(true);
    } else if (event.shiftKey && event.code === 'Digit1') {
      scene.fit();
    } else if (event.shiftKey && event.code === 'Digit2') {
      if (this.selected) this.flyToSelection();
      else scene.fit();
    } else if (key === '?') {
      this.shortcuts.hidden = this.chromeless || !this.shortcuts.hidden;
    } else if (key === 'h') {
      scene.setTool('hand');
    } else if (key === 'v' || event.code === 'Digit1') {
      scene.setTool('select');
    } else if (key === 'escape') {
      this.shortcuts.hidden = true;
      this.choose(null, false);
    }
  };
}

if (!customElements.get('tomography-board')) customElements.define('tomography-board', TomographyBoard);
