// What the live page asks of the editor whose tab it's in. In a plain browser there's no editor, so nothing here happens.

export const embedded = window.parent !== window;

export function openFile(path: string, line: number | null): void {
  if (embedded) window.parent.postMessage({ type: 'open', path, line }, '*');
}

export function onRescan(rescan: () => void): void {
  window.addEventListener('message', (event) => {
    if (event.source === window.parent && event.data?.type === 'rescan') rescan();
  });
}

// A focused frame keeps its keys from the editor, so the editor's shortcuts would stop working over the board.
// Added after the board's own key handling, so a key the board took is not sent on.
export function forwardEditorKeys(): void {
  if (!embedded) return;
  window.addEventListener('keydown', (event) => {
    if (event.defaultPrevented || !(event.ctrlKey || event.metaKey || event.altKey || /^F\d+$/.test(event.key))) return;
    const { key, code, keyCode, ctrlKey, metaKey, altKey, shiftKey, repeat } = event;
    window.parent.postMessage({ type: 'key', event: { key, code, keyCode, ctrlKey, metaKey, altKey, shiftKey, repeat } }, '*');
  });
}
