# Tomography for VS Code

Design the architecture that works for your software, and see at once where the code leaves it.

Tomography checks a codebase against a map of its architecture: which modules exist, what each may
import, how their files are named. This extension shows the result where you work. The board opens
in a tab, and whatever breaks the map shows as a squiggle and in the Problems panel.

![The board in a tab: modules as districts, files as buildings, forbidden imports as red wires](https://raw.githubusercontent.com/F-ONE-Group/tomography/main/docs/images/board.png)

It reads Python, TypeScript and CSS. The analyzer is inside the extension, so there is nothing
else to install, and it reads source code without running it.

## Getting started

1. Open your project and run **Tomography: Draft a Map from This Codebase** from the Command
   Palette. It writes `tomography.yaml`: a module for each folder, and every import between
   modules that exists today permitted.
2. Run **Tomography: Open Board**, or click the score in the status bar.
3. Edit the map until it says what the architecture should be. Take out an import you don't want,
   and every file that makes it turns red, on the board and in the Problems panel.

[Writing the map](https://github.com/F-ONE-Group/tomography/blob/main/docs/map.md) has every key,
and [the rules](https://github.com/F-ONE-Group/tomography/blob/main/docs/rules.md) says what each
one catches and why you would want it.

## What it does

- **The board.** Each module is a district where your map put it, and each file a building. An
  import the map permits is a trace on the board, and one it doesn't is a red wire. Click anything
  to inspect it. Double-click a building, or click a `file:line` in the side panel, to open that
  code beside the board.
- **Findings as you work.** A change to a scanned file, the map or the theme checks the project
  again. Findings appear as squiggles and in the Problems panel, each with the rule it breaks.
- **The score in the status bar.** The share of files that break no rule. Click it to open the board.
- **Your own look.** **Tomography: Edit the Board's Theme** writes `tomography.css` beside the map,
  with every colour and font of the board ready to change, and opens it.

| Command | What it does |
|---|---|
| Tomography: Open Board | Opens the board in a tab |
| Tomography: Check Now | Checks the project again |
| Tomography: Draft a Map from This Codebase | Writes a first `tomography.yaml` |
| Tomography: Edit the Board's Theme | Writes `tomography.css` and opens it |

## With CI and coding agents

The same check runs from the command line, for CI and for coding agents:
`npm install -D @f-one/tomography`, then `npx tomography check`. See
[the command](https://github.com/F-ONE-Group/tomography/blob/main/docs/command.md).

When the project has installed the command itself, in a `.venv` or in `node_modules`, in the
workspace folder or one folder down, the extension runs that one and not its own. It is the one
the project's CI runs, so the editor and CI agree. The `tomography.command` setting names another.

In a workspace that isn't trusted, only the command inside the extension runs.

## Settings

| Setting | Default | What it is |
|---|---|---|
| `tomography.map` | `tomography.yaml` | The project's map, relative to the workspace folder |
| `tomography.command` | empty | The path to the command, when it is neither in the project nor the extension's own |

Tomography is built by [F-One](https://f-one.group) and is open source under the MIT licence.
