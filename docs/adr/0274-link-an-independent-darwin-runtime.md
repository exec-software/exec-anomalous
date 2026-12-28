# ADR 0274 — Link an independent Darwin runtime

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0272](0272-run-a-static-darwin-program-through-a-ny-veil.md) and [0273](0273-check-darwin-bsd-replies-in-the-caller.md)

## Context

The original Mach-O checks a BSD register reply. A program calling a C
library expects a different result on failure. The library must return a
signed -1, make the error available through a stable pointer and preserve
a full-width byte count on success. Putting those rules in the veil would
change what a direct syscall observes.

## Decision

Keep the raw test and add an opt-in `darwin_runtime_test` profile.
Build the [Darwin dimension](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/39584df5a9b031558d2ced2c555e114ffb97df0e)
as a static archive. A separate assembly client imports only `_write`,
`___error` and `__exit`. The bindings clear unused arguments and issue
the traps. The write binding captures carry and tail-calls Ny. Ny
translates the reply and stores a four-byte errno only on failure.
The service remains in another address space with the same gate protocol.

Use the pinned vessel compiler with the freestanding export added in
[NIL-0236](https://github.com/exec-software/exec-nilf/blob/4be8eb5e6a2621c97211e92e3691c37daef4379a/docs/design/NIL-0236-freestanding-export.md).
Only the new dimension uses the extra assembler. GNU ld resolves the
archive and caller above 4 GiB. ELF objects are internal build inputs.
Only the resolved RX bytes go into the 768-byte Mach-O. Extend the
existing Rust host builder so both profiles share Mach-O construction,
read-only kernel link inspection, boot and log validation. Keeping these
checks together avoids duplicating the host admission rules.

Use published [write](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/write.2.html)
and [_exit](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/_exit.2.html)
behavior and the [errno declaration](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/sys/errno.h).
The test imports no vendor SDK, runtime, shared cache or implementation
source. The [Dimension declaration](https://github.com/exec-software/exec-anomalous-dimension/blob/99369ad68112ac3aaf28549eae61a2432e28a16b/code/interop/darwin/open.h)
describes the C interface. The booted consumer is assembly.

## Consequences

The caller reserves 32 bytes at the top of its private stack. Its one
thread owns errno at `0x7ffeffeffff0`. Both writes resume at the same
library PC. At each trap the kernel copies 40 bytes from the current
caller through the checked user-copy path, including the saved return
address. It validates the order, full-width previous result, pointer,
guarded errno and spare word. It reports observations after teardown.

The host and kernel independently check a SHA-256 pin covering all 408
payload bytes. Changed compiler output needs fresh review. Each profile
admits one fixed executable. Supporting other programs, multiple threads,
dynamic imports or general file descriptors will need separate tests
and storage decisions. This adds no native authority.

## Verification

Follow the [runtime build instructions](../optional-runtime.md#darwin-runtime).
The host checks a count above 4 GiB and two guard words. Boot both
profiles at 96 and 320 MiB. The raw test must continue to observe positive
9 with carry set. The library caller must observe -1 and errno 9, then a
ten-byte result with errno still 9. Both exit with zero and restore their
resources. Replay must reject mismatched profiles, altered observations
and missing records. Run `./djinn run -- normal-exclusion` to check that
neither payload nor its proof markers appear in the ordinary kernel.
