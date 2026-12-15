# ADR 0168 — Qualify bounded NIL guide constructs

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0161 and 0167

## Context

The unchanged `guide-constructs.matrix` edition compiles examples
from the Matrix guide into one program. It combines class dispatch,
tagged choices, typed faults, owned bytes, parallel mapping and time
requests. Earlier host profiles exercise these behaviors in narrower
editions.

## Decision

Select host profile 50 through `bundled_guide_constructs`. Recognize
the bounded guide catalogue and its application `job_state` choice
between two stock enum groups. Limit this route to 256 KiB and keep
the 416 KiB public envelope so earlier bundled editions remain
eligible. Authenticate each inert SDK range and the shared empty
literal. Keep the application choice, declarations and instruction
bodies under ordinary validation. Preserve the exact edition bytes
in the package and execution witness.

Reuse checked class dispatch, the typed fault and ownership rules,
and closed scalar parallel workers. Verify the compiler's two dormant
time declarations through the existing wrapper checks. Live time
operations use the existing console, wall-clock and sleep grants.
The authored edition requires its main intent and the caller's grant
ceiling.

## Acceptance

Compare the unchanged edition and a separately compiled combined
witness with the pinned SDK. Check dispatch through a base receiver,
fault cleanup, owned-byte transfer, ordered parallel results and
clock-read and sleep sequencing. Exercise provider refusal, ceilings,
catalogue changes and worker validation. Guest execution remains
gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
