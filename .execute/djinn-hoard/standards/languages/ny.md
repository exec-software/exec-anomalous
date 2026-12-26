# Ny — the standard

> We own this language, so the standard is ours to set.  It is written from the
> annotated exhaustive source files in `analysis/` per `standards/readme.md`;
> until that annotation lands this records the decisions made while building the
> language and the spec fixture (`spec/language-spec.ny`), and says so.

Ny is the systems language of the NIL Framework.  It compiles through
`nilcompiler`; the same rules govern Ny and the Matrix surface over the shared
type checker.

## 1. Formatting: K&R, modified

Ny uses **modified K&R**:

- Opening brace on the **same line** as the declaration or control keyword.
- Two-space indentation; no tabs.
- One statement per line; `end fn` / `end if` / `end match` / `end struct` /
  `end enum` / `end class` / `end impl` / `end trait` close every block — the
  closer names what it closes, on its own line, at the opener's indentation.
- Blank lines separate logical sections inside a function; at most one.
- A long parameter list stays on one line while it fits; when it wraps, every
  parameter sits on its own line at one indentation level past the declaration,
  aligned.

The house difference from vanilla K&R is in the names, below — the braces and
the indentation are K&R, modified only by the two-space width.

## 2. Names: context in the name

Our one difference from every other language's standard: **context goes in the
name**, the way it goes in our directories — `project-system-area-section`.
A name says what it belongs to before it says what it is.

- Modules carry the estate context: `nil.std.core`, `djinn.vault`,
  `spec.language`.
- A function that serves one unit is qualified by that unit when the bare name
  would be ambiguous in the wider tree: `find-project-root`, not `find-root`;
  `entry-digest`, not `digest`.
- Hyphens join the words of one name; a hyphen is never followed by a digit.

## 3. Comments

`#` to end of line.  A comment states why, not what.

## 4. Visibility

`pub` exports; no modifier is module-private.  There is no third visibility.

## 5. Errors

`Result<T, E>` and `Option<T>` for the recoverable; `attempt` / `fault` /
`recover` / `raise` for the exceptional.  A fault type is a struct named for
the failure (`ReadFault`), not for the operation.

## 6. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`:

```ny
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
```

While copyright enforcement is on, a file missing the mark — or carrying the
older mark-less form — is a build failure.

## 7. The spec fixture

`spec/language-spec.ny` in a managed project is the Ny feature checklist: what
the formatter, the analyzer and the standards enforcement must handle.  A
feature is supported only once the spec covers it and the tooling does.
