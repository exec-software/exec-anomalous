# HTML — the standard

> Base: **the HTML5 / W3C conventions, modified.**  HTML is markup, not a
> programming language; the standard is about how the estate's markup is written
> and indexed.

## 1. Formatting

- **Two-space indentation**, no tabs.
- Element ids are kebab-case (`main-content`, `page-title`) — the house web
  convention.
- Void elements close without a slash (`<br>`, `<img ...>`); the rest close
  explicitly.

## 2. The graph

HTML is indexed by the code graph (`.html`): element ids (`id="..."`) become
property symbols, so a graph walk can find every id in a page.  A `<script>`
block's content is JavaScript and is extracted by the TypeScript/JavaScript
extractor when that content is extracted on its own.

## 3. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
