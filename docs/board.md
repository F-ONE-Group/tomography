# The board

The board draws a codebase as a city on a circuit board. Modules are districts where the map put
them, files are buildings, what the map permits is a trace printed on the board, and what it
doesn't is a red wire soldered across the top.

![The demo codebase on the board](images/board.png)

There are four ways to get one:

| | |
|---|---|
| In VS Code | **Tomography: Open Board**. See [the extension](../vscode/README.md) |
| In a browser, live | `tomography serve`, then open http://127.0.0.1:8765. It scans again whenever the page asks |
| As one file | `tomography export --html -o board.html`. It needs no network and opens from disk |
| In your own app | `tomography export -o tomography.json` and the `<tomography-board>` element. See [below](#in-your-own-app) |

## Reading it

| On the board | Meaning |
|---|---|
| District | A module from the map. Its position and size come from the map, never the code |
| Building | A file. Green follows every rule, purple breaks one only with an exception, yellow has warnings, red has errors, unless colour is set to a metric. Height follows the selected metric; footprint follows its class and function count |
| Solid frost trace with pulses | **Convergence**: permitted and used. Pulses flow from importer to imported, and width follows the import count |
| Dashed trace | **Absence**: permitted but never used |
| Dim grey trace | Permitted, but the code can't confirm it: a link with nothing to match, or a language nothing reads |
| Red wire over the board | **Divergence**: an import the map doesn't permit, drawn file to file like a bodge wire |
| Red wire to or from the unplaced parts area | An import touching a file that isn't on the map |
| Red diamond above a building | That file has errors, so they stay visible when colour shows a metric |
| Pad beyond a zone's edge, with a lead to a district | A pin: where the code meets the outside. The lead's head points in for a way in and out for a way out. A pad a pipeline uses is orange. Selecting one shows who calls it |
| Orange cap on a roof, orange arcs between them | A stage of a pipeline. The arcs run from the pin its input comes in by, through its stages in order, to the ways out they ask. Selecting a pipeline in the Overview outlines every file it names and puts a sign over each stage with its first measured number |
| Unplaced parts area | Files no module holds, each an error, off to the side of the zone that uses their language, or the nearest one in the tree if several do |

The score is conformance: the share of buildings that break no rule of any kind, which is the share
that are green. It rounds down, so 100% means every building.

Height and colour can follow what the scan counted (lines, complexity, imports) or any number the
project measured itself and named under `measurements`, such as test coverage.

Keys and gestures follow Excalidraw. Hold Space and drag to pan, or press H for the hand and V to
go back. Scroll pans, Shift + scroll pans sideways, and Ctrl + scroll or a pinch zooms. Shift + 1
fits the board and Shift + 2 zooms to the selection. Right-drag orbits. Click anything to inspect
it, and `?` lists the rest. Selecting a file keeps only the wires on its import path lit: what it
reaches and what reaches it, as far as an entry district.

## Changing its look

```
tomography theme
```

This writes `tomography.css` beside the map: every colour and font of the board as a CSS custom
property, each with its built-in value, ready to change. `serve`, `export --html` and the editor
all read it. The board has a dark and a light theme built in, and a theme file changes only the
properties it names.

```css
tomography-board {
  --tomography-board: #1b2b24;
  --tomography-accent: hotpink;
  --tomography-font: Inter, sans-serif;
}
```

The state colours carry meaning: clean, excepted, warning, critical and pipeline should stay easy
to tell apart. [board/README.md](../board/README.md#theming) lists every property.

## In your own app

A deployed app has no source code to scan, so it shows a result that CI made:

```
tomography export -o public/tomography.json
```

```html
<script type="module">import '@f-one/tomography-board';</script>
<tomography-board src="/tomography.json" theme="auto" style="height: 80vh"></tomography-board>
```

`<tomography-board>` is a custom element, so it works in any framework or in none. It tells its
host what was selected and what to open, takes live numbers from the host through its
`measurements` property, such as request counts from your observability stack, and takes its
colours and fonts from the page's CSS. [board/README.md](../board/README.md) has its attributes,
properties, events and theme.

Where a script tag is too much, `tomography export --html` is one page with everything inside it,
which an `<iframe>` can show.
