# ADR 0130: Return the pinned Linux loader task ID registration

- Status: Accepted for the bounded loader proof
- Date: 2026-12-02
- Builds on: ADRs 0128 and 0129

## Context

After its FS update, the interpreter calls
`set_tid_address(0x140001450)` at sequence 19. The address lies inside
the live private anonymous allocation. Linux records the address and
returns the calling thread's ID. The exit store and futex wake apply
to a thread sharing its address space with other threads.
[Linux `set_tid_address` manual](https://man7.org/linux/man-pages/man2/set_tid_address.2.html)

## Decision

The veil recognizes the pinned invocation after the acknowledged FS
reply. It assigns TID 1 to the sole Linux task in the proof namespace.
Native operation 36 stages the nonzero aligned exit word under the
actual suspended caller's authority. The kernel verifies the bound,
writable, non-executable anonymous page and observes the four bytes.
An early completion, an outside address, duplicate staging and a
completion missing the stage token leave the held request intact.

Revalidate the page, owner and unchanged bytes under the exact prepared
reply. Commit the registration with the scalar result and change only RAX
in the caller's saved frame. Keep the registration bound to that caller
across the next actual syscall.

Retain the earlier fifteen lifetimes. In the new lifetime, inspect the
registered word under the next held request and retire the registration
before releasing the private page lease. This supervised single-task
retirement leaves the observed word intact until the mapping is scrubbed
as part of ordinary reclamation.

## Consequences

The default-off proof supplies the pinned registration and thread ID.
Shared-address-space exit, futex wake, dynamic linking, application entry
and Linux exit remain separate milestones.

## Evidence

The registered word reads zero at staging and at the sealed reply.
The interpreter receives 1 and stores it in the word. Its next real
call is `set_robust_list(0x140001460, 24)` at sequence 20. The proof
records that invocation with FS still set to `0x140001180`, then retires
with the request pending and the observed word still holding 1.
