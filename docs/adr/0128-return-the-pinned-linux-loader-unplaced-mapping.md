# ADR 0128: Return the pinned Linux loader unplaced mapping

- Status: Accepted for the bounded loader proof
- Date: 2026-12-02
- Builds on: ADRs 0125, 0126 and 0127

## Context

After closing the libc descriptor, the unchanged interpreter requests an
8 KiB private anonymous mapping at sequence 17. The six Linux argument
registers hold `[0, 8192, 3, 0x22, 0xffffffff, 0]`. The descriptor has been
removed, and the original libc reservation and its later overlays remain
owned by the caller.

## Decision

The veil recognizes the Linux invocation after the close acknowledgement.
Native operation 35 stages the bounded anonymous size and user RW/NX rights
through the authenticated pending call. The kernel selects a hole in its
five-to-six GiB window after checking the initial and retained geometry.
Staging preserves the caller frame and allocates no backing. Premature
completion, duplicate staging and a different aligned address all leave the
pending request intact.

Under the exact prepared scheduler reply, recompute placement and retain the
fresh owner before acquiring storage. Verify all 8,192 new bytes. Check the
two DATA frames and four table frames against the allocator ledger, the
original root, the retained source and its live zero-backed and snapshot
leases. Attach the new circle child and publish its subtree in a separate
directory-pointer slot. Verify both subtrees and the whole caller tree before
resuming with only RAX changed.

Keep the thirteen prior lifetimes and add one. On the actual next invocation,
verify a checked caller copy spanning the two new pages and refuse a copy
spanning the end of the mapping before altering its output. Keep the next
invocation pending through inspected retirement. Withdraw the new edge,
invalidate the translations and verify the retained libc tree before
scrubbing and releasing the new storage.

The Linux loader image exercises multi-chunk Threshold loading with its own
file-backed content and omits the synthetic 40 KiB smoke padding. The
standalone smoke and controlled source mapping images retain the padding.
The Threshold staging limit stays at 384 KiB.

## Consequences

This default-off loader proof enables a second mapping owner with independent
backing and retirement. It exercises the pinned interpreter's two-page
request. Dynamic linking, main application entry and Linux exit remain
separate milestones.

## Evidence

The interpreter receives `0x140000000`, writes to both pages, and then
requests `arch_prctl(ARCH_SET_FS, 0x140001180)` at sequence 18. The proof
records that request under the same caller identity and retires with the
request pending. The verified thread pointer lies inside the second page
of the new allocation.
