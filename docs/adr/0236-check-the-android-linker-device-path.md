# ADR 0236 — Check the Android linker's device path

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0234](0234-register-the-android-linker-exit-word.md)

## Context

Bionic asks whether it can read `/dev/urandom` after receiving its
thread ID a second time. The call carries a pointer into the interpreter
image. Matching the pointer alone would skip the pathname check.
Forwarding the request to the host would give a guest test an implicit
dependency on the host filesystem.

## Decision

Keep the first six launches. In a seventh launch the observer recognizes
the sequence, preceding acknowledgement, syscall number, zero-extended
`AT_FDCWD`, pointer and `R_OK` mode of the pinned request. It requests
13 bytes through native caller-read operation 18. Only the exact
`/dev/urandom` pathname including its trailing zero earns the fixture's
success result. The observer completes the call through operation 20.
No host pathname lookup, descriptor or device is involved.

Limit this read to initialized bytes in the interpreter's first
read-only, non-executable load. Require the argument in the suspended
call and recheck the caller's live translations. Refuse a stale sequence
and a different address in the caller's writable anonymous allocation.
Both refusals must preserve the same 13-byte destination. Check the
successful delivery against the observer's buffer and clear the copy
journal and scratch storage. Keep a bounded witness for the test.

Refuse a completion carrying the spent thread registration token.
Compare the delivered bytes with the live source after this refusal,
under the prepared scalar reply and again at the next suspended call.
Check the matching scheduler tickets, thread registration and thread
storage through retirement. Hold the next request without writing a
result or touching its output buffer.

## Consequences

This permits one reproducible access decision for a single fixture.
The guest still needs a provider and an explicit failure policy before
it can answer the subsequent entropy request. No general filesystem,
random device or production entropy claim follows from this test.

The existing freestanding Rust observer must drive all seven histories
through the same assembly gate. Its shared policy tests use the same
recognizer. The Rust xtask verifier reuses the Linux retained-image
pathname check and compares the saved frames against the test input.
Keeping these checks together avoids a second implementation of image
replay. The extra launch raises the Android transcript bound to 96 KiB.
The 4 KiB record limit, Linux limits, native operations, SDK contract
and Djinn targets remain unchanged.

## Verification

Run the [Android linker smoke test](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md)
and replay the logs at both memory sizes. Require a held `faccessat`
in launch six, one verified access reply in launch seven and a held
40-byte nonblocking `getrandom` request. Check that all three tasks
retire in each launch and the normal image excludes this supervisor.

[Guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20Access.md)
