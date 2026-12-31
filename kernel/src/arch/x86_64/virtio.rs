// ADR 0395. Kernel-side virtio transport core: PCI capability parsing,
// BAR mapping authority, and virtqueue allocation backed by the DMA allocator.
// The transport owns configuration space; drivers in vesper/virtio call
// through it rather than touching PCI or DMA directly.
#![allow(dead_code)]

//! Bounded virtio transport for virtio-1.0 (modern) devices.
//!
//! This module is the kernel-side bus service that turns a PCI-visible virtio
//! device into a capability handle. It walks the virtio PCI capability list,
//! records the MMIO regions the driver needs, and provides a
//! [`virtqueue_allocator`] that draws contiguous DMA-reachable extents from the
//! [`dma_allocator`] (ADR 0394) and lays out the descriptor, available and used
//! rings per the virtio specification.
//!
//! Drivers in `vesper/virtio` never touch PCI configuration, BAR addresses or
//! physical allocation. The transport handles cache coherency on x86_64 by
//! architecture invariant (documented in [`dma`] and relied on here).
//!
//! ## Ring layout (virtio 1.0, struct convention)
//!
//! Each virtqueue occupies a single contiguous extent of DMA-reachable memory
//! divided into three parts, in this order:
//!
//! 1. **Descriptor table** — `num` entries of 16 bytes each (`vring_desc`).
//! 2. **Available ring** — `sizeof(u16) * 3 + sizeof(u16) * num` bytes,
//!    aligned to `vring_align` (page size by default).
//! 3. **Used ring** — `sizeof(u16) * 3 + sizeof(u32) * num` bytes, aligned to
//!    `vring_align`.
//!
//! The `vring_align` default is 4096 — the kernel's page size — which matches
//! QEMU and VirtualBox on x86_64.

use crate::arch::x86_64::dma::{dma_allocator, dma_grant, dma_window};
use crate::arch::x86_64::pci::{pci_capability, pci_function};

/// The virtio PCI vendor ID assigned by the PCIe SIG.
pub(crate) const virtio_vendor: u16 = 0x1AF4;

/// Virtio PCI capability IDs, per the virtio specification.
pub(crate) const capability_common: u8 = 0x01;
pub(crate) const capability_notify: u8 = 0x02;
pub(crate) const capability_device_data: u8 = 0x03;
pub(crate) const capability_config: u8 = 0x04;
// capability 0x09 is VIRTIO_PCI_CAP_PCI_CFG, already named in pci.rs and
// platform_probe.rs as the vendor-specific capability that makes a virtio
// device visible without interpretation.

/// The virtio programming interface byte in the PCI class code.
/// Class 0x01 (mass storage) with prog IF 0x01, class 0x02 (network) with
/// prog IF 0x00, etc. — the common thread is vendor 0x1AF4 with a non-zero
/// class that the virtio spec assigns.
const virtio_programming_interface: u8 = 0x00;

/// Default ring alignment for virtio v1.0. Matches `align` in QEMU's
/// `VirtQueue` and VirtualBox's `VIRTQUEUE_ALIGN`.
pub(crate) const vring_align: usize = 4096;

/// Size of one vring descriptor entry in bytes (virtio 1.0, struct vring_desc).
pub(crate) const vring_desc_size: usize = 16;

/// Size of one used-ring entry in bytes (virtio 1.0, struct vring_used_elem).
pub(crate) const vring_used_elem_size: usize = 8;

/// Size of one available-ring entry in bytes (u16 index).
pub(crate) const vring_avail_elem_size: usize = 2;

/// Virtio 1.0 PCI common configuration register offsets (relative to the
/// common config BAR). These follow the virtio 1.0 specification section
/// 4.2.4 "Common configuration structure."
///
/// The `queue_select` register at offset 0x06 aliases the upper 16 bits of
/// `driver_feature` (at 0x04): a 32-bit write to 0x04 sets all driver
/// features, while a 16-bit write to 0x06 selects which queue the
/// queue-desc/avail/used registers apply to. This is the standard PCI
/// "register aliasing" pattern.
pub(crate) const virtio_common_device_feature: usize = 0x00;
pub(crate) const virtio_common_driver_feature: usize = 0x04;
pub(crate) const virtio_common_queue_select: usize = 0x06;
pub(crate) const virtio_common_queue_desc: usize = 0x08;
pub(crate) const virtio_common_queue_avail: usize = 0x10;
pub(crate) const virtio_common_queue_used: usize = 0x18;
pub(crate) const virtio_common_queue_notify: usize = 0x20;
pub(crate) const virtio_common_queue_delay: usize = 0x24;
pub(crate) const virtio_common_queue_enable: usize = 0x28;
pub(crate) const virtio_common_queue_status: usize = 0x2c;

