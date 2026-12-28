# ADR 0233 — Map the Android linker's thread storage

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0128](0128-return-the-pinned-linux-loader-unplaced-mapping.md) and [ADR 0232](0232-return-the-android-initial-thread-identity.md)

## Context

Immediately after learning its thread ID, Bionic asks for three private
anonymous pages. At this point the Android launch owns its executable,
interpreter and stack. The Linux test reaches its first anonymous
allocation after mapping a file and changing permissions on parts of it.
Requiring those steps for Android would give this caller a file binding
that it never requested.

## Decision

Preserve the three earlier stopping points. In a fourth launch, the
userspace observer recognizes the exact mapping request after the
acknowledged thread ID. It asks for 12 KiB through native operation 35.
The existing operation carries the request sequence, size and writable
permissions. Staging selects an address without allocating any frames.
The test checks that a short request, a duplicate stage and a completion
one page above the proposed base leave the same request pending.

The kernel rechecks the proposal under the prepared scheduler reply.
It binds the exact caller, service, root, call tickets and allocator
accounting. A dedicated runtime owner then acquires three data frames
and four page-table frames in two leases. Verify all 12,288 bytes are
zero before making the pages visible. Bind one mapping child to the
caller's circle and install the subtree at the empty 4 GiB directory
pointer slot. Only those three user leaves may be writable and none may
execute. Both neighboring pages stay unmapped.

Keep the original root. Authorize selection only after verifying the
composed tree and committing the exact reply. Require both owners for
subsequent copies and recheck the suspended call before observing the
original stack or new pages. The Linux file-backed path retains its
read-only admission and its separate permission transitions.

At the next request, observe the two pointer stores, check writes can
reach every page, read across both internal boundaries and reject reads
that cross either guard without changing the destination buffer. Leave
the request unanswered. After retirement, revoke selection, detach the
subtree, verify the original tree and invalidate translations before
releasing the leases and circle binding. Require the original allocator
counts before reporting success.

## Scope

This extends the existing freestanding Rust observer and its shared
policy so the same compiled assembly gate can exercise all four histories.
The existing Rust xtask verifier checks the retained inputs, full frames
and ticket chains together. The kernel owns memory and scheduling.
There is no new service, native operation, public SDK field or Djinn
target. The normal image excludes this test.

The next request is `set_tid_address`. No exit word is registered and
the command has yet to enter its own code. General mapping placement,
unmapping, library loading and Android framework services remain open.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20Mapping.md)
