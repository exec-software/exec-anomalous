# ADR 0380 — Interrupt a Windows write before commit

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-29
- Related decisions — [0301](0301-accept-windows-input-after-a-write.md), [0305](0305-relaunch-windows-programs-in-one-boot.md) and [0307](0307-relaunch-after-a-windows-read-failure.md)

## Context

The original LTR Data ROT13 executable exits 1 after either a failed
read or a failed write. A supervisor that checks only the exit code
cannot tell which operation failed. Counting one console commit per
input delivery would also claim output the user never received.

## Decision

Extend the first live prompt of [the supervised pair](0307-relaunch-after-a-windows-read-failure.md).
After the first write commits, byte `0xfe` requests an interrupted
second write. A count from 1 through the first write's length and that
many printable ASCII bytes must follow. Check the full delivery before
arming the error. Empty, truncated, oversized or malformed replies end
the session after cleanup. The ordinary count, EOF and failed read
replies retain their meanings. The new byte is invalid on an ordinary
prompt, including a replacement program's prompt.

Deliver the new input normally. ROT13 computes its own output and calls
`WriteFile`. Admit the second console call, copy and validate its actual
payload, then reject it with the existing `interrupted` status after
revalidating the task. Clear the scratch buffer. The commit closure
never runs. Require the first console copy and the cumulative committed
byte count to remain intact.

Only the private ROT13 binding accepts this empty interrupted reply.
Check the envelope, sequence 4, one completed write and a pending write.
Return false with zero bytes written. Require the original executable
to call `ExitProcess(1)` at the next gate. Check both deliveries and
both attempts. Report the second as `kernel.ny_vessel.peer.write_failed`
with its input, attempted bytes and zero committed bytes. Count the
interruption as one call with no commit, console write or policy denial.
The driver reconstructs stdout exclusively from successful commits.

Follow the existing release checks and identify `WriteFile` with two
deliveries in the retirement record. Check the complete first result
before offering a second executable. The second application receives
fresh state. Only one replacement is possible.

## Tradeoffs

The opt-in test exercises a real rejected console call and the Windows
program's own error handling. The device interruption is simulated.
Short writes, Windows pipes, last-error reporting, crashes and arbitrary
program recovery remain open. No public guest or NIL interface changes.

Keep the checked acknowledgment beside the private Win64 binding in
the existing two-page layout. The generic Ny adapter and other Windows
profiles retain their original reply checks. Extend the existing Rust
transcript verifier to reuse its exact launch, retirement and resource
checks. The existing Bash driver owns QEMU, input framing and execution
traces. The Ny planner and Matrix presentation remain unchanged.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_smoke`
and `./djinn run -- windows-x64-write-failure-smoke`. With `AB` then
`CD`, expect committed `NO`, attempted `PQ`, exit 1 and a fresh launch.
The control prints `NOPQ` and exits 0. The error trace must contain two
successful read returns, two write returns, one failed write and no EOF
or failed read. Replay with `verify-ny-write-failure-transcript` and
reject altered input, attempted bytes, success counts or handoff order.

Repeat the read failure, image recovery, paired, selectable and dedicated
Windows tests. Check the ordinary image with `./djinn run -- normal-exclusion`.
