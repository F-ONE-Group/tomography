// The DOM around the board: toolbar, inspector, import matrix, legend and tooltip. Colours are the stylesheet's
// custom properties, so a change of theme needs nothing drawn again here.

import { colorMetrics, heightMetrics, scaleOf, type ColorMetric, type Encoding, type HeightMetric } from './encoding.ts';
import { measurementsOf, stageNumbers } from './measurements.ts';
import type { BoardLayout } from './layout.ts';
import { capitalized, filesOf, isUnplaced, pipelineFiles, pipelineRoles, pipelinesOf, shownNumber, unplacedLabel } from './model.ts';
import type { Hover } from './scene.ts';
import { RAMP, resolvedVar, type Token } from './theme.ts';
import type { BoardEdge, BoardSelection, EdgeState, Excepted, FileRow, GraphNode, MeasuredNumber, Measurement, Meta, ModuleRow, PinRow, PipelineRow, ResultDocument, Severity, Violation } from './types.ts';

type Child = Node | string | number | null | undefined | false;
type Props = Record<string, unknown> & { class?: string; onclick?: (event: MouseEvent) => void };

export function h<K extends keyof HTMLElementTagNameMap>(tag: K, props: Props = {}, ...children: Child[]): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null) continue;
    if (key === 'class') element.className = String(value);
    else if (key === 'style') element.setAttribute('style', String(value));
    else if (key in element) (element as unknown as Record<string, unknown>)[key] = value;
    else if (value !== false) element.setAttribute(key, String(value));
  }
  for (const child of children) {
    if (child === null || child === undefined || child === false) continue;
    element.append(child instanceof Node ? child : String(child));
  }
  return element;
}

function present(children: Child[]): (Node | string)[] {
  return children.flatMap((c) => (c === null || c === undefined || c === false ? [] : [c instanceof Node ? c : String(c)]));
}

function color(token: Token): string {
  return `var(${resolvedVar(token)})`;
}

const SEVERITY: Record<Severity, { icon: string; label: string; color: string }> = {
  error: { icon: '✕', label: 'Error', color: color('critical') },
  warning: { icon: '▲', label: 'Warning', color: color('warning') },
  info: { icon: 'i', label: 'Info', color: color('frame') },
};

// The chip showing exceptions in place of a rule's violations. No rule has this name.
const EXCEPTIONS = 'exceptions';

const RULE_LABELS: Record<string, string> = {
  'forbidden-import': 'Forbidden imports',
  'private-import': 'Private imports',
  'import-cycle': 'Import cycles',
  'unmatched-link': 'Unmatched links',
  'external-import': 'Denied packages',
  shape: 'Component shape',
  naming: 'Naming',
  unmapped: 'Not on the map',
  'forbidden-file': 'Forbidden files',
  'level-split': 'Folder levels',
  'single-use': 'Single-use components',
  'parse-error': 'Parse errors',
  'pipeline-file': 'Pipeline files',
  'measurement-file': 'Measurement files',
  'pin-file': 'Pin files',
  unpinned: 'Files without a pin',
  'stage-order': 'Stage order',
  visibility: 'Visibility',
  exception: 'Invalid exceptions',
  [EXCEPTIONS]: 'Exceptions',
};

const STATE_INFO: Record<EdgeState, { label: string; explain: string }> = {
  convergence: { label: 'Convergence', explain: 'The map permits this dependency and the code uses it.' },
  divergence: { label: 'Divergence', explain: 'The code has this dependency, but the map does not permit it.' },
  absence: { label: 'Absence', explain: 'The map permits this dependency, but the code never uses it.' },
  unscanned: { label: 'Not observable', explain: 'The map permits this dependency, but imports can’t confirm it: it crosses languages, or one end isn’t scanned.' },
  unmapped: { label: 'Off the map', explain: 'This dependency touches a file that no module claims, so the map can’t permit it.' },
};

export function shortPath(path: string): string {
  return path.length > 46 ? `…${path.slice(-45)}` : path;
}

function moduleLabel(result: ResultDocument, id: string): string {
  if (isUnplaced(id)) return unplacedLabel(id);
  return result.logical.nodes.find((n) => n.id === id)?.label ?? id;
}

function moduleNodes(result: ResultDocument): GraphNode[] {
  return result.logical.nodes.filter((n) => n.kind === 'module');
}

function severityTag(severity: Severity) {
  const info = SEVERITY[severity];
  return h('span', { class: 'severity' },
    h('span', { class: 'severity-icon', style: `color:${info.color}`, 'aria-hidden': 'true' }, info.icon),
    info.label);
}

function exceptedTag() {
  return h('span', { class: 'severity' },
    h('span', { class: 'severity-icon', style: `color:${color('excepted')}`, 'aria-hidden': 'true' }, '◇'),
    'Exception');
}

function metricGrid(rows: [string, string | number][]) {
  return h('dl', { class: 'metric-grid' }, ...rows.flatMap(([label, value]) => [h('dt', {}, label), h('dd', {}, value)]));
}

/** What a project's own tools keep on the map, shown as it is: a row for each key. */
function metaRows(meta: Meta | undefined, title = 'Meta'): Child[] {
  const rows = Object.entries(meta ?? {});
  if (!rows.length) return [];
  return [h('h3', {}, title), h('dl', { class: 'metric-grid meta' }, ...rows.flatMap(([key, value]) => [h('dt', {}, key), h('dd', {}, typeof value === 'string' ? value : JSON.stringify(value))]))];
}

