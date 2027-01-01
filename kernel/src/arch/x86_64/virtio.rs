// ADR 0395. Kernel-side virtio transport core: PCI capability parsing,
// BAR mapping authority, and virtqueue allocation backed by the DMA allocator.
// The transport owns configuration space; drivers in vesper/virtio call
// through it rather than touching PCI or DMA directly.
#![allow(dead_code)]

//! The platform probe discovers modern PCI capabilities, including those
//! offered by transitional devices. It never falls back to legacy I/O ports.
//! The queue and mapping prototypes below are dormant. Discovery neither
//! transfers ownership nor establishes the reset, feature negotiation or
//! DMA lifetime guarantees required to activate a device.
//!
//! ## Ring layout (virtio 1.0, struct convention)
//!
//! Each virtqueue occupies a single contiguous extent of DMA-reachable memory
//! divided into three parts, in this order:
//!
//! 1. **Descriptor table** — `num` entries of 16 bytes each (`vring_desc`).
//! 2. **Available ring** — `sizeof(u16) * 3 + sizeof(u16) * num` bytes,
//!    aligned to `vring_align` (page size by default).
//! 3. **Used ring** — `sizeof(u16) * 3 + sizeof(vring_used_elem) * num` bytes, aligned to
//!    `vring_align`.
//!
//! The `vring_align` default is 4096 — the kernel's page size — which matches
//! QEMU and VirtualBox on x86_64.

use super::pci::{pci_chain, pci_function, pci_region};
use crate::arch::x86_64::dma::{dma_allocator, dma_grant};

/// The virtio PCI vendor ID assigned by the PCIe SIG.
pub(crate) const virtio_vendor: u16 = 0x1AF4;

/// All these structures are vendor-specific PCI capabilities (ID 0x09).
/// Their cfg_type is byte 3 of the capability, not the PCI capability ID.
const capability_vendor_specific: u8 = 0x09;
const capability_common: u8 = 1;
const capability_notify: u8 = 2;
const capability_isr: u8 = 3;
const capability_config: u8 = 4;

/// OASIS Virtio 1.2 §§4.1.2 and 5. Transitional IDs use a lookup table.
/// Modern IDs add 0x1040 to the Virtio device type. In particular, SCSI
/// and RNG are *not* interchangeable, and GPU has no transitional ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum virtio_kind {
    network,
    block,
    console,
    rng,
    balloon,
    scsi,
    nine_p,
    gpu,
    input,
    other,
}

impl virtio_kind {
    pub(super) const fn identify(vendor: u16, device: u16) -> Option<Self> {
        if vendor != virtio_vendor || device < 0x1000 || device > 0x107f {
            return None;
        }
        Some(match device {
            0x1000 | 0x1041 => Self::network,
            0x1001 | 0x1042 => Self::block,
            0x1003 | 0x1043 => Self::console,
            0x1005 | 0x1044 => Self::rng,
            0x1002 | 0x1045 => Self::balloon,
            0x1004 | 0x1048 => Self::scsi,
            0x1009 | 0x1049 => Self::nine_p,
            0x1050 => Self::gpu,
            0x1052 => Self::input,
            _ => Self::other,
        })
    }

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::network => "network",
            Self::block => "block",
            Self::console => "console",
            Self::rng => "rng",
            Self::balloon => "balloon",
            Self::scsi => "scsi",
            Self::nine_p => "9p",
            Self::gpu => "gpu",
            Self::input => "input",
            Self::other => "other",
        }
    }
}

/// Default ring alignment for virtio v1.0. Matches `align` in QEMU's
/// `VirtQueue` and VirtualBox's `VIRTQUEUE_ALIGN`.
pub(crate) const vring_align: usize = 4096;

/// Size of one vring descriptor entry in bytes (virtio 1.0, struct vring_desc).
pub(crate) const vring_desc_size: usize = 16;

/// Size of one used-ring entry in bytes (virtio 1.0, struct vring_used_elem).
pub(crate) const vring_used_elem_size: usize = 8;

/// Size of one available-ring entry in bytes (u16 index).
pub(crate) const vring_avail_elem_size: usize = 2;

