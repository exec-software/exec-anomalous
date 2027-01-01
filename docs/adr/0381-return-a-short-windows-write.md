# ADR 0381 — Return a short Windows write

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-29
- Related decisions — [0298](0298-separate-windows-code-and-imports.md), [0301](0301-accept-windows-input-after-a-write.md) and [0380](0380-interrupt-a-windows-write-before-commit.md)

## Context

A successful synchronous [WriteFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-writefile)
reports the byte count through a DWORD. A device can accept only a
prefix, as in a [nonblocking byte pipe](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-type-read-and-wait-modes).
The LTR Data ROT13 executable passes that same DWORD as the capacity
of its next read. An implementation that returns the requested length
could print the correct prefix and still leave the program in the wrong
state. The previous interrupted-write test cannot detect this case.

## Decision

On the first live prompt of a supervised `NYF1` pair, accept `0xfd`,
one byte for the accepted count, one byte for the reply length and the
complete reply. Require 1 ≤ count < length ≤ first write length ≤ 16.
Validate every input byte as printable ASCII before offering a second
delivery. Missing or invalid input leaves the first write intact and
ends the session after cleanup. Ordinary prompts reject this tag.

Admit and copy the entire second console request. Check its full length
and printable bytes before revalidating the task and committing only
the accepted prefix. Count one successful console operation. Preserve
all attempted bytes for verification and count only committed bytes in
the console ledger. Verify the console copy against the saved prefix
before reporting `peer.write_short`. The record names the input, full
attempt, actual output and byte count. Only the output contributes to
stdout.

Keep the normal empty OK rite reply. After the commit and reply checks,
publish `0x100 | bytes_committed` in the stopped peer's existing private
mode cell. The Win64 binding checks the reply, sequence 4, one previous
write, the pending request and a positive strict prefix. Return true and
the exact DWORD. Require the next read to present that count before
returning EOF. The application chooses exit 0 without retrying the suffix.
Check the first launch and full retirement before supplying a fresh
program. No limit survives into the replacement.

## Tradeoffs

The opt-in fixture simulates limited device capacity. It does not
implement pipes, asynchronous output, zero-byte success or a general
short-write policy for native callers. The private mode cell avoids
changing the public rite format or the NIL runtime. A later general
device interface will need its own byte-count contract.

The adapter must stay on the executable page while the import page
remains read-only and non-executable. The Ny vessel's optional
`anomalous_ny_compact_headers=1` assembly setting shares the request
header stores across eight sites. Each interrupt keeps its own return
address. The ordinary layout remains byte-identical. Only the ROT13
build requests the compact form. Keep this ABI-specific assembly in
the existing binding. Extend the existing Rust transcript checker and
Bash QEMU driver so they share the established accounting, ordering
and retirement checks. Ny placement and Matrix presentation stay intact.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_`,
`./djinn run -- ny-vessel-smoke` and the [short-write checks](../djinn.md#return-a-short-write).
With `AB`, `CD` and count 1, expect `NOP`, exit 0 and one EOF. The
full-write control prints `NOPQ` and exits 0. The interrupted case prints
`NO` and exits 1. Check both the trace and the raw serial records.
Repeat ordinary launches, failed reads and writes, refusal and cleanup
tests, and `./djinn run -- normal-exclusion`.
