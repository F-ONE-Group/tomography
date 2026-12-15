// The standalone page: one file with a result document inside it, for a board that needs no server.

import './tomography-board.ts';
import type { ResultDocument } from './types.ts';

const board = document.querySelector('tomography-board')!;
// Whatever makes the file puts a result document where this tag has `null`.
const result = JSON.parse(document.querySelector('#tomography-data')!.textContent || 'null') as ResultDocument | null;

const theme = new URLSearchParams(location.search).get('theme');
if (theme) board.setAttribute('theme', theme);
board.result = result;
if (result) {
  const s = result.summary;
  document.querySelector('#status')!.textContent = `${result.map}: ${s.files.toLocaleString()} files, ${s.errors} errors, ${s.warnings} warnings, ${s.exceptions} exceptions`;
}
