# ADR 0276 — Protect the Android linker's RELRO pages

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [Stack guard](0267-protect-the-android-linker-stack-prefix.md), [signal stack registration](0270-register-the-android-linker-signal-stack.md) and [stack name](0272-name-the-android-linker-signal-stack.md)

## Context

After naming the alternate signal stack, Bionic asks to make its own
relocated data read-only. The original ELF bytes cannot serve as a
reference for data the interpreter has already modified. A successful
return must preserve the live contents and leave the next writable
segment usable, including the registered thread word.

## Decision

Keep the first fifteen launches unchanged. In the sixteenth, the veil
proposes result 1 for sequence 16. The supervisor refuses it, retains
the pending ticket and saves the ten writable pages in private scratch
space. The only supported request is
`mprotect(0x60180000, 40960, PROT_READ)`.

For a zero reply, bind the caller to the prepared scheduler transition,
the earlier stack allocation and the named registration. Check the
inactive root, all leases, the composed page tree and the two writable
load segments. Compare the snapshot again. Remove only the writable
bit from each leaf of the first segment, invalidate translations and
verify the complete paths before resuming Bionic.

Read back every byte and check write preflight on every protected
page. Check the first and last pages of the next load for write
access. Repeat these checks at the next suspension, then clear the
scratch space. Keep the next `prctl` pending. Restore write permissions
in reverse order after retirement while all owners are still present.
An uncertain store prevents normal selection and release.

## Tradeoffs

The Android profile uses one complete ten-page range. Linux still
uses the original one- and two-page prefixes. Their shared mapping
code records the first physical leaf and per-page accessed and dirty
bits. It verifies that these reproduce each original entry before
any store. This requires contiguous backing and uniform permissions.

Reuse private buffers from the mutually exclusive Linux loader test
and keep relocated bytes out of the serial transcript. The existing
single-page Rust observer and Rust xtask replay share the earlier
frame and correlation checks. No native operation, new service or
Dimension interface is added. The Android recording limit grows
from 288 to 320 KiB. Each record still has a 4 KiB limit.

The next request covers only the zero-fill part of the following load.
Handling that name, general protection changes, signal delivery and
dynamic application entry remain open.

## Verification

Use the [fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/440c326dbfdb6ccc9175ee7ef0b9a6d8c343c0fb/README.md).
Run `./djinn run -- android-linker-smoke` at both memory sizes.
Launch fifteen holds sequence 16. Launch sixteen emits one
`relro_reply` and holds sequence 17 with five projected arguments.
The [guest measurements](../../notebook/Development/2026-12-28%20Android%20Linker%20RELRO.md)
include independent page-table observations.

Run `cargo test --locked -p kernel --lib --features android_linker_test`
for mapping geometry, interrupted stores and restoration. Run
`cargo test --locked -p xtask android` for replay and retained inputs.
Use Djinn's `linux-loader-entry-smoke`, `linux-loader-echo-smoke` and
`linux-loader-cat-smoke` targets to exercise both Linux reductions.
