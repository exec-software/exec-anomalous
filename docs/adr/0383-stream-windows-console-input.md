# ADR 0383 — Stream Windows console input

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-30
- Related decisions — [0301](0301-accept-windows-input-after-a-write.md), [0305](0305-relaunch-windows-programs-in-one-boot.md) and [0382](0382-read-after-a-short-windows-write.md)

## Context

LTR Data's ROT13 repeats ReadFile and WriteFile until it receives EOF
or an error. The previous launch modes specify the final delivery in
advance. Extending their phase and observation tables for every extra
line would tie guest storage to session length and still require a
fixed stopping point.

## Decision

Accept `NYL1` only as the first selection on the selectable test disk,
with profile 2 and the reviewed ROT13 executable. Require a live first
chunk tagged with `0x80 | length` and 1 to 16 printable ASCII bytes.
Run one task on one channel until EOF. Keep the other modes intact.

After each write, check the read and write observations, grant, copied
bodies, replies and committed console bytes. Require an idle receive
FIFO. Publish `kernel.ny_vessel.peer.stream` with the delivery number,
rite sequence, input, actual output, capacity and grant. A response
contains one length byte and that many printable ASCII bytes. Zero
means EOF. The last successful write bounds the next length. Reject
queued data, incomplete replies, device tags and oversized lengths.

Only a valid new delivery retires the current observation pair. Carry
forward totals for completed pairs and bytes. Offset rite sequences
by twice the completed pair count and input delivery numbers by that
count. Reserve counter space for the final exit and accounting.
The Win64 adapter uses the existing private cell to distinguish
another read (5) from EOF (6). In both cases it checks that the next
ReadFile requests the actual WriteFile count. The first read keeps
the application's original buffer capacity.

On EOF retain the final observations through exit and verify the
cumulative totals. Report `kernel.ny_vessel.peer.stream_closed` and
check retirement. On a late refusal preserve committed output, let the
application observe EOF and exit, then report the error after release.
The host independently validates the ordered writes against every
accepted input and checks the full lifecycle, including native runs.

## Tradeoffs

The guest uses constant storage. The host stores the complete input,
output, serial transcript and, under TCG, execution trace. The verifier
limits each input file to 16 MiB. Each serial exchange has a finite
wait, and a slow sender holds the test gate while it waits. This
fixture supports one supervised printable ASCII stream. General pipes,
dynamic DLL loading and a public Windows ABI remain outside its scope.

Keep the count checks in the existing Win64 assembly binding and extend
the Bash QEMU driver. The Rust xtask already verifies the ordered boot,
image, release and terminal records for these runs. Adding a stream
case there keeps one implementation of those checks across launch
modes. There is no new service, public rite or NIL runtime change.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_`
and the [stream checks](../djinn.md#stream-rot13-until-eof). Expect
`Uryyb, Al!NOP` in four writes followed by a fifth read and exit 0.
Exercise EOF after one write, full and shrinking inputs, whitespace,
257 writes and refused replies. Check read and write counts in the TCG
traces, replay with an altered input history, repeat under KVM and
run the earlier Windows smoke tests and normal-image exclusion.
