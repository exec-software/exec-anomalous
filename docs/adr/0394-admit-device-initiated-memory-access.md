# ADR 0394 — Admit device-initiated memory access

> **Implementation update.** The original proposal below is historical. Its virtual aliases, mutable slices and hardware confinement claims do not describe the implemented allocator. The ledger restricts issued frames. Hardware confinement still needs an IOMMU. See [ADR 0400](0400-fence-dma-ownership-through-ahci-recovery.md).

* Status: proposed
* Category: kernel
* Decision-maker: Anomalous kernel team
* Date: 2026-12-30

## Context

The driver inventory records that virtio's virtqueues are shared rings of
guest-physical addresses, and that `kernel/src/memory/` has no allocator that
returns a physical address a device may write to. ADR 0179 made this a
governed capability rather than a hole punched under the permission model:
device access is a sixth link, refused by default, and every grant is bounded
to a physical window the kernel already owns.

The kernel already has two pieces that this builds on:

- `frame_allocator` in `memory/physical.rs` owns every free frame through a
  two-bit ledger and hands out `frame_lease` records that are opaque,
  generation-checked, and cannot be fabricated or duplicated. The lease carries
  a `frame_purpose` (`data`, `page_table`) and an activity flag.
- `planned_physical_window` in `arch/x86_64/physical_window.rs` validates a
  physical extent against the 4 GiB bootstrap-identity window and maps it into
  the kernel's high virtual address space with explicit permissions.

Neither, on its own, admits a device. The allocator hands out frames scattered
across the physical address space — fine for kernel virtual memory, but a PCI
device with no IOMMU cannot address all of it, and a device with an IOMMU still
must be told exactly what it may reach. The window planner maps a range the
caller has already chosen, but does not choose one from the free pool.

This record is the seam between them: an allocator that reserves contiguous,
device-reachable physical extents and a grant type that pairs them with a
kernel virtual mapping, so that a driver writes the virtqueue contents through
one handle and hands the guest-physical address to the device through another.

### Decision drivers

- **Bounded reach (ADR 0179, decision 4).** A device grant is to a physical
  window the kernel already owns. Below the IOMMU, that means low memory that
  the device can address. Above it, it means a window the IOMMU page tables
  authorize. Either way, the grant is to an extent the allocator chose, not an
  address the device requested.
