# 0395 — Virtio as the first device transport family

> **Implementation update.** PCI discovery remains available. The proposed queue API below requires a device owner and acknowledged reset before it can allocate live DMA rings. See [ADR 0400](0400-fence-dma-ownership-through-ahci-recovery.md).

## Status

Proposed. [ADR 0397](0397-probe-storage-and-virtio-without-activation.md)
defines the measured discovery subset. The following driver API, repository
and activation sequence remain design sketches.

## Context

The q35 discovery fixture attaches a Virtio entropy source (1af4:1005)
and memory balloon (1af4:1002). Both expose modern register descriptions
through vendor-specific PCI capabilities. The kernel must identify these
structures before a future driver can request a device.

The driver inventory reserves `exec-anomalous-vesper-virtio` for the transport
core and its siblings `exec-anomalous-vesper-virtio-<device>` for individual
drivers. Per AGENTS.md, the transport core is a kernel-side bus service that
owns configuration space and hands drivers mapped BARs plus a virtqueue
allocator; the device drivers are Ny-language vesper projects. This record
defines that kernel-side boundary.

## Decision

Add `kernel::arch::x86_64::virtio` — a kernel-side virtio transport that:

1. Identifies virtio-pci devices from PCI enumeration (vendor 0x1AF4 and
   the device IDs in Virtio 1.2 section 4.1.2).
2. Walks the virtio PCI capability list to locate the common, notify,
   device-specific, and config regions.
3. Maps the BARs covering those regions through the kernel's virtual memory
   system, with `Device` or `WriteCombining` memory type as appropriate.
4. Provides a `virtqueue_allocator` that draws contiguous, DMA-reachable
   physical extents from the `dma_allocator` (ADR 0394) and splits them into
   the descriptor, driver, and device rings per the virtio physical layout
   specification.
5. Exposes a `virtio_device` handle to the vesper driver layer: the set of
   mapped MMIO registers, the notification method (notify region base and
   offset), and a virtqueue allocation API. The driver calls
   `allocate_virtqueue(num_queues)` and receives grants whose physical
   addresses it fills into virtqueue descriptors.

### What the driver sees

The `vesper/virtio` repository (Ny) links against the kernel's transport
service. The first release exposes:

```nyl
-- A virtio device handle grants access to a single physical device.
let device = virtio::open(address);

-- Allocate and initialize a virtqueue. The kernel maps the rings in
-- DMA-reachable memory and returns a handle whose physical_base goes
-- into the device's queue descriptor.
let queue = device.allocate_virtqueue(0, 128);

-- Submit a buffer: the driver writes through `queue`, then notifies.
queue.add_buffer(buffer);
device.notify(queue);
```

The kernel owns configuration space access: reading device features, writing
queue configuration, acknowledging the device. The driver never touches PCI
configuration or BAR raw addresses.

### What the driver does NOT see

- PCI configuration reads/writes.
- Physical address mapping or BAR decoding.
- DMA allocation or physical window construction.
- Cache synchronization (the x86_64 coherence invariant covers this).

These are the transport's responsibility. An IOMMU integration replaces the
window construction step, not the driver interface.

### Capability chain walking

The PCI capability ID is 9. Byte three of each vendor capability holds
its separate Virtio configuration type.

| Type | Structure |
| --- | --- |
| 1 | Common configuration |
| 2 | Notification and multiplier |
| 3 | Interrupt status |
| 4 | Device-specific configuration |
| 5 | Indirect PCI access, outside this diagnostic |

The diagnostic checks the first three structures and records a usable
device configuration when present. It does not acknowledge interrupts.

### Virtqueue layout

Each virtqueue consists of three physically contiguous parts:

1. **Descriptor table**: `num` entries of 16 bytes, each pointing to a buffer.
2. **Available ring**: `num` entries plus a header, for the driver to offer buffers.
3. **Used ring**: `num` entries plus a header, for the device to report completions.

The layout follows `linux/virtio_ring.h`'s `vring_packed` convention with
`vring_packed_align` page alignment. The transport allocates this as a single
extent from the DMA allocator, then returns offsets to the driver.

## What is in scope

- The kernel-side virtio transport module: capability parsing, BAR mapping,
  virtqueue allocation.
- Host fixtures for the capability walker and virtqueue layout calculations.
- The `exec-anomalous-vesper-virtio` repository stub, created from the canon
  template with the Execute Starter Kit, pinned at `vesper/virtio`, with a
  Djinn manifest naming the project `virtio`.

## What is not in scope

- The virtio-blk, virtio-net, virtio-gpu, etc. drivers themselves. These are
  separate `exec-anomalous-vesper-virtio-<device>` repositories.
- IOMMU integration. The transport is written so an IOMMU layer can replace
  the DMA window construction without changing the driver interface.
- MSI-X table programming. Interrupt delivery is ADR 0392; virtio uses the
  same interrupt routing the APIC transport provides.
- Live virtio migration. Deferred.

## Consequences

- Activation depends on verified reset, feature agreement, complete mapping
  cleanup, owned DMA lifetimes and device-specific I/O evidence. No Vesper
  package currently receives a live handle through this proposal.
- Cache coherency remains an x86_64 architecture invariant. A non-coherent
  port must add sync hooks before any virtqueue allocation succeeds.
