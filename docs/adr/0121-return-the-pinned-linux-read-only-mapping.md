# ADR 0121: Return the pinned Linux read-only mapping

- Status: Accepted for the bounded loader proof
- Date: 2026-11-21
- Builds on: ADRs 0073, 0097 and 0120
- Scope: Default-off Linux loader proof

## Context

Following the pinned executable mapping reply, the unchanged glibc
interpreter requests `mmap(0x1001b1000, 0x4f000, 1, 0x812, 3, 0x1b1000)`.
The 79 pages lie immediately after the committed executable interval and
already have the requested read-only, non-executable permissions. Their
file offsets match their offsets in the retained libc mapping. The earlier
Linux branch qualified a retained reply on a different libc snapshot.

## Decision

Keep the nine existing lifetimes and add a tenth for the retained reply.
Reuse the earlier retained-mapping completion path with the current pinned
geometry. The Linux veil recognizes all six arguments and verifies the
retained creation and execute requests, the live descriptor and generation,
the source binding, and the unchanged file snapshot. Recognition selects
the exact address as the result of the existing completion operation.

The kernel authenticates the fresh pending caller, full saved frame,
independent service root and transition stack. It checks the live mapping
owner, source, and allocator, then revalidates the complete composition
and immutable bytes. The ticket is private and specific to one scheduler
reply. Completion updates RAX and consumes the prepared scheduler reply
once. The existing executable admission stays active. This path makes zero
software page-table writes or invalidations and allocates no mapping.

A source or tree validation fault revokes admission while retaining the
owners for containment. Confirm the mapping again while the caller is
inactive, then withdraw it and invalidate translations before releasing
the backing. The kernel checks the native scalar effect and its owner.
The Linux veil and independent transcript oracle check the Linux range.

## Evidence

Require a fresh sealed correlation, a complete RAX-only frame comparison,
unchanged permissions and execute epoch, full source verification, and
resource restoration. Sampled paths supplement complete runtime tree
checks. Test rejected requests, stale replies, malformed completion
fields, copyout mixing, and replay. Retain the actual next interpreter
boundary as a separate observation. Reverify the existing loader lifetimes
and controlled executable-source proof at both memory sizes.

Both profiles passed TCG and KVM at 96 and 320 MiB. All 21 repository
qualification jobs passed on the first attempt. The observed next request is
`mmap(0x100200000, 0x6000, 3, 0x812, 3, 0x1ff000)` from the unchanged
interpreter. The caller retires at that request with its resources restored.
