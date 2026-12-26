# PHP — the standard

> Base: **PSR-12, modified.** The deltas below are ours; everything else is
> PSR-12.

PHP is a language we did not design, so the standard is a named base plus our
deltas.

## 1. Formatting

PSR-12 with the house deltas:

- **Four-space indentation** (PSR-12), no tabs.
- **camelCase** for methods and variables; **PascalCase** for classes, interfaces
  and traits.  This is the convention the refactor validation enforces.
- PSR-12's 120-column soft limit; the house wrap is 100.

## 2. Names: context in the name

The house difference: **context goes in the name**, the way it goes in our
directories.  A class or function that serves one unit is named for that unit
when the bare name would be ambiguous.

## 3. The graph and the refactor

PHP is indexed by the code graph (`.php`): `function`/`class`/`interface`/`trait`/
`const` become symbols, `use` becomes an import, calls become references.  The
refactor rename validates the new name as camelCase and refuses one that is not.

## 4. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