function numberTiles(numbers: MeasuredNumber[]) {
  return h('div', { class: 'pipeline-numbers' }, ...numbers.map((n) =>
    h('div', { class: `pipeline-number${n.bad && n.value ? ' bad' : ''}` }, h('div', { class: 'tile-value' }, shownNumber(n)), h('div', { class: 'tile-label', title: n.label }, n.label))));
}

/** Each way something was measured, under its title, with when on hover or, in full, beside it. */
function measuredNumbers(measurements: Measurement[], full: boolean): Child[] {
  return measurements.flatMap((m) => [
    h('div', { class: 'pipeline-measured', title: `Measured ${m.measured_at}${m.source ? `, from ${m.source}` : ''}` }, m.title, full ? h('span', { class: 'muted' }, ` ${m.measured_at}`) : null),
    numberTiles(m.numbers),
  ]);
}

function statTile(label: string, value: string | number, hint?: string) {
  return h('div', { class: 'tile', title: hint ?? '' }, h('div', { class: 'tile-value' }, value), h('div', { class: 'tile-label' }, label));
}

// Toolbar

export interface ToolbarHandlers {
  onEncoding(encoding: Encoding): void;
  onCamera(preset: 'iso' | 'top'): void;
}

/** What a page puts in the `toolbar` slot comes first, then what height and colour stand for, then the camera. */
export class Toolbar {
  readonly root = h('header', { class: 'topbar' });
  private heightSelect = h('select', { 'aria-label': 'Building height' });
  private colorSelect = h('select', { 'aria-label': 'Building color' });

  constructor(handlers: ToolbarHandlers) {
    const emitEncoding = () => handlers.onEncoding({ height: this.heightSelect.value as HeightMetric, color: this.colorSelect.value as ColorMetric });
    this.heightSelect.onchange = emitEncoding;
    this.colorSelect.onchange = emitEncoding;
    const field = (label: string, control: HTMLElement) => h('label', { class: 'field' }, h('span', {}, label), control);
    this.root.append(
      h('slot', { name: 'toolbar' }),
      h('div', { class: 'spacer' }),
      field('Height', this.heightSelect),
      field('Color', this.colorSelect),
      h('div', { class: 'segmented', role: 'group', 'aria-label': 'Camera' },
        h('button', { type: 'button', onclick: () => handlers.onCamera('iso') }, 'City'),
        h('button', { type: 'button', onclick: () => handlers.onCamera('top') }, 'Plan')),
    );
  }

  /** Offers the metrics there are numbers for, and shows the ones in use. */
  setEncoding(encoding: Encoding, measurements: Measurement[]): void {
    const options = (metrics: [string, string][], current: string) => metrics.map(([value, label]) => h('option', { value, selected: value === current }, label));
    this.heightSelect.replaceChildren(...options(heightMetrics(measurements), encoding.height));
    this.colorSelect.replaceChildren(...options(colorMetrics(measurements), encoding.color));
  }
}

// Tabs

class Tabs {
  readonly root = h('div', { class: 'tabs' });
  private strip = h('div', { class: 'tab-strip', role: 'tablist' });
  private body = h('div', { class: 'tab-body' });
  private buttons = new Map<string, HTMLButtonElement>();
  private panes = new Map<string, HTMLElement>();

  constructor(tabs: { id: string; label: string; content: HTMLElement }[]) {
    for (const tab of tabs) {
      const button = h('button', { type: 'button', role: 'tab', onclick: () => this.show(tab.id) }, tab.label);
      this.buttons.set(tab.id, button);
      this.panes.set(tab.id, tab.content);
      this.strip.append(button);
      this.body.append(tab.content);
    }
    this.root.append(this.strip, this.body);
    this.show(tabs[0].id);
  }

  show(id: string): void {
    for (const [key, button] of this.buttons) {
      button.classList.toggle('active', key === id);
      button.setAttribute('aria-selected', String(key === id));
    }
    for (const [key, pane] of this.panes) pane.hidden = key !== id;
  }
}

// Info panel

export interface InfoHandlers {
  onSelect(selection: BoardSelection): void;
  onOpen(path: string, line: number | null): void;
}

export class InfoPanel {
  readonly root = h('aside', { class: 'info-panel' });
  private overview = h('div', { class: 'tab-scroll' });
  private deviations = h('div', { class: 'tab-scroll' });
  private inspect = h('div', { class: 'tab-scroll' });
  private matrix = h('div', { class: 'tab-scroll' });
  private tabs: Tabs;
  private ruleFilter: string | null = null;
  private result: ResultDocument | null = null;
  private measurements: Measurement[] = [];

  constructor(private handlers: InfoHandlers) {
    this.tabs = new Tabs([
      { id: 'overview', label: 'Overview', content: this.overview },
      { id: 'deviations', label: 'Deviations', content: this.deviations },
      { id: 'inspect', label: 'Inspect', content: this.inspect },
      { id: 'matrix', label: 'Import rules', content: this.matrix },
    ]);
    this.root.append(this.tabs.root);
  }

  /** Shows a result, with the document's measurements and the host app's together. */
  render(result: ResultDocument, measurements: Measurement[], selection: BoardSelection): void {
    this.result = result;
    this.measurements = measurements;
    this.renderOverview(result);
    this.renderDeviations(result);
    this.renderMatrix(result);
    this.renderSelection(selection, false);
  }

