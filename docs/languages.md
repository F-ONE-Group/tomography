# Languages

Tomography reads Python, TypeScript and CSS itself. Any other language can be added from outside,
by a tool that writes down what it found.

## What the analyzer does and doesn't see

It parses source text with tree-sitter and never runs the target code. It works from imports, not
from call graphs, so a use that crosses languages can't be confirmed unless the map declares it as
a link. It shows the paths code can take, not the requests that happened.

**Python:** sees `import` and `from` statements anywhere in a file, and labels `TYPE_CHECKING` and
function-level imports. It doesn't see `importlib` calls. A file's public surface is `__all__` if
defined, otherwise every name without a leading underscore.

**TypeScript:** sees imports, re-exports and literal `import('./x')` calls, and labels type-only
and dynamic imports. It resolves extensions, `index` files and tsconfig `paths` and `baseUrl`, but
not aliases defined only in a bundler config. A named import counts as a dependency on the file
declaring that name, followed through any barrel files. A top-level `const` holding a function
counts as a function. Plain `.js` and `.jsx` files aren't scanned.

**CSS:** sees `@import` and `composes ... from`.

## Another language

Any tool can supply the facts for a language Tomography doesn't read. It writes a document that
lists, for each file, its classes, functions and imports, each import already followed to a file
of the codebase or named as an outside package. `--facts kotlin.json` on any command adds those
files, and they are held to the map like the rest. `tomography schema facts` prints the format,
and `tomography facts` shows what it looks like for the languages that are built in.
