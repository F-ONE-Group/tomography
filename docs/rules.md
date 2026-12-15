# The rules

Every rule Tomography can enforce: what it catches, why you would want it, and what in the map
turns it on. A rule the map doesn't ask for finds nothing, so a map starts small and grows a rule
at a time. [Writing the map](map.md) has the syntax of each key.

`tomography explain` lists the rules from the command line, and `tomography explain <rule>` says
how to fix what one finds.

| Rule | Severity | Turned on by | A comment can excuse it |
|---|---|---|---|
| [`forbidden-import`](#forbidden-import) | error | `rules.imports`, `rules.forbid_imports` | yes |
| [`import-cycle`](#import-cycle) | error | always | yes, for the file |
| [`private-import`](#private-import) | error | always, Python | yes |
| [`external-import`](#external-import) | error | `rules.external_deny` | yes |
| [`visibility`](#visibility) | error | `rules.visible_to` | yes |
| [`unmatched-link`](#unmatched-link) | error or warning | `links` with `match` | yes |
| [`stage-order`](#stage-order) | error | `pipelines` | yes |
| [`naming`](#naming) | warning | `components`, `rules.subclasses` | yes |
| [`shape`](#shape) | error | `rules.shape` | yes |
| [`single-use`](#single-use) | warning | `rules.single_use` | yes, for the file |
| [`forbidden-file`](#forbidden-file) | error | `rules.forbid_files` | yes, for the file |
| [`unpinned`](#unpinned) | error | `rules.pinned` | yes, for the file |
| [`unmapped`](#unmapped-and-level-split) | error | always | no |
| [`level-split`](#unmapped-and-level-split) | warning | always | no |
| [`pin-file`, `pipeline-file`, `measurement-file`](#the-map-names-something-that-isnt-there) | error | `pins`, `pipelines`, `measurements` | no |
| [`parse-error`](#parse-error) | error | always | no |
| [`exception`](#exception) | error | always | no |

Errors fail `tomography check`. Warnings are printed and don't.

## What may use what

### forbidden-import

A file imports from a module that its own module may not use.

```yaml
rules:
  imports:
    handlers: [repos, types]    # handlers may import these two and nothing else
```

This is the rule most architectures come down to. Layers that only point downward, a domain that
knows nothing of the web framework, features that don't reach into each other: each is a list of
who may import whom. Once it is written down, an import that crosses it is caught on the line it
was typed, not found a year later as the reason a change is hard.

`rules.forbid_imports` narrows it further: files a module must not import even from a module it
may use, such as a page importing a stylesheet.

### import-cycle

Files import each other in a ring. It is always on, within a module as well as between modules.
Files in a cycle can't be understood, tested or moved one at a time. Type-only imports and imports
inside a function don't count, since they are the usual ways to break one on purpose.

### private-import

A Python folder whose name starts with an underscore is imported from outside the folder holding
it. The underscore already says "this is how the package works inside". The rule makes that true.

### external-import

A module imports a third-party package the map denies it.

```yaml
rules:
  external_deny:
    handlers: [sqlalchemy]      # only repos talk to the database
```

A package is often the real boundary. If only one module may use the ORM, the HTTP client or the
model SDK, then replacing it, mocking it or measuring it touches one module.

### visibility

A file is imported by something other than the few importers the map names for it.

```yaml
rules:
  visible_to:
    - {glob: "app/clients/model_client.py", only: ["pipeline:*"], why: "whatever asks a model is measured"}
```

`rules.imports` works a module at a time. This rule is for the single file that needs a shorter
guest list than its module: a client that costs money per call, an admin-only repository, a
feature flag reader. Its own module may always import it.

### unmatched-link

Two modules are tied by names, not imports, and a name on one side has no partner on the other.

```yaml
links:
  - from: api_clients
    to: endpoints
    match:
      from: {export: "fetch{key}s"}
      to: {function: "list_{key}", decorated: [get]}
```

Imports can't show a frontend calling a backend, a worker picking up a job by name, or a handler
registered under a string. A link declares that use and pairs the names on both sides. A client
function with no endpoint behind it is an error, because it calls what isn't there. An endpoint no
client uses is a warning. A matched pair is drawn on the board like an import, so a path can be
followed from a page to the database.

### stage-order

A stage of a pipeline imports a stage that runs after it. A pipeline is listed in the map in the
order its stages run. If an early stage reaches for a later one, the order on paper is no longer
the order in the code, and a stage can no longer be measured or replaced by itself.

## What things are called and how big they are

### naming

A file, class or function doesn't match the patterns its module sets.

```yaml
modules:
  - id: repos
    folder: app/repos
    components: {file: "*_repo.py", class: ["*Repo", "*Error"]}
rules:
  subclasses:
    BaseModel: "*Schema"        # wherever the subclass is
```

When names follow the module, a name tells you where a thing lives and what it may do, and a file
in the wrong folder gives itself away. An agent that is told the pattern before writing the file
gets it right the first time. It is a warning, because a wrong name does less harm than a wrong
import.

### shape

A file exports more classes or functions than its module permits.

```yaml
rules:
  shape:
    repos: {max_classes: 1, max_functions: 0}   # one repo a file, and no loose functions
```

It keeps "one thing per file" true where you want it, so that the board's buildings, the file
names and the things themselves stay one to one.

### single-use

A shared component is used by fewer files than the map asks.

```yaml
rules:
  single_use:
    composed: {used_by: routes, min: 2}
```

A folder of shared components fills up with things only one page uses. This rule sends those back
to the page, so what is in the shared folder is really shared.

### forbidden-file

A file exists that the map says must not.

```yaml
rules:
  forbid_files:
    - {glob: "web/routes/**/*.css", why: "pages do no design work: styling belongs to components"}
```

Some decisions are about what isn't there: no CSS beside pages, no `utils.py`, no second config
file. The `why` is printed with the finding, so whoever meets the rule learns the reason with it.

### unpinned

A file of a connector module has no pin. A pin is a place where the code meets the outside: a
webhook that is called, a client that calls out. Listing a module under `rules.pinned` says every
file in it is such a place, so a new integration can't appear without being named on the map.

## The map and the code cover each other

### unmapped and level-split

A file belongs to no module (`unmapped`), or a folder sits beside modules and isn't one
(`level-split`). A map that covers half the code checks half the code. These two keep new folders
from growing outside it: give the folder a module, or list it under `ignore` and say the map
isn't meant to cover it.

### The map names something that isn't there

`pin-file`, `pipeline-file` and `measurement-file` fire when the map points at a file that doesn't
exist, isn't on the map, or can't be read. They keep the map from going stale after a rename.

### parse-error

A file couldn't be parsed, so nothing in it could be checked.

### exception

A `tomography-allow` comment names no rule it can excuse, gives no reason, or excuses nothing any
more. Stale exceptions are errors so they can't pile up. See
[exceptions](command.md#exceptions).

## What is not a rule

`rules.limits` sets sizes: lines in a file, lines in a function, cyclomatic complexity.
`tomography complexity` lists what goes over them, furthest over first, and always exits 0. These
numbers are prompts for a reviewer's judgement. Code bent to fit them gets worse, so they fail
nothing and need no comment to excuse them.
