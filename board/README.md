# The Tomography board

A code city on a circuit board. It draws one result document, which the Tomography engine writes for a
codebase and its map: districts for modules, buildings for files, traces for what the map permits and
red wires for what it doesn't. [docs/board.md](../docs/board.md) says how to read it.

The board is a custom element, `<tomography-board>`, written in TypeScript on three.js. `npm run build`
makes three things from it:

| Output | What it is |
|---|---|
| `dist/lib/` | The library, published as `@f-one/tomography-board`: `tomography-board.js`, an ES module with three.js inside it, and `tomography-board.d.ts` |
| `dist/app/` | The live page that `serve` hosts and VS Code frames: a board with a map picker, a codebase field and a Scan button |
| `dist/standalone.html` | One file with everything inside it, for a board made from a saved result. It makes no network requests and opens from `file://` |

## Using the element

Importing the module registers the element. It needs a browser, so import it where code runs in one.

```html
<script type="module" src="tomography-board.js"></script>
<tomography-board src="result.json" theme="auto" style="height: 80vh"></tomography-board>
```

```ts
import '@f-one/tomography-board';
import type { ResultDocument } from '@f-one/tomography-board';

const board = document.querySelector('tomography-board')!;
board.result = (await (await fetch('/result.json')).json()) as ResultDocument;
board.addEventListener('tomography-open', (event) => openInEditor(event.detail.path, event.detail.line));
```

The element is a block 600 pixels high unless the page gives it another height. Several can share a page.

| Attribute | Values | Meaning |
|---|---|---|
| `src` | A URL | A result document to fetch and draw. A failure is said on the board, and the last good board stays up |
| `theme` | `dark` (the default), `light`, `auto` | The built-in colours to start from. `auto` follows the system's `prefers-color-scheme` |
| `chrome` | `full` (the default), `none` | `full` has the toolbar, the inspector, the legend and the shortcuts list. `none` has the canvas and its tooltip |

| Property or method | Meaning |
|---|---|
| `result` | The result document on the board, or null. Setting one draws it, and keeps the selection if what was selected is still there. Only schema 1 is drawn |
| `measurements` | Numbers from the host app at run time, as an array in the shape of the document's `measurements`. They are shown together with the document's, and `unit`, `bad`, `title`, `measured_at` and `source` may be left out |
| `selection` | What is selected: `{kind: 'file', path}`, `{kind: 'module', id}`, `{kind: 'pin', id}`, `{kind: 'pipeline', id}`, `{kind: 'edge', source, target}` or null. Setting it sends no event |
| `fit()` | Shows the whole board from wherever the camera is looking |
| `focus(selection)` | Selects something and flies the camera to it. With no selection it gives the board the keyboard, as `focus()` does on any element |
| `refreshTheme()` | Reads the theme again and redraws. Call it after changing a stylesheet while the board is up |
| `stats()` | Counts what is drawn: `{buildings, traces, wires, calls}`. For a page's own tests |

| Event | `detail` | Sent when |
|---|---|---|
| `tomography-select` | The selection, or null | A person selects something on the board or in the inspector, clears the selection, or a new result no longer has what was selected |
| `tomography-open` | `{path, line}`, where `line` is null for a whole file | A person double-clicks a building or clicks a place in the code in the inspector |

Both events bubble and cross shadow roots. The board never navigates anywhere: opening the code is up to
the page.

Whatever the page gives `slot="toolbar"` goes at the start of the toolbar, before the height and colour
controls. The live page puts its map picker there.

Keyboard shortcuts work on the board that has the focus or is under the pointer, and `?` lists them.
A board that has neither leaves every key to the page, and so does typing in a field.

Where a newest measurement is wanted, as for a stage's sign, a pipeline's nameplate or a file's measured
number, it is the one with the latest `measured_at`, compared as text. Of two with the same time, the
later in the list is the newer, and the host app's come after the document's.

## Theming

Every colour and font is a CSS custom property. Set any of them on the element or on anything above it,
in the page's own CSS, and the rest keep their built-in values:

```css
tomography-board {
  --tomography-board: #1b2b24;
  --tomography-accent: hotpink;
  --tomography-font: Inter, sans-serif;
}
```

A colour can be written any way CSS allows. One the browser can't read falls back to the built-in value.
The board reads the properties when it joins the page, when `theme` changes and when the system's scheme
changes under `auto`. For anything else, such as swapping a stylesheet, call `refreshTheme()`. The
element's class names and its `--tb-…` properties are its own and may change.

Lighting and materials are not part of the theme. The only thing the board adjusts by itself is the pulse
on a trace, which darkens on a light board and lightens on a dark one.