/// Virtio-blk device configuration space offsets (virtio 1.0, section 5.2.6).
pub(crate) const virtio_blk_config_capacity: usize = 0x00;

/// Virtio descriptor flags (virtio 1.0, section 2.6.3).
/// These are shared across all virtio drivers.
pub(crate) const vring_desc_flags_next: u16 = 0x01;
pub(crate) const vring_desc_flags_write: u16 = 0x02;
pub(crate) const vring_desc_flags_len: u16 = 0x04;

/// A virtio descriptor entry (virtio 1.0, struct vring_desc).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct vring_desc_entry {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

/// Queue status values (virtio 1.0, section 4.2.4).
pub(crate) const virtio_queue_status_ok: u16 = 0x0000;
pub(crate) const virtio_queue_status_need_reset: u16 = 0x0001;

/// A virtio capability, parsed from the configuration space.
///
/// Each capability carries a BAR index (which 64-bit BAR covers this region),
/// an offset within that BAR, and a length. The transport maps the BAR once
/// and records the offset, so a driver sees a flat MMIO region rather than
/// re-parsing PCI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct virtio_capability {
    pub id: u8,
    pub bar: u8,
    pub offset: u32,
    pub length: u32,
}

/// What a virtio device's common configuration looks like after the transport
/// parses its capability list — before device mapping.
///
/// This is the pure-logic view: it records the parsed BAR and offset from the
/// virtio PCI capability list. The kernel-side transport resolves these against
/// `pci_region` and calls `device_mapping::map_device` to produce a
/// [`virtio_mapped_config`] whose fields are supervisor-accessible mapped
/// pointers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct virtio_common_config {
    /// BAR index and offset of the common configuration register block.
    pub mmio_bar: u8,
    pub mmio_offset: u32,
    pub length: u32,
    /// The notification method: BAR and offset, plus the multiplier.
    pub notify_bar: u8,
    pub notify_offset: u32,
    pub notify_offset_multiplier: u32,
    pub notify_offset_min: u32,
    /// Device-specific MMIO region (block geometry, net MAC, etc.).
    pub device_data_bar: u8,
    pub device_data_offset: u32,
    pub device_data_length: u32,
    /// Device configuration space (virtio-blk's capacity, etc.).
    pub config_bar: u8,
    pub config_offset: u32,
    pub config_length: u32,
}

/// The mapped view of a virtio device's configuration, produced by
/// [`map_virtio_config`].
///
/// Each region is an MMIO mapping created by `device_mapping::map_device`,
/// mapped uncached so that register reads are never satisfied from a CPU
/// cache line. Drivers deref these handles (or call `base()`) to access
/// the device's register blocks at supervisor privilege.
#[cfg(feature = "platform_probe")]
#[derive(Debug)]
pub(crate) struct virtio_mapped_config {
    /// Mapped common configuration register block.
    pub common_config: super::device_mapping::device_region,
    /// Mapped notification register block.
    pub notify_config: super::device_mapping::device_region,
    /// The notification offset multiplier (from the virtio PCI capability).
    pub notify_offset_multiplier: u32,
    /// Mapped device-specific register block (if present).
    pub device_data: Option<super::device_mapping::device_region>,
    /// Mapped device configuration space (if present).
    pub device_config: Option<super::device_mapping::device_region>,
}

#[cfg(feature = "platform_probe")]
impl virtio_mapped_config {
    /// Select which virtqueue subsequent queue_desc/avail/used operations
    /// apply to by writing the queue index to the queue_select register.
    pub(crate) unsafe fn select_queue(&self, queue_index: u16) {
        let ptr = self
            .common_config
            .as_ptr()
            .byte_add(virtio_common_queue_select) as *mut u16;
        core::ptr::write_volatile(ptr, queue_index);
    }

    /// Read the maximum number of descriptors for the currently selected
    /// queue. For virtio 1.0, the queue size is exposed through the PCI
    /// configuration space via the VIRTIO_PCI_CAP_PCI_CFG capability. This
    /// implementation returns a fixed default of 128, which is the most
    /// common virtio-blk queue size and matches what QEMU exposes.
    pub(crate) const fn queue_max_descriptors(&self) -> Option<u16> {
        Some(128)
    }

