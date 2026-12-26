# Matrix — the standard

> We own this language, so the standard is ours to set.  It is written from the
> annotated exhaustive source files in `analysis/` per `standards/readme.md`;
> until that annotation lands this records the decisions made while building the
> language and the spec fixture (`spec/language-spec.matrix`), and says so.

Matrix is the prose surface of the NIL Framework: declarations read as sentences,
`begin paragraph ... end paragraph` blocks, and a type checker shared with Ny.
Its formatting is **blocky by design** — the code is meant to look like a
typeset block, and columns align.

## 1. Formatting: blocky, aligned columns

Matrix does NOT use K&R.  It uses the house **blocky** style:

- **Long parameter lists wrap, and the wrapped parameters stay aligned.**  When
  a paragraph's parameters do not fit on one line, each parameter takes its own
  line, indented one level, and the `being` clauses line up in a column:

  ```matrix
  public store-entry receives vault-dir as text,
                             name as text,
                             payload-hex as text,
                             vault-key-hex as text
  returns vault-entry-record begin paragraph
      ...
  end paragraph
  ```

- **Columns align.**  Record fields, choice variants, table-shaped code, and
  consecutive similar statements line up so a column of values reads down the
  page:

  ```matrix
  point begin record
      field x as override long
      field y as override long
  end record
  ```

- Two-space indentation; no tabs.  `begin ... end ...` blocks are indented as
  one unit.
- Comments are `!!!` to end of line, and a run of them forms a comment block
  that lines up at the code's indentation.

Blocky is the whole point: Matrix is met to look blocky, so the formatter's job
is to make the block hold together — aligned columns, wrapped parameters kept
in step, nothing left ragged.

## 2. Names: context in the name

The house difference, same as every language: **context goes in the name**, the
way it goes in our directories — `project-system-area-section`.

- Books carry the estate context: `nil.std.core`, `djinn.vault`, `spec.language`.
- A paragraph that serves one unit is qualified by that unit when the bare name
  would be ambiguous: `find-project-root`, `entry-digest`.
- Hyphens join the words of one name.

## 3. Visibility

`public` exports; no modifier is private to the book.  There is no third
visibility.

## 4. Errors

`attempt` / `caught` / `recover` / `raise` for the exceptional, with a fault
record named for the failure (`read-fault`), not the operation.

## 5. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`:

```matrix
!!! Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
```

While copyright enforcement is on, a file missing the mark — or carrying the
older mark-less form — is a build failure.

## 6. The spec fixture

`spec/language-spec.matrix` in a managed project is the Matrix feature checklist:
what the formatter, the analyzer and the standards enforcement must handle.  A
feature is supported only once the spec covers it and the tooling does.
