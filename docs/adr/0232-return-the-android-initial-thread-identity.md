# ADR 0232 — Return the Android initial thread identity

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-26
- Related — [ADR 0130](0130-return-the-pinned-linux-loader-tid.md) and [ADR 0231](0231-install-the-android-linker-thread-pointer.md)

## Context

After installing its temporary thread pointer, the stock Android linker
asks for its process ID and then its thread ID. Both calls return the
same value for the initial thread. That value depends on the launch.
The emulator's PID and Anomalous task handles have independent lifetimes.

## Decision

Keep the two earlier launches intact. Add a third launch in the existing
`android_linker_test` image with a new caller, observer and peer. The
observer owns a single-process namespace for this launch. Its initial
thread is the process leader and has ID 1, as in the pinned Linux test.
This ID conveys no authority and has no connection to a human or agent
principal.

The userspace veil creates the binding only after acknowledging the
`ARCH_SET_FS` return and receiving the next request, `getpid`. It sends
the process ID through the ordinary scalar completion. After the delayed
receipt and the next request, `gettid`, it consumes the same binding to
return the thread ID. Neither call takes arguments. The verifier records
unused registers as evidence for these inputs only.

The existing native completion operation carries each result. Present
the spent FS token once with the first scalar reply. The gate must refuse
it without changing the saved frame, consuming a ticket or staging a new
FS update. Retry without a token. For each successful return, recheck
the exact suspended owner, initial stack and thread control block under
the prepared scheduler reply. Only RAX changes in the saved caller frame.
Require a new pair of handoff tickets and the original FS base on the
successor request.

Retire the third launch at the first `mmap` request. No memory is
allocated for that request. Release all three tasks and the launch's
resources before reporting success.

## Scope

This extends the existing freestanding Rust observer, its shared
userspace policy and the Rust xtask verifier. The same compiled observer
must exercise all three launch histories through the existing assembly
gate. The verifier reuses the retained ELF, frame and ticket checks for
those histories. No new service, native operation, public SDK declaration
or Djinn target is needed.

The test does not provide a general PID allocator, thread creation,
cross-process lookups or thread-exit registration. Mapping the three
writable pages and observing their use by Bionic is the next step.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Guest measurements](../../notebook/Development/2026-12-26%20Android%20Linker%20Identity.md)
