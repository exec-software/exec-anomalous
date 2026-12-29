# ADR 0272 — Relaunch Windows programs in one boot

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-28
- Related decisions — [0257](0257-deliver-a-windows-image-after-boot.md), [0268](0268-accept-windows-input-after-a-write.md), [0270](0270-share-windows-image-placement.md) and [0271](0271-select-a-windows-program-after-boot.md)

## Context

A reboot between GetKey and ROT13 resets the processor, allocator and
UART. A successful second boot says little about what the first program
left behind. These utilities share code addresses but require different
writable extents, mailboxes, input protocols and return addresses.

## Decision

Extend the default-off selectable disk with an explicit two-launch
session. Preserve the original prompt and all single-launch exchanges.
A selection consists of a four-byte tag followed by the binary profile
ID from ADR 0271. The driver knows which version of the disk it built.

| Prompt | Tag | Effect |
| --- | --- | --- |
| `kernel.ny_vessel.select` | `NYS1` | Run the existing single launch |
| `kernel.ny_vessel.select` | `NYP1` | Run the first launch of a pair |
| `kernel.ny_vessel.next` | `NYN1` | Run the second and final launch |

Each choice fixes that launch's complete carrier before the `NYI1`
transfer. Each launch starts a new Ny planner, checks the complete
release, withdraws the planner and source, and creates an isolated
application peer. A repeated program must take that same path. No host
command names a mapping, binding, grant or executable address.

The first speaking task yields to its peer. Both must exit, return
their frames and retire their channels, tasks, mappings and circles.
Check the inactive gate, restored kernel page tables, protection bits,
interrupt state and original allocator accounting. A late live-input
failure remains terminal after cleanup. Reject data or a line error
already pending at the UART before the second prompt. Only then may the
driver send another choice and wait for its acknowledgment and readiness.
No third choice is read. The UART check covers bytes pending at the
boundary. It cannot establish when an in-flight byte was sent.

Run the five other Ny cases once, after the final speaking task.
One terminal record covers both peers and all seven runs. Each
application starts its input sequence at one. Preserve the physical
display and the serial transcript across the handoff. Keep input,
application buffers, writable pages and permissions local to a launch.

## Tradeoffs

A bounded pair exercises both directions of a layout change and permits
repeated launches without adding a command interpreter, new rites or a
Windows process service. Each launch pays the cost of a full transfer
and verification. A failure terminates the test. Concurrent processes,
arbitrary PE files, DLL loading and retries remain out of scope.

Extend the existing Rust host verifier to check the original serial
stream against one boot and one allocator baseline. Sharing the existing
speaking, release and terminal checks avoids a second implementation
of the lifecycle grammar. The existing Bash driver owns QEMU and the
trace files. The placement logic remains in Ny. No public NIL or guest
ABI changes are needed.

## Verification

Run `cargo test -p kernel --lib ny_vessel_layout`,
`cargo test -p xtask ny_vessel_smoke`, and
`./djinn run -- windows-x64-pair-smoke`. Check both orders, repeated
GetKey, live EOF and two live requests. Split the QEMU user trace after
the first peer and its speaking task both reach their exit gates.
Check each part against its own planner and binding symbols. Entry
addresses alone are ambiguous because the planners and vessels reuse the
same user window.

A queued request or a failed first live reply must prevent a second
prompt. An invalid or truncated second selection, bad trailer,
other utility or changed file digest must prevent second application
entry. Replay a saved transcript with `verify-ny-pair-transcript` and
reject a second boot, displaced release, stale input or wrong totals.
Repeat `windows-x64-selectable-smoke` and `normal-exclusion` to check
the earlier path and the ordinary kernel.