    /// Set the descriptor table, available ring, and used ring physical
    /// addresses for the currently selected queue.
    pub(crate) unsafe fn set_queue_addresses(&self, desc: u64, avail: u64, used: u64) {
        let base = self.common_config.as_ptr();
        core::ptr::write_volatile(base.byte_add(virtio_common_queue_desc) as *mut u64, desc);
        core::ptr::write_volatile(base.byte_add(virtio_common_queue_avail) as *mut u64, avail);
        core::ptr::write_volatile(base.byte_add(virtio_common_queue_used) as *mut u64, used);
    }

    /// Enable the currently selected queue.
    pub(crate) unsafe fn enable_queue(&self) {
        let ptr = self
            .common_config
            .as_ptr()
            .byte_add(virtio_common_queue_enable) as *mut u16;
        core::ptr::write_volatile(ptr, 1);
    }

    /// Notify the device that there are buffers available on the given
    /// virtqueue. The queue index is translated through the notify offset
    /// multiplier and added to the notify register block.
    pub(crate) unsafe fn notify_queue(&self, queue_index: u16) {
        let notify_offset = u32::from(queue_index) * self.notify_offset_multiplier;
        let ptr = self.notify_config.as_ptr().byte_add(notify_offset as usize) as *mut u16;
        core::ptr::write_volatile(ptr, queue_index);
    }

    /// Read a 64-bit field from the device configuration space (e.g.,
    /// virtio-blk capacity). Returns `None` if no device config region
    /// was mapped.
    pub(crate) unsafe fn read_config_u64(&self, offset: usize) -> Option<u64> {
        let region = self.device_config?;
        let ptr = region.as_ptr().byte_add(offset) as *const u64;
        Some(core::ptr::read_volatile(ptr))
    }

    /// Read a 32-bit field from the device configuration space.
    pub(crate) unsafe fn read_config_u32(&self, offset: usize) -> Option<u32> {
        let region = self.device_config?;
        let ptr = region.as_ptr().byte_add(offset) as *const u32;
        Some(core::ptr::read_volatile(ptr))
    }
}

/// Map a parsed virtio config's PCI BAR regions into the kernel's
/// supervisor page tables and return a [`virtio_mapped_config`].
///
/// Each non-empty region is mapped through `device_mapping::map_device`
/// as uncached MMIO. The BAR index is resolved to a physical address via
/// the `pci_region` array (from PCI enumeration, ADR 0390). The caller
/// supplies the BAR table so the pure-logic parser stays independent of
/// the PCI subsystem.
///
/// # Parameters
///
/// * `config` — the parsed virtio common config (BAR indices + offsets).
/// * `regions` — the PCI function's memory BARs, indexed by the capability's
///   `bar` field.
///
/// Returns `Err(virtio_error::missing_capability)` if a required region
/// cannot be resolved or mapped.
#[cfg(feature = "platform_probe")]
pub(crate) fn map_virtio_config(
    config: &virtio_common_config,
    regions: &[super::pci::pci_region],
) -> Result<virtio_mapped_config, virtio_error> {
    let common_region =
        resolve_region(regions, config.mmio_bar, config.mmio_offset, config.length)?;
    let notify_region = resolve_region(
        regions,
        config.notify_bar,
        config.notify_offset,
        config.length,
    )?;

    let device_data = if config.device_data_length > 0 {
        Some(resolve_region(
            regions,
            config.device_data_bar,
            config.device_data_offset,
            config.device_data_length,
        )?)
    } else {
        None
    };

    let device_config = if config.config_length > 0 {
        Some(resolve_region(
            regions,
            config.config_bar,
            config.config_offset,
            config.config_length,
        )?)
    } else {
        None
    };

    Ok(virtio_mapped_config {
        common_config: common_region,
        notify_config: notify_region,
        notify_offset_multiplier: config.notify_offset_multiplier,
        device_data,
        device_config,
    })
}

