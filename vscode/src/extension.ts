import { execFile } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, basename, isAbsolute, join } from 'node:path';
import * as vscode from 'vscode';
import { Board } from './board';
import { Problems } from './problems';
import { bundledCommand, chooseCommand, MAP_NAME, projectArguments } from './project';

export interface Project {
  root: string;
  map: string;
  command: string;
}

const CHECK_DELAY_MS = 800;
const SCANNED_FILES = '**/*.{py,ts,tsx,mts,cts,css}';
const NO_COMMAND =
  'This build of the extension has no analyzer in it. Install the `tomography` command in the project, or point tomography.command at one.';

/** A workspace folder with the map it has or would have, and the command that runs for it. */
interface Candidate {
  folder: vscode.WorkspaceFolder;
  map: string;
  command: string | undefined;
}

function candidates(bundled: string | undefined): Candidate[] {
  return (vscode.workspace.workspaceFolders ?? [])
    .filter((folder) => folder.uri.scheme === 'file')
    .map((folder) => {
      const root = folder.uri.fsPath;
      const settings = vscode.workspace.getConfiguration('tomography', folder.uri);
      const mapSetting = settings.get<string>('map') || MAP_NAME;
      return {
        folder,
        map: isAbsolute(mapSetting) ? mapSetting : join(root, mapSetting),
        command: chooseCommand({ setting: settings.get<string>('command'), root, bundled, trusted: vscode.workspace.isTrusted }),
      };
    });
}

type Found = { project: Project } | { problem: string } | null;

/** The first workspace folder with a map. No map at all means this isn't a Tomography project yet, and the extension keeps quiet. */
function findProject(bundled: string | undefined): Found {
  const mapped = candidates(bundled).find((candidate) => existsSync(candidate.map));
  if (!mapped) return null;
  if (!mapped.command) return { problem: `${mapped.folder.name} has a map, but there is nothing to check it with. ${NO_COMMAND}` };
  return { project: { root: mapped.folder.uri.fsPath, map: mapped.map, command: mapped.command } };
}

/** Runs the command to its end. Gives what it printed, or fails with what it said went wrong. */
function run(command: string, args: string[], cwd: string): Promise<string> {
  return new Promise((resolve, reject) => {
    execFile(command, args, { cwd, windowsHide: true }, (error, stdout, stderr) => {
      if (error) reject(new Error(stderr.trim() || error.message));
      else resolve(stdout);
    });
  });
}

class Session implements vscode.Disposable {
  private problems: Problems;
  readonly board: Board;
  private disposables: vscode.Disposable[] = [];
  private timer: NodeJS.Timeout | undefined;

  constructor(readonly project: Project, status: vscode.StatusBarItem, log: vscode.OutputChannel) {
    this.problems = new Problems(project, status, log);
    this.board = new Board(project, log);
    const later = () => {
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.check(), CHECK_DELAY_MS);
    };
    // Files, not saves: a rename, a checkout or generated code changes the result as well.
    // The theme and the measurements sit beside the map or under the root, and change what the board shows.
    for (const pattern of [
      new vscode.RelativePattern(vscode.Uri.file(project.root), SCANNED_FILES),
      new vscode.RelativePattern(vscode.Uri.file(dirname(project.map)), `{${basename(project.map)},tomography.css}`),
    ]) {
      const watcher = vscode.workspace.createFileSystemWatcher(pattern);
      this.disposables.push(watcher, watcher.onDidChange(later), watcher.onDidCreate(later), watcher.onDidDelete(later));
    }
    this.problems.check();
  }

  check(): void {
    this.problems.check();
    this.board.rescan();
  }

  dispose(): void {
    clearTimeout(this.timer);
    for (const disposable of this.disposables) disposable.dispose();
    this.problems.dispose();
    this.board.dispose();
  }
}