  // A place in the code. Clicking it asks the page to open the file there.
  private codeLink(text: string, path: string, line: number | null = null, className?: string) {
    return h('button', { type: 'button', class: 'code-link', title: 'Open this place in the code', onclick: () => this.handlers.onOpen(path, line) }, h('code', { class: className }, text));
  }

  /** The numbers measured of one thing, under a heading, or nothing when there are none. */
  private measured(kind: 'file' | 'module' | 'pin', ...ids: string[]): Child[] {
    const measurements = measurementsOf(this.measurements, kind, ...ids);
    return measurements.length ? [h('h3', {}, 'Measured'), ...measuredNumbers(measurements, true)] : [];
  }

  renderSelection(selection: BoardSelection, reveal = true): void {
    const result = this.result;
    if (!result) return;
    if (selection && reveal) this.tabs.show('inspect');
    if (!selection) {
      this.inspect.replaceChildren(h('p', { class: 'hint' }, 'Click a building, district or trace to inspect it.'));
    } else if (selection.kind === 'file') {
      this.inspect.replaceChildren(...present(this.fileView(result, selection.path)));
    } else if (selection.kind === 'module') {
      this.inspect.replaceChildren(...present(this.moduleView(result, selection.id)));
    } else if (selection.kind === 'pipeline') {
      this.inspect.replaceChildren(...present(this.pipelineView(result, selection.id)));
    } else if (selection.kind === 'pin') {
      this.inspect.replaceChildren(...present(this.pinView(result, selection.id)));
    } else {
      this.inspect.replaceChildren(...present(this.edgeView(result, selection.source, selection.target)));
    }
    // Back to the top for something newly selected. The same thing drawn again, with newer numbers, stays where it was read.
    if (reveal) this.inspect.scrollTop = 0;
  }

  /** Empties every tab, for a board with no result to show. */
  clear(): void {
    this.result = null;
    for (const pane of [this.overview, this.deviations, this.inspect, this.matrix]) pane.replaceChildren();
  }

  private renderOverview(result: ResultDocument): void {
    const s = result.summary;
    // Rounded down, so that 100% always means every building.
    const hero = s.conformance === null ? 'n/a' : `${Math.floor(s.conformance * 100)}%`;
    const clean = result.files.filter((f) => !f.worst && !f.exceptions).length;
    this.overview.replaceChildren(
      h('div', { class: 'hero' },
        h('div', { class: 'hero-value' }, hero),
        h('div', { class: 'hero-label' }, s.conformance === null ? 'No files to judge' : `of buildings follow every rule: ${clean} of ${result.files.length.toLocaleString()}`)),
      h('div', { class: 'tiles four' },
        statTile('Errors', s.errors),
        statTile('Warnings', s.warnings),
        statTile('Exceptions', s.exceptions, 'Rule breaks excused by a tomography-allow comment, each with its reason'),
        statTile('Off the map', s.unmapped_files, 'Files that no module claims')),
      h('div', { class: 'tiles' },
        statTile('Divergences', s.divergences, 'Module pairs with imports the map does not permit'),
        statTile('Absences', s.absences, 'Permitted module pairs the code never uses'),
        statTile('Convergences', s.convergences, 'Permitted module pairs the code uses')),
      h('div', { class: 'tiles four' },
        statTile('Files', s.files.toLocaleString()),
        statTile('Lines', s.sloc.toLocaleString()),
        statTile('Classes', s.classes.toLocaleString()),
        statTile('Functions', s.functions.toLocaleString())),
      ...(result.pipelines.length ? [h('h3', {}, 'Pipelines'), ...result.pipelines.map((p) => this.pipelineCard(result, p))] : []),
      ...(result.pins.length ? [h('h3', {}, 'Ways in and out'), this.pinRow(result, 'in'), this.pinRow(result, 'out')] : []),
      h('h3', {}, 'Modules'),
      this.moduleTable(result),
      ...present(metaRows(result.meta)),
    );
  }

  /** What a pipeline's files break: the deviations in them, and the files it names that aren't there. */
  private pipelineDeviations(result: ResultDocument, pipeline: PipelineRow): Violation[] {
    const files = pipelineFiles(pipeline);
    return result.violations.filter((v) => (v.file ? files.has(v.file) : v.rule.startsWith('pipeline-') && v.message.startsWith(`pipeline ${pipeline.id}:`)));
  }

  private pipelineNumbers(pipeline: PipelineRow, full: boolean): Child[] {
    const measurements = measurementsOf(this.measurements, 'pipeline', pipeline.id);
    return measurements.length ? measuredNumbers(measurements, full) : [h('p', { class: 'hint' }, 'Not measured yet.')];
  }

  private pinButton(pin: PinRow) {
    return h('button', { type: 'button', class: 'chip pin-chip', onclick: () => this.handlers.onSelect({ kind: 'pin', id: pin.id }) }, pin.label);
  }

  private pinRow(result: ResultDocument, way: PinRow['way']) {
    return h('div', { class: 'pin-row' }, h('span', { class: 'muted' }, way === 'in' ? 'In' : 'Out'), ...result.pins.filter((p) => p.way === way).map((p) => this.pinButton(p)));
  }

