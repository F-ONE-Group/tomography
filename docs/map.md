# Writing the map

The map is `tomography.yaml` at the root of the codebase. It says what the architecture should be:
the modules, where each lives, what each may use, and where each stands on the board. This page
has every key. [The rules](rules.md) says what each rule is for.

## Starting one

```
tomography init
```

`init` drafts a map from the code as it is: a module for each folder of sources, and every use
between two modules that exists today permitted. It describes the code and forbids nothing yet.
The map starts to say something once you take out the uses you don't want, give modules the names
their files should have, and place them on the board the way you think about the system. Files
that fit no module are listed under `ignore` with a note, so the first check shows only real
findings, such as import cycles.

`tomography schema map` prints the map's JSON Schema, which an editor can validate against. A key
the map doesn't know is refused, so a typo can't silently switch a rule off.

## Every key

The example reads top to bottom in the direction imports may flow, so an upward wire is wrong at a
glance. Positions are yours to set: nothing rearranges them. Two districts that face each other
across a free line get a straight wire, so a map does well to keep to a grid of rows and columns,
with a lane wherever a wire has to pass a layer.

```yaml
zones:                      # frames on the board, which can't overlap
  backend: {at: [30, 16], size: [40, 20]}
modules:
  - id: repos
    label: Repos
    zone: backend           # the zone it's in, and must fit inside
    lang: python            # python, typescript or css are read; for another language see languages.md
    folder: app/repos       # one folder, relative to the codebase root
    entry: true             # optional: a public API, so importing through it counts as importing it
    components:             # name patterns for what's inside, one or a list; {Pascal}, {camel} and {kebab} match a whole word
      file: "*_repo.py"
      class: ["*Repo", "*Error"]
    at: [34, 20]            # board position, in grid units
    size: [12, 8]
    meta: {team: platform}  # yours: passed on and never read

rules:
  imports:                  # anything not listed here is a divergence
    repos: [db_models, types, config]
  external_deny:            # third-party packages a module must not use
    handlers: [sqlalchemy]
  forbid_files:             # files that must not exist
    - {glob: "web/routes/**/*.css", why: "pages have no CSS"}
    - {glob: "web/routes/**/-*/**", except: "web/routes/**/-components/{Pascal}.tsx", why: "one folder, of components"}
  forbid_imports:           # files a module must not import, even from a module it may use
    routes:
      - {glob: "**/*.css", why: "pages have no CSS"}
  single_use:               # a component must be reached by this many files of another module
    composed: {used_by: routes, min: 2}
  visible_to:               # files only some may import, besides their own module
    - {glob: "app/clients/model_client.py", only: ["pipeline:*"], why: "what asks a model is measured"}
  pinned: [clients]         # modules whose every file needs a pin
  shape:                    # most exported classes and functions per file
    repos: {max_classes: 1, max_functions: 0}
  subclasses:               # names that hold wherever the class is
    BaseModel: "*Schema"
  one_building:             # a main file and the parts around it are drawn as one building; parts are paths from its folder
    routes: {main: ["route.tsx", "index.tsx"], parts: "-*"}
  limits: {file_lines: 200, function_lines: 40, complexity: 10}  # for `tomography complexity`

links:                      # what one module uses of another without importing it
  - from: api_clients       # names on both sides are paired by the {key} they share
    to: controllers
    match:
      from: {export: "get{key}Url"}
      to: {decorated: [get, post, put, patch, delete]}
  - {from: components, to: tokens}   # no match: permitted, and nothing can confirm it

pins:                       # where the code meets the outside, drawn beyond the edge of the zone
  - {id: mail, label: Mail, way: in, file: app/handlers/mail_handler.py}     # a way in: what an outside system calls
  - {id: model, label: Model, way: out, file: app/clients/model_client.py}   # a way out: what calls one
  - {id: browser, label: Browser, way: in, module: routes, side: left}       # a whole module; side is top, bottom, left or right

pipelines:                  # chains of stages run in order: none imports a later one
  - id: matching
    label: Matching
    input: mail                                   # the pin what it processes comes in by
    runner: app/services/matching_service.py      # what runs the stages
    stages:                                       # in the order they run, one file each
      - {id: extractor, file: app/services/extractor_service.py}
      - {id: resolver, file: app/services/resolver_service.py}
    files:                                        # what else it is made of, by a role you name; each has to exist
      evaluation: app/scripts/match_eval.py
    meta: {label_tables: [messages]}              # yours: passed on and never read

measurements:               # globs of the files your project writes its measured numbers to
  - "app/data/*.metrics.json"

ignore: ["**/tests/**"]
roots: ["src"]              # where Python imports start from, if not the root
notes:                      # optional: labels on the board, and dashed lines with `to`
  - {text: "→ database", at: [60, 24]}
  - {at: [30, 0], to: [30, 40]}
meta: {owner: logistics}    # yours: passed on and never read
```