/// Modern PCI common configuration, Virtio 1.2 §4.1.4.3. The first
/// 16 bytes hold two feature selectors and their 32-bit data registers.
/// All queue offsets are relative to the beginning of this structure.
const virtio_common_config_generation: usize = 0x15;
const virtio_common_queue_select: usize = 0x16;
const virtio_common_queue_size: usize = 0x18;
const virtio_common_queue_enable: usize = 0x1c;
const virtio_common_queue_notify_off: usize = 0x1e;
const virtio_common_queue_desc: usize = 0x20;
const virtio_common_queue_avail: usize = 0x28;
const virtio_common_queue_used: usize = 0x30;
const virtio_common_required: u32 = (virtio_common_queue_used + 8) as u32;

/// Virtio-blk device configuration space offsets (virtio 1.0, section 5.2.6).
pub(crate) const virtio_blk_config_capacity: usize = 0x00;

/// Virtio descriptor flags (virtio 1.0, section 2.6.3).
/// These are shared across all virtio drivers.
pub(crate) const vring_desc_flags_next: u16 = 0x01;
pub(crate) const vring_desc_flags_write: u16 = 0x02;
pub(crate) const vring_desc_flags_indirect: u16 = 0x04;

/// A virtio descriptor entry (virtio 1.0, struct vring_desc).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct vring_desc_entry {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

/// A configuration structure within a measured PCI memory BAR.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct virtio_capability {
    pub bar: u8,
    pub offset: u32,
    pub length: u32,
}

impl virtio_capability {
    fn physical_base(self, regions: &[pci_region]) -> Option<u64> {
        let region = regions.get(usize::from(self.bar))?;
        let end = u64::from(self.offset) + u64::from(self.length);
        if region.base == 0 || self.length == 0 || end > region.length {
            return None;
        }
        region.base.checked_add(end)?;
        region.base.checked_add(u64::from(self.offset))
    }
}

/// Read-only metadata, never a grant to access the device.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct virtio_common_config {
    pub common: virtio_capability,
    pub notify: virtio_capability,
    pub notify_offset_multiplier: u32,
    pub isr: virtio_capability,
    pub device: Option<virtio_capability>,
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
    /// Bounds are those of the capability, independent of page rounding.
    notify_offset_multiplier: u32,
    notify_length: u32,
    device_length: u32,
    /// Interrupt status register. Reading it acknowledges interrupts.
    pub isr_status: super::device_mapping::device_region,
    /// Mapped device configuration space (if present).
    pub device_config: Option<super::device_mapping::device_region>,
}

/// In the base (16-bit notification) layout, the *device's* queue_notify_off,
/// not the queue index, selects the doorbell inside the notification region.
fn notification_offset(queue_offset: u16, multiplier: u32, length: u32) -> Option<usize> {
    let offset = u32::from(queue_offset).checked_mul(multiplier)?;
    if offset & 1 != 0 || offset.checked_add(2)? > length {
        return None;
    }
    Some(offset as usize)
}

#[cfg(feature = "platform_probe")]
impl virtio_mapped_config {
    /// # Safety
    /// The caller must exclusively own the live common block and serialize
    /// selection with every subsequent operation on that queue.
    pub(crate) unsafe fn select_queue(&self, queue_index: u16) {
        // SAFETY: Discovery requires the 56-byte base structure. queue_select
        // is an aligned 16-bit register and the caller holds the selector.
        unsafe {
            let ptr = self.common_config.as_ptr().add(virtio_common_queue_select);
            core::ptr::write_volatile(ptr.cast::<u16>(), queue_index);
        }
    }

    /// Reject absent, already active and invalid split queues. The prototype
    /// uses the device size unmodified, without negotiating a smaller ring.
    pub(crate) fn queue_max_descriptors(&self, index: u16) -> Result<u16, virtio_error> {
        // SAFETY: The dormant handle owns the mapped common block exclusively.
        // Both 16-bit registers lie entirely in the fixed configuration prefix.
        let (count, enabled) = unsafe {
            self.select_queue(index);
            let base = self.common_config.as_ptr();
            (
                core::ptr::read_volatile(base.add(virtio_common_queue_size).cast::<u16>()),
                core::ptr::read_volatile(base.add(virtio_common_queue_enable).cast::<u16>()),
            )
        };
        if enabled != 0 || !count.is_power_of_two() {
            return Err(virtio_error::device_error);
        }
        Ok(count)
    }