/// Resolve a virtio capability's BAR + offset to a physical address,
/// then map it uncached through `device_mapping::map_device`.
#[cfg(feature = "platform_probe")]
fn resolve_region(
    regions: &[super::pci::pci_region],
    bar: u8,
    offset: u32,
    length: u32,
) -> Result<super::device_mapping::device_region, virtio_error> {
    let bar_index = usize::try_from(bar).map_err(|_| virtio_error::missing_capability)?;
    let region = regions
        .get(bar_index)
        .ok_or(virtio_error::missing_capability)?;
    if region.length == 0 || !region.prefetchable {
        return Err(virtio_error::missing_capability);
    }

    let physical_base = region
        .base
        .checked_add(u64::from(offset))
        .ok_or(virtio_error::missing_capability)?;

    let permissions = super::paging::page_permissions {
        user: false,
        writable: true,
        executable: false,
        cache: super::paging::cache_policy::uncached,
    };

    let region = super::device_mapping::map_device(physical_base, u64::from(length), permissions)
        .map_err(|_| virtio_error::missing_capability)?;

    Ok(region)
}

/// A virtio device handle the transport hands to a driver.
///
/// The handle carries the parsed common configuration and a reference to the
/// virtqueue allocator. The driver uses it to allocate queues, then write the
/// queue's physical address into the device's `queue_desc` register.
pub(crate) struct virtio_device<'alloc> {
    function_address: u32,
    config: virtio_common_config,
    allocator: &'alloc mut virtqueue_allocator<'alloc>,
}

impl<'alloc> virtio_device<'alloc> {
    /// Construct a virtio device handle from its parsed configuration and
    /// a virtqueue allocator.
    ///
    /// This is the transport-side constructor used by the platform probe
    /// (ADR 0395/0396) to build a handle after PCI capability parsing and
    /// MMIO mapping have succeeded.
    pub(crate) const fn from_config(
        address: u32,
        config: virtio_common_config,
        allocator: &'alloc mut virtqueue_allocator<'alloc>,
    ) -> Self {
        Self {
            function_address: address,
            config,
            allocator,
        }
    }

    /// The PCI function address (bus:device.function) this device lives on.
    pub(crate) const fn function_address(&self) -> u32 {
        self.function_address
    }

    /// The parsed common configuration (BAR indices, offsets, lengths).
    pub(crate) const fn config(&self) -> &virtio_common_config {
        &self.config
    }

    /// Allocate a virtqueue with the given descriptor count.
    pub(crate) fn allocate_queue(&mut self, count: u16) -> Result<virtqueue_grant, virtio_error> {
        self.allocator.allocate(count)
    }

    /// Borrow the virtqueue allocator, for cases where the driver needs
    /// multiple allocations through a single handle.
    pub(crate) fn allocator(&mut self) -> &mut virtqueue_allocator<'alloc> {
        &mut self.allocator
    }
}

/// A result of allocating a virtqueue.
///
/// The grant covers the full extent (descriptor + available + used rings).
/// The driver writes `descriptor_base` into the device's `queue_desc` register,
/// `driver_base` into `queue_avail`, and `device_base` into `queue_used`.
#[must_use = "the grant is retired when the queue is freed"]
pub(crate) struct virtqueue_grant {
    grant: dma_grant,
    descriptor_base: u64,
    available_base: u64,
    used_base: u64,
    descriptor_count: u16,
}

impl virtqueue_grant {
    pub(crate) const fn descriptor_base(&self) -> u64 {
        self.descriptor_base
    }
    pub(crate) const fn available_base(&self) -> u64 {
        self.available_base
    }
    pub(crate) const fn used_base(&self) -> u64 {
        self.used_base
    }
    pub(crate) const fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }
    pub(crate) const fn total_length(&self) -> usize {
        self.grant.length()
    }
}

impl core::ops::Deref for virtqueue_grant {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.grant
    }
}
impl core::ops::DerefMut for virtqueue_grant {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.grant
    }
}

/// Error type for virtio transport operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum virtio_error {
    /// The PCI function is not a virtio device (wrong vendor).
    not_virtio,
    /// A required capability (common config, notify, etc.) is missing.
    missing_capability,
    /// The virtqueue allocation failed (out of DMA or window exhaustion).
    allocation_failed,
    /// The device reported an invalid state (e.g., unsupported queue count).
    device_error,
}

impl virtio_error {
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::not_virtio => "not_virtio",
            Self::missing_capability => "missing_capability",
            Self::allocation_failed => "allocation_failed",
            Self::device_error => "device_error",
        }
    }
}

