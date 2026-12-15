// The board in a tab. The page comes from `tomography serve`, so it matches the version of the command that checks the project; this is only the frame around it.

import { spawn, type ChildProcess } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import * as vscode from 'vscode';
import { insideRoot, projectArguments } from './project';
import type { Project } from './extension';

function startServer(project: Project, log: vscode.OutputChannel): Promise<{ server: ChildProcess; url: string }> {
  return new Promise((resolve, reject) => {
    const server = spawn(project.command, [...projectArguments(project), 'serve', '--port', '0'], { cwd: project.root, windowsHide: true });
    let errors = '';
    server.stderr.on('data', (chunk: Buffer) => {
      errors += chunk.toString('utf-8');
      log.append(chunk.toString('utf-8'));
    });
    server.stdout.on('data', (chunk: Buffer) => {
      const url = /http:\/\/\S+/.exec(chunk.toString('utf-8'))?.[0];
      if (url) resolve({ server, url });
    });
    server.on('error', reject);
    server.on('exit', (code) => reject(new Error(errors.trim() || `tomography serve exited with ${code}`)));
  });
}

function frameHtml(url: vscode.Uri): string {
  const nonce = randomBytes(16).toString('hex');
  const origin = `${url.scheme}://${url.authority}`;
  return `<!doctype html>
<html>
  <head>
    <meta charset="utf-8" />
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src ${origin}; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'" />
    <style>html, body, iframe { margin: 0; padding: 0; width: 100%; height: 100%; border: 0; overflow: hidden; display: block; }</style>
  </head>
  <body>
    <iframe id="board" src="${url.toString(true)}"></iframe>
    <script nonce="${nonce}">
      const vscode = acquireVsCodeApi();
      const board = document.getElementById('board');
      window.addEventListener('message', ({ source, data }) => {
        if (source !== board.contentWindow) board.contentWindow.postMessage(data, '*');
        else if (data?.type === 'key') window.dispatchEvent(new KeyboardEvent('keydown', data.event));
        else vscode.postMessage(data);
      });
    </script>
  </body>
</html>`;
}

export class Board implements vscode.Disposable {
  private panel: vscode.WebviewPanel | null = null;
  private server: ChildProcess | null = null;

  constructor(private project: Project, private log: vscode.OutputChannel) {}

  async open(): Promise<void> {
    if (this.panel) {
      this.panel.reveal();
      return;
    }
    const panel = vscode.window.createWebviewPanel('tomography.board', 'Tomography Board', vscode.ViewColumn.Active, {
      enableScripts: true,
      // Building the board again takes a while, so it stays up in a background tab.
      retainContextWhenHidden: true,
      localResourceRoots: [],
    });
    this.panel = panel;
    panel.onDidDispose(() => this.closed());
    panel.webview.onDidReceiveMessage((message) => this.received(message));
    try {
      const { server, url } = await startServer(this.project, this.log);
      if (this.panel !== panel) {
        server.kill();
        return;
      }
      this.server = server;
      panel.webview.html = frameHtml(await vscode.env.asExternalUri(vscode.Uri.parse(url)));
    } catch (error) {
      panel.dispose();
      void vscode.window.showErrorMessage(`Tomography can't start the board: ${(error as Error).message}`);
    }
  }

  rescan(): void {
    void this.panel?.webview.postMessage({ type: 'rescan' });
  }

  private received(message: { type?: string; path?: unknown; line?: unknown }): void {
    if (message?.type !== 'open') return;
    const path = insideRoot(this.project.root, message.path);
    if (path) void this.show(path, typeof message.line === 'number' ? message.line : null);
  }

  private async show(path: string, line: number | null): Promise<void> {
    // Beside would walk one group further right with every click, once focus has moved to the code.
    const other = vscode.window.tabGroups.all.find((group) => group.viewColumn !== this.panel?.viewColumn);
    const at = new vscode.Position(Math.max((line ?? 1) - 1, 0), 0);
    try {
      await vscode.window.showTextDocument(vscode.Uri.file(path), { viewColumn: other?.viewColumn ?? vscode.ViewColumn.Beside, selection: new vscode.Range(at, at) });
    } catch (error) {
      void vscode.window.showErrorMessage(`Tomography can't open ${path}: ${(error as Error).message}`);
    }
  }

  private closed(): void {
    this.panel = null;
    this.server?.kill();
    this.server = null;
  }

  dispose(): void {
    this.panel?.dispose();
    this.closed();
  }
}
