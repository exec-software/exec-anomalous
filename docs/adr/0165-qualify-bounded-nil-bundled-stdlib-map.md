# ADR 0165 — Qualify bounded NIL standard-library maps

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0164

## Context

The unchanged `stdlib-map-construction.matrix` edition includes the
compiler's core catalogue and specialized map, vector and entry
records. Its three live Option declarations sit between core enums.
The reachable path inserts and looks up records through the generated
map and vector functions and reports the results through the console.

## Decision

Select host profile 47 explicitly through `bundled_stdlib_map`. Set
the supported textual map bundle ceiling to 248 KiB. Verify the
compiler catalogue ranges, including the split enum blocks and the
eight unused stock collections helpers. Keep the original edition
bytes in the admission witness. Keep verified inert declarations
outside the callable plan and refuse references to them throughout
the application declarations and instruction bodies.

Validate the concrete Item, entry, vector and map layouts and each
Option's payload identity. Reuse the existing record array arena
and the compiler's generated collection algorithms. Allow an indexed
record replacement only when the value's nominal layout matches the
array element layout. Keep the same array identity for its aliases.
The compiler's one-cell vector length array keeps signed `i32`
storage and narrows writes to the signed low word. Use the existing
console grant, authored main intent and execution limits. Earlier
profiles retain their established paths.

## Acceptance

Compare the unchanged corpus edition with the pinned SDK. Verify
first insertion, same-key replacement, absent lookup, preserved
old and new record aliases, and exact lengths on an independently
compiled authored witness. Refuse catalogue mutations, wrong record
layouts and mismatched Option payloads before dispatch. Guest execution
remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
