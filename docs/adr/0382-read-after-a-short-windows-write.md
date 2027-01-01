# ADR 0382 — Read after a short Windows write

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-30
- Related decisions — [0301](0301-accept-windows-input-after-a-write.md), [0305](0305-relaunch-windows-programs-in-one-boot.md) and [0381](0381-return-a-short-windows-write.md)

## Context

LTR Data's ROT13 passes the number of bytes written to its next
`ReadFile`. The short-write test checks that argument and returns EOF.
That leaves open whether a new delivery can reach the application at
the reduced capacity, whether it retries a discarded suffix, and which
count it uses after another successful write.

## Decision

Keep the immediate EOF control. On the first supervised live prompt of
`NYF1`, tag `0xfc` takes the same accepted count, length and full reply
as `0xfd`. Check the complete second attempt and commit only the strict
prefix. Compare the console copy with the saved attempt before any
later write can reuse that copy. The second prompt reports sequence 4,
delivery 2, the committed prefix and its length as capacity.

Require an idle receive FIFO before this prompt. Accept one length
byte and that many printable ASCII bytes, from 1 through the count just
committed. No other device decision is valid here. A refused answer
leaves the two earlier writes intact. Deliver the short count and EOF,
retire the tasks, then report the reason and end the session.

For a valid answer publish `0x200 | count` in the existing private cell.
The Win64 adapter checks the short acknowledgment exactly as for
`0x100 | count`. It returns the count and requires ROT13 to request
that capacity before making the third native read. After the ordinary
third console commit publish mode 3. Check the fourth read against the
third write's actual count before returning EOF. The private failed-read
mode moves to 4. The kernel and adapter ship together in the same disk.

Preserve the full second attempt, the short prefix and the third output
separately. Only committed bytes reach stdout. Require the program's
own exit 0, checked retirement and a new selection before the driver
sends another executable. No input, count or device state crosses that
boundary.

## Tradeoffs

The extra prompt proves the driver can withhold input until the
preceding commit. It holds the existing test gate for one more bounded
serial wait. This remains a simulated device with at most three input
deliveries, confined to the supervised fixture. It supplies no general
pipe service or public ABI change.

Keep the Win64 argument checks in the existing two-page assembly
binding. Extend the Bash QEMU driver and the Rust xtask verifier in
place so all launch modes use the same trace, accounting and cleanup
checks. Ny placement, Matrix presentation and the NIL runtime are
unchanged.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_`
and the [continuation checks](../djinn.md#read-after-a-short-write).
Expect `NOPR` for `AB CD 1 E`, compared with `NOP` for immediate EOF.
Check four reads, three writes, one short acknowledgment and one EOF
before GetKey echoes `Z`. Exercise a shorter final input, a full
15-byte final input, refused replies and a fresh ROT13 launch.
Repeat the previous Windows smoke tests and normal-image exclusion.
