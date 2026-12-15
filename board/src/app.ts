// The live page: a board, with the map, the codebase and the Scan button in its toolbar. The local server
// hosts it and VS Code frames it. It asks the server for the maps and for a result, and the board draws it.

import { embedded, forwardEditorKeys, onRescan, openFile } from './host.ts';
import './tomography-board.ts';
import type { ResultDocument } from './types.ts';

const MAP_KEY = 'tomography.map';

function remembered(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function remember(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Private windows can refuse storage; the app works without it.
  }
}

async function api<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(path, body === undefined ? undefined : {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  const data = await response.json();
  if (!response.ok) throw new Error(data.error ?? `Request failed (${response.status})`);
  return data as T;
}

const linked = new URLSearchParams(location.search);

const state = {
  mapName: linked.get('map') ?? remembered(MAP_KEY) ?? '',
  root: linked.get('root') ?? '',
  requestId: 0,
};

const board = document.querySelector('tomography-board')!;
const mapSelect = document.querySelector<HTMLSelectElement>('#map-select')!;
const rootInput = document.querySelector<HTMLInputElement>('#root-input')!;
const status = document.querySelector<HTMLElement>('#status')!;

function setStatus(text: string, isError = false): void {
  status.textContent = text;
  status.classList.toggle('error', isError);
  status.title = text;
}

async function reflect(): Promise<void> {
  const id = ++state.requestId;
  setStatus('Scanning…');
  try {
    const result = await api<ResultDocument>('/api/reflect', { map: state.mapName, root: state.root });
    if (id !== state.requestId) return;
    board.result = result;
    const s = result.summary;
    setStatus(`${s.files.toLocaleString()} files, ${s.errors} errors, ${s.warnings} warnings, ${s.exceptions} exceptions`);
  } catch (error) {
    if (id !== state.requestId) return;
    // The last good board stays up.
    setStatus((error as Error).message, true);
  }
}

async function start(): Promise<void> {
  try {
    const { maps, root } = await api<{ maps: string[]; root: string }>('/api/maps');
    state.root ||= root;
    rootInput.value = state.root;
    if (!maps.includes(state.mapName)) state.mapName = maps[0];
    mapSelect.replaceChildren(...maps.map((name) => new Option(name, name, false, name === state.mapName)));
    await reflect();
  } catch (error) {
    setStatus(`Cannot reach the server: ${(error as Error).message}`, true);
  }
}

mapSelect.onchange = () => {
  state.mapName = mapSelect.value;
  remember(MAP_KEY, state.mapName);
  void reflect();
};

document.querySelector<HTMLFormElement>('#scan-form')!.onsubmit = (event) => {
  event.preventDefault();
  state.root = rootInput.value.trim();
  void reflect();
};

// A tab in an editor belongs to the open project, so it has no map or codebase to choose.
document.querySelector<HTMLElement>('#map-field')!.hidden = embedded;
rootInput.hidden = embedded;

const theme = linked.get('theme');
if (theme) board.setAttribute('theme', theme);

board.addEventListener('tomography-open', (event) => openFile(event.detail.path, event.detail.line));
onRescan(() => void reflect());
forwardEditorKeys();

// A handle for poking at the app from the console and from browser tests.
Object.assign(window, { tomography: { state, board } });
void start();
