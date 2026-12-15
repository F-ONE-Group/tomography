---
name: tomography
description: Work in a codebase that has a tomography.yaml, or set one up. Use before creating or moving a file (to learn which module it belongs to, what it must be called and what it may import), after editing code (to check it against the map), when a check fails, when asked to write or change the map, and when asked to show the architecture board in an app or a dashboard.
---

# Tomography

Tomography checks a codebase against a map of the architecture it should have. The map is
`tomography.yaml` at the root of the project. The `tomography` command reads source text, never
runs it, and reports where the code and the map differ. Run it as `tomography`, or `npx tomography`
in a project that installed it with npm.

## While writing code

1. **Before creating or moving a file, ask what it will be held to.** The path does not have to exist.

   ```
   tomography show backend/services/invoice_service.py
   ```

   This prints the module the file would be in, the name patterns for its file, classes and
   functions, what it may import, and who may import it. If it says the file would be unplaced,
   pick a folder that is a module instead: do not add a module to the map to make room.

2. **After editing, check the files you touched.**

   ```
   tomography check path/to/file.py path/to/folder
   ```

   Each finding is one line: `path:line: severity[rule] message`. Exit code 0 means no errors in
   those paths, 1 means errors, 2 means the command could not run (the message says why).

3. **Before you say the work is done, run the whole check:** `tomography check`. A change in one
   file can cause a finding in another, such as an import cycle or a component that lost its second
   user, and only the whole check sees those.

4. **For a rule you do not know,** `tomography explain <rule>` says what it means, how to fix it
   and whether a comment can excuse it. `tomography explain` lists every rule.

## When the check fails

Fix the code. The map is the architecture someone decided on, and the finding says the code left it.

- Do not edit `tomography.yaml` to make a finding go away unless the user asked for the
  architecture to change. If you think the map is what is wrong, say so and stop.
- Do not run `tomography check --update-baseline`. The baseline is the list of errors the project
  agreed to live with for now, and adding to it is the project's decision. It may only get shorter:
  when you fix an error it lists, run `--update-baseline` to take it off, and say that you did.
- Do not add a `tomography-allow` comment on your own judgement. An exception is permanent and
  carries a reason a person stands behind. If the code has a good reason to break a rule, propose
  the comment and its reason to the user. Its form is `tomography-allow <rule>: <reason>` on the
  line or the line above, or `tomography-allow-file <rule>: <reason>` for the file itself.
- `known[...]` lines are in the baseline and do not fail the check. `allowed[...]` lines are
  exceptions. Leave both alone unless your task is about them.

`tomography complexity` lists what goes over the map's size and complexity limits. Those are for a
reviewer to weigh, and nothing fails on them. Do not reshape code only to get under a limit.

## Writing or changing a map

For a project with no map, `tomography init` drafts one from the code as it is: a module for each
folder, and every use between modules that exists today permitted. That draft describes the code
and forbids nothing. Turning it into the intended architecture is a conversation with the user:

1. Ask what the layers or parts of the system are meant to be, and which may use which.
2. Under `rules.imports`, take out the uses that should not be permitted. The board and the check
   then show them as divergences.
3. Give modules the name patterns their files should have, under `components`.
4. Place modules on the board with `at` and `size` so that it reads top to bottom in the direction
   imports flow. Keep to a grid of rows and columns, with modules of the same size where you can,
   and leave a free lane between rows for wires. Zones are frames around groups of modules and
   must not overlap.
5. Run `tomography check` after each change to the map. A map with a mistake in it is refused with
   every problem listed.

`tomography schema map` prints the JSON Schema of the map, which is the full reference. The parts:

| Key | What it says |
|---|---|
| `modules` | Each is one folder with everything in it: `id`, `folder`, `lang`, `zone`, `components`, `at`, `size`. Two modules cannot share or nest folders |
| `rules.imports` | What each module may use. Anything else is a divergence |
| `rules.external_deny` | Third-party packages a module must not import |
| `rules.shape`, `rules.subclasses` | How many classes and functions a file may export, and names for subclasses of a base class |
| `rules.forbid_files`, `rules.forbid_imports` | Files that must not exist or be imported, each with a `why` |
| `rules.visible_to` | Files only some may import: `only: ["pipeline:*", "module:x", "file:glob"]` |
| `links` | A use imports do not show, such as an API client calling a route. With `match`, names on both sides are paired by the `{key}` they share |
| `pins` | Where the code meets the outside: a way `in` or a way `out` |
| `pipelines` | A chain of stages run in order. No stage imports a later one |
| `measurements` | Globs of JSON files with numbers the project measured, shown on the board |
| `meta` | Anything the project's own tools want to keep in the map. Tomography passes it on and never reads it |
| `ignore` | Globs of what the map leaves out |

A file that no module holds is an error. Give its folder a module, or list it under `ignore`.

## Showing the result somewhere

- **The board in a browser:** `tomography serve`.
- **The board in an app or a dashboard:** scan in CI and ship the result with the app. The app
  never scans, because it has no source code to read.

  ```
  tomography export -o public/tomography.json        # the result document
  tomography export --html -o board.html             # or one page that needs nothing else
  ```

  ```html
  <script type="module">import '@f-one/tomography-board';</script>
  <tomography-board src="/tomography.json" theme="auto" style="height: 80vh"></tomography-board>
  ```

  The element fires `tomography-select` and `tomography-open` (with `detail: {path, line}`), and
  the app decides what opening a file means. Its colours and fonts are CSS custom properties,
  `--tomography-…`, set on the element or above it. `tomography theme` writes a file listing all
  of them. Live numbers from the app go in through its `measurements` property, in the shape the
  result's own `measurements` have.

- **Your own table, badge or chart:** read the result document. `tomography schema result` prints
  its schema. `summary` has the counts and the conformance score, `violations` the findings,
  `modules` and `files` the numbers per module and per file. Build these in the app's own
  components. Do not try to redraw the board: use the element.

## A language Tomography does not read

Python, TypeScript and CSS are read. For any other language, write a facts document for its files
and pass it with `--facts file.json`. `tomography schema facts` prints the format: for each file its
path, language, classes, functions, and its imports already followed to a file of the codebase or
named as an outside package. Those files are then held to the map like any other.