A key the map doesn't know is refused, so a typo can't silently switch a rule off.

## Modules

One district is one folder, with everything in it, so a component's CSS belongs with
the component. A district can't be a file, a glob or part of a folder, and two districts can't
overlap: the map is refused. If a folder's children are districts, the rest of that level should
be too, and any that aren't get a `level-split` warning. Files directly in a folder that's split
this way, or in a folder with no district, show as unplaced. An unplaced file is an error: give it
a district, or say the map doesn't cover it with `ignore`.

Name patterns cover a district's whole folder, except a Python `_folder`. That is a district's own
workings: its names are free, and importing it from outside the folder holding it is an error.

A TypeScript import usually counts as reaching the file that declares the name, not the barrel it
came through. Mark a district `entry: true` when its barrel is the point: importers then depend on
that district alone, and importing past it is a divergence, unless the map also permits it. The
same goes for a Python `from package import X`, which reaches the file `__init__.py` got X from.

## Links

A link is a use that imports don't show, and it is permitted like an import. With
`match`, each side has a selector: `export`, `function` or `class` with a name pattern, and
optionally `decorated`, a list of decorator names. `{key}` in a pattern is the part of the name
both sides share, and without it the whole name is the key. Keys are compared whatever their case
and separators, so `listOrders`, `list_orders` and `ListOrders` are one. Each pair of names that
match counts as an import between their files. A name on the `from` side with no counterpart is an
error, and one on the `to` side a warning (`unmatched-link`). The example ties the functions an
OpenAPI generator writes to the route handlers they are named after, so a path runs from a page to
the database. A link with no `match` is drawn and never confirmed.

## Pins

A pin is where the code meets the outside: a way in is the file an outside system calls,
a way out is the file that calls one. It sits beyond the edge of its file's zone, on the top for a
way in and the bottom for a way out unless `side` says otherwise, in line with its building, so put
the district at that edge. A pin's file has to be on the map (`pin-file`). A module under `pinned`
is a connector: each of its files needs a pin (`unpinned`), and its buildings stand in one row,
each over its pad.

## Pipelines

A pipeline is a chain of files run in order: each stage is one file. The check
holds the code to it: every file it names exists (`pipeline-file`), and a stage imports no later
stage (`stage-order`). A file is a stage or a runner of one pipeline only. Its `input` is a pin
that is a way in, and the ways out it asks are read from the imports of its stages and its runner.

## Measurements

The numbers on the board that the scan didn't count are the project's own. It
writes them to JSON files and names them under `measurements`:

```json
{"measurements": [
  {"of": "pipeline:matching", "title": "Live", "measured_at": "2026-11-26T17:36+00:00",
   "numbers": [{"label": "mails processed", "value": 17000},
               {"label": "corrected by a person", "value": 3, "bad": true}]},
  {"of": "file:app/services/extractor_service.py", "title": "Tests", "measured_at": "2026-11-26",
   "numbers": [{"label": "coverage", "value": 62.5, "unit": "%"}]}
]}
```

`of` says what was measured: `file:`, `module:`, `pin:`, `pipeline:` or `stage:` and its path or
id. `bad` marks a count of what went wrong. A file that can't be read, or measures something the
map doesn't have, is an error (`measurement-file`) and none of its numbers are shown.

## Meta

The map, a module, a pin, a pipeline and a stage each take a `meta` mapping. Tomography
passes it into the result and shows it, and never reads it. It is where your own tools keep what
they need to know about the same things, so that a pipeline is described in one place.
