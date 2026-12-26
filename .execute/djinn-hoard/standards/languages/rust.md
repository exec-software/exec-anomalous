# Rust — the standard

> Base: **rustfmt default, modified.** The deltas below are ours; everything else
> is rustfmt.

Rust is a language we did not design, so the standard is a named base plus our
deltas.

## 1. Formatting

rustfmt with the house deltas:

- **Four-space indentation** (rustfmt), no tabs.
- **snake_case** for functions, variables and methods; **PascalCase** for types
  and traits; **SCREAMING_SNAKE_CASE** for constants (rustfmt / the Rust API
  guidelines).  This is the convention the refactor validation enforces.
- rustfmt's 100-column default; the house wrap aligns a wrapped parameter list.

## 2. Names: context in the name

The house difference: **context goes in the name**, the way it goes in our
directories.  A module or type that serves one unit is named for that unit when
the bare name would be ambiguous.

## 3. The graph and the refactor

Rust is indexed by the code graph (`.rs`): `fn`/`struct`/`enum`/`trait`/`const`/
`static` become symbols (the `pub ` prefix is stripped), `use`/`mod` become
imports, calls become references.  The refactor rename validates the new name as
snake_case and refuses one that is not.

## 4. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
