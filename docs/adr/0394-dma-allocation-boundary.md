# 0394 — DMA Allocation Boundary

## Status

Accepted (kernel-private, compiled under `platform_probe`)

## Context

virtio (ADR 0393) and future device drivers need bounded physical memory a
device can reach via DMA. On x86_64 without an IOMMU, that is the low 4 GiB;
with an IOMMU, it is the range the IOMMU page tables authorize. The allocator
must pair each grant's guest-physical address (for the device descriptor) with a
kernel virtual mapping (for the driver to write contents), and must fail closed
if an extent falls outside the device's window.

## Decision

Introduce a `dma_allocator` in `arch/x86_64/dma.rs` that wraps
`frame_allocator` and bounds allocations to a `dma_window`. The allocator:

- Calls `frame_allocator::allocate_with` with a clear-and-verify callback, then
  validates the returned extent is within the window.
- Returns a `dma_grant` pairing `physical_base`, `virtual_base`, and `length`,
  derefs to `[u8]` for direct content writes.
- Releases via `frame_allocator::release_with` with a zeroing callback to
  prevent cross-allocation data leakage.

The platform probe is responsible for marking out-of-window frames unavailable
before constructing the DMA allocator; the module additionally validates each
allocation, failing closed with `extent_outside_window` if the allocator were
misconfigured.

x86_64 cache coherence is assumed (per architecture invariant); non-coherent
ports must add `clflush`-backed sync hooks before any allocation succeeds.

## Consequences

- The kernel gains a bounded DMA allocation module ready for virtio transport.
- The `dma_window` geometry and `dma_grant` API are kernel-private; a future
  public kit would expose a capability handle rather than raw addresses.
- No new Rust above the kernel; the module is purely kernel-internal.
