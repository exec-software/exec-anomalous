# ADR 0300 — Repeat Windows console input

- Status — Accepted for the pinned ROT13 x64 image
- Date — 2026-12-28
- Related decisions — [0264](0298-separate-windows-code-and-imports.md), [0265](0265-assemble-the-public-workspace-during-setup.md) and [0266](0299-run-a-windows-text-filter.md)

## Context

The first ROT13 image always returned EOF on its second read. That proved
a short read and a counted write. It left the reuse of the program's buffer,
the order of repeated calls and a short final write untested. The original
utility asks for 8,192 bytes initially and uses its last count on retry.
A full 16-byte delivery alone cannot tell the binding whether more data
is waiting.

## Decision

Keep the one-byte length on the serial link and admit 1–32 printable ASCII
bytes after image acceptance. Check the entire frame before allowing the
application to run. A bad byte in the second half must leave no visible
prefix. Split a long frame after byte 16. Keep each native input delivery
and the corresponding output capture limited to 16 bytes.

In the filter task only, initialize the existing mode cell with the number
of deliveries. The Windows binding tracks completed writes and a pending
byte count. A successful read must be followed by a write of the same size
before another read. The final read succeeds with a count of zero. The
kernel enforces the order independently through the task's phase list.
The planner, file identity, permissions and native rite formats stay fixed.

The kernel retains a copy of each write before the next call can reuse the
buffer. Each `kernel.ny_vessel.peer.committed` record carries that write
and its matching input. The existing host verifier checks the split and
byte strings against independently supplied values before the driver joins
the output. The Windows tools ship in their own [source unit](../source-units.md).
Update the guest, tools and host verifier together when rebuilding this disk.

| Input bytes | Write sequences | Delivery numbers | Exit sequence | Serial records |
| ---: | --- | --- | ---: | ---: |
| 1–16 | 2 | 1 | 3 | 51 |
| 17–32 | 2, 4 | 1, 2 | 5 | 52 |

## Tradeoffs

One prevalidated frame keeps rejection atomic and fits the existing
six observation slots. Two deliveries exercise the original read loop
without increasing the native buffer size. An open-ended stream or input
arriving after the first write would need different waiting, cancellation
and partial-output rules. GetKey retains its one-byte input contract.

## Verification

Run `./setup.sh` and follow the [Windows commands](../djinn.md).
`./djinn run -- windows-x64-rot13 'Hello from the second delivery!'`
should produce `Uryyb sebz gur frpbaq qryvirel!` in writes of 16 and 15
bytes, then exit 0. Compare `windows-x64-rot13-smoke` with
`windows-x64-rot13-wine` at lengths 1, 16, 17, 31 and 32. The trace for
17 bytes must show two data reads, two writes, two zero-duration sleeps
and one final EOF. A length of 33, a missing 17th byte or a line feed
at byte 17 must stop before application entry.

Run `cargo test -p kernel --lib` and `cargo test -p xtask ny_vessel` for
frame boundaries and altered transcripts. Repeat `windows-x64-getkey-smoke`
and `ny-vessel-smoke` to check both other peer paths.
