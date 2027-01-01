# ADR 0404 — Run two independent Windows streams

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2027-01-01
- Extends [0383](0383-stream-windows-console-input.md) and [0403](0403-relaunch-after-windows-stream-eof.md)

## Context

After one ROT13 stream ends, the guest can already run GetKey or
a new ROT13 with buffered input or one live reply. This checks a fresh
initial read but leaves open whether the second process can reuse
its own observation slots, reduce its read limit and finish on its
own EOF. The two processes run at the same user addresses.

## Decision

Keep the opening `NYT1` request and the existing second prompt. After
a successful stream and complete retirement, that prompt accepts
`NYU1` with profile 2 for another streaming ROT13. The existing `NYN1`
response retains its ordinary launch behavior. No opening selection,
retry or other paired launch accepts `NYU1`.

Represent the choice after a stream as a distinct selection phase.
The kernel executes at most one additional speaking run before its
final launch. The final selection supplies the new input policy and
profile. It never requests another selection. Keep the existing checks
for a quiet UART, restored allocator, inactive gate, wiped pages and
retired channel. Load the original executable through the planner
again. Each stream starts at delivery one with a fresh input limit.
A malformed reply ends its own exchange after cleanup.

Keep the Bash transport and Rust xtask checks with the existing driver
and verifier. They already own the QEMU conversation, the ordered Ny
lifecycle and the two execution traces. Reuse the stream parser on
each LF-terminated input history separately. Both sequences must match
their prompts, writes, closes, exits and releases. Require one terminal
record with totals across the two speaking runs and five native runs.
No new service, Win64 import, public rite or NIL API is required.

## Tradeoffs

The host supplies each initial chunk separately. A blank line closes
the active stream. End of file persists, so the next process can still
write its initial chunk but receives no replies. Both programs use the
same display. Host histories and traces grow with input. Each verifier
input file remains bounded at 16 MiB. The guest reuses its existing
fixed storage. The programs run in sequence and share no pipe.

## Verification

Run `cargo test --locked -p kernel --lib ny_launch_profile` and
`cargo test --locked -p xtask ny_vessel_smoke::tests::stream_pair`.
Use the [two-stream example](../djinn.md#run-two-rot13-streams-in-one-boot)
and the [relaunch smoke test](../djinn.md#launch-another-program-after-stream-eof).
End the first process at capacity one. Check that the second accepts
two full chunks and then smaller inputs. Test an empty stdin, more than
255 writes in both streams, an invalid profile and a late invalid
second reply. Swap the histories and remove either close or release
to confirm replay rejects those records.