  private pipelineCard(result: ResultDocument, pipeline: PipelineRow) {
    const deviations = this.pipelineDeviations(result, pipeline).length;
    const pinLabel = (id: string) => result.pins.find((p) => p.id === id)?.label ?? id;
    const chain = [...(pipeline.input ? [pinLabel(pipeline.input)] : []), ...pipeline.stages.map((s) => s.id), ...pipeline.asks.map((a) => pinLabel(a.pin))];
    return h('button', { type: 'button', class: 'pipeline-card', onclick: () => this.handlers.onSelect({ kind: 'pipeline', id: pipeline.id }) },
      h('div', { class: 'pipeline-head' },
        h('strong', {}, pipeline.label),
        deviations ? h('span', { class: 'pipeline-flag' }, `${deviations} deviation${deviations === 1 ? '' : 's'}`) : null),
      h('div', { class: 'pipeline-chain mono' }, chain.join(' → ')),
      ...present(this.pipelineNumbers(pipeline, false)));
  }

  private pipelineView(result: ResultDocument, id: string): Child[] {
    const pipeline = result.pipelines.find((p) => p.id === id);
    if (!pipeline) return [h('p', { class: 'hint' }, 'That pipeline is not in the map.')];
    const deviations = this.pipelineDeviations(result, pipeline);
    const onBoard = (path: string) => result.files.some((f) => filesOf(f).includes(path));
    const fileRow = (path: string, note?: Child) => h('li', {},
      onBoard(path)
        ? h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path }) }, h('code', {}, shortPath(path)), note ? h('span', { class: 'muted' }, ' ', note) : null)
        : h('span', { class: 'pipeline-off-board' }, this.codeLink(shortPath(path), path), pipeline.missing.includes(path) ? h('span', { class: 'tip-bad' }, ' missing') : note ? h('span', { class: 'muted' }, ' ', note) : null));
    const section = (title: string, paths: string[], hint: string) =>
      paths.length ? [h('h3', { title: hint }, title), h('ul', { class: 'imports' }, ...paths.map((p) => fileRow(p)))] : [];
    const stageNote = (stage: string) => h('span', {}, stage, ...stageNumbers(this.measurements, stage).map((n) =>
      h('span', { class: n.bad && n.value ? 'tip-bad' : '' }, `, ${shownNumber(n)} ${n.label}`)));
    const pinsOf = (ids: (string | null)[]) => result.pins.filter((p) => ids.includes(p.id)).map((p) => this.pinButton(p));
    return [
      h('div', { class: 'eyebrow' }, 'Pipeline'),
      h('h2', {}, pipeline.label),
      h('code', { class: 'block' }, pipeline.id),
      ...this.pipelineNumbers(pipeline, true),
      pipeline.input ? h('h3', { title: 'The pin what it processes comes in by' }, 'Comes in by') : null,
      pipeline.input ? h('div', { class: 'pin-row' }, ...pinsOf([pipeline.input])) : null,
      h('h3', { title: 'In the order they run. Each is one file, and no stage imports a later one.' }, 'Stages'),
      h('ol', { class: 'imports pipeline-stages' }, ...pipeline.stages.map((s) => fileRow(s.file, stageNote(s.id)))),
      pipeline.asks.length ? h('h3', { title: 'The ways out its stages or its runner import' }, 'Asks') : null,
      pipeline.asks.length ? h('div', { class: 'pin-row' }, ...pinsOf(pipeline.asks.map((a) => a.pin))) : null,
      ...section('Runner', pipeline.runner ? [pipeline.runner] : [], 'What runs the stages in order'),
      ...Object.entries(pipeline.files).flatMap(([role, paths]) => section(capitalized(role), paths, `The files the map lists as ${role} for this pipeline`)),
      ...metaRows(pipeline.meta),
      ...pipeline.stages.flatMap((s) => metaRows(s.meta, `Meta of ${s.id}`)),
      deviations.length ? h('h3', {}, `Deviations (${deviations.length})`) : null,
      deviations.length ? h('ul', { class: 'violations' }, ...deviations.map((v) => this.violationRow(v))) : null,
    ];
  }

  private pinView(result: ResultDocument, id: string): Child[] {
    const pin = result.pins.find((p) => p.id === id);
    if (!pin) return [h('p', { class: 'hint' }, 'That pin is not in the map.')];
    const importers = pin.file ? result.file_imports.filter(([, target]) => target === pin.file).map(([source]) => source).sort() : [];
    const hidden = new Set(result.violations.filter((v) => v.rule === 'visibility' && v.target === pin.file).map((v) => v.file));
    const importerNote = (path: string) => hidden.has(path)
      ? h('span', { class: 'tip-bad' }, ' the map does not let it see this file')
      : h('span', { class: 'muted' }, pipelineRoles(result.pipelines, path).map((r) => ` ${r.text}`).join(','));
    const pipelines = pipelinesOf(result.pipelines, pin.id);
    const deviations = result.violations.filter((v) => v.rule === 'pin-file' && v.message.startsWith(`pin ${pin.id}:`));
    return [
      h('div', { class: 'eyebrow' }, pin.way === 'in' ? 'Way in' : 'Way out'),
      h('h2', {}, pin.label),
      h('p', {}, pin.way === 'in' ? 'Where something outside calls the code.' : 'Where the code calls an outside system.'),
      pin.file && pin.module ? h('ul', { class: 'imports' }, h('li', {}, h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path: pin.file! }) }, h('code', {}, shortPath(pin.file))))) : null,
      pin.module ? h('button', { type: 'button', class: 'link', onclick: () => this.handlers.onSelect({ kind: 'module', id: pin.module! }) }, `${pin.file ? 'In' : 'All of'} ${moduleLabel(result, pin.module)}`) : null,
      ...pipelines.map((p) => h('button', { type: 'button', class: 'link pipeline-link', onclick: () => this.handlers.onSelect({ kind: 'pipeline', id: p.id }) }, p.input === pin.id ? `Feeds ${p.label}` : `Asked by ${p.label}`)),
      pin.way === 'out' && importers.length ? h('h3', { title: 'The files that import it' }, `Called from (${importers.length})`) : null,
      pin.way === 'out' && importers.length ? h('ul', { class: 'imports' }, ...importers.map((path) =>
        h('li', {}, h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path }) }, h('code', {}, shortPath(path)), importerNote(path))))) : null,
      ...this.measured('pin', pin.id),
      ...metaRows(pin.meta),
      deviations.length ? h('h3', {}, `Deviations (${deviations.length})`) : null,
      deviations.length ? h('ul', { class: 'violations' }, ...deviations.map((v) => this.violationRow(v))) : null,
    ];
  }

  private renderMatrix(result: ResultDocument): void {
    const modules = moduleNodes(result);
    const edges = new Map(result.edges.map((e) => [`${e.source}>${e.target}`, e]));
    const head = h('tr', {}, h('th', {}), ...modules.map((m) => h('th', { class: 'col', scope: 'col', title: m.label }, h('span', {}, m.label))));
    const rows = modules.map((source) =>
      h('tr', {}, h('th', { scope: 'row', title: source.label }, source.label), ...modules.map((target) => {
        if (source.id === target.id) return h('td', { class: 'self' });
        const { symbol, cls, what } = matrixCell(edges.get(`${source.id}>${target.id}`));
        return h('td', {}, h('span', { class: `cell ${cls}`, title: `${source.label} → ${target.label}: ${what}` }, symbol));
      })));
    this.matrix.replaceChildren(
      h('p', { class: 'hint' }, 'Rows import columns.'),
      h('table', { class: 'matrix' }, h('thead', {}, head), h('tbody', {}, ...rows)),
      h('ul', { class: 'matrix-key' },
        h('li', {}, h('span', { class: 'cell live' }, '●'), ' permitted and used'),
        h('li', {}, h('span', { class: 'cell open' }, '○'), ' permitted, unused'),
        h('li', {}, h('span', { class: 'cell copper' }, '◌'), ' permitted, can’t be seen from imports'),
        h('li', {}, h('span', { class: 'cell bad' }, '✕'), ' used, not permitted')),
    );
  }

  private moduleTable(result: ResultDocument) {
    const rows = result.modules.map((m: ModuleRow) =>
      h('tr', { class: 'clickable', onclick: () => this.handlers.onSelect({ kind: 'module', id: m.id }) },
        h('th', { scope: 'row', title: moduleLabel(result, m.id) }, moduleLabel(result, m.id)),
        ...(m.analyzed
          ? [m.files, m.sloc.toLocaleString(), m.max_complexity, m.instability === null ? '–' : m.instability.toFixed(2), m.errors || '–', m.warnings || '–'].map((v) => h('td', {}, v))
          : [h('td', { colSpan: 6, class: 'muted' }, 'not scanned')])));
    return h('table', { class: 'data' },
      h('thead', {}, h('tr', {},
        h('th', {}, 'Module'),
        h('th', { title: 'Files' }, 'Files'),
        h('th', { title: 'Lines of code' }, 'LOC'),
        h('th', { title: 'Highest complexity of any function' }, 'CC'),
        h('th', { title: 'Instability: outgoing / (incoming + outgoing) module dependencies' }, 'I'),
        h('th', { title: 'Errors' }, 'Err'),
        h('th', { title: 'Warnings' }, 'Warn'))),
      h('tbody', {}, ...rows));
  }

  private renderDeviations(result: ResultDocument): void {
    const all = result.violations;
    const excepted = result.exceptions;
    if (!all.length && !excepted.length) {
      this.deviations.replaceChildren(h('p', { class: 'hint' }, 'No deviations. The code matches the map.'));
      return;
    }
    const counts = new Map<string, number>();
    for (const v of all) counts.set(v.rule, (counts.get(v.rule) ?? 0) + 1);
    if (excepted.length) counts.set(EXCEPTIONS, excepted.length);
    if (this.ruleFilter && !counts.has(this.ruleFilter)) this.ruleFilter = null;
    const chip = (rule: string | null, label: string, count: number) => h('button', {
      type: 'button',
      class: `chip${this.ruleFilter === rule ? ' active' : ''}`,
      onclick: () => {
        this.ruleFilter = rule;
        this.renderDeviations(result);
      },
    }, `${label} ${count}`);
    const shown = all.filter((v) => !this.ruleFilter || v.rule === this.ruleFilter);
    const limit = 400;
    const rows = this.ruleFilter === EXCEPTIONS ? excepted.map((v) => this.exceptedRow(v)) : shown.slice(0, limit).map((v) => this.violationRow(v));
    this.deviations.replaceChildren(...present([
      h('div', { class: 'chips' }, chip(null, 'All', all.length),
        ...[...counts].map(([rule, count]) => chip(rule, RULE_LABELS[rule] ?? rule, count))),
      h('ul', { class: 'violations' }, ...rows),
      this.ruleFilter !== EXCEPTIONS && shown.length > limit ? h('p', { class: 'hint' }, `Showing the first ${limit} of ${shown.length}.`) : null,
    ]));
  }

  private violationRow(v: Violation) {
    const target: BoardSelection = v.file ? { kind: 'file', path: v.file } : { kind: 'module', id: v.module };
    return h('li', {},
      h('button', { type: 'button', onclick: () => this.handlers.onSelect(target) },
        severityTag(v.severity),
        h('span', { class: 'violation-message' }, v.message)),
      v.file ? this.codeLink(`${shortPath(v.file)}${v.line ? `:${v.line}` : ''}`, v.file, v.line) : null);
  }

  private exceptedRow(v: Excepted) {
    return h('li', {},
      h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path: v.file }) },
        exceptedTag(),
        h('span', { class: 'violation-message' }, v.message),
        h('span', { class: 'exception-reason' }, v.reason)),
      this.codeLink(`${shortPath(v.file)}:${v.comment_line}`, v.file, v.comment_line));
  }

  private fileView(result: ResultDocument, path: string): Child[] {
    const file = result.files.find((f) => filesOf(f).includes(path));
    if (!file) return [h('p', { class: 'hint' }, 'That file is not in the latest scan.')];
    const paths = filesOf(file);
    const violations = result.violations.filter((v) => v.file && paths.includes(v.file));
    const excepted = result.exceptions.filter((v) => paths.includes(v.file));
    const crossing = result.edges.flatMap((e) => e.imports.filter((i) => paths.includes(i.source) || paths.includes(i.target)));
    // Only a building of several files has to say which one a line is in.
    const lineLabel = (at: string, line: number) => file.parts.length ? `${at.split('/').pop()}:${line}` : `line ${line}`;
    return [
      h('div', { class: 'eyebrow' }, 'File'),
      // A building of several files goes by its folder: every route's main file has the same name.
      h('h2', { class: 'mono', title: file.path }, file.path.split('/').at(file.parts.length ? -2 : -1)!),
      this.codeLink(file.path, file.path, null, 'block'),
      h('button', { type: 'button', class: 'link', onclick: () => this.handlers.onSelect({ kind: 'module', id: file.module }) }, `In ${moduleLabel(result, file.module)}`),
      ...paths.flatMap((p) => pipelineRoles(result.pipelines, p)).map((role) =>
        h('button', { type: 'button', class: 'link pipeline-link', onclick: () => this.handlers.onSelect({ kind: 'pipeline', id: role.pipeline.id }) }, role.text)),
      ...result.pins.filter((pin) => pin.file && paths.includes(pin.file)).map((pin) =>
        h('button', { type: 'button', class: 'link pin-link', onclick: () => this.handlers.onSelect({ kind: 'pin', id: pin.id }) }, `${pin.way === 'in' ? 'Way in' : 'Way out'}: ${pin.label}`)),
      file.parts.length ? h('h3', {}, 'Parts') : null,
      file.parts.length ? h('ul', { class: 'imports' }, ...file.parts.map((p) =>
        h('li', {}, this.codeLink(p.path.split('/').pop()!, p.path), h('span', { class: 'muted' }, ` ${p.sloc} lines`)))) : null,
      file.parse_error ? h('p', { class: 'hint' }, `Could not parse: ${file.parse_error}`) : null,
      metricGrid([
        ['Lines of code', file.sloc], ['Classes', file.classes], ['Functions and methods', file.functions],
        ['Total complexity', file.complexity], ['Worst function', file.max_complexity],
        ['Imported by', file.fan_in], ['Imports', file.fan_out],
      ]),
      ...this.measured('file', ...paths),
      violations.length ? h('h3', {}, `Deviations (${violations.length})`) : null,
      violations.length ? h('ul', { class: 'violations plain' }, ...violations.map((v) =>
        h('li', {}, severityTag(v.severity), h('span', { class: 'violation-message' }, v.message), v.line ? this.codeLink(lineLabel(v.file!, v.line), v.file!, v.line) : null))) : null,
      excepted.length ? h('h3', {}, `Exceptions (${excepted.length})`) : null,
      excepted.length ? h('ul', { class: 'violations plain' }, ...excepted.map((v) =>
        h('li', {}, exceptedTag(), h('span', { class: 'violation-message' }, v.message), h('span', { class: 'exception-reason' }, v.reason), this.codeLink(lineLabel(v.file, v.comment_line), v.file, v.comment_line)))) : null,
      file.members.length ? h('h3', {}, 'Components') : null,
      file.members.length ? this.membersTable(file) : null,
      crossing.length ? h('h3', {}, 'Imports across modules') : null,
      crossing.length ? this.importList(crossing, paths) : null,
    ];
  }

  private membersTable(file: FileRow) {
    return h('table', { class: 'data' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Name'), h('th', {}, 'Kind'), h('th', { title: 'Lines' }, 'Lines'), h('th', { title: 'Complexity' }, 'CC'))),
      h('tbody', {}, ...file.members.map((m) =>
        h('tr', {},
          h('th', { scope: 'row', class: 'mono', title: `Line ${m.line}` }, this.codeLink(m.name, m.file, m.line), m.exported ? null : h('span', { class: 'muted' }, ' private')),
          h('td', {}, m.kind === 'class' ? `class (${m.methods})` : 'function'),
          h('td', {}, m.lines),
          h('td', {}, m.complexity)))));
  }

  private importList(imports: BoardEdge['imports'], from?: string[]) {
    return h('ul', { class: 'imports' }, ...imports.map((imp) => {
      const other = from?.includes(imp.source) ? imp.target : imp.source;
      const arrow = from?.includes(imp.source) ? '→' : '←';
      const tags = [imp.type_only ? 'type-only' : '', imp.deferred ? 'deferred' : ''].filter(Boolean).join(', ');
      const shown = from ? `${arrow} ${shortPath(other)}` : `${shortPath(imp.source)}:${imp.line} → ${shortPath(imp.target)}`;
      return h('li', {}, h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path: from ? other : imp.source }) },
        h('code', {}, shown), tags ? h('span', { class: 'muted' }, ` ${tags}`) : null),
        this.codeLink(`${shortPath(imp.source)}:${imp.line}`, imp.source, imp.line));
    }));
  }

  private moduleView(result: ResultDocument, id: string): Child[] {
    const node = result.logical.nodes.find((n) => n.id === id);
    const row = result.modules.find((m) => m.id === id);
    const files = result.files.filter((f) => f.module === id).sort((a, b) => b.sloc - a.sloc);
    const components = result.logical.nodes.filter((n) => n.kind === 'component' && n.parent === id);
    const outgoing = result.edges.filter((e) => e.source === id);
    const incoming = result.edges.filter((e) => e.target === id);
    const violations = result.violations.filter((v) => v.module === id);
    const excepted = result.exceptions.filter((v) => v.module === id);
    const edgeRow = (e: BoardEdge, other: string, arrow: string) => h('li', {},
      h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'edge', source: e.source, target: e.target }) },
        `${arrow} ${moduleLabel(result, other)}`,
        h('span', { class: 'muted' }, ` ${STATE_INFO[e.state].label}${e.weight ? `, ${e.weight} imports` : ''}`)));
    return [
      h('div', { class: 'eyebrow' }, node?.zone || 'Module'),
      h('h2', {}, moduleLabel(result, id)),
      isUnplaced(id) ? h('p', { class: 'hint' }, 'Files in no district’s folder. Move them into one, give their folder a district, or add them to `ignore`.') : null,
      node?.folder ? h('code', { class: 'block' }, node.folder) : null,
      node?.analyzed === false ? h('p', { class: 'hint' }, `${node.lang} isn’t scanned yet, so this district stays dark.`) : null,
      components.length ? metricGrid(components.map((c) => [`${c.component} pattern`, c.pattern ?? ''])) : null,
      row && row.analyzed ? metricGrid([
        ['Files', row.files], ['Lines of code', row.sloc.toLocaleString()], ['Classes', row.classes],
        ['Functions and methods', row.functions], ['Worst function complexity', row.max_complexity],
        ['Modules depending on it', row.afferent], ['Modules it depends on', row.efferent],
        ['Instability', row.instability === null ? 'n/a' : row.instability.toFixed(2)],
        ['Errors', row.errors], ['Warnings', row.warnings], ['Exceptions', row.exceptions],
      ]) : null,
      ...this.measured('module', id),
      ...metaRows(node?.meta),
      outgoing.length ? h('h3', {}, 'Depends on') : null,
      outgoing.length ? h('ul', { class: 'imports' }, ...outgoing.map((e) => edgeRow(e, e.target, '→'))) : null,
      incoming.length ? h('h3', {}, 'Depended on by') : null,
      incoming.length ? h('ul', { class: 'imports' }, ...incoming.map((e) => edgeRow(e, e.source, '←'))) : null,
      violations.length ? h('h3', {}, `Deviations (${violations.length})`) : null,
      violations.length ? h('ul', { class: 'violations' }, ...violations.slice(0, 100).map((v) => this.violationRow(v))) : null,
      excepted.length ? h('h3', {}, `Exceptions (${excepted.length})`) : null,
      excepted.length ? h('ul', { class: 'violations' }, ...excepted.map((v) => this.exceptedRow(v))) : null,
      files.length ? h('h3', {}, 'Largest files') : null,
      files.length ? h('ul', { class: 'imports' }, ...files.slice(0, 12).map((f) =>
        h('li', {}, h('button', { type: 'button', onclick: () => this.handlers.onSelect({ kind: 'file', path: f.path }) },
          h('code', {}, shortPath(f.path)), h('span', { class: 'muted' }, ` ${f.sloc} lines`))))) : null,
    ];
  }

  private edgeView(result: ResultDocument, source: string, target: string): Child[] {
    const edge = result.edges.find((e) => e.source === source && e.target === target);
    if (!edge) return [h('p', { class: 'hint' }, 'That link is not in the latest scan.')];
    const info = STATE_INFO[edge.state];
    return [
      h('div', { class: 'eyebrow' }, info.label),
      h('h2', {}, `${moduleLabel(result, source)} → ${moduleLabel(result, target)}`),
      h('p', {}, info.explain),
      edge.weight ? h('h3', {}, `Imports (${edge.weight})`) : null,
      edge.weight ? this.importList(edge.imports) : null,
    ];
  }
}

