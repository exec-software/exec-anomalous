# ADR 0123: Prepare pinned Linux zero backing

- Status: Accepted for the detached storage and host model proofs
- Date: 2026-11-26
- Builds on: ADRs 0073, 0097, 0120, 0121 and 0122
- Scope: Inert Linux recognition, host transaction model, and opt-in memory proof

## Context

The pinned loader reaches `mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)`
after receiving its writable file mapping. The request needs 13 pages inside
the existing reservation. It replaces two backed file-tail pages and populates
eleven absent pages. The writable file interval directly before it contains
six private pages that can already differ from the sealed file.

## Decision

Reintegrate the earlier anonymous request model and detached storage owner
for the current geometry. The userspace policy recognizes the exact pending
invocation and checks the actual preceding writable request, acknowledged
result, and retained file binding supplied by the caller. The 96-byte native
request describes the reservation-relative interval and RW/NX rights.
Its predecessor checks measure the earlier writable interval in destination
coordinates and preserve the original file offset as source metadata.

The host model keeps the original storage and table owners. It checks the
exact earlier private bytes, zero-filled fresh storage, the old and new
leaf words, and the detach, invalidation, and publication order. Reads and
writes through its completed composition must preflight the full range.
Uncertain stores retain both possible leaf values for containment.

The default-off memory profile uses a real allocator and physical alias to
prepare 13 detached DATA pages and a separate six-page snapshot of the
earlier destination. It verifies every fresh byte, including the 624-byte
rounded tail, and every snapshot byte. It retains the original 520-page
backing, including both file-tail pages and the original zero padding.
The storage owner tracks partial effects and supports explicit scrub and
release after prepublication failures. Retirement restores the allocator,
the physical window, and the original kernel root.

## Consequences

The storage owner is available for the next physical integration. Attaching
its pages requires a retained ownership transfer, complete leaf and copy
validation, and a withdrawal gate that invalidates translations before
reclaiming the fresh pages. Sequence 15 remains pending in the Linux proof.

## Evidence

Both memory and loader profiles pass TCG and KVM at 96 and 320 MiB.
The memory proof verifies 53,248 zero bytes and 24,576 snapshot bytes,
rejects corruption, and restores all resources. The rebuilt Linux boot
image matches ADR 0122 byte-for-byte and all eleven loader lifetimes
retain their behavior. The
[Pinned Zero Backing Log](../../notebook/Development/2026-11-26%20Pinned%20Zero%20Backing%20Log.md)
records the exact proof scope and retained evidence.
