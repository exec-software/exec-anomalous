# ADR 0163 — Qualify bounded NIL context and console interop

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0161 and 0162

## Context

The unchanged context-and-interop Matrix editions contain helper
contexts, an inline hint, a console wrapper, an AI context registration
declaration and a native-only function. Their reachable interpreter
operations use only the console service. They have no authored
context on the entry point.

## Decision

Select host profile 45 explicitly through `context_interop` in textual
NIL and binary v5. Keep the held edition bytes and verify the retained
declarations before lowering the executable plan. The supported helper
contexts and inline hint remain declaration metadata. Only the main
declaration can provide the package's authored intent.

Validate the exact registration and native-only declaration shapes and
keep them outside the executable plan. Reject references to either
declaration from any decoded body, including unreachable rows. The
console wrapper uses the existing console operation and contributes
that grant to the edition's authority union.

## Acceptance

Compare both unchanged editions with the pinned SDK. Use an independently
authored main context in text and binary v5 to verify raw validation and
packaged admission. Exercise denied console authority, altered
declaration metadata and attempted references to inert bodies.
Guest execution remains subject to
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