function matrixCell(edge?: BoardEdge): { symbol: string; cls: string; what: string } {
  if (edge?.state === 'divergence') return { symbol: '✕', cls: 'bad', what: `${edge.weight} imports, not permitted` };
  if (edge?.state === 'convergence') return { symbol: '●', cls: 'live', what: `permitted, ${edge.weight} imports` };
  if (edge?.state === 'absence') return { symbol: '○', cls: 'open', what: 'permitted, never used' };
  if (edge?.state === 'unscanned') return { symbol: '◌', cls: 'copper', what: 'permitted, can’t be seen from imports' };
  return { symbol: '', cls: 'none', what: 'not permitted' };
}

// Legend

export function renderLegend(root: HTMLElement, result: ResultDocument, measurements: Measurement[], encoding: Encoding): void {
  const swatch = (token: Token, style: string, label: string) =>
    h('span', { class: 'legend-item' }, h('i', { class: `swatch ${style}`, style: `--swatch:${color(token)}` }), label);
  const s = result.summary;
  const heights = scaleOf(encoding.height, result.files, measurements);
  const items: Child[] = [
    swatch('used', 'line', 'Permitted and used'),
    s.absences ? swatch('permitted', 'dash', 'Permitted, unused') : null,
    s.unscanned_edges ? swatch('unobservable', 'line', 'Not observable') : null,
    s.divergences ? swatch('critical', 'wire', 'Forbidden import') : null,
    s.unmapped_files ? swatch('critical', 'wire', 'Off the map') : null,
    result.pipelines.length ? swatch('pipeline', 'wire', 'Pipeline, from its way in to what it asks') : null,
    result.pins.length ? swatch('frame', 'pad', 'Way in or out') : null,
    moduleNodes(result).some((m) => m.analyzed === false) ? h('span', { class: 'legend-item' }, 'Hatched: language not scanned') : null,
    h('span', { class: 'legend-sep' }),
    h('span', { class: 'legend-item muted' }, `Height: ${heights.name.toLowerCase()}${heights.measured ? ', lowest where not measured' : ''}`),
  ];
  if (encoding.color === 'conformance') {
    items.push(swatch('clean', 'block', 'Follows every rule'), s.exceptions ? swatch('excepted', 'block', 'Has exceptions') : null, swatch('warning', 'block', 'Has warnings'), swatch('critical', 'block', 'Has errors'));
  } else {
    const colors = scaleOf(encoding.color, result.files, measurements);
    items.push(h('span', { class: 'legend-item' },
      colors.name,
      h('span', { class: 'ramp-label' }, '0'),
      h('span', { class: 'ramp', style: `background:linear-gradient(90deg,${RAMP.map(color).join(',')})`, title: 'Square-root scale, so that one giant file does not flatten the rest' }),
      h('span', { class: 'ramp-label' }, `${colors.max.toLocaleString()}${colors.unit}`)),
    colors.measured ? swatch('unmeasured', 'block', 'Not measured') : null,
    h('span', { class: 'legend-item' }, h('span', { style: `color:${color('critical')}` }, '◆'), 'Has errors'));
  }
  root.replaceChildren(...present(items));
}

