# ADR 0262 — Return the Android linker's scheduling policy

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0261](0261-name-the-android-linker-random-state.md) and [ADR 0238](0238-map-the-android-linker-random-state.md)

## Context

After initializing its stack guard, Bionic calls `sched_getscheduler(0)`.
The zero selects the calling thread. This test has one initial Android
thread and a fixed policy. Looking up a host task would make the result
depend on the environment running QEMU.

Returning from the query also extends the lifetime of the named
allocation. The old check tied its name to exactly one successor of
the naming call. The next syscall can carry different inputs as well
as private register values left over from initialization.

## Decision

Keep the first ten launches. In launch eleven the observer checks the
acknowledgement for naming the allocation and the complete request for
syscall 145. Use the existing completion operation twice. Refuse 1
without consuming the request. Return `SCHED_OTHER` (0) on the same
ticket, then require the acknowledgement for sequence 11.

Keep the name with the allocation. For each new call, require the
immediate successor of the last verified ticket and compare the label
with all 16 bytes read again from the original load. Check the owner,
both mappings, thread links and exit word through retirement. Recheck
the nonzero guard at `FS+0x28` against the caller's global guard and
compare the remaining 64 bytes of the thread control block with their
original values. Clear the temporary guard copies.

The next request is syscall 9, a private anonymous read/write mapping
for 48 KiB. Require the six measured words
`[0, 49152, 3, 34, 0xffffffff, 0]` before exposing them. In particular
the file descriptor occupies the low 32 bits of its register. Hold
sequence 12 without allocating memory.

Compare full frames in the supervisor. Publish only the one scheduler
argument or the six mapping arguments, together with the return and
trap state. Zero the unused argument slots and the six saved general
registers. Require the argument count and projection marker when
replaying either call.

## Consequences

This fixture can answer one policy query for its own thread. It cannot
query another task, change scheduling or provide a general Linux
scheduler interface. A different linker build, argument encoding or
allocation length needs separate qualification. Replay can check the
projected records. Live checks still have to compare the complete
frames, private guard and mapping contents.

Extending the existing Rust observer and replay checker keeps the same
one-page executable, completion protocol and independently checked
transcript. Sharing the two mapping exchanges leaves room for the new
reply in that page. This adds no service, SDK operation or normal-image
capability. Allow 160 KiB per boot for the eleven launches and retain
the 4 KiB record limit.

## Verification

Use the [pinned inputs](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) and run
`./djinn run -- android-linker-smoke`. Check the hold on sequence 11
in the tenth launch, one refusal and one return in the eleventh, then
the pending mapping and retirement of both existing allocations.
Run `cargo test --locked -p kernel --lib --features android_linker_test`
and `cargo test --locked -p xtask android` for ticket progression,
register projection, reply substitution and mapping argument checks.
See the [guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20Scheduler.md).