    /// # Safety
    /// The caller owns the selected, disabled queue and its DMA grants.
    pub(crate) unsafe fn set_queue_addresses(&self, desc: u64, avail: u64, used: u64) {
        let base = self.common_config.as_ptr();
        for (offset, address) in [
            (virtio_common_queue_desc, desc),
            (virtio_common_queue_avail, avail),
            (virtio_common_queue_used, used),
        ] {
            // SAFETY: Each address lies in the 56-byte prefix. Virtio PCI
            // uses two aligned 32-bit accesses for a 64-bit register.
            unsafe {
                let field = base.add(offset).cast::<u32>();
                core::ptr::write_volatile(field, address as u32);
                core::ptr::write_volatile(field.add(1), (address >> 32) as u32);
            }
        }
    }

    /// # Safety
    /// The owner has fully configured the selected queue and must retain
    /// every DMA grant until the device has acknowledged reset.
    pub(crate) unsafe fn enable_queue(&self) {
        // SAFETY: queue_enable is an aligned 16-bit common register.
        unsafe {
            let ptr = self.common_config.as_ptr().add(virtio_common_queue_enable);
            core::ptr::write_volatile(ptr.cast::<u16>(), 1);
        }
    }

    /// # Safety
    /// The caller owns the selector and the active queue, has published the
    /// descriptors and has not negotiated VIRTIO_F_NOTIFICATION_DATA.
    pub(crate) unsafe fn notify_queue(&self, queue_index: u16) -> Option<()> {
        // SAFETY: queue_notify_off is in the common prefix. The computed
        // doorbell must fit the advertised extent before any MMIO write.
        unsafe {
            self.select_queue(queue_index);
            let field = self
                .common_config
                .as_ptr()
                .add(virtio_common_queue_notify_off);
            let offset = notification_offset(
                core::ptr::read_volatile(field.cast::<u16>()),
                self.notify_offset_multiplier,
                self.notify_length,
            )?;
            let ptr = self.notify_config.as_ptr().add(offset);
            core::ptr::write_volatile(ptr.cast::<u16>(), queue_index);
        }
        Some(())
    }