// Tooltip

export function tooltipContent(hover: Hover, result: ResultDocument, layout: BoardLayout): Node[] {
  if (hover.kind === 'file' && hover.file) {
    const f = hover.file;
    return [
      h('strong', { class: 'mono' }, shortPath(f.path)),
      ...(f.parts.length ? [h('div', { class: 'muted' }, `${1 + f.parts.length} files`)] : []),
      ...pipelineRoles(result.pipelines, f.path).map((role) => h('div', { class: 'tip-pipeline' }, role.text)),
      h('div', {}, `${f.sloc} lines, ${f.classes} classes, ${f.functions} functions`),
      h('div', {}, `Complexity ${f.complexity}, worst function ${f.max_complexity}`),
      h('div', {}, `Imported by ${f.fan_in}, imports ${f.fan_out}`),
      f.violations ? h('div', { class: 'tip-bad' }, `${f.violations} deviation${f.violations === 1 ? '' : 's'}`) : h('div', { class: 'muted' }, 'No deviations'),
      ...(f.exceptions ? [h('div', {}, `${f.exceptions} exception${f.exceptions === 1 ? '' : 's'}`)] : []),
    ];
  }
  if (hover.kind === 'pin' && hover.pin) {
    const pin = hover.pin;
    return [
      h('strong', {}, pin.label),
      h('div', {}, pin.way === 'in' ? 'A way in: called from outside' : 'A way out: calls an outside system'),
      ...(pin.file ? [h('div', { class: 'mono muted' }, shortPath(pin.file))] : []),
      ...pipelinesOf(result.pipelines, pin.id).map((p) => h('div', { class: 'tip-pipeline' }, p.input === pin.id ? `Feeds ${p.label}` : `Asked by ${p.label}`)),
    ];
  }
  if (hover.kind === 'module' && hover.district) {
    const d = hover.district;
    const row = d.row;
    const lines: Node[] = [h('strong', {}, d.label)];
    if (d.node?.analyzed === false) lines.push(h('div', { class: 'muted' }, `${d.node.lang}: not scanned`));
    else if (row) lines.push(h('div', {}, `${row.files} files, ${row.sloc.toLocaleString()} lines`), h('div', {}, `${row.errors} errors, ${row.warnings} warnings`));
    if (isUnplaced(d.id)) lines.push(h('div', { class: 'muted' }, 'No module claims these files'));
    return lines;
  }
  if (hover.kind === 'edge' && hover.edge) {
    const e = hover.edge;
    const label = (id: string) => layout.districts.find((d) => d.id === id)?.label ?? id;
    const stateText = { convergence: 'Permitted and used', divergence: 'Not permitted', absence: 'Permitted, never used', unscanned: 'Permitted, can’t be seen from imports', unmapped: 'Off the map' }[e.state];
    return [
      h('strong', {}, `${label(e.source)} → ${label(e.target)}`),
      h('div', {}, stateText),
      e.weight ? h('div', {}, `${e.weight} import${e.weight === 1 ? '' : 's'}`) : h('div', { class: 'muted' }, 'No imports'),
    ];
  }
  return [];
}
