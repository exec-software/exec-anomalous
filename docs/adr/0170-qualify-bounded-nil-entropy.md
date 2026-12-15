# ADR 0170 — Qualify bounded NIL entropy

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0161 and 0166

## Context

The unchanged 367,477-byte `entropy.matrix` edition imports the
SDK's random and text catalogues. It checks lengths, sample bounds,
and error outcomes through fixed console output. The byte and hex
operations use the same entropy source. The bounded integer operation
uses rejection sampling.

## Decision

Select host profile 52 through `bundled_entropy`. Cap the entropy
catalogue route at 376 KiB and retain the 416 KiB public envelope for
earlier profiles. Authenticate the stock ranges and keep the five
exact SDK wrappers for random bytes, lowercase hex, bounded integers,
byte lookup and byte length visible to Flow. Only the three random
wrappers use the entropy grant. Keep application rows subject to
ordinary validation and preserve the exact edition identity.

Use an explicit host fill provider. Each attempt carries the edition
identity, sequence and byte count. A request can fill at most 1,024
bytes. The executor limits each run to 2,048 attempts and 65,536
requested bytes. Bounded integer sampling permits 32 attempts and
uses the SDK's unsigned big-endian threshold comparison. Reject
invalid arguments before a fill and preserve the declared Result
payloads on failure. Raw byte results use the existing bounded text
arena. Keep host entropy outside the native grant mask.

## Acceptance

Rebuild the original and a separately authored source against the
pinned SDK. Compare their complete console output across multiple
SDK executions and replay using deterministic host fills. Exercise
the singleton retry limit, partial fills, absent providers, ceiling
denial, dead intrinsic references and catalogue tampering. Guest
execution remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
