# The command

`tomography` is one program with no runtime to set up. It is what CI runs, what a coding agent
runs, and what the editor extension runs underneath.

```
npm install -D @f-one/tomography     # then: npx tomography check
```

Every command finds the map by itself: it is the nearest `tomography.yaml` at or above the current
folder, and the folder it is in is the codebase. `--map` and `--root` name others.

| Command | What it does |
|---|---|
| `check [PATHS]` | The report. Exits 1 when there are errors, so it is the gate for CI |
| `show PATH\|MODULE\|PIPELINE\|PIN` | What the map holds one thing to. A path doesn't have to exist yet |
| `explain [RULE]` | What a rule means, how to fix what it finds, and how to excuse it |
| `complexity [PATHS]` | What goes over the map's size and complexity limits, for a reviewer. Always exits 0 |
| `init` | Drafts a map from the code as it is |
| `serve` | The live board in a browser, scanning again whenever the page asks |
| `export [-o FILE] [--html]` | The result as a document for an app to embed, or one self-contained page |
| `theme` | Writes `tomography.css` beside the map: every colour and font of the board, ready to change |
| `schema map\|result\|facts\|measurements` | The JSON Schema of what this version reads and writes |
| `facts` | What the analyzers found in each file, as the document `--facts` reads |

A project keeps at most these files, beside each other at its root:

| File | Needed | Written by |
|---|---|---|
| `tomography.yaml` | Yes | `init`, then you or your agent |
| `tomography.baseline.json` | No | `check --update-baseline` |
| `tomography.css` | No | `theme`, then you |

## Checking

```
$ tomography check app/handlers/payment_handler.py app/handlers/coupon_logic.py
app/handlers/payment_handler.py: error[import-cycle] import cycle of 2 files: app/handlers/order_handler.py, app/handlers/payment_handler.py
app/handlers/payment_handler.py:60: error[shape] 2 exported classes, at most 1 permitted
app/handlers/coupon_logic.py: warning[naming] file coupon_logic.py should match *_handler.py
app/handlers/payment_handler.py:60: warning[naming] class PaymentService should match *Handler

app/handlers/payment_handler.py, app/handlers/coupon_logic.py: 2 errors, 2 warnings, 0 exceptions
whole codebase: 119 files, 32 errors, 10 warnings, 0 exceptions
```

Each finding is one line: `path:line: severity[rule] message`. Paths after `check` choose what is
reported. The whole codebase is still scanned, because imports need all of it. A scoped check is
for the loop of editing and looking. The gate is the whole check, since a change in one file can
cause a finding in another.

| Exit code | Meaning |
|---|---|
| 0 | No errors. Warnings and exceptions don't fail the check |
| 1 | Errors |
| 2 | The command could not run: no map, a map that is refused, a path outside the codebase. It says why |

| `--format` | For |
|---|---|
| `text` | People and editors. The default |
| `github` | GitHub Actions: each finding becomes an annotation on the pull request |
| `sarif` | Code scanning, as SARIF 2.1.0 |
| `json` | The whole result document, which the board draws. `tomography schema result` describes it |

## In CI

```yaml
# .github/workflows/architecture.yml
name: Architecture
on: [pull_request]
jobs:
  tomography:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: npx @f-one/tomography check --format github
```

Tomography reads source text and never runs it, so the job needs no dependencies installed and no
build. In a project that has `@f-one/tomography` among its own dependencies, `npx tomography`
after `npm ci` runs the version the project pinned. To keep the board of each build, add `npx @f-one/tomography export --html -o board.html` and
upload the file as an artifact.

## A codebase that already breaks its map

A codebase with errors can still hold the line. `tomography check --update-baseline` writes the
errors found now to `tomography.baseline.json`, by rule, place and message. From then on those are
printed as `known` and pass. An error the file doesn't list fails the check, and so does a listed
one that is gone, so the list can only get shorter. When it is empty the file is removed. The
board and the editor still show every one of them as an error. `--no-baseline` fails on all of them.

## Exceptions

When code has a good reason to break a rule, say so in a comment, with the rule's name and the reason:

```python
# tomography-allow naming: the carrier's webhook calls it by this name
def TariffFor(order): ...
```

```ts
// tomography-allow-file naming: the carrier's API requires this file name
```

`tomography-allow` covers the line of code below it, or the line it sits on if it follows code, and
above a decorator it covers what's decorated. `tomography-allow-file` goes anywhere in a file and
covers a rule the file itself breaks, such as its name, but not one of its lines. Each comment
excuses one rule, and the same comment form works in Python, TypeScript and CSS.

An exception passes the check, but it stays on the record. `check` prints each one with its reason
as `allowed[rule]`, and so does the board, under its own chip in Deviations. Its building is purple
rather than green and doesn't count towards the score, so 100% still means nothing had to be
excused. An excepted import keeps its red wire, because the dependency is still there.

A comment with no reason, an unknown rule, or nothing left to excuse is itself an error, so stale
exceptions can't pile up. `tomography explain <rule>` says whether a comment can excuse a rule.
A file off the map or a file that won't parse needs fixing instead.

An exception and the baseline are different things. An exception says the code is right to break
the rule, for a reason someone wrote down. The baseline says the code is wrong and not fixed yet.

## For coding agents

An agent needs three things from an architecture: to know the rules before it writes, to hear
quickly when it broke one, and to know what it may not do about that. The command gives the first
two.

```
$ tomography show app/handlers/refund_handler.py
app/handlers/refund_handler.py (not there yet)
module       handlers (Handlers), zone backend
names        file *_handler.py; class *Handler
shape        at most 1 exported class and 0 exported functions a file
may import   config, repos, types
imported by  endpoints
no packages  sqlalchemy
```

`show` works on a path that doesn't exist yet, so the agent asks before it creates a file. `check
path/to/what/changed` answers in the time of one tool call, and `explain <rule>` gives the fix.

The third is in [skill/SKILL.md](../skill/SKILL.md). It tells an agent to ask `show` first and run
`check` after, and what to leave alone when a check fails: the map, the baseline, and exceptions,
which are a person's decisions. It also covers drafting a map and embedding the board. Copy it to
`.claude/skills/tomography/` in your project, or into whatever your agent reads its instructions
from, such as `AGENTS.md`.

## For review

`tomography complexity` prints what goes over the map's `limits`, furthest over first:

```
$ tomography complexity
app/handlers/inventory_handler.py:98: rebalance has complexity 25, limit 10
app/handlers/inventory_handler.py:98: rebalance spans 50 lines, limit 40
```

These numbers are prompts for a reviewer's judgement, not rules: code bent to fit them gets worse.
So `check`, the score and the Problems panel leave them out, the command exits 0 whatever it
finds, and no comment needs to excuse them.