- **No DMA without translation.** On hardware without an IOMMU (the common
  case in this tree's QEMU q35 targets and every pre-AVX512 Intel client chipset),
  "translation" means the allocator only returns frames from the low 4 GiB —
  the window the bootstrap page tables already map — and the caller's IOMMU
  integration, when it exists, replaces the filter rather than the interface.
- **Lease accounting.** Every granted frame must be returned to the free pool
  when the driver releases it, and the existing `frame_lease` / `frame_release`
  machinery is the only path that retires leases through the allocator. The DMA
  allocator must reuse it rather than inventing a parallel bookkeeping path.
- **Cache coherency.** On x86_64 the cache is hardware-coherent for device
  access by default (no `Device` or `WriteCombining` memory types reach the
  virtqueue allocator's extents). The allocator must document this as an
  architecture invariant and provide the hooks for a non-coherent target, but
  need not implement them until the invariant breaks.
- **Alignment.** Virtio descriptors benefit from cache-line and page alignment,
  and some devices require buffers aligned to power-of-two boundaries. The
  allocator must accept an alignment parameter and reject anything it cannot
  satisfy rather than guessing.

### What is *not* in scope

- IOMMU programming. The IOMMU is its own boundary (ADR 0179 decision 4: "above
  the IOMMU"). This record defines the allocator the IOMMU sits behind.
- MSI-X table entry programming. Interrupt delivery is ADR 0392.
- Buffer synchronization primitives for non-coherent caches. Documented as a
  future hook.
- Device-specific register access. BARs are ADR 0390's device-region mapping
  authority.

## Decision

Add `kernel::arch::x86_64::dma` — a `dma_allocator` that wraps `frame_allocator`
and a `dma_grant` that pairs the lease with a kernel virtual mapping, bounded
to a configurable physical window.

### Bounded physical window

The allocator is constructed with a `dma_window`:

```
pub(crate) struct dma_window {
    base: u64,
    length: u64,
}
```

This is the extent the allocator will return frames from. On x86_64 with no
IOMMU, this is the low 4 GiB (or a subset chosen by the platform probe). With
an IOMMU, the platform probe will instead program the IOMMU to translate the
device's requests and set the window to the range the IOMMU covers.

The constructor walks the firmware memory regions and marks every frame
outside the window as `unavailable` to the DMA allocator. Frames inside the
window that are not free in the base allocator are also unavailable — the DMA
allocator never re-owns a frame.

### Allocation contract

```
pub(crate) struct dma_grant {
    lease: frame_lease,
    virtual_base: *mut u8,
    physical_base: u64,
    length: usize,
}
```

`allocate(frame_count, alignment_frames)` returns a `dma_grant` whose:
- `physical_base` is the guest-physical address the driver writes into the
  virtqueue descriptor.
- `virtual_base` is the kernel address the driver uses to write the contents.
- `lease` is the opaque claim that must be returned to retire the grant.

The grant implements `Deref` and `DerefMut` to a `[u8]` slice of the full
extent, so drivers write virtqueue contents directly and the bounds are
checked.

### Release contract

`release(grant)` calls `allocator.release_with(|| true)` after:
1. The caller has dropped all references to `virtual_base`.
2. The device has ceased DMA to the extent (the driver's responsibility to
   establish before calling).

The `release_with` contract requires that no hardware, mapping, or hidden
caller still uses the lease's physical extent. The DMA allocator adds the
requirement that the caller assert device quiescence, which is recorded in
the `# Safety` contract.

### Cache coherency

```
/// # Architecture invariant (x86_64)
/// On x86_64, the cache hierarchy is hardware-coherent for device access by
/// default: writes from the kernel to a DMA grant's extent are globally
/// visible before the device is notified, and writes from the device are
/// visible to the kernel after the device's completion is observed. This
/// record relies on that invariant and does not implement software flushes.
/// A non-coherent target must add sync_before_read and sync_after_write
/// hooks here, backed by clflush or equivalent.
```

### The `timebase` feature gate

Like the clock module, the DMA allocator is feature-gated behind `feature =
"platform_probe"` (it requires ACPI-enumerated memory regions). It is also
compiled under `#[cfg(test)]` for host fixtures.

### What the driver sees

A virtio driver does not call the DMA allocator directly. Per the inventory,
the virtio transport is a kernel-side bus service that owns configuration
space and "hands drivers mapped BARs plus a virtqueue allocator." This record
is the virtqueue allocator: it is the kernel service that sits behind the
transport and returns `dma_grant`s whose physical addresses go into virtqueue
descriptors.

### Error model

| Error | Cause | Handling |
| --- | --- | --- |
| `out_of_memory` | No contiguous extent in the DMA window | Propagate to caller; virtio transport returns a transport-level error |
| `unaligned_window` | The DMA window is not frame-aligned | Panic at construction: a misconfigured platform probe |
| `device_unreachable` | The physical base is outside the device's addressable range | Not detectable without the IOMMU; the window is the rule |
| `lease_capacity_exhausted` | 128 active leases is too few for the workload | Increase `lease_record_capacity` (it is a compile-time constant) |

## Consequences

This changes the kernel's device-access posture from "no DMA by stated intent"
to "DMA under a governed allocator," which is the change ADR 0179 decided to
make. The security property moves from "no device can write memory" to "a
device can only write within a bounded window chosen by the allocator," which
is the minimum the virtio transport needs.

- **No new unsafe boundary in the allocator itself.** The `dma_grant` wraps the
  `frame_lease` and maps the extent through `planned_physical_window`, both of
  which already have `# Safety` contracts. The new `# Safety` is the
  device-quiescence assertion on `release`, which lives in the driver, not the
  allocator.
- **The low-4GiB filter is replaceable, not bypassable.** An IOMMU integration
  replaces the window construction step, not the allocation API. Drivers are
  insulated from whether they run with or without an IOMMU.
- **The lease capacity may need raising.** Virtio devices with many virtqueues
  (a network card with separate TX/RX/control rings) may exhaust the 128-lease
  limit. This is a tuning constant, not a design flaw, but the first
  `dma_grant` allocation will reveal if it is too small.
- **Cache coherency is an architecture invariant, not a runtime check.** The
  code documents this as a precondition. A non-x86_64 port that is not
  cache-coherent by default must add sync hooks before any DMA allocation
  succeeds, or the `# Safety` contract is violated silently.

## Verification

The allocation and release logic is pure over the existing `frame_allocator`
test fixtures: a injected ledger with a DMA window carved out of it, and the
same `clear_and_verify` callback pattern the base allocator uses. Covered:

- An allocation within the window returns a grant whose physical base matches
  the ledger's frame address and whose virtual base maps to the same bytes.
- An allocation that would cross the window boundary fails with
  `out_of_memory`, even if the base allocator has free frames beyond it.
- A second allocation does not overlap the first; the lease records in the base
  allocator reflect the ownership.
- Release returns frames to the free pool: a subsequent allocation can reclaim
  the same extent.
- A release of an extent still mapped (virtual base not dropped) is a logic
  error in the caller, not the allocator — the `# Safety` contract names it.
- An alignment larger than the window is rejected at construction.
- The `Deref`/`DerefMut` implementation bounds all access to the grant's extent.

No physical DMA is exercised in host fixtures. The "no physical machine has run
this" limitation applies as it does to ADR 0392 and 0393.