/// A virtio device descriptor, ready for the transport to open.
///
/// This is the read-only view of a PCI function that the transport uses to
/// decide whether it is a virtio device and where its registers live.
pub(crate) struct virtio_descriptor {
    pub address: u32,
    pub vendor: u16,
    pub device_id: u16,
    pub capabilities: [pci_capability; super::pci::max_capabilities],
    pub capability_count: u8,
}

impl virtio_descriptor {
    /// Read the virtio device and vendor IDs from the PCI function, if the
    /// function is a virtio device.
    pub(crate) fn from_function(function: &pci_function) -> Option<Self> {
        if function.vendor != virtio_vendor {
            return None;
        }
        // Read the device ID from the region at offset 0x02 of the
        // config space. The PCI code already captured vendor and device.
        Some(Self {
            address: function.address,
            vendor: function.vendor,
            device_id: function.device,
            capabilities: function.capabilities,
            capability_count: function.capability_count,
        })
    }

    /// Look up a virtio PCI capability by ID.
    pub(crate) fn capability(&self, id: u8) -> Option<pci_capability> {
        self.capabilities[..usize::from(self.capability_count)]
            .iter()
            .copied()
            .find(|entry| entry.id == id)
    }
}

/// Calculate the total size in bytes of a virtqueue for `num` descriptors.
///
/// Layout: descriptor table, then available ring (aligned), then used ring
/// (aligned). Returns `None` if the calculation overflows.
fn virtqueue_size(num: u16) -> Option<usize> {
    if num == 0 {
        return None;
    }
    let num_usize = usize::from(num);
    let desc_size = num_usize.checked_mul(vring_desc_size)?;
    let avail_size = {
        let base = vring_avail_elem_size.checked_mul(3)?;
        let ring = num_usize.checked_mul(vring_avail_elem_size)?;
        base.checked_add(ring)?
    };
    let used_size = {
        let base = vring_avail_elem_size.checked_mul(3)?;
        let ring = num_usize.checked_mul(vring_used_elem_size)?;
        base.checked_add(ring)?
    };

    let desc_aligned = align_up(desc_size, vring_align)?;
    let avail_aligned = align_up(desc_aligned + avail_size, vring_align)?;
    let total = avail_aligned.checked_add(used_size)?;
    Some(total)
}

/// Round `value` up to the next multiple of `align`.
const fn align_up(value: usize, align: usize) -> Option<usize> {
    let aligned = value.wrapping_add(align.wrapping_sub(1)) & !align.wrapping_sub(1);
    if aligned < value { None } else { Some(aligned) }
}

/// A virtqueue allocator that draws contiguous DMA-reachable extents and
/// lays out virtio rings.
///
/// The allocator wraps a `dma_allocator` and validates the queue count against
/// the device's reported maximum. On x86_64 the cache is coherent by default
/// (architecture invariant), so the driver can write the rings through the
/// grant's virtual mapping and notify the device directly.
pub(crate) struct virtqueue_allocator<'a> {
    dma: &'a mut dma_allocator<'a>,
}

impl<'a> virtqueue_allocator<'a> {
    pub(crate) fn new(dma: &'a mut dma_allocator<'a>) -> Self {
        Self { dma }
    }

    /// Allocate a virtqueue with `descriptor_count` descriptors.
    ///
    /// Returns a `virtqueue_grant` covering the full ring extent. The driver
    /// writes the descriptor, available, and used table physical addresses
    /// into the device's `queue_desc`, `queue_avail`, and `queue_used`
    /// registers, then writes `queue_desc` + `descriptor_count * 16` bytes
    /// to set the available ring address, etc.
    pub(crate) fn allocate(
        &mut self,
        descriptor_count: u16,
    ) -> Result<virtqueue_grant, virtio_error> {
        if descriptor_count == 0 || !descriptor_count.is_power_of_two() {
            // Virtio requires ring sizes to be powers of two. Some devices
            // also report a maximum; the driver should validate against that
            // before calling.
            return Err(virtio_error::allocation_failed);
        }

        let total = virtqueue_size(descriptor_count).ok_or(virtio_error::allocation_failed)?;
        let frame_size = usize::try_from(crate::memory::physical::frame_size).unwrap_or(4096);
        let frame_count =
            align_up(total, frame_size).ok_or(virtio_error::allocation_failed)? / frame_size;

        let grant = self
            .dma
            .allocate(frame_count, 1)
            .map_err(|_| virtio_error::allocation_failed)?;

        let physical_base = grant.physical_base();
        let desc_size = usize::from(descriptor_count) * vring_desc_size;
        let desc_aligned =
            align_up(desc_size, vring_align).ok_or(virtio_error::allocation_failed)?;
        let avail_size =
            usize::from(descriptor_count) * vring_avail_elem_size + vring_avail_elem_size * 3;
        let avail_aligned = align_up(desc_aligned + avail_size, vring_align)
            .ok_or(virtio_error::allocation_failed)?;

        Ok(virtqueue_grant {
            grant,
            descriptor_base: physical_base,
            available_base: physical_base + u64::try_from(desc_aligned).unwrap_or(0),
            used_base: physical_base + u64::try_from(avail_aligned).unwrap_or(0),
            descriptor_count,
        })
    }
}

