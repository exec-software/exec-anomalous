# ADR 0156 — Qualify bounded v3 JSON-over-SSE execution

- Status — Accepted for experimental host qualification
- Date — 2026-12-14
- Builds on — ADRs 0104 and 0155

## Context

The retained Antimatter JSON-over-SSE fixture combines `accept-stream`,
`feed-sse`, `accept-packet` and `decode-chat-packet`. The edition has
128,441 serialized bytes, 65 functions and 484 validation blocks. That
exceeds the 64 KiB, 64-function and 256-block limits of profile 38.

## Decision

Select host profile 39 explicitly through `binary_v3::genuine_json_sse`
or `conformance::validate_binary_v3_genuine_json_sse`. This profile
accepts up to 128 KiB of binary NIL v3, 160 KiB of lowered text,
80 functions and 512 validation blocks. The profile retains the
profile 38 instruction, type and authority rules. The shared executor
uses its existing limits.

The selected admission path applies its own limits to package framing,
binary lowering and control-flow validation. It verifies the package
and manifest tags, exact edition digest, derived intent and declared
authority against the caller's ceiling. Earlier profiles retain their
admission limits, and freestanding builds keep their existing workspace
sizes.

## Acceptance

The unchanged fixture returns 104 in both pinned SDK formats and
both Anomalous host paths at a zero service ceiling. The harness
checks reasoning and UTF-8 content order, finish and `[DONE]`,
and the exact malformed-JSON error with no delivered events.
It supplies alternate decoder, completion and settlement stubs.
Boundary fixtures exercise each enlarged limit independently.
The native interpreter remains subject to the corpus gate.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
