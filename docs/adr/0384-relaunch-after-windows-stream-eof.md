# ADR 0384 — Relaunch after Windows stream EOF

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-31
- Related decisions — [0305](0305-relaunch-windows-programs-in-one-boot.md) and [0383](0383-stream-windows-console-input.md)

## Context

A single ROT13 process can keep reading until EOF. It uses the last
write count as its next read capacity. The guest reuses observation
slots and carries forward delivery and byte totals. Rebooting after a
stream clears that state and cannot demonstrate whether the next
program receives a fresh console, input sequence and writable space.

## Decision

Accept `NYT1` with profile 2 only at the first selection on the
selectable disk. Resolve it into one streaming speaking run followed
by a single ordinary launch. Keep `NYL1` as the one-program stream.
Both use the same Win64 adapter and the same length-prefixed protocol.
An empty line on the host sends a zero length to the first program.
A later line can belong to a live replacement.

Require the ordered stream writes, cumulative close and application
exit 0. Check both task releases, channel retirement, wiped memory,
restored allocator accounting and the inactive gate before requesting
another selection. A late input error remains terminal after cleanup.
Reject queued bytes before the next prompt. The driver validates the
first release against this boot's initial frame count before sending
the second choice. It withholds that choice on invalid local input.

Accept only `NYN1` at the second prompt. Run the selected planner again
and verify a separate image transfer, even for a second ROT13. The
replacement can use GetKey, buffered ROT13 or a live ROT13 with one
reply. Each starts at delivery one with its own read capacity. The
physical display and boot transcript persist. The terminal counts cover
both speaking runs and the five remaining native runs.

## Tradeoffs

Two launches exercise reuse of the same user addresses without adding
a general process manager. Input is still printable ASCII and each host
reply has a 30-second deadline. The stream can have a variable number
of writes, so the host records its history on disk and the verifier
applies the existing 16 MiB per-file limit. The UART check detects
already queued bytes, without making a timing claim about bytes in
flight.

The existing Bash driver compares the retirement records and splits the
TCG trace at the first task pair's last exit. Extend the Rust xtask
verifier in place to share the existing stream parser, ordered lifecycle
checks and terminal accounting with both single and paired launches.
The native replay command also uses the shared boot parser once. It
accepts archived logs from before device reporting, while live boots
require exactly one absent-device record at the expected position.
Stream relaunch was introduced after that record, so even an offline
relaunch replay must contain it.
The change adds no service, public rite, Win64 import or NIL SDK API.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_`
and the [relaunch checks](../djinn.md#launch-another-program-after-stream-eof).
After `Uryyb, Al!NOP`, expect GetKey to echo `Z` and exit 122, or a
fresh ROT13 to accept two 16-byte chunks after a one-byte final read
limit. Exercise 257 writes, malformed stream input, a queued selection,
repeated opening tags and a mismatched second file. Compare TCG and
KVM, verify an altered history is refused, and repeat the original
stream, pair and normal-image exclusion checks.