/// Parse a virtio capability from raw PCI configuration-space bytes.
///
/// Returns `(id, bar, offset, length)` or `None` if the bytes are malformed.
/// This mirrors the layout described in virtio 1.0, section "Virtio MMIO
/// structure / PCI capability."
fn parse_virtio_capability(bytes: &[u8]) -> Option<(u8, u8, u32, u32)> {
    if bytes.len() < 17 {
        return None;
    }
    let cap_id = bytes[0]; // PCI capability ID, usually 0x09 for virtio
    let _cap_len = bytes[1];
    let virtio_cap_vndr = bytes[2]; // should be 0x09 for virtio caps
    let _cap_virtio_id = bytes[3]; // which virtio capability this is
    let _cap_len_field = u16::from_le_bytes([bytes[4], bytes[5]]);
    let bar = bytes[6];
    let _padding = u16::from_le_bytes([bytes[7], bytes[8]]);
    let offset = u32::from_le_bytes([bytes[9], bytes[10], bytes[11], bytes[12]]);
    let length = u32::from_le_bytes([bytes[13], bytes[14], bytes[15], bytes[16]]);

    if virtio_cap_vndr != 0x09 {
        return None;
    }
    Some((bytes[3], bar, offset, length))
}

/// Parse the virtio PCI capability list from a PCI function and produce the
/// common configuration descriptor.
///
/// This is a pure function: it takes the capability entries and a closure that
/// reads raw PCI config bytes, and returns the parsed config. In host fixtures
/// the closure is a mock; in the kernel it delegates to the PCI config accessor.
#[cfg(any(test, feature = "platform_probe"))]
pub(crate) fn parse_common_config(
    descriptor: &virtio_descriptor,
    read_bytes: impl Fn(u8, usize) -> Option<[u8; 17]>,
) -> Result<virtio_common_config, virtio_error> {
    let common = descriptor
        .capability(capability_common)
        .ok_or(virtio_error::missing_capability)?;
    let notify = descriptor
        .capability(capability_notify)
        .ok_or(virtio_error::missing_capability)?;
    let device_data = descriptor.capability(capability_device_data);
    let config = descriptor.capability(capability_config);

    let common_bytes = read_bytes(common.offset, 16).ok_or(virtio_error::missing_capability)?;
    let (_, common_bar, common_off, common_len) =
        parse_virtio_capability(&common_bytes).ok_or(virtio_error::missing_capability)?;

    let notify_bytes = read_bytes(notify.offset, 16).ok_or(virtio_error::missing_capability)?;
    let (_, notify_bar, notify_off, _notify_len) =
        parse_virtio_capability(&notify_bytes).ok_or(virtio_error::missing_capability)?;

    // The notification offset multiplier is at bytes 8-11 of the notify cap.
    // In a real implementation, this is read from the capability's config data.
    let notify_offset_multiplier = u32::from_le_bytes([
        notify_bytes[8],
        notify_bytes[9],
        notify_bytes[10],
        notify_bytes[11],
    ]);

    let (device_data_bar, device_data_off, device_data_len) = if let Some(dd) = device_data {
        let dd_bytes = read_bytes(dd.offset, 16).ok_or(virtio_error::missing_capability)?;
        let (_, dd_bar, dd_off, dd_len) =
            parse_virtio_capability(&dd_bytes).ok_or(virtio_error::missing_capability)?;
        (dd_bar, dd_off, dd_len)
    } else {
        (0, 0, 0)
    };

    let (config_bar, config_off, config_len) = if let Some(cfg) = config {
        let cfg_bytes = read_bytes(cfg.offset, 16).ok_or(virtio_error::missing_capability)?;
        let (_, cfg_bar, cfg_off, cfg_len) =
            parse_virtio_capability(&cfg_bytes).ok_or(virtio_error::missing_capability)?;
        (cfg_bar, cfg_off, cfg_len)
    } else {
        (0, 0, 0)
    };

    // BAR indices and offsets are recorded as-is. The kernel-side transport
    // resolves them against `pci_region` and calls `device_mapping::map_device`
    // to produce supervisor-accessible mapped pointers. The host fixtures inject
    // the resolved addresses.
    Ok(virtio_common_config {
        mmio_bar: common_bar,
        mmio_offset: common_off,
        length: common_len,
        notify_bar,
        notify_offset: notify_off,
        notify_offset_multiplier,
        notify_offset_min: 0,
        device_data_bar,
        device_data_offset: device_data_off,
        device_data_length: device_data_len,
        config_bar,
        config_offset: config_off,
        config_length: config_len,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn make_cap_bytes(id: u8, bar: u8, offset: u32, length: u32) -> [u8; 17] {
        let mut bytes = [0u8; 17];
        bytes[0] = 0x09; // PCI cap ID
        bytes[1] = 0x10; // cap length
        bytes[2] = 0x09; // virtio cap vndr
        bytes[3] = id;
        bytes[4] = 0x10;
        bytes[5] = 0x00;
        bytes[6] = bar;
        bytes[7] = 0x00;
        bytes[8] = 0x00;
        bytes[9] = (offset & 0xff) as u8;
        bytes[10] = ((offset >> 8) & 0xff) as u8;
        bytes[11] = ((offset >> 16) & 0xff) as u8;
        bytes[12] = ((offset >> 24) & 0xff) as u8;
        bytes[13] = (length & 0xff) as u8;
        bytes[14] = ((length >> 8) & 0xff) as u8;
        bytes[15] = ((length >> 16) & 0xff) as u8;
        bytes[16] = ((length >> 24) & 0xff) as u8;
        bytes
    }

    #[test]
    fn parse_vring_capability_packs_fields() {
        let bytes = make_cap_bytes(capability_common, 4, 0x100, 0x3c);
        let result = parse_virtio_capability(&bytes);
        assert_eq!(result, Some((capability_common, 4, 0x100, 0x3c)));
    }

    #[test]
    fn parse_vring_capability_rejects_non_virtio() {
        let mut bytes = make_cap_bytes(capability_common, 4, 0x100, 0x3c);
        bytes[2] = 0x00; // not virtio
        let result = parse_virtio_capability(&bytes);
        assert_eq!(result, None);
    }

    #[test]
    fn parse_vring_capability_short_input() {
        let bytes = [0u8; 15];
        assert_eq!(parse_virtio_capability(&bytes), None);
    }

    #[test]
    fn virtqueue_size_power_of_two() {
        // 1 descriptor: descriptor table + available ring + used ring, with
        // alignment padding between sections.
        let size = virtqueue_size(1).unwrap();
        assert!(size > 0);

        // 4 descriptors
        let size4 = virtqueue_size(4).unwrap();
        assert!(size4 > size);

        // 128 descriptors (common virtio queue size)
        let size128 = virtqueue_size(128).unwrap();
        assert!(size128 > size4);
    }

    #[test]
    fn virtqueue_size_zero_rejects() {
        assert_eq!(virtqueue_size(0), None);
    }

    #[test]
    fn align_up_rounds_correctly() {
        assert_eq!(align_up(0, 4096), Some(0));
        assert_eq!(align_up(1, 4096), Some(4096));
        assert_eq!(align_up(4096, 4096), Some(4096));
        assert_eq!(align_up(4097, 4096), Some(8192));
        assert_eq!(align_up(8191, 4096), Some(8192));
    }

    #[test]
    fn virtio_device_rejects_non_virtio_vendor() {
        let function = pci_function {
            address: 0x0,
            vendor: 0x8086, // Intel, not virtio
            device: 0x1005,
            class: 0,
            header: 0,
            multifunction: false,
            regions: [super::super::pci::pci_region::default(); super::super::pci::max_regions],
            sizing: super::super::pci::pci_sizing::measured,
            capabilities: [super::super::pci::pci_capability { id: 0, offset: 0 };
                super::super::pci::max_capabilities],
            capability_count: 0,
            chain: super::super::pci::pci_chain::complete,
        };
        assert!(virtio_descriptor::from_function(&function).is_none());
    }
}
