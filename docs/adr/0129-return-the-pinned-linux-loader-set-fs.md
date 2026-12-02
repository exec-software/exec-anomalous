# ADR 0129: Return the pinned Linux loader FS update

- Status: Accepted for the bounded loader proof
- Date: 2026-12-02
- Builds on: ADRs 0077, 0078 and 0128

## Context

After receiving its 8 KiB anonymous mapping, the interpreter initializes
its thread data and requests `arch_prctl(ARCH_SET_FS, 0x140001180)` at
sequence 18. The requested address is inside the second page of the
retained anonymous allocation.

## Decision

The veil uses the existing Linux SET_FS policy to decode the call. Its
deployment scope requires the prior mapping acknowledgement and the
pinned request. Native operation 22 stages the existing suspended FS
update on behalf of the held caller. The native owner checks that all
24 bytes in the observed thread data window lie inside a writable,
non-executable page of the caller's live anonymous owner. It binds
that path to the allocator's retained data lease and copies the bytes
through the normal suspended caller path.

The ready proposal preserves the caller's zero FS base. A premature
reply, an out-of-owner address, duplicate staging and a reply with a
missing token leave the held call and frame intact. Recheck the owner
and thread bytes under the exact prepared reply before committing
the TLS update with the reply. Return zero with only RAX changed in the
saved general-purpose register frame. The return entry applies the
new FS base to the caller's actual hardware context.

Keep the fourteen prior lifetimes. In the new lifetime observe FS on
the next real syscall and clear TLS ownership before withdrawing
the anonymous mapping. Kernel entry and both native tasks attest
zero FS. The next raw invocation remains pending through retirement.

## Consequences

This default-off profile connects the existing native TLS mechanism to
the pinned interpreter's thread pointer. Dynamic linking, main
application entry and Linux exit remain separate milestones.

## Evidence

The interpreter receives zero from request 18. Its actual next entry
at `0x60014f20` reports FS `0x140001180` and requests
`set_tid_address(0x140001450)`. That invocation remains pending.
The two thread self pointers copied before the reply equal the accepted
FS base. Retirement clears the task TLS state, restores the kernel's
zero bases and recovers both mapping owners.
