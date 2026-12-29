//! Reaching a device's registers through the identity map.
//!
//! A measured region is a physical address and a length. Using it means
//! forming a pointer, and the only addresses this kernel can form a pointer to
//! without building a mapping are those the boot loader identity-mapped. So a
//! window is admitted only when every byte of it falls below that limit, and
//! the check happens once, when the window is made, rather than at each access.
//!
//! What this cannot do is choose a caching attribute. The page tables this
//! kernel builds carry no cache-control bits at all, so a device region is
//! reached through whatever attribute the firmware's memory type ranges give
//! it. On a PC those mark the region below the top of memory that PCI decodes
//! into as uncacheable, and an uncacheable range wins over a cacheable page
//! table entry, so the accesses reach the device. That is a property of the
//! platform rather than of anything decided here, and it is the reason every
//! access below is volatile: the compiler must not merge, reorder or drop a
//! read or write whose whole purpose is its effect on a device.

use super::paging::identity_map_limit;

/// A checked view of one device region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct device_window {
    base: u64,
    length: u32,
}

/// Whether every byte of a region can be reached without building a mapping.
///
/// An empty region is refused: there is nothing to reach. The end is compared
/// against the limit as the first byte past the region, so a region ending
/// exactly at the limit is admitted and one extending past it is not.
pub(super) fn reachable(base: u64, length: u32) -> bool {
    if length == 0 {
        return false;
    }
    match base.checked_add(length as u64) {
        Some(end) => end <= identity_map_limit,
        None => false,
    }
}

/// The address of one access, or `None` when it would leave the region or
/// straddle a boundary.
///
/// A device register is read and written whole. An access that is not aligned
/// to its own width is split by the processor into more than one bus
/// operation, which a device is entitled to treat as two accesses to different
/// registers, so it is refused rather than performed.
pub(super) fn address_of(base: u64, length: u32, offset: u32, width: u32) -> Option<u64> {
    debug_assert!(width.is_power_of_two() && width <= 8);
    let end = offset.checked_add(width)?;
    if end > length {
        return None;
    }
    let address = base.checked_add(offset as u64)?;
    if address % width as u64 != 0 {
        return None;
    }
    Some(address)
}

impl device_window {
    /// Admit a region, or refuse one that cannot be reached.
    pub(super) fn new(base: u64, length: u32) -> Option<Self> {
        reachable(base, length).then_some(Self { base, length })
    }

    pub(super) fn base(&self) -> u64 {
        self.base
    }

    pub(super) fn length(&self) -> u32 {
        self.length
    }

    fn at(&self, offset: u32, width: u32) -> Option<u64> {
        address_of(self.base, self.length, offset, width)
    }
}

impl device_window {
    pub(super) fn read8(&self, offset: u32) -> Option<u8> {
        let address = self.at(offset, 1)?;
        // SAFETY: the window admitted only identity-mapped bytes, so this
        // address is mapped, and the access is within the region and aligned
        // to its width. The read is volatile because its value comes from a
        // device and may differ between two reads of the same address.
        Some(unsafe { core::ptr::read_volatile(address as *const u8) })
    }

    pub(super) fn read16(&self, offset: u32) -> Option<u16> {
        let address = self.at(offset, 2)?;
        // SAFETY: as read8.
        Some(unsafe { core::ptr::read_volatile(address as *const u16) })
    }

    pub(super) fn write16(&self, offset: u32, value: u16) -> bool {
        match self.at(offset, 2) {
            // SAFETY: as write8.
            Some(address) => {
                unsafe { core::ptr::write_volatile(address as *mut u16, value) };
                true
            }
            None => false,
        }
    }

    pub(super) fn read32(&self, offset: u32) -> Option<u32> {
        let address = self.at(offset, 4)?;
        // SAFETY: as read8.
        Some(unsafe { core::ptr::read_volatile(address as *const u32) })
    }

    pub(super) fn write8(&self, offset: u32, value: u8) -> bool {
        match self.at(offset, 1) {
            // SAFETY: as read8. The write is volatile because its effect is on
            // a device and must not be merged with another or dropped.
            Some(address) => {
                unsafe { core::ptr::write_volatile(address as *mut u8, value) };
                true
            }
            None => false,
        }
    }

