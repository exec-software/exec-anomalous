# ADR 0120: Return the pinned Linux executable mapping

- Status: Accepted for the bounded loader and controlled proofs
- Date: 2026-11-21
- Builds on: ADRs 0073, 0097 and 0098
- Scope: Default-off Linux loader and controlled source-execution proofs

## Context

The current Linux-loader proof runs the unchanged interpreter from Ubuntu's
glibc 2.39-0ubuntu8.9. Its eleventh reply maps immutable libc bytes read-only
and non-executable. The next request is
`mmap(0x100028000, 0x189000, 5, 0x812, 3, 0x28000)`. It selects 393
pages of the executable ELF segment, starting at file page 40. The file
offset equals the offset in the retained mapping. The predecessor Linux
branch qualified this operation with a 408-page segment from a different
libc snapshot. This increment brings that implementation into the current
checkout and binds the proof to the current retained inputs.

## Decision

Keep the eight prior Linux loader lifetimes and add a ninth. The userspace
veil recognizes the exact request against the retained descriptor, file
snapshot, and creation binding. Its file offset and service sequence stay
stable. The native execute request carries complete mapping and source
correlation fields. The kernel copies its twelve words into private
scratch and binds them to the actual sealed pending caller and source
owner before using them. A handle or decoded request alone grants no
mapping authority.

Detach the retained mapping while the caller is blocked, invalidate,
update only the selected leaf permissions, verify the complete tree,
publish, and invalidate again. The pages retain their physical addresses
and stay read-only. The selected leaves become executable. Their
neighbours remain non-executable. Preserve the original mapping and
backing owners throughout, including when a store or invalidation has an
uncertain result. Wipe request scratch on ordinary outcomes.

Authorize resumption with the fresh one-use execute ticket and the
prepared scheduler reply. Commit the exact native result in RAX and
preserve the other saved frame words. Shared return admission allows
execution in the initialized committed RX interval. Terminal cleanup
withdraws the mapping and completes invalidation before releasing
its backing and source.

## Evidence

The Linux proof must return the exact RX address and capture the actual
next guest boundary. Bind syscall bytes to the retained interpreter or the
committed executable source. Check both permission neighbours, exact
source bytes, complete saved frames, distinct correlations, fault cleanup,
and the existing eight lifetimes. The controlled proof separately checks
instruction fetch from retained RX and faults for writes and executable
access to NX neighbours. A later syscall from the interpreter measures
resumption. The Linux milestone still requires reaching the executable's
entry point and observing its exit.

Both proofs passed TCG and KVM at 96 and 320 MiB with byte-identical
images across the four runs for each profile. The observed thirteenth
request is `mmap(0x1001b1000, 0x4f000, 1, 0x812, 3, 0x1b1000)` from
the unchanged interpreter. The runtime retires the caller without a
reply to that request. The complete repository check and 32 other
jobs passed. The separate application CPU fixture reproduced its TCG
fault mismatch on the starting commit and passed on KVM.
