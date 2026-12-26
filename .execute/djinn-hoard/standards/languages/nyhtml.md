# NILHTML — the standard

> Base: **the estate's own HTML templating** (NIL-0037).  NILHTML is the
> templating surface over HTML: `<%= %>` and `<%@ %>`.  We own it, so the
> standard is ours to set.

NILHTML is the estate's HTML templating format, rendered by `nil.std.nilmarkup`
and the nil-web template engine (NIL-0037).  It is HTML with template directives:

- `<%= expr %>` — evaluate, HTML-escape, write to output.
- `<%! expr %>` — evaluate, write RAW (unescaped).
- `<% stmt %>` — execute (no output): loops, conditionals.
- `<%@ include "path" %>` — pull in a partial.
- `<%@ layout "path" %>` — wrap the page in a layout.

## 1. Formatting

- The HTML body follows the HTML standard (two-space indent, kebab-case ids).
- A directive sits on its own line or inline where it reads; the template engine
  compiles `.nyhtml` to Ny at build time.

## 2. The graph

NILHTML is indexed by the code graph (`.nyhtml`): `<%@ include/layout %>` partials
become imports (the files the template pulls in), and the `<%= %>` / `<%! %>`
expression model fields become references (what the template reaches for).  The
graph records what the template depends on.

## 3. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
