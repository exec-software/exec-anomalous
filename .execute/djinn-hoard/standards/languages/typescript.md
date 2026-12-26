# TypeScript (and JavaScript) — the standard

> Base: **the TypeScript style guide / Prettier default, modified.**  JavaScript
> follows the same standard; the two languages share one.

TypeScript and JavaScript are languages we did not design, so the standard is a
named base plus our deltas.

## 1. Formatting

- **Two-space indentation**, no tabs.
- **camelCase** for functions, variables and methods; **PascalCase** for classes,
  types and interfaces.  This is the convention the refactor validation enforces.
- 100-column wrap; a long parameter list wraps one per line, aligned.
- Semicolons (the house style); single quotes.

## 2. Names: context in the name

The house difference: **context goes in the name**, the way it goes in our
directories.  A module that serves one unit is named for that unit when the bare
name would be ambiguous.

## 3. The graph and the refactor

TypeScript and JavaScript are indexed by the code graph (`.ts`/`.tsx`/`.js`/
`.jsx`): `function`/`class`/`interface`/`type`/`enum`/`const`/`let`/`var` become
symbols (export/default stripped), `import...from` becomes an import, calls
become references.  The refactor rename validates the new name as camelCase and
refuses one that is not.

Note: Antimatter's code graph also covers TypeScript; djinn writes the same
`enigma.records.v1` records into the same shared store, so the two are
interoperable rather than competing.

## 4. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
