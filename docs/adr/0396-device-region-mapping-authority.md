# 0396 Device-region mapping authority

## Status

The mapping boundary remains in use. [ADR 0397](0397-probe-storage-and-virtio-without-activation.md)
supersedes the original PAT programming plan and qualifies a read-only
diagnostic mapping. The following is the historical proposal.

## Context

ADR 0390 enumerates PCI devices and reports the physical base and length of each
BAR. PCI enumeration is information, not authority: the module deliberately
maps nothing, enables no bus mastering, and makes no device usable. The driver
inventory (2026-12-30) identifies the gap: *nothing in `address_space.rs` or
`owned_mapping.rs` maps device memory, and nothing sets a cache policy suitable
for MMIO.*

The virtio transport (ADR 0395) parses capabilities and allocates virtqueues
but cannot hand a driver an MMIO region it can actually read or write. A
virtio-blk driver needs to read and write the device's common configuration,
notification, and device-specific register blocks — all of which live in PCI
BARs that are only visible as physical addresses until mapped into the kernel's
page tables.

The existing `address_space::map_owned` and `map_owned_extent` functions map
*allocator-owned RAM extents* (frame leases). Device MMIO regions are neither
owned RAM nor frame leases — they are device windows at fixed physical
addresses that must be mapped with uncached or write-combining cache attributes
to prevent the CPU from speculating reads or merging writes through a write
buffer. The current `page_permissions` struct has no cache attribute field, and
the page table entry flags only carry the architectural present, writable,
user, and NX bits — not PWT or PCD, which select cache policy on x86_64.

## Decision

We adopt a Page Attribute Table (PAT)-based device-region mapping authority.

### Cache policy model

Introduce a `device_cache` enum with two variants:

- `uncached` — maps device register windows. Sets PCD in the page table entry
  (and the corresponding PAT entry to Uncached). Prevents all CPU caching,
  write combining, and speculative reads. Required for memory-mapped device
  registers where every read can have side effects and every write must reach
  the device in order.

- `write_combining` — maps framebuffer-like regions. Sets PWT and PCD to select
  the Write-Combining PAT entry. Allows the CPU to merge writes into a single
  burst but buffers each write until a fence or cache-line boundary. Suitable
  for framebuffers and large streaming writes, not for register access.

The kernel default remains Write-Back (PWT=0, PCD=0, no PAT bits); this decision
only adds cache policy to device mappings and does not change existing behavior
for RAM.

### PAT MSR initialization

The original plan would program the PAT MSR (`IA32_PAT`, 0x277) at boot to establish the four
architecturally-meaningful entries:

| Index | PWT | PCD | Policy |
|-------|-----|-----|--------|
| 0 | 0 | 0 | Write-Back |
| 1 | 0 | 1 | Write-Combined |
| 2 | 1 | 0 | Write-Protected (direct entry; rarely used) |
| 3 | 1 | 1 | Uncached |

This is a kernel-lifetime invariant, set once during `initialize_device_mapping`
and verified before any device mapping is created. A mismatch is a boot-time
panic, not a silent downgrade.

### Mapping interface

A new `device_mapping` module provides:

- `map_device(physical_address, length, cache)` — maps a device physical region
  into the kernel's supervisor page tables with the specified cache policy.
  Returns a `device_region` handle that carries the virtual and physical bases
  and the length, and derefs to a `*mut u8` for register access.

- `unmap_device(region)` — releases the mapping. On x86_64 this flushes the TLB
  for the affected virtual range.

The module maps physical addresses directly (no frame lease), because device
windows are not RAM and must not be treated as free page-frame allocator input.

### Scope

This record covers the mapping authority only. Enabling bus mastering, setting
the device's command register, or programming a device's DMA engine is the
transport's job (the virtio transport's `virtio_device::enable` method, to be
written). This record establishes that the kernel can safely hand a driver an
MMIO region with the right cache policy and revoke it afterward.

### Relationship to PCI and virtio

The platform probe reads a PCI function's BAR base and length through `pci.rs`
(ADR 0390). The virtio transport calls `device_mapping::map_device` with the BAR
base from a parsed capability, and the resulting `device_region` is stored in
`virtio_common_config` as a mapped pointer rather than a raw physical address.
The boot path wires `initialize_device_mapping` before any PCI device is opened.

## Consequences

### Positive

- Drivers never touch cache-attribute bits directly. The `device_cache` enum is
  the only exported policy choice; PWT and PCD manipulation stays inside the
  kernel module, reviewed once.

- A device register read cannot be satisfied from a CPU cache line, eliminating
  a source of hardware-protocol bugs where a register is read twice and the
  second read returns a stale cached value.

- The kernel page tables carry correct attributes for devices, which is a
  prerequisite for IOMMU integration: an IOMMU replaces the physical window
  construction, not the cache-policy interface.

### Negative

- Requires extending `page_permissions` (or providing an alternative page-table
  entry constructor) to carry PWT and PCD bits. Existing `leaf_flags` must be
  updated to propagate the new bits without changing Write-Back output for
  existing callers.

- PAT MSR programming is a boot-time change. If firmware or a VMM has already
  configured a non-standard PAT, the kernel's `initialize_device_mapping`
  reprograms it. This is architecturally correct but changes visible state.

### Neutral

- No new crate, submodule, or external dependency. The mapping authority lives in
  `kernel/src/arch/x86_64/device_mapping.rs` alongside the other Tier 0
  platform modules, gated behind the `platform_probe` feature.
