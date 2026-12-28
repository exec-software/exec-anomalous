# ADR 0231 — Install the Android linker's temporary thread pointer

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-26
- Related — [ADR 0077](0077-prove-task-owned-fs-bases.md), [ADR 0129](0129-return-the-pinned-linux-loader-set-fs.md) and [ADR 0213](0213-observe-the-android-linker-first-call.md)

## Context

The Android linker first sets FS to a temporary thread control block
on its initial stack. The pinned glibc linker uses a later anonymous
mapping. Neither glibc's mapping requirement nor a check for a canonical
address establishes that Bionic's block belongs to the suspended caller.

## Decision

Keep two independent launches in the existing, default-off
`android_linker_test`. The first retires the initial request unchanged.
The second returns zero from `arch_prctl(ARCH_SET_FS)` exactly once and
retires the next request, `getpid`, without publishing a process ID.
Use the unmodified program, interpreter, initial stack and firmware item
from ADR 0213. Neither launch has a library file service.

The existing userspace observer recognizes the pinned request. It reads
72 bytes through native operation 18, checking the self pointer at offset
zero and the two linker pointers at offsets 8 and 64. The window covers
the three observed words. It makes no claim about the size of a general
Bionic thread control block.

The kernel treats the bytes as opaque. Require the entire window to
reside in one readable, writable page of the caller's admitted initial
stack. Accept eight-byte alignment. Recheck the live suspended pair,
the original address space, the stack extent and the observed bytes
under the prepared reply. The witness carries no authority. Only the
live scheduler authorization may commit the task's staged FS update.

- Refuse an address in the program mapping. The pending caller and zero
  FS base must survive the attempt.
- Stage the real base with native operation 22. Refuse a mismatched
  completion token without consuming the proposal or changing the frame.
- Commit the matching completion with the scheduler handoff. Only RAX
  changes in the saved caller frame. The hardware return path installs
  FS for the caller. Require that base on the next actual syscall and
  zero FS on kernel entry and in both native tasks.
- Check the owner and stack again before retiring the unanswered second
  request. Release TLS before the original stack, then recover the
  initial allocator and CPU state.

## Implementation scope

This extends the existing freestanding Rust observer and Rust xtask
verifier in place. They use the same assembly gate, native invocation
encoding, saved-frame checks and retained artifact reader as the first
launch. Keeping both launches in the same vessel and verifier lets the
test compare the two paths without introducing a second runtime or a
new service. The existing operations and their wire formats are unchanged.
There is no new public Dimension declaration or build target.

## Consequences

The first successful return qualifies one temporary FS base. It leaves
process identity, subsequent TLS installation, relocation, library loading
and application entry open. The addresses and register values in the
verifier apply only to these measurements.

[Reproduce the test](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Guest measurements](../../notebook/Development/2026-12-26%20Android%20Linker%20TLS.md)