| Property | What it colours | Dark | Light |
|---|---|---|---|
| `--tomography-surface-page` | The background behind the board, and behind the legend and tooltip | `#242933` | `#DDE2EB` |
| `--tomography-surface-1` | The toolbar and the inspector | `#2E3440` | `#ECEFF4` |
| `--tomography-surface-2` | Buttons, selects, tiles and cards | `#3B4252` | `#E0E5ED` |
| `--tomography-surface-3` | A button or card under the pointer | `#434C5E` | `#D0D7E2` |
| `--tomography-border` | Lines between panels and around controls | `rgba(216, 222, 233, 0.14)` | `rgba(46, 52, 64, 0.18)` |
| `--tomography-ink-primary` | Text, and the text on a stage's sign | `#ECEFF4` | `#2E3440` |
| `--tomography-ink-secondary` | Quieter text: code, table headings, hairlines | `#D8DEE9` | `#3B4252` |
| `--tomography-ink-muted` | Labels and hints | `#A3ADBF` | `#5A6477` |
| `--tomography-ink-inverse` | Text on the accent colour and on a chosen chip | `#2E3440` | `#FFFFFF` |
| `--tomography-accent` | Links, the active tab, focus rings, primary buttons | `#88C0D0` | `#2A6C8C` |
| `--tomography-accent-hover` | A primary button under the pointer | `#8FBCBB` | `#225A76` |
| `--tomography-clean` | A building that follows every rule | `#8FAE7C` | `#5E9150` |
| `--tomography-excepted` | A building that breaks a rule only with an exception | `#B48EAD` | `#8E5EA6` |
| `--tomography-warning` | A building with warnings | `#EBCB8B` | `#C79100` |
| `--tomography-critical` | A building with errors, forbidden wires, error markers, unplaced parts | `#BF616A` | `#C2414F` |
| `--tomography-critical-text` | Text that says something is wrong | `#E3A5AB` | `#A32D3B` |
| `--tomography-pipeline` | Pipelines: stage caps, arcs, signs, and the pins they use | `#D08770` | `#C8612A` |
| `--tomography-board` | The board itself | `#2E3440` | `#E9EDF3` |
| `--tomography-board-edge` | The side of the board | `#3B4252` | `#BCC4D1` |
| `--tomography-silk` | Everything printed on the board: names, numbers, notes | `#D8DEE9` | `#2E3440` |
| `--tomography-frame` | District outlines, pins and their leads | `#9AA5B8` | `#6B7689` |
| `--tomography-district` | The fill of a district, laid over the board | `rgba(255, 255, 255, 0.05)` | `rgba(46, 52, 64, 0.05)` |
| `--tomography-pad` | The fill of a pin's pad | `#434C5E` | `#D3DAE5` |
| `--tomography-hole` | The rings of the mounting holes | `#4C566A` | `#AEB7C6` |
| `--tomography-used` | A permitted link the code uses | `#88C0D0` | `#2B8CA3` |
| `--tomography-permitted` | A permitted link the code never uses, and the pad a trace starts at | `#81A1C1` | `#5E81AC` |
| `--tomography-unobservable` | A permitted link that imports can't confirm | `#7B88A1` | `#7E8798` |
| `--tomography-zone-1` | The first zone's frame and name | `#88C0D0` | `#2B8CA3` |
| `--tomography-zone-2` | The second zone's | `#B48EAD` | `#8E5EA6` |
| `--tomography-zone-3` | The third zone's. A fourth zone starts again at the first | `#81A1C1` | `#5E81AC` |
| `--tomography-ramp-1` | Colour by a metric: the least | `#4A6488` | `#B9CADF` |
| `--tomography-ramp-2` | Colour by a metric, step 2 | `#5E81AC` | `#98B2D2` |
| `--tomography-ramp-3` | Colour by a metric, step 3 | `#81A1C1` | `#7799C4` |
| `--tomography-ramp-4` | Colour by a metric, step 4 | `#9DB7D1` | `#587FB3` |
| `--tomography-ramp-5` | Colour by a metric, step 5 | `#BBCCDF` | `#406699` |
| `--tomography-ramp-6` | Colour by a metric: the most | `#D8DEE9` | `#2B4A75` |
| `--tomography-unmeasured` | A building with no value for the measured number that colour shows | `#74777D` | `#B5B2AB` |
| `--tomography-selection` | The outline around what is selected | `#ECEFF4` | `#1F2430` |
| `--tomography-font` | Text in the panels and on the board | `system-ui, -apple-system, "Segoe UI", sans-serif` | `system-ui, -apple-system, "Segoe UI", sans-serif` |
| `--tomography-font-mono` | Code, paths and the small print on the board | `ui-monospace, "Cascadia Code", Consolas, monospace` | `ui-monospace, "Cascadia Code", Consolas, monospace` |

## The standalone page

`dist/standalone.html` holds two tags for whatever fills it in. Each appears exactly once:

- `<script id="tomography-data" type="application/json">null</script>` takes the result document in
  place of `null`. Write `<` in the JSON as `\u003c`, so that nothing in it can end the tag. With `null`
  the page says "No data".
- `<style id="tomography-theme"></style>` takes the project's theme CSS. It comes after the page's own
  styles.

`?theme=light` or `?theme=auto` on the address sets the board's `theme`, here and on the live page.

## The live page

It asks the server for `GET /api/maps` and `POST /api/reflect`, takes `?map=` and `?root=`, and remembers
the map under `tomography.map`. It links `/theme.css` after its own styles, where the server gives the
project's theme. Framed in an editor, it posts `{type: 'open', path, line}` and `{type: 'key', event}` to
its parent, and scans again on `{type: 'rescan'}`. `window.tomography` holds its state and its board,
for the console and for browser tests.

## Working on it

```
npm run dev      # the live page on Vite, with /api and /theme.css passed on to a server on port 8765
npm run build    # type-checks, then builds all three outputs
npm test         # the parts with no browser in them
```

In `src`:

- `types.ts`: the result document
- `model.ts`, `measurements.ts`: small readings of it, and which measured numbers are shown where
- `layout.ts`, `router.ts`: packs buildings into districts and routes the traces
- `encoding.ts`: what height and colour stand for
- `theme.ts`: the theme's properties and their built-in values
- `scene.ts`: the three.js board
- `panels.ts`, `style.css`: the toolbar, inspector, legend and tooltip
- `tomography-board.ts`: the element
- `app.ts`, `host.ts`, `standalone.ts`: the two pages around it

`test/fixtures/shop.json` is a result with pins, pipelines, measurements and meta in it, for looking at
the board by hand.
