---
title: "Anomalous — NIL Monotonic Clock"
date: 2026-12-14
tags: [nil, antimatter, execution, capability, conformance]
status: active
---

# NIL monotonic clock

Antimatter's retained `settle-turn` uses
`INTEROP_CALL std_time monotonic_milliseconds 0 i64`. The 988-byte
binary fixture makes two calls and verifies that the second reading
is at least the first. The retained package SDK returns 106 in both
NIL formats. Raw validation and packaged admission return 106 in 14
instructions with the same fixture and two injected clock readings.

Profile 40 also accepts the exact SDK wrapper and derives the clock
grant from the complete verified instruction stream, including calls
in unreachable code. Requests bind to the edition digest and their
order within the execution. They generate zero console traffic.
A zero ceiling refuses the edition before dispatch.

Both host paths reproduced 16 pre-execution refusals and five runtime
refusals. The proofs include missing and refusing providers, backwards
readings, and refusal at the instruction limit before an additional
request. A provider may return equal readings. All 1,277 archived probe
processes from 21 earlier profiles reproduced their exit codes and
output. Both pinned Antimatter inventories matched byte for byte.

All 18 repository checks passed against 964 frozen non-Markdown files.
The native manifest image, mixed Ny/Matrix vessel image and vessel
transcript matched the previous checkpoint byte for byte.

## Retained settlement

Two standalone 16,453-byte editions execute the retained `settle-turn`
and `finish-sse` bodies with a counted stand-in for exchange close.
The release VM and both host paths return 107 for failure and 108 for
completion. Both fixtures check the terminal phase, exact error text,
cleared SSE buffers and completion timestamp. A repeat call preserves
that state. Each host run reads the clock once at ceiling 4. A zero
ceiling refuses both before execution.

Anomalous has a kernel-private PIT timebase. The supervised native
program gate needs a clock operation with a task-bound grant and
checked tick-to-millisecond conversion. Live exchange close also
needs task-bound connection and resolver cleanup. Native interpretation
follows the existing corpus gate.

The input pins and receipts are indexed in
`work/program-v3-monotonic-clock-2026-12-14`.
[ADR 0157](../../docs/adr/0157-qualify-bounded-nil-monotonic-clock.md)
