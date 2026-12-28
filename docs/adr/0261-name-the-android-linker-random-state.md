# ADR 0261 — Name the Android linker's random state

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0238](0238-map-the-android-linker-random-state.md) and [ADR 0237](0237-supply-the-android-linker-entropy-request.md)

## Context

Bionic asks to name its second anonymous mapping after setting up the
main thread. Returning zero without keeping the name would conceal
whether the caller still owns the requested range. The earlier 12 KiB
thread allocation is also live. The new request names 1,104 bytes even
though the second allocation occupies a full page.

The first boot past this call exposed two more changes. The linker
initializes a stack guard in the thread control block (TCB), and unused
registers can carry private intermediates into the next system call.

## Decision

Keep the first nine launches. In the tenth, the observer requires the
previous acknowledgement and the complete pinned `prctl` request.
Exercise operation 20 with result 1 first. Refuse this completion while
the frame remains suspended and the allocation remains unnamed.

Under the prepared zero reply, verify both mappings, the registered
thread ID, the calling pair, the retained root and the immediate successor
of the second mapping ticket. Compare the requested address and original
byte count with that allocation. Copy all 16 bytes of `arc4random data`
including its terminating zero from the initialized read-only load.
The name belongs to the live allocation and grants no access. Publish
it at commit, check it against a fresh read under the next ticket and
drop it with the allocation. Keep the same permissions and leases.

On the next suspended call only, compare the eight bytes at `FS+0x28`
with the guard at `0x6019d080` in the caller's original writable load.
The slot must transition from zero to a matching nonzero value. Clear
the temporary guard copies and verify all 64 other TCB bytes and the
original owner. Preserve the initial stack witness in the transcript.

The successor is `sched_getscheduler(0)`. Send only its first argument
and zero the five unused argument slots. Compare complete saved frames
in the supervisor. In the public terminal frames also omit the six saved
general registers, representing them as zero. Mark the record with
`argument_count=1` and `frame_projected=true`. The observer and replay
validator both check the successor. Leave the scheduler query pending.

## Consequences

This handles one name on one allocation. Renaming, partial ranges, an
interface for reading names, and a scheduler policy service remain open.
An all-zero guard would fail the transition test. A replay can check the
recorded predicates and the retained label. Only a live run can establish
the private guard comparison and complete frame equality.

Extending the existing Rust observer, supervisor and replay checker keeps
the wire protocol and the one-page observer image intact. This is a
test-only extension of those components. It adds no service, general
application capability or Dimension operation. The 144 KiB boot limit
leaves room for line endings and boot metadata. The record limit remains
4 KiB.

## Verification

Run `./djinn run -- android-linker-smoke` with the
[pinned inputs](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md). Check that the
ninth launch holds the naming request and the tenth returns zero before
holding the scheduler query. Run `cargo test --locked -p kernel --lib --features android_linker_test`
and `cargo test --locked -p xtask android`. The tests cover stale
tickets, altered names, guard changes and extraneous register values.
See the [guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20VMA%20Name.md).
