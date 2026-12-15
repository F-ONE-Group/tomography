// Runs `tomography check` and shows what it finds in the Problems panel and the status bar.

import { spawn, type ChildProcess } from 'node:child_process';
import * as vscode from 'vscode';
import { byFile, projectArguments, scoreText, type Report, type Violation } from './project';
import type { Project } from './extension';

const SEVERITY = {
  error: vscode.DiagnosticSeverity.Error,
  warning: vscode.DiagnosticSeverity.Warning,
};

function diagnostic(violation: Violation): vscode.Diagnostic {
  const line = Math.max((violation.line ?? 1) - 1, 0);
  const found = new vscode.Diagnostic(new vscode.Range(line, 0, line, Number.MAX_SAFE_INTEGER), violation.message, SEVERITY[violation.severity]);
  found.source = 'Tomography';
  found.code = violation.rule;
  return found;
}

export class Problems implements vscode.Disposable {
  private diagnostics = vscode.languages.createDiagnosticCollection('tomography');
  private running: ChildProcess | null = null;

  constructor(private project: Project, private status: vscode.StatusBarItem, private log: vscode.OutputChannel) {}

  check(): void {
    // A newer change makes a check in progress out of date.
    this.running?.kill();
    const { command, root } = this.project;
    // The baseline is for CI's gate. The editor shows every finding, known or not.
    const child = spawn(command, [...projectArguments(this.project), 'check', '--no-baseline', '--format', 'json'], { cwd: root, windowsHide: true });
    this.running = child;
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    child.stdout.on('data', (chunk: Buffer) => out.push(chunk));
    child.stderr.on('data', (chunk: Buffer) => err.push(chunk));
    child.on('error', (error) => this.fail(child, error.message));
    child.on('close', (code) => {
      // 1 only means the check found errors.
      if (code === 0 || code === 1) this.show(child, JSON.parse(Buffer.concat(out).toString('utf-8')));
      else this.fail(child, Buffer.concat(err).toString('utf-8').trim() || `tomography check exited with ${code}`);
    });
  }

  private show(child: ChildProcess, report: Report): void {
    if (child !== this.running) return;
    this.running = null;
    this.diagnostics.clear();
    for (const [path, violations] of byFile(this.project.root, this.project.map, report.violations)) {
      this.diagnostics.set(vscode.Uri.file(path), violations.map(diagnostic));
    }
    const { errors, warnings, exceptions } = report.summary;
    this.status.text = `$(circuit-board) ${scoreText(report)}`;
    this.status.tooltip = `${errors} errors, ${warnings} warnings, ${exceptions} exceptions. Open the board.`;
    this.status.backgroundColor = undefined;
  }

  private fail(child: ChildProcess, message: string): void {
    if (child !== this.running) return;
    this.running = null;
    this.log.appendLine(message);
    this.status.text = '$(circuit-board) Tomography: check failed';
    this.status.tooltip = message;
    this.status.backgroundColor = new vscode.ThemeColor('statusBarItem.errorBackground');
  }

  dispose(): void {
    this.running?.kill();
    this.running = null;
    this.diagnostics.dispose();
  }
}