export function activate(context: vscode.ExtensionContext): void {
  const log = vscode.window.createOutputChannel('Tomography');
  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left);
  const bundled = bundledCommand(context.extensionPath);
  status.command = 'tomography.openBoard';
  let session: Session | null = null;
  let problem: string | null = null;

  const start = () => {
    session?.dispose();
    session = null;
    problem = null;
    const found = findProject(bundled);
    if (!found) {
      status.hide();
    } else if ('problem' in found) {
      problem = found.problem;
      status.text = '$(circuit-board) Tomography: nothing to check with';
      status.tooltip = found.problem;
      status.show();
    } else {
      status.text = '$(sync~spin) Tomography';
      status.tooltip = 'Checking the project';
      status.show();
      session = new Session(found.project, status, log);
    }
  };

  /** Drafts a map for a workspace folder that has none, from its code as it is, and opens the board on it. */
  const draftMap = async () => {
    if (session) {
      void vscode.window.showInformationMessage(`This workspace has a map already: ${session.project.map}`);
      return;
    }
    const unmapped = candidates(bundled);
    if (!unmapped.length) {
      void vscode.window.showInformationMessage('Open a folder first: a map is drafted from the code in it.');
      return;
    }
    const chosen = unmapped.length === 1 ? unmapped[0] : (await vscode.window.showQuickPick(unmapped.map((candidate) => ({ label: candidate.folder.name, candidate })), { title: 'Draft a map for which folder?' }))?.candidate;
    if (!chosen) return;
    if (!chosen.command) {
      void vscode.window.showErrorMessage(NO_COMMAND);
      return;
    }
    const root = chosen.folder.uri.fsPath;
    try {
      const said = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: 'Tomography is reading the code' }, () =>
        run(chosen.command!, ['--map', chosen.map, '--root', root, 'init'], root),
      );
      log.appendLine(said);
    } catch (error) {
      void vscode.window.showErrorMessage(`Tomography couldn't draft a map: ${(error as Error).message}`);
      return;
    }
    start();
    await vscode.window.showTextDocument(vscode.Uri.file(chosen.map), { preview: false });
    void (session as Session | null)?.board.open();
    void vscode.window.showInformationMessage('The map describes the code as it is and forbids nothing yet. Take out the uses you don\'t want under rules.imports, and the board will show them.');
  };

  const whenReady = (action: (ready: Session) => void) => async () => {
    if (session) return action(session);
    if (problem) return void vscode.window.showInformationMessage(problem);
    const draft = 'Draft a map';
    const picked = await vscode.window.showInformationMessage(`This workspace has no ${MAP_NAME}. Tomography can draft one from the code as it is.`, draft);
    if (picked === draft) await draftMap();
  };

  /** Writes the theme file beside the map, where there is none yet, and opens it. */
  const addTheme = whenReady(async (ready) => {
    const { project } = ready;
    const theme = join(dirname(project.map), 'tomography.css');
    try {
      if (!existsSync(theme)) await run(project.command, [...projectArguments(project), 'theme'], project.root);
      await vscode.window.showTextDocument(vscode.Uri.file(theme), { preview: false });
    } catch (error) {
      void vscode.window.showErrorMessage(`Tomography couldn't write a theme file: ${(error as Error).message}`);
    }
  });

  context.subscriptions.push(
    log,
    status,
    { dispose: () => session?.dispose() },
    vscode.commands.registerCommand('tomography.openBoard', whenReady((ready) => void ready.board.open())),
    vscode.commands.registerCommand('tomography.check', whenReady((ready) => ready.check())),
    vscode.commands.registerCommand('tomography.init', draftMap),
    vscode.commands.registerCommand('tomography.theme', addTheme),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('tomography')) start();
    }),
    vscode.workspace.onDidChangeWorkspaceFolders(start),
    vscode.workspace.onDidGrantWorkspaceTrust(start),
  );
  // A map made outside the editor, by the command or a checkout, starts the extension too.
  for (const folder of vscode.workspace.workspaceFolders ?? []) {
    const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(folder, MAP_NAME));
    context.subscriptions.push(watcher, watcher.onDidCreate(() => session ?? start()), watcher.onDidDelete(start));
  }
  start();
}

export function deactivate(): void {}
