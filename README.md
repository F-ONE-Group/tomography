# Tomography

[![CI](https://github.com/F-ONE-Group/tomography/actions/workflows/ci.yml/badge.svg)](https://github.com/F-ONE-Group/tomography/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Design the architecture that works for your software. Let agents build inside it.**

Tomography checks a codebase against a map of its architecture. The map is a file you write: which
modules exist, what each may import, how their files are named. Tomography reads the Python and
TypeScript source without running it, and shows every place where the code has left the map: in
the terminal, in CI, in the editor, and on a board.

![A codebase on the board: modules as districts, files as buildings, forbidden imports as red wires](docs/images/board.png)

## Why

Coding agents write a lot of code quickly, and they copy what they find nearby. An architecture
that lives in people's heads or in a wiki doesn't reach them. It wears away one reasonable-looking
import at a time, faster than review can notice.

A map makes the architecture something code can be held to. An agent asks what a file is held to
before writing it and runs the check after. It is told which line breaks which rule and how to fix
it, in under a second on a codebase of a thousand files.

Tomography has no opinion about what a good architecture is. Layers, hexagons, feature slices, a
pipeline of stages: you draw what suits your software, and Tomography holds the code to it.

## Install

```
npm install -D @f-one/tomography
```

It installs the `tomography` command, a single program with no runtime to set up. The VS Code
extension is **Tomography** in the Marketplace. It has the command inside it and needs nothing else.

## 1. Write the map

`tomography init` drafts `tomography.yaml` from the code as it is: a module for each folder, and
every import that exists today permitted. Then you take out what you don't want.

```yaml
modules:
  - {id: endpoints, folder: app/api,      lang: python}
  - {id: handlers,  folder: app/handlers, lang: python,
     components: {file: "*_handler.py", class: "*Handler"}}   # how its files and classes are named
  - {id: repos,     folder: app/repos,    lang: python}

rules:
  imports:                      # what each module may import. Anything not listed is forbidden
    endpoints: [handlers]
    handlers: [repos]
    repos: []
  external_deny:
    endpoints: [sqlalchemy]     # only repos talk to the database
    handlers: [sqlalchemy]
```

A map can also say how many classes a file may export, which files must not exist, which files
only some may import, how two languages meet, where the code touches the outside, and in what order
the stages of a pipeline run. See [the rules and why to enforce them](docs/rules.md) and
[writing the map](docs/map.md).

## 2. See it in the editor

Install the extension and run **Tomography: Open Board**. The board opens in a tab, with each
module where your map put it. Whatever breaks the map shows as a squiggle and in the Problems
panel, and is checked again as you save. Double-click a building to open its file. A project with
no map yet gets one from **Tomography: Draft a Map from This Codebase**.
See [the extension](vscode/README.md).

## 3. Hold the code to it

```
$ tomography check
app/api/order_endpoint.py:1: error[external-import] endpoints must not import sqlalchemy
app/api/order_endpoint.py:3: error[forbidden-import] endpoints must not import repos: app/repos/order_repo.py
app/handlers/coupon_logic.py: warning[naming] file coupon_logic.py should match *_handler.py
```

**In CI**, `check` exits 1 when there are errors, and `--format github` puts each finding on the
pull request. A codebase that already has errors can list them in a baseline and fail only on new
ones.

**For an agent**, `tomography show` answers before any code is written, and the
[skill](skill/SKILL.md) tells the agent when to ask and what not to do when a check fails:

```
$ tomography show app/handlers/refund_handler.py
module       handlers (Handlers), zone backend
names        file *_handler.py; class *Handler
may import   config, repos, types
no packages  sqlalchemy
```

**When the code is right and the rule doesn't fit**, say so beside the code. The check passes, and
the exception stays on the record with its reason:

```python
# tomography-allow external-import: the health check pings the pool itself
from sqlalchemy import text
```

See [the command, CI and agents](docs/command.md).

## Documentation

| | |
|---|---|
| [The rules](docs/rules.md) | Every rule: what it catches, why to enforce it, and how the map turns it on |
| [Writing the map](docs/map.md) | Every key of `tomography.yaml`, with an example |
| [The command](docs/command.md) | Checking, CI, coding agents, exceptions and the baseline |
| [The extension](vscode/README.md) | The board and the findings in VS Code |
| [The board](docs/board.md) | Reading it, changing its look, and showing it in your own app |
| [Languages](docs/languages.md) | What is read in Python, TypeScript and CSS, and how to add another language |

`examples/shop` is a small codebase with deviations planted on purpose, and its
[map](examples/shop/tomography.yaml) is written to be read.

## Licence

[MIT](LICENSE). Tomography is built by [F-One](https://f-one.group).