    pub(super) fn write32(&self, offset: u32, value: u32) -> bool {
        match self.at(offset, 4) {
            // SAFETY: as write8.
            Some(address) => {
                unsafe { core::ptr::write_volatile(address as *mut u32, value) };
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
impl device_window {
    /// A window over host memory, so the accessors and anything built on them
    /// can be exercised without a device. The reachability check is for
    /// addresses the boot loader mapped, which host memory is not, so this
    /// bypasses it deliberately and is the only thing that may.
    pub(super) fn over(buffer: &mut [u32], bytes: u32) -> Self {
        assert!(bytes as usize <= buffer.len() * 4);
        Self {
            base: buffer.as_mut_ptr() as u64,
            length: bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_over_host_memory_reads_back_what_was_written() {
        let mut backing = [0u32; 8];
        let window = device_window::over(&mut backing, 32);
        assert!(window.write32(0, 0xdead_beef));
        assert!(window.write8(20, 0x0f));
        assert!(window.write16(22, 0x1234));
        assert_eq!(window.read16(22), Some(0x1234));
        // A sixteen-bit access at an odd address straddles, so it is refused.
        assert!(!window.write16(21, 1));
        assert_eq!(window.read16(21), None);
        assert_eq!(window.read32(0), Some(0xdead_beef));
        assert_eq!(window.read8(20), Some(0x0f));
        // And the bounds still hold over host memory.
        assert!(!window.write32(32, 1));
        assert_eq!(window.read32(32), None);
        assert_eq!(window.read8(32), None);
    }

    #[test]
    fn a_region_inside_the_identity_map_is_reachable() {
        // Where QEMU puts a virtio network function's registers.
        assert!(reachable(0xfe00_0000, 0x1000));
        assert!(device_window::new(0xfe00_0000, 0x1000).is_some());
    }

    #[test]
    fn a_region_the_boot_loader_did_not_map_is_refused() {
        // A 64-bit register can name an address above the identity map, and
        // forming a pointer to one would fault or, worse, not.
        assert!(!reachable(identity_map_limit, 0x1000));
        assert!(!reachable(identity_map_limit - 0x800, 0x1000));
        assert!(!reachable(0x1_0000_0000, 0x1000));
        assert!(device_window::new(0x1_0000_0000, 0x1000).is_none());
        // One ending exactly at the limit is the largest that still fits.
        assert!(reachable(identity_map_limit - 0x1000, 0x1000));
    }

    #[test]
    fn an_empty_region_and_one_that_wraps_are_refused() {
        assert!(!reachable(0xfe00_0000, 0));
        assert!(!reachable(u64::MAX, 0x1000));
    }

    #[test]
    fn an_access_is_bounded_by_the_region_it_belongs_to() {
        let base = 0xfe00_0000;
        assert_eq!(address_of(base, 0x1000, 0, 4), Some(base));
        assert_eq!(address_of(base, 0x1000, 0xffc, 4), Some(base + 0xffc));
        // One byte past the end, and one that starts inside but ends outside.
        assert_eq!(address_of(base, 0x1000, 0x1000, 1), None);
        assert_eq!(address_of(base, 0x1000, 0xffd, 4), None);
        assert_eq!(address_of(base, 0x1000, u32::MAX, 4), None);
    }

    #[test]
    fn an_access_that_would_straddle_a_boundary_is_refused() {
        // A four-byte read at an odd offset is two bus operations, which a
        // device may treat as two accesses to different registers.
        let base = 0xfe00_0000;
        assert_eq!(address_of(base, 0x1000, 1, 4), None);
        assert_eq!(address_of(base, 0x1000, 2, 4), None);
        assert_eq!(address_of(base, 0x1000, 3, 4), None);
        assert_eq!(address_of(base, 0x1000, 4, 4), Some(base + 4));
        // A single byte has no alignment to violate.
        for offset in 0..4 {
            assert_eq!(
                address_of(base, 0x1000, offset, 1),
                Some(base + offset as u64)
            );
        }
    }

    #[test]
    fn alignment_is_measured_from_the_address_not_the_offset() {
        // On a region whose own base is unaligned, offset zero is already a
        // misaligned address, and it is the address the processor splits.
        assert_eq!(address_of(0xfe00_0002, 0x1000, 0, 4), None);
        assert_eq!(address_of(0xfe00_0002, 0x1000, 4, 4), None);
        // The converse: an offset that looks misaligned lands on an aligned
        // address, and is allowed. Checking the offset instead of the address
        // would get both of these the wrong way round.
        assert_eq!(address_of(0xfe00_0002, 0x1000, 2, 4), Some(0xfe00_0004));
        assert_eq!(address_of(0xfe00_0002, 0x1000, 6, 4), Some(0xfe00_0008));
    }

    #[test]
    fn a_window_reports_what_it_admitted() {
        let window = device_window::new(0xfe00_3000, 0x1000).expect("a window");
        assert_eq!(window.base(), 0xfe00_3000);
        assert_eq!(window.length(), 0x1000);
    }
}