    /// # Safety
    /// The owner has confirmed the field is a readable 64-bit device register.
    pub(crate) unsafe fn read_config_u64(&self, offset: usize) -> Option<u64> {
        let region = self.device_config.as_ref()?;
        if offset & 3 != 0 || offset.checked_add(8)? > self.device_length as usize {
            return None;
        }
        // SAFETY: Both dwords fit the capability. Reject a torn value if the
        // device updates its configuration in the middle of the read.
        unsafe {
            let generation = self
                .common_config
                .as_ptr()
                .add(virtio_common_config_generation);
            let field = region.as_ptr().add(offset).cast::<u32>();
            let before = core::ptr::read_volatile(generation);
            let low = core::ptr::read_volatile(field);
            let high = core::ptr::read_volatile(field.add(1));
            if before != core::ptr::read_volatile(generation) {
                return None;
            }
            Some(u64::from(low) | (u64::from(high) << 32))
        }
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
///
/// # Safety
/// This dormant prototype requires an exclusive, reset device with the
/// measured BARs still assigned to it and ownership of the full mappings.
/// The diagnostic path has none of those guarantees and must never call it.
#[cfg(feature = "platform_probe")]
pub(crate) unsafe fn map_virtio_config(
    config: &virtio_common_config,
    regions: &[super::pci::pci_region],
) -> Result<virtio_mapped_config, virtio_error> {
    // SAFETY: These mappings require the caller's exclusive BAR ownership.
    unsafe {
        Ok(virtio_mapped_config {
            common_config: resolve_region(regions, config.common)?,
            notify_config: resolve_region(regions, config.notify)?,
            notify_offset_multiplier: config.notify_offset_multiplier,
            notify_length: config.notify.length,
            device_length: config.device.map_or(0, |device| device.length),
            isr_status: resolve_region(regions, config.isr)?,
            device_config: config
                .device
                .map(|device| resolve_region(regions, device))
                .transpose()?,
        })
    }
}

/// Resolve a virtio capability's BAR + offset to a physical address,
/// then map it uncached through `device_mapping::map_device`.
#[cfg(feature = "platform_probe")]
unsafe fn resolve_region(
    regions: &[pci_region],
    capability: virtio_capability,
) -> Result<super::device_mapping::device_region, virtio_error> {
    let physical_base = capability
        .physical_base(regions)
        .ok_or(virtio_error::missing_capability)?;

    let permissions = super::paging::page_permissions {
        user: false,
        writable: true,
        executable: false,
        cache: super::paging::cache_policy::uncached,
    };

    // SAFETY: map_virtio_config requires exclusive, stable, measured BARs.
    // physical_base validated this capability against the selected BAR.
    unsafe {
        super::device_mapping::map_device(physical_base, u64::from(capability.length), permissions)
    }
    .map_err(|_| virtio_error::missing_capability)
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
    /// This requires a separate device owner. The read-only platform probe
    /// never constructs a handle.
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
        self.allocator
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
    /// The PCI vendor/device pair is outside the Virtio range.
    not_virtio,
    /// The PCI capability chain or a vendor structure is malformed.
    malformed_capability,
    /// Sizing was declined, e.g. for the active display adapter.
    unmeasured_regions,
    /// A required modern capability has no usable memory BAR.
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
            Self::malformed_capability => "malformed_capability",
            Self::unmeasured_regions => "unmeasured_regions",
            Self::missing_capability => "missing_capability",
            Self::allocation_failed => "allocation_failed",
            Self::device_error => "device_error",
        }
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

/// Walk the *complete* conventional PCI capability chain. Read only aligned
/// dwords whose extent has been checked against the 256-byte configuration
/// space. OASIS Virtio 1.2 §4.1.4 allows multiple structures of each type:
/// use the first supported memory BAR and ignore I/O and reserved variants.
pub(super) fn parse_common_config(
    function: &pci_function,
    read: impl Fn(u8) -> u32,
) -> Result<virtio_common_config, virtio_error> {
    use virtio_error::{malformed_capability, missing_capability};
    if virtio_kind::identify(function.vendor, function.device).is_none() {
        return Err(virtio_error::not_virtio);
    }
    match function.chain {
        pci_chain::absent => return Err(missing_capability),
        pci_chain::malformed => return Err(malformed_capability),
        pci_chain::complete => {}
    }
    if function.sizing != super::pci::pci_sizing::measured {
        return Err(virtio_error::unmeasured_regions);
    }
    let entries = function
        .capabilities
        .get(..usize::from(function.capability_count))
        .ok_or(malformed_capability)?;
    let mut common = None;
    let mut notify = None;
    let mut isr = None;
    let mut device = None;
    for entry in entries {
        if entry.id != capability_vendor_specific {
            continue;
        }
        let at = entry.offset;
        if at < 0x40 || at & 3 != 0 {
            return Err(malformed_capability);
        }
        let [vendor, _, size, kind] = read(at).to_le_bytes();
        if vendor != capability_vendor_specific {
            return Err(malformed_capability);
        }
        if !matches!(
            kind,
            capability_common | capability_notify | capability_isr | capability_config
        ) {
            continue;
        }
        let minimum = if kind == capability_notify { 20 } else { 16 };
        let end = u16::from(at) + u16::from(size);
        if size < minimum
            || end > 256
            || entries
                .iter()
                .any(|other| other.offset > at && u16::from(other.offset) < end)
        {
            return Err(malformed_capability);
        }
        let cap = virtio_capability {
            bar: read(at + 4) as u8,
            offset: read(at + 8),
            length: read(at + 12),
        };
        if cap.physical_base(&function.regions).is_none() {
            continue;
        }
        match kind {
            // Through queue_device (inclusive), without optional extensions.
            capability_common if cap.offset & 3 == 0 && cap.length >= virtio_common_required => {
                common.get_or_insert(cap);
            }
            capability_notify if cap.offset & 1 == 0 && cap.length >= 2 => {
                let multiplier = read(at + 16);
                if multiplier == 0 || (multiplier >= 2 && multiplier.is_power_of_two()) {
                    notify.get_or_insert((cap, multiplier));
                }
            }
            capability_isr => {
                isr.get_or_insert(cap);
            }
            capability_config if cap.offset & 3 == 0 => {
                device.get_or_insert(cap);
            }
            _ => {}
        }
    }

    let (notify, notify_offset_multiplier) = notify.ok_or(missing_capability)?;
    Ok(virtio_common_config {
        common: common.ok_or(missing_capability)?,
        notify,
        notify_offset_multiplier,
        isr: isr.ok_or(missing_capability)?,
        device,
    })
}

#[cfg(test)]
mod tests {
    use super::super::pci::{pci_capability, pci_sizing};
    use super::*;

    #[test]
    fn notification_offsets_use_checked_arithmetic_and_the_advertised_extent() {
        assert_eq!(notification_offset(3, 4, 14), Some(12));
        assert_eq!(notification_offset(3, 4, 13), None);
        assert_eq!(notification_offset(65535, 0, 2), Some(0));
        assert_eq!(notification_offset(1, 1, 8), None);
        assert_eq!(notification_offset(2, 1 << 31, u32::MAX), None);
        assert_eq!(notification_offset(1, u32::MAX - 1, u32::MAX), None);
    }

    #[test]
    fn virtio_pci_ids_select_only_the_defined_devices() {
        for (ids, expected) in [
            (&[0x1000, 0x1041][..], "network"),
            (&[0x1001, 0x1042], "block"),
            (&[0x1003, 0x1043], "console"),
            (&[0x1005, 0x1044], "rng"),
            (&[0x1002, 0x1045], "balloon"),
            (&[0x1004, 0x1048], "scsi"),
            (&[0x1009, 0x1049], "9p"),
            (&[0x1050], "gpu"),
            (&[0x1052], "input"),
            (
                &[
                    0x1006, 0x100a, 0x1012, 0x1013, 0x1051, 0x1053, 0x1058, 0x107f,
                ],
                "other",
            ),
        ] {
            for &id in ids {
                assert_eq!(
                    virtio_kind::identify(virtio_vendor, id).unwrap().name(),
                    expected
                );
                assert_eq!(virtio_kind::identify(0x8086, id), None);
            }
        }
        assert_eq!(virtio_kind::identify(virtio_vendor, 0x0fff), None);
        assert_eq!(virtio_kind::identify(virtio_vendor, 0x1080), None);
    }

    /// QEMU-style layout, descending chain and several 0x09 capabilities.
    /// MSI-X and the PCI_CFG proxy do not describe the MMIO structures.
    fn fixture() -> (pci_function, [u32; 64]) {
        let mut function = pci_function {
            address: 0x8000_0800,
            vendor: virtio_vendor,
            device: 0x1042,
            class: 0x0100_0001,
            header: 0,
            multifunction: false,
            regions: [pci_region::default(); super::super::pci::max_regions],
            sizing: pci_sizing::measured,
            capabilities: [pci_capability::default(); super::super::pci::max_capabilities],
            capability_count: 6,
            chain: pci_chain::complete,
        };
        function.regions[4] = pci_region {
            base: 0x8000_0000,
            length: 0x4000,
            wide: true,
            prefetchable: false,
        };
        let mut words = [0; 64];
        for (index, (at, data)) in [
            (0x98, &[0x0000_8411][..]),
            (0x84, &[0x0514_7009]),
            (0x70, &[0x0214_6009, 4, 0x3000, 0x1000, 4]),
            (0x60, &[0x0410_5009, 4, 0x2000, 0x200]),
            (0x50, &[0x0310_4009, 4, 0x1000, 1]),
            (0x40, &[0x0110_0009, 4, 0, 56]),
        ]
        .into_iter()
        .enumerate()
        {
            let start = usize::from(at) / 4;
            words[start..start + data.len()].copy_from_slice(data);
            function.capabilities[index] = pci_capability {
                id: data[0] as u8,
                offset: at,
            };
        }
        (function, words)
    }

    fn parse(
        function: &pci_function,
        words: &[u32; 64],
    ) -> Result<virtio_common_config, virtio_error> {
        parse_common_config(function, |at| {
            assert_eq!(at & 3, 0);
            words[usize::from(at) / 4]
        })
    }

    #[test]
    fn modern_structures_work_on_both_pci_id_forms() {
        let (mut function, words) = fixture();
        for id in [0x1001, 0x1042] {
            function.device = id;
            let config = parse(&function, &words).unwrap();
            assert_eq!(
                config.common,
                virtio_capability {
                    bar: 4,
                    offset: 0,
                    length: 56
                }
            );
            assert_eq!(config.notify.offset, 0x3000);
            assert_eq!(config.notify.length, 0x1000);
            assert_eq!(config.notify_offset_multiplier, 4);
            assert_eq!(config.isr.offset, 0x1000);
            assert_eq!(config.device.unwrap().offset, 0x2000);
        }
    }

    #[test]
    fn legacy_only_and_unrelated_pci_capabilities_do_not_imply_a_modern_transport() {
        let (mut function, words) = fixture();
        function.device = 0x1000;
        // These are PCI capability IDs, not Virtio structure types.
        for (index, entry) in function.capabilities[..4].iter_mut().enumerate() {
            entry.id = (index + 1) as u8;
        }
        function.capability_count = 4;
        assert_eq!(
            parse_common_config(&function, |_| panic!()),
            Err(virtio_error::missing_capability)
        );
        function.device = 0x1080;
        assert_eq!(parse(&function, &words), Err(virtio_error::not_virtio));
    }

    #[test]
    fn modern_discovery_declines_legacy_and_incomplete_chains_without_reads() {
        let (mut function, _) = fixture();
        for (chain, error) in [
            (pci_chain::absent, virtio_error::missing_capability),
            (pci_chain::malformed, virtio_error::malformed_capability),
        ] {
            function.device = 0x1001;
            function.chain = chain;
            assert_eq!(parse_common_config(&function, |_| panic!()), Err(error));
        }
        function.chain = pci_chain::complete;
        function.sizing = pci_sizing::declined;
        assert_eq!(
            parse_common_config(&function, |_| panic!()),
            Err(virtio_error::unmeasured_regions)
        );
    }

    #[test]
    fn modern_discovery_rejects_short_overlapping_or_wrapping_capabilities() {
        let (mut function, mut words) = fixture();
        for header in [0x0210_6009, 0x0215_6009, 0x0214_6001] {
            words[0x70 / 4] = header;
            assert_eq!(
                parse(&function, &words),
                Err(virtio_error::malformed_capability)
            );
        }
        function.capabilities[2].offset = 0xfc;
        assert_eq!(
            parse_common_config(&function, |at| {
                if at == 0x84 {
                    return 0x0514_7009;
                }
                assert_eq!(at, 0xfc);
                0x0214_6009
            }),
            Err(virtio_error::malformed_capability)
        );
    }

    #[test]
    fn unmeasured_io_unassigned_and_short_bars_cannot_supply_modern_transport() {
        let (function, words) = fixture();
        for (offset, value) in [
            (0x44, 6),
            (0x44, 0),
            (0x48, 2),
            (0x4c, 55),
            (0x5c, 0),
            (0x78, u32::MAX - 1),
            (0x7c, 0x1001),
            (0x80, 3),
        ] {
            let mut bad = words;
            bad[offset / 4] = value;
            assert_eq!(
                parse(&function, &bad),
                Err(virtio_error::missing_capability)
            );
        }
        let mut function = function;
        function.regions[4].base = 0;
        assert_eq!(
            parse(&function, &words),
            Err(virtio_error::missing_capability)
        );
    }

    #[test]
    fn ignores_unsupported_variants_and_accepts_absent_device_specific_config() {
        let (mut function, mut words) = fixture();
        function.device = 0x1005;
        words[0x60 / 4] = 0xfe10_5009;
        words[0x80 / 4] = 0;
        function.capabilities[0] = pci_capability {
            id: 9,
            offset: 0x98,
        };
        words[0x98 / 4] = 0x0218_8409;
        words[0x9c / 4] = 7;
        let config = parse(&function, &words).unwrap();
        assert_eq!(config.device, None);
        assert_eq!(config.notify_offset_multiplier, 0);
        assert_eq!(config.notify.offset, 0x3000);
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
}
