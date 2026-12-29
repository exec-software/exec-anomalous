# ADR 0311 — Run the Darwin dimension C consumer

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0273](0309-check-darwin-bsd-replies-in-the-caller.md) and [0274](0310-link-an-independent-darwin-runtime.md)

## Context

The assembly caller verifies the library at its machine entry points.
It cannot tell us whether a consumer of the public Dimension header
gets the same return values, symbol spellings or errno pointer.
[Dimension ADR 0014](https://github.com/exec-software/exec-anomalous-dimension/blob/fa3b8a3516798589b028517a5456bce19b7d67cb/docs/adr/0014-darwin-c-interop.md)
requires an actual guest call through those declarations.

## Decision

Add a separate opt-in `darwin_c_test` profile. Compile the published
[C11 client](https://github.com/exec-software/exec-anomalous-dimension/blob/fa3b8a3516798589b028517a5456bce19b7d67cb/code/tests/darwin.c)
against the pinned [header](https://github.com/exec-software/exec-anomalous-dimension/blob/fa3b8a3516798589b028517a5456bce19b7d67cb/code/interop/darwin/open.h)
with Clang targeting x86-64 Darwin, without system headers or libraries.
C is the external compatibility test. The result function and service
remain Ny. [NIL-0237](https://github.com/exec-software/exec-nilf/blob/8ca1ef5d4fd177c39d0cf52c877ba5c23417c47b/docs/design/NIL-0237-darwin-freestanding-export.md)
allows that same function to be compiled as a Mach-O object. The
[Darwin dimension](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/2d4863490fe1eeb621b160d92345fd521767e207)
archives it with the x86-64 bindings. A small entry routine reserves
stack storage, calls the consumer and traps if it returns.

The host uses LLD to resolve the native objects. The build checks the
two source digests, compiled client, import set, archive definitions and
complete intermediate. That private file contains an LC_MAIN entry and
a dylinker command. It has no imports left, no rebases and no bindings.
The existing Rust image builder verifies the full file digest, then
copies only the linked code and constant at their original VM addresses.
This reuses the existing static header and admission checks and avoids
a second independent Mach-O writer. The new LC_UNIXTHREAD names the
actual shim entry. Unused space before it contains INT3. The kernel
independently pins the entire payload including this gap.

## Evidence and tradeoffs

The kernel checks the approved call sequence and samples the active C
frame before scheduling the veil. R14 holds the errno pointer. The
volatile result at RBP minus 24 preserves the signed return value for
the next trap. Each observation also validates the return PC, saved
registers, entry continuation, four-byte errno and adjacent guard.
Unlike the assembly retry, Clang's retry follows a successful comparison
and enters with carry clear. Keep the assembly test for both incoming
carry transitions.

The profile depends on the reviewed compiler layout. A changed build
needs a new comparison of code, frame and section offsets. A pin mismatch
stops packaging. This profile grants no new native operation and accepts
no supplied executable. It does not implement general dyld loading, other
clients or multiple threads. All fixture inputs are project sources.

## Verification

Follow the [build guide](../optional-runtime.md#darwin-c-consumer).
Run all three Darwin smoke commands and check each transcript only with
its own verifier. The C caller must observe -1, then 10, with errno
changing from 0 to 9 and remaining 9. It exits with status zero. A C
return of 1 or 2 instead reaches UD2 at `0x1000002c1`.
Check the host tests for altered stack words, register pointers, link
outputs and mislabeled transcripts. Run `./djinn run -- normal-exclusion`
to confirm the ordinary image contains none of the three fixtures.
