# ADR 0306 — Replace a refused Windows image

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-28
- Related decisions — [0257](0257-deliver-a-windows-image-after-boot.md), [0270](0303-share-windows-image-placement.md), [0271](0304-select-a-windows-program-after-boot.md) and [0272](0305-relaunch-windows-programs-in-one-boot.md)

## Context

A rejected file used to end the boot. That hid whether the planner
could release its private copy and the kernel could clear the original
receive buffer, then admit a fresh file. The two supported applications
have the same file length and use the same virtual addresses. They need
different writable memory, imports and input handling.

## Decision

Add an explicit recovery request to the default-off selectable test.
Keep the initial selection prompt. The supervisor may send `NYR1` and
the profile byte from ADR 0271. The guest acknowledges the profile and
requires the usual complete `NYI1` transfer and `END1` trailer. A valid
first image starts the ordinary single application run.

Only three typed decisions before application admission permit a retry.

| Reason | Condition |
| --- | --- |
| `ny_plan_declined` | The Ny planner exits with status 1 through 5, leaves its input unchanged and offers zero bytes of placement data. |
| `ny_plan_policy_mismatch` | The planner succeeds and all seven spans pass structural checks, but the proposed copies differ from the linked policy. |
| `ny_plan_digest_mismatch` | Placement passes and the digest of the whole file differs from the selected release. |

On every retry path the planner must have exited normally and retired
with its address space. Wipe and verify the original source pages before
returning their lease. Require the boot allocator baseline, inactive
context and gate, kernel page tables, protection bits and expected
interrupt state. A cleanup error takes precedence over the file decision.
Transfer errors, a malformed plan, unexpected planner status and all
failures after admission are terminal.

Emit `kernel.ny_vessel.image.refused` with the reason, byte count, planner
exit and release evidence, original and current accounting, and confirmation
that no application has started. Reject pending UART data or line errors.
Emit `kernel.ny_vessel.retry` for attempt two. Only then accept `NYN1`
and a profile byte. The host must wait for the new acknowledgment and
readiness before sending a complete file, even for the same profile.
Use that choice for all six vessel runs. A second refusal ends the test.
Single and paired requests retain their earlier failure behavior.

## Tradeoffs

One retry bounds serial and planner work and permits a different profile
without retaining rejected pages. It costs a full second transfer. Checking
the UART detects data already queued at the boundary and cannot date bytes
still in flight. The two pinned releases and their admission rules remain
unchanged. There is no recovery after application entry, command loop or
general Windows loader.

Extend the existing Rust transcript verifier so recovery shares the boot,
application, accounting and shutdown checks with the other launch modes.
The existing Bash harness controls QEMU and validates the execution traces.
The Ny planner still resolves the PE imports. No NIL framework changes,
public guest interfaces or new runtime services are required.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_smoke`
and `./djinn run -- windows-x64-recover-smoke`. Check both directions,
same-profile replacement, buffered and live input, EOF and a valid opening
file. A bad trailer, early or invalid selection and repeated refusal must
end the session. Count planner exits before looking for application entry
in the trace. Reconcile successful retries against one boot and one
allocator baseline with `verify-ny-recovery-transcript`.

Repeat `windows-x64-pair-smoke`, `windows-x64-selectable-smoke` and
`normal-exclusion` through Djinn. Check that the normal image contains
no recovery event or rollback diagnostic.
