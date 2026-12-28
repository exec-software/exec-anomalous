# ADR 0267 — Protect the Android linker's stack prefix

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [ADR 0238](0238-map-the-android-linker-random-state.md), [ADR 0261](0261-name-the-android-linker-random-state.md) and [ADR 0263](0263-map-the-android-linker-additional-stacks.md)

## Context

After receiving 48 KiB for additional stacks, Bionic asks to make the
first 16 KiB inaccessible. The existing allocation owns lease and
page-table records for the whole extent. A successful reply must change
actual user access and the supervisor's suspended-copy checks while
retaining the backing and the offsets of the remaining pages.

## Decision

Preserve the first twelve launches. In the thirteenth, the Linux veil
recognizes syscall 10 only for the base returned by sequence 12, length
16,384 and protection zero. It exercises a rejected result of 1, then
offers zero for the same suspended call. The supervisor checks the sealed
caller, saved frame, placement, preceding mapping ticket, active name
and unchanged allocation. The rejection leaves all twelve pages writable.

Under the prepared reply, validate the inactive caller's complete mapping
and its leases. Clear the four leading leaf entries. Keep the old root,
all backing pages and both siblings pinned. Flush the non-global
translations on the single bootstrap processor and read the tree back
before permitting the caller to run. After a partial write, failed flush
or ambiguous readback the caller stays fenced. The test fails without
sending a success reply. The existing terminal withdrawal handles the
verified prefix and keeps the mapping owners until removal is certain.

Check the four pages and the boundary into the usable stack through
the suspended-copy paths on the next call. Read and write preflight must
deny the guard. Reads must leave the destination unchanged. All eight
remaining pages must be readable, writable and non-executable at their
original offsets. Preserve the thread allocation, named random state,
registered word, thread pointer and private stack canary throughout.

Hold request 14, `sigaltstack(0x7fff0000e930, NULL)`. Only two arguments
are public. Compare the complete saved frames inside the supervisor.
Retire the tasks and withdraw the allocations in reverse order.

## Consequences

The operation has a fixed geometry and a single owner. It adds neither
a new native operation nor a Dimension SDK contract. This extends the
existing one-page Rust observer and its Rust replay checker so earlier
receipts and the same executable-page limit apply throughout the test.
A separate service would require a new handoff and an independent
qualification path.

The earlier twelve-launch transcript is incomplete for this revision.
Use all thirteen launches and matching retained inputs. Replay accepts
at most 224 KiB per boot and 4 KiB per record. Arbitrary protection
changes, restoration of access, alternate stack registration and signal
delivery remain open. The dynamic application has yet to enter its own
code in Anomalous.

## Verification

Use the [pinned Android inputs](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/5acfd497abf6e73089f8a700ba20ed5f44e90bbf/README.md).
Run `./djinn run -- android-linker-smoke` at both memory sizes and compare
the twelfth and thirteenth launches. Check the three projected protection
inputs, the single refusal, four inaccessible pages, eight writable pages,
successor request and resource restoration. Run
`cargo test --locked -p kernel --lib --features android_linker_test` for
page and ownership checks, including partial writes and flush failures.
Run `cargo test --locked -p xtask android` for the replay rules and
[compare the guest measurements](../../notebook/Development/2026-12-28%20Android%20Linker%20Stack%20Guard.md).
