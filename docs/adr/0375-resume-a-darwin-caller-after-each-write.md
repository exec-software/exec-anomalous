# ADR 0375 — Resume a Darwin caller after each write

- Status — Proposed
- Date — 2026-12-30
- Related decisions — [0314](0314-discover-darwin-images-at-boot.md) and [0368](0368-run-a-returning-darwin-c-main.md)

## Context

A returning C program could make one successful write. Its next trap
had to be the exit call from the startup shim. A program that emits the
same greeting in three pieces therefore failed on its second call.
Collecting the pieces in a C wrapper would hide the very behavior we
need to exercise. Each call must suspend the client, reach the Ny
service and return a result before the next call starts.

## Decision

Extend the returning entry convention from ADR 0368. Keep the same
loader, two providers, call selectors, service and process exit.
Permit one to eight stdout writes with a combined limit of 256 bytes.
The [service entry](https://github.com/exec-software/exec-anomalous-vessels-darwin-veil/tree/2bc4334c0e91d71089b052edfab3e325c9b2e4f8)
resumes the Ny task for each request. If the first write was refused,
retain the earlier contract of one successful retry and then exit.
The kernel selects the permitted sequence from the admitted executable
before the first trap.

Use the bytes before the final NUL in the client's constant array as
the payload. Advance the input offset by the number of committed bytes
modulo the payload length. A write must start at that offset, consume
at least one byte and stop at or before the end of the payload. A new
pass can start at the beginning only after completing the previous one.
Exit requires at least one complete pass and no unfinished pass.

At syscall entry, copy each slice to the unused tail of the fixed
capture before handing the call to the Ny service. Check the bytes, the live bindings and the two saved
return addresses on every write. Keep the committed length unchanged
until the scheduler consumes the matching reply and the resumed frame
has been read back. At exit the shim must have reused its saved slot
for the exit call. Publish the individual records only after restoring
both tasks' resources.

Extend the existing Rust host verifier so offline replay and live
boots still use the same file resolver, boot checks and record parser.
Each adjacent `held` and `write` pair describes exactly one call.
Validate the received bytes against the executable and compare the
partition as well as the aggregate output between the two memory
sizes. The public kit also checks the exact partition of its example.

## Alternatives and consequences

The fixed limits bound storage for request frames, replies and logs.
They keep single-write transcripts valid without introducing an
allocator or a second service. The order rule allows an independent
replay check using the original executable. It excludes unrelated
buffers, skipped ranges and partial final messages. Replay alone
cannot infer the intended sequence of calls from arbitrary C code.
Two legal partitions can produce identical stdout.

## Verification

Follow [Multiple writes from C](../optional-runtime.md#multiple-writes-from-c).
Compare the 7, 6 and 2 byte greeting with the one-write client.
Run the [four-call client](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/3e47ff532c6ad67051f893396bb52493d9c2045f/test_writes.c)
to exercise the offset reset and direct errno access. Test eight
writes totaling 256 bytes. Reject a ninth write, an overrun, a gap,
an overlap and an incomplete final pass. Replay the logs with the
wrong client and check both original refusal and retry clients.
