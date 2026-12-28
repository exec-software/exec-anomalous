# ADR 0234 — Register the Android linker's exit word

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0130](0130-return-the-pinned-linux-loader-tid.md) and [ADR 0233](0233-map-the-android-linker-thread-storage.md)

## Context

After setting up its temporary thread storage, Bionic asks to register
the address of its main thread's ID. The ID already occupies four bytes
in the original interpreter image. The Linux test validates a word in
an anonymous mapping acquired later in startup. Both regions are
writable, so a write permission check alone cannot establish which
allocation owns the proposed word.

## Decision

Keep the four earlier stopping points. Add a fifth launch that returns
the previously observed thread ID from `set_tid_address` and holds a
second `gettid`. In a sixth launch, answer that call with the same ID
and hold the next request. The observer selects the ID and recognizes
the foreign calls. It uses the existing native stage operation 36 and
completion operation 20.

Require the live suspended caller's writable, non-executable final load
region, before its stack. Check the aligned word and the corresponding
physical offset against the retained mapping. Verify that the separate
three-page allocation is attached and disjoint. Sample the word under
the sealed request, then again under the prepared scheduler reply.
Bind the sample to the caller and observer, service incarnation, root,
FS base and dispatch tickets. Only the exact completion can publish the
registration and return the earlier ID. Preserve the pending request
across a writable address in the wrong allocation, a second proposal,
a spent mapping token and a different result.

Check both thread storage pointers and the original word under each
successive suspended call. A spent registration token cannot complete
the scalar reply. Retire the registration with the final prepared
exchange. Retain only measurement data after retirement. Discard any
pending or active registration on a contained fault.

## Consequences

The single caller has no surviving shared address space or futex waiter.
As in the Linux test, retirement leaves the word intact until mapping
teardown. Clearing a shared word at thread exit and waking waiters
require a separate lifecycle test. The original-region restriction also
limits this path to the pinned launch layout.

The shared Rust policy and freestanding observer must exercise the
same assembly gate and saved frames in all six launches. The Rust
xtask verifier reconstructs those frames from the same retained inputs.
Extending these existing components keeps one reproducible test from
guest entry through replay. No new service, native operation, SDK
contract or build target is required. The normal image excludes this
supervisor.

## Verification

Run [the Android linker smoke test](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md)
and replay both transcripts. Require two registration receipts, one
retirement at sequence 6 and one at 7. The last request is a read-access
check for `/dev/urandom`. Leave it pending. The interpreter has yet to
transfer control to the dynamic command.

[Guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20Registration.md)
