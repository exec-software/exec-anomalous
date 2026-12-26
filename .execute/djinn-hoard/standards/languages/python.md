# Python — the standard

> Base: **PEP 8, modified.** The deltas below are ours; everything else is PEP 8.

Python is a language we did not design, so the standard is a named base plus our
deltas, never a from-scratch invention.

## 1. Formatting

PEP 8 with the house deltas:

- **Four-space indentation** (PEP 8), no tabs.
- **snake_case** for functions, variables and methods; **PascalCase** for classes
  (PEP 8).  This is the convention the refactor validation enforces.
- 100-column wrap; a long parameter list wraps one per line, aligned.
- Two blank lines between top-level definitions, one between methods.

## 2. Names: context in the name

The house difference: **context goes in the name**, the way it goes in our
directories — `project-system-area-section`.  A module that serves one unit is
named for that unit when the bare name would be ambiguous in the wider tree.

## 3. The graph and the refactor

Python is indexed by the code graph (`.py`): `def` and `class` become symbols,
`import` / `from...import` become imports, calls become references.  The refactor
rename validates the new name as snake_case and refuses one that is not.

## 4. Copyright

Every source file carries the Execute copyright header with the `(C)` mark, per
`profiles/copyright.nildata`.
