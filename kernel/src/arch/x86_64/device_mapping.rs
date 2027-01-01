//! Device MMIO mapping support.
//!
//! Maps physical device MMIO into a supervisor-only virtual window after
//! verifying the requested cache type against the inherited PAT. Reprogramming
//! the PAT would also change the memory type of live bootstrap mappings.
//!
//! The device window occupies the highest 512 GiB of the canonical high half,
//! backed by PML4 entry 511 (virtual base `0xffff_ff80_0000_0000`).
//! `map_device` / `unmap_device` install and remove leaf entries in this branch.
//!
//! `map_device` is intended for board bring-up and driver initialisation that
//! runs before or outside the per-process `address_space` leasing machinery.
//! It allocates intermediate page-table frames on demand from the global frame
//! allocator and leaves them resident for the kernel lifetime; individual
//! `unmap_device` calls clear individual leaf entries but do not reclaim
//! intermediate table frames (device regions are mapped once at boot).
//!
//! See ADR 0396 for the architectural rationale.

#![cfg_attr(not(test), allow(dead_code))]

use super::paging;
use super::paging::{cache_policy, page_permissions, page_size, present};

/// Virtual base of the highest 512 GiB PML4 slot (entry 511).
///
/// PML4 entry 511 maps the top 512 GiB of the canonical high half
/// (virtual `0xffff_ff80_0000_0000` … `0xffff_ffff_ffff_ffff`).
const device_window_base: u64 = 0xffff_ff80_0000_0000;

/// PML4 entry used for device MMIO windows.
const device_pml4_index: usize = 511;

/// Error returned by device-mapping operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum device_error {
    /// The requested region is not page-aligned or has zero length.
    invalid_extent,
    /// The region overlaps an existing active device mapping.
    overlapping_mapping,
    /// The frame allocator could not satisfy a request for an intermediate
    /// page-table frame.
    out_of_memory,
    /// The virtual address is not within the device window.
    out_of_window,
    /// The inherited PAT cannot supply this device memory type.
    unsupported_cache_policy,
}

/// Compute the offset within the device window for a given physical address.
///
/// The device window identity-maps within its 512 GiB slot, so the offset
/// equals the physical address itself (must fit in 512 GiB).
fn compute_virtual_offset(physical_base: u64) -> Result<u64, device_error> {
    let window_size: u64 = 512u64 * 1024 * 1024 * 1024;
    if physical_base >= window_size {
        return Err(device_error::out_of_window);
    }
    Ok(physical_base)
}

/// Validate inputs for `map_device` / `unmap_device`.
///
/// Extracted so the validation logic is testable without the allocator or MSR
/// primitives (which are only available under platform features).
fn validate_device_request(
    physical_base: u64,
    length: u64,
    permissions: page_permissions,
) -> Result<(usize, u64), device_error> {
    if length == 0 || physical_base & (page_size - 1) != 0 {
        return Err(device_error::invalid_extent);
    }
    if permissions.user || permissions.executable {
        return Err(device_error::invalid_extent);
    }

    // Both the window and the physical base are page aligned, so checking
    // the last requested byte also covers the rounded final page.
    let last = physical_base
        .checked_add(length - 1)
        .ok_or(device_error::out_of_window)?;
    compute_virtual_offset(last)?;
    let page_count = length.div_ceil(page_size) as usize;

    // Compute the virtual window offset.
    let virtual_offset = compute_virtual_offset(physical_base)?;
    let virtual_base = device_window_base
        .checked_add(virtual_offset)
        .ok_or(device_error::out_of_window)?;

    Ok((page_count, virtual_base))
}

/// ADR 0396 permits UC for registers and WC for streaming surfaces.
/// Verify the actual leaf encoding, including the WB slot used by normal RAM.
/// A default x86 PAT has WT at slot 1, so WC is refused on that layout.
fn device_leaf_flags(permissions: page_permissions, pat: Option<u64>) -> Result<u64, device_error> {
    let flags = paging::leaf_flags(permissions).ok_or(device_error::invalid_extent)?;
    let expected = match permissions.cache {
        cache_policy::uncached => 0,
        cache_policy::write_combining => 1,
        _ => return Err(device_error::unsupported_cache_policy),
    };
    let pat = pat.ok_or(device_error::unsupported_cache_policy)?;
    let slot = (flags & (paging::page_level_cache_disable | paging::page_level_write_through)) >> 3;
    if pat & 0xff != 6 || (pat >> (8 * slot)) & 0xff != expected {
        return Err(device_error::unsupported_cache_policy);
    }
    Ok(flags)
}

/// Reserve the entire leaf range before publishing any device translation.
/// Empty intermediate tables can remain resident after a refused request.
fn preflight_leaves(
    virtual_base: u64,
    page_count: usize,
    mut inspect: impl FnMut(u64) -> Result<u64, device_error>,
) -> Result<(), device_error> {
    for page in 0..page_count {
        if inspect(virtual_base + page as u64 * page_size)? != 0 {
            return Err(device_error::overlapping_mapping);
        }
    }
    Ok(())
}

/// Descend only through a supervisor table installed in the device window.
/// A huge leaf would otherwise be mistaken for a page-table frame.
fn child_table(entry: u64) -> Result<u64, device_error> {
    let mask = present | paging::writable | paging::user_accessible | paging::huge_page;
    if entry & mask != (present | paging::writable) || paging::entry_address(entry) == 0 {
        return Err(device_error::overlapping_mapping);
    }
    Ok(paging::entry_address(entry))
}

#[cfg(feature = "platform_probe")]
mod platform {
    use super::paging::entries_per_table;
    use super::*;
    use crate::memory::physical::{frame_allocator, frame_purpose, physical_range};

    /// A mapped device MMIO region: the virtual address through which the region
    /// can be accessed and the span of pages mapped.
    #[derive(Debug)]
    pub(crate) struct device_region {
        /// Start of the mapped virtual window.
        base: u64,
        /// Number of 4 KiB pages mapped.
        page_count: usize,
    }

    impl device_region {
        /// The virtual address at which the device region is mapped.
        #[must_use]
        pub(crate) const fn base(&self) -> u64 {
            self.base
        }

        /// The number of bytes mapped.
        #[must_use]
        pub(crate) const fn length(&self) -> usize {
            self.page_count * page_size as usize
        }

        /// A pointer covering the mapped region.
        ///
        /// # Safety
        ///
        /// The caller must ensure accesses stay within `length()` bytes and respect
        /// the device's access-width requirements (MMIO regions may fault on
        /// misaligned or wrong-width accesses).
        #[must_use]
        pub(crate) const fn as_ptr(&self) -> *mut u8 {
            self.base as *mut u8
        }
    }

    /// Map a physical device MMIO region into the device mapping window.
    ///
    /// The region is mapped supervisor-only (never user-accessible) with no
    /// execute (MMIO must not be fetched as instructions). The caller selects
    /// the cache policy via `page_permissions.cache`. An unavailable PAT or
    /// incompatible inherited cache configuration fails before allocation.
    ///
    /// Intermediate PDPT, PD, and PT frames are allocated as needed and left
    /// resident. The caller is responsible for calling `unmap_device` to clear
    /// leaf entries before the device region is no longer accessed.
    ///
    /// # Parameters
    ///
    /// * `physical_base` – page-aligned physical address of the MMIO region.
    /// * `length` – byte length (rounded up to a page boundary; must be non-zero).
    /// * `permissions` – must be supervisor-only (`user == false`). The `cache`
    ///   field selects the PAT entry. `executable` must be `false` (MMIO is
    ///   never fetched).
    ///
    /// # Safety
    ///
    /// The caller guarantees that the physical range names valid device MMIO
    /// space and that no other kernel subsystem maps overlapping virtual space
    /// in the device window. The region must be page-aligned.
    pub(crate) unsafe fn map_device(
        physical_base: u64,
        length: u64,
        permissions: page_permissions,
    ) -> Result<device_region, device_error> {
        let (page_count, virtual_base) =
            super::validate_device_request(physical_base, length, permissions)?;

        let leaf_flags = device_leaf_flags(permissions, paging::read_pat())?;

        // Walk and install. We allocate intermediate tables on demand and use
        // an inline clearing callback (see ADR 0396 for the zero-on-allocate
        // invariant that `frame_allocator::allocate_with` requires).
        let result = crate::memory::with_frame_allocator(|allocator| {
            install_device_mapping(
                allocator,
                physical_base,
                virtual_base,
                page_count,
                leaf_flags,
            )
        });

        match result {
            Ok(Ok(())) => Ok(device_region {
                base: virtual_base,
                page_count,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(device_error::out_of_memory),
        }
    }

    /// Remove a device mapping previously created by `map_device`.
    ///
    /// Clears the leaf entries for the region but does not reclaim intermediate
    /// page-table frames (they may be shared with sibling device mappings).
    /// Reloads the boot processor's CR3 to flush non-global translations.
    ///
    /// # Safety
    ///
    /// The caller must supply the live mapping exactly once, under the same
    /// bootstrap root, and retire every user of the region before unmapping.
    pub(crate) unsafe fn unmap_device(region: device_region) -> Result<(), device_error> {
        let result = crate::memory::with_frame_allocator(|_| {
            remove_device_mapping(region.base, region.page_count)
        });

        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(device_error::out_of_memory),
        }
    }

    /// Walk the kernel CR3-based page table and install leaf entries for each
    /// page in the device region.
    ///
    /// Allocates PDPT → PD → PT frames as needed using the frame allocator.
    /// Each allocated frame is cleared via an inline clearing callback before
    /// being written into the parent table.
    fn install_device_mapping(
        allocator: &mut frame_allocator<'_>,
        physical_base: u64,
        virtual_base: u64,
        page_count: usize,
        leaf_flags: u64,
    ) -> Result<(), device_error> {
        let cr3 = paging::read_cr3();

        // PML4 is identity-mapped in the kernel's physical access window.
        let pml4_phys = cr3 & paging::page_address_mask;
        let pml4 = map_physical_to_identity(pml4_phys)?;

        // The BSP owns this window with interrupts masked and the frame
        // allocator borrowed. Allocate and validate the complete walk first,
        // so a collision or allocation failure leaves every leaf untouched.
        preflight_leaves(virtual_base, page_count, |vaddr| {
            let (pt, index) = leaf_slot(pml4, vaddr, Some(allocator))?;
            // SAFETY: The walk checked the identity-mapped table and slot.
            Ok(unsafe { read_table_entry(pt, index) })
        })?;
        for page in 0..page_count {
            let vaddr = virtual_base + page as u64 * page_size;
            let paddr = physical_base + page as u64 * page_size;
            let (pt, index) = leaf_slot(pml4, vaddr, None)?;
            // SAFETY: This BSP still exclusively owns the checked empty slot.
            unsafe { write_table_entry(pt, index, paddr | leaf_flags)? };
        }

        // SAFETY: Reloading the live root flushes non-global translations.
        unsafe { paging::write_cr3(cr3) };
        Ok(())
    }

    /// Remove leaf entries for a device region, leaving intermediate tables intact.
    fn remove_device_mapping(virtual_base: u64, page_count: usize) -> Result<(), device_error> {
        let cr3 = paging::read_cr3();
        let pml4 = map_physical_to_identity(cr3 & paging::page_address_mask)?;
        for page in 0..page_count {
            let vaddr = virtual_base + page as u64 * page_size;
            let (pt, index) = leaf_slot(pml4, vaddr, None)?;
            // SAFETY: The caller has retired all users of this live mapping.
            unsafe { write_table_entry(pt, index, 0)? };
        }

        // SAFETY: Reloading the live root flushes non-global translations.
        unsafe { paging::write_cr3(cr3) };
        Ok(())
    }

    /// Only the preflight pass may allocate an intermediate table.
    fn leaf_slot(
        mut table: u64,
        vaddr: u64,
        mut allocator: Option<&mut frame_allocator<'_>>,
    ) -> Result<(u64, usize), device_error> {
        let indexes = paging::indexes(vaddr);
        for index in [
            device_pml4_index,
            indexes.directory_pointer,
            indexes.directory,
        ] {
            // SAFETY: All three indices are nine bits. Each successive table
            // has been checked to lie inside the bootstrap identity window.
            let entry = unsafe { read_table_entry(table, index) };
            let child = if entry == 0 {
                let allocator = allocator
                    .as_deref_mut()
                    .ok_or(device_error::invalid_extent)?;
                allocate_table(allocator, table, index)?
            } else {
                child_table(entry)?
            };
            table = map_physical_to_identity(child)?;
        }
        Ok((table, indexes.table))
    }

    /// Read a 64-bit entry from an identity-mapped page table frame.
    ///
    /// # Safety
    ///
    /// `table` must be the identity-mapped physical address of a valid 4 KiB
    /// page table frame, and `entry_index` must be within `entries_per_table`.
    unsafe fn read_table_entry(table: u64, entry_index: usize) -> u64 {
        let entry_addr = (table + entry_index as u64 * 8) as *const u64;
        // SAFETY: The caller guarantees `table` names a valid table frame and
        // `entry_index` is in range.
        unsafe { core::ptr::read_volatile(entry_addr) }
    }

    /// Write a 64-bit entry into an identity-mapped page table frame.
    ///
    /// # Safety
    ///
    /// `table` must be the identity-mapped physical address of a valid 4 KiB
    /// page table frame, and `entry_index` must be within `entries_per_table`.
    unsafe fn write_table_entry(
        table: u64,
        entry_index: usize,
        value: u64,
    ) -> Result<(), device_error> {
        if entry_index >= entries_per_table {
            return Err(device_error::invalid_extent);
        }
        let entry_addr = (table + entry_index as u64 * 8) as *mut u64;
        // SAFETY: The caller guarantees `table` names a valid table frame and
        // `entry_index` is in range.
        unsafe { core::ptr::write_volatile(entry_addr, value) };
        Ok(())
    }

    /// Install an empty, supervisor-only table under an unused parent entry.
    fn allocate_table(
        allocator: &mut frame_allocator<'_>,
        parent_table: u64,
        entry_index: usize,
    ) -> Result<u64, device_error> {
        // Allocate a new table frame.
        // SAFETY: The callback has exclusive writable access to the
        // allocator-supplied range and clears it.
        let lease = unsafe {
            allocator.allocate_with(1, 1, frame_purpose::page_table, |range| {
                clear_and_verify_frame(range)
            })
        }
        .map_err(|_| device_error::out_of_memory)?;

        let table_phys = lease.range().ok_or(device_error::out_of_memory)?.base;

        // Keep write permission on parent tables so the leaf can select
        // either read-only or writable access under CR0.WP.
        let new_entry = table_phys | present | paging::writable;
        // SAFETY: The caller checked the unused slot under exclusive access.
        unsafe {
            write_table_entry(parent_table, entry_index, new_entry)?;
        }

        Ok(table_phys)
    }

    /// Map a physical address through the kernel's identity-mapped physical
    /// access window so it can be dereferenced at CPL 0.
    ///
    /// The kernel identity-maps low memory (the first 4 GiB), so physical
    /// addresses below that limit are directly accessible. For addresses above
    /// the identity map limit, the caller should use the physical access window.
    ///
    /// This function assumes the kernel's boot-time identity map is still active
    /// (which it is — the kernel never tears down the low 4 GiB identity map).
    fn map_physical_to_identity(phys: u64) -> Result<u64, device_error> {
        if phys >= paging::identity_map_limit {
            return Err(device_error::out_of_memory);
        }
        Ok(phys)
    }

    /// Clear and verify callback for `frame_allocator::allocate_with`.
    ///
    /// Zeros every byte in `range` and then reads back to confirm the zeroing
    /// succeeded. Returns `true` only if every word reads back as zero.
    ///
    /// # Safety
    ///
    /// `range` must be an exclusive extent supplied synchronously by the
    /// allocator's `allocate_with` callback. No hardware, mapping, or hidden
    /// caller may access it for the duration of this operation.
    unsafe fn clear_and_verify_frame(range: physical_range) -> bool {
        let length = range.length;
        if length == 0 || length & (page_size - 1) != 0 {
            return false;
        }
        let Some(base) = usize::try_from(range.base).ok() else {
            return false;
        };
        let Some(len) = usize::try_from(length).ok() else {
            return false;
        };
        let word_count = len / core::mem::size_of::<u64>();
        let table = base as *mut u64;
        // SAFETY: The live allocator granted this whole-frame extent below the
        // identity-map limit exclusively to the caller. Every address is aligned.
        unsafe {
            for index in 0..word_count {
                core::ptr::write_volatile(table.add(index), 0);
            }
            core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
            for index in 0..word_count {
                if core::ptr::read_volatile(table.add(index)) != 0 {
                    return false;
                }
            }
        }
        true
    }
}

/// One synchronous read-only probe on the bootstrap processor. Only a
/// bounded dword reader is lent out. Retire its leaf even on parse failure.
///
/// # Safety
/// The caller must own the bootstrap selector with interrupts disabled,
/// verify the page belongs to the expected device and read only registers
/// that allow side-effect-free aligned dword accesses.
#[cfg(all(feature = "platform_probe", not(test)))]
pub(super) unsafe fn probe_page<T>(
    base: u64,
    inspect: impl FnOnce(&dyn Fn(u32) -> Option<u32>) -> T,
) -> Result<T, probe_error> {
    let permissions = page_permissions {
        user: false,
        writable: false,
        executable: false,
        cache: cache_policy::uncached,
    };
    // SAFETY: Caller has verified the device page and the register read
    // protocol. Only the boot processor runs and interrupts are masked.
    let region = unsafe { map_device(base, page_size, permissions) }
        .map_err(|_| probe_error::mapping_failed)?;
    let result = inspect(&|offset| {
        if offset & 3 != 0 || u64::from(offset) + 4 > page_size {
            return None;
        }
        // SAFETY: An aligned dword within the live UC page. The virtual
        // address never escapes, even if the inspector returns an error.
        let register = (region.base() + u64::from(offset)) as *const u32;
        Some(unsafe { core::ptr::read_volatile(register) })
    });
    // SAFETY: The reader has returned and the sole handle is consumed here.
    unsafe { platform::unmap_device(region) }.map_err(|_| probe_error::unmap_failed)?;
    Ok(result)
}

#[derive(Debug)]
#[cfg(all(feature = "platform_probe", not(test)))]
pub(super) enum probe_error {
    mapping_failed,
    unmap_failed,
}

#[cfg(all(feature = "dma_recovery_test", not(test)))]
pub(super) use platform::unmap_device;
#[cfg(feature = "platform_probe")]
pub(crate) use platform::{device_region, map_device};

#[cfg(test)]
mod tests {
    use super::*;

    const probe_permissions: page_permissions = page_permissions {
        user: false,
        writable: false,
        executable: false,
        cache: cache_policy::uncached,
    };
    const reset_pat: u64 = 0x0007_0406_0007_0406;

    #[cfg(feature = "platform_probe")]
    #[test]
    fn host_probe_declines_mmio_without_privileged_instructions() {
        assert_eq!(
            // SAFETY: Host builds have no PAT reader and cannot install a mapping.
            unsafe { map_device(0xfebd_6000, page_size, probe_permissions) }.unwrap_err(),
            device_error::unsupported_cache_policy
        );
    }

    #[test]
    fn inherited_pat_must_match_the_selected_slot_and_preserve_ram() {
        let flags = device_leaf_flags(probe_permissions, Some(reset_pat)).unwrap();
        assert_eq!(flags, present | paging::no_execute | 0x18);
        for pat in [None, Some(reset_pat | (6 << 24)), Some(reset_pat & !0xff)] {
            assert_eq!(
                device_leaf_flags(probe_permissions, pat),
                Err(device_error::unsupported_cache_policy)
            );
        }
    }

    #[test]
    fn a_streaming_surface_needs_an_explicit_write_combining_slot() {
        let permissions = page_permissions {
            writable: true,
            cache: cache_policy::write_combining,
            ..probe_permissions
        };
        assert_eq!(
            device_leaf_flags(permissions, Some(reset_pat)),
            Err(device_error::unsupported_cache_policy)
        );
        assert_eq!(
            device_leaf_flags(permissions, Some(0x0007_0106)),
            Ok(present | paging::writable | paging::no_execute | 0x08)
        );
        for cache in [cache_policy::write_back, cache_policy::write_protected] {
            assert_eq!(
                device_leaf_flags(
                    page_permissions {
                        cache,
                        ..permissions
                    },
                    Some(reset_pat)
                ),
                Err(device_error::unsupported_cache_policy)
            );
        }
    }

    #[test]
    fn the_last_page_fits_but_cannot_wrap_into_the_low_half() {
        let last_page = (1u64 << 39) - page_size;
        assert_eq!(
            validate_device_request(last_page, page_size, probe_permissions),
            Ok((1, u64::MAX - page_size + 1))
        );
        for length in [page_size + 1, u64::MAX] {
            assert_eq!(
                validate_device_request(last_page, length, probe_permissions),
                Err(device_error::out_of_window)
            );
        }
    }

    #[test]
    fn preflight_stops_at_a_later_occupied_or_inaccessible_leaf() {
        for (entry, error) in [
            (Ok(present), device_error::overlapping_mapping),
            (
                Ok(paging::ownership_marker),
                device_error::overlapping_mapping,
            ),
            (
                Err(device_error::out_of_memory),
                device_error::out_of_memory,
            ),
        ] {
            let mut visits = 0;
            assert_eq!(
                preflight_leaves(device_window_base, 3, |address| {
                    assert_eq!(address, device_window_base + visits * page_size);
                    visits += 1;
                    if visits == 1 { Ok(0) } else { entry }
                }),
                Err(error)
            );
            assert_eq!(visits, 2);
        }
        assert_eq!(preflight_leaves(device_window_base, 3, |_| Ok(0)), Ok(()));
    }

    #[test]
    fn a_huge_leaf_or_foreign_parent_is_never_a_child_table() {
        let table = 0x1000 | present | paging::writable;
        assert_eq!(child_table(table), Ok(0x1000));
        for invalid in [
            table | paging::huge_page,
            table | paging::user_accessible,
            table & !present,
            table & !paging::writable,
            present | paging::writable,
        ] {
            assert_eq!(child_table(invalid), Err(device_error::overlapping_mapping));
        }
    }

    #[test]
    fn device_window_base_is_high_canonical() {
        assert!(paging::is_canonical(device_window_base));
        assert_eq!(paging::indexes(device_window_base).pml4, device_pml4_index);
    }

    #[test]
    fn compute_virtual_offset_passes_through() {
        assert_eq!(compute_virtual_offset(0x10000000).unwrap(), 0x10000000);
        assert_eq!(compute_virtual_offset(0).unwrap(), 0);
    }

    #[test]
    fn compute_virtual_offset_rejects_above_window() {
        assert_eq!(
            compute_virtual_offset(512u64 * 1024 * 1024 * 1024),
            Err(device_error::out_of_window)
        );
    }

    #[test]
    fn validate_device_request_rejects_zero_length() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        assert_eq!(
            validate_device_request(0x10000000, 0, perms),
            Err(device_error::invalid_extent)
        );
    }

    #[test]
    fn validate_device_request_rejects_unaligned_physical() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        assert_eq!(
            validate_device_request(0x10000001, 4096, perms),
            Err(device_error::invalid_extent)
        );
    }

    #[test]
    fn validate_device_request_rejects_user_mappable() {
        let perms = page_permissions {
            user: true,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        assert_eq!(
            validate_device_request(0x10000000, 4096, perms),
            Err(device_error::invalid_extent)
        );
    }

    #[test]
    fn validate_device_request_rejects_executable() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: true,
            cache: cache_policy::uncached,
        };
        assert_eq!(
            validate_device_request(0x10000000, 4096, perms),
            Err(device_error::invalid_extent)
        );
    }

    #[test]
    fn validate_device_request_rejects_above_window() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        assert_eq!(
            validate_device_request(512u64 * 1024 * 1024 * 1024, 4096, perms),
            Err(device_error::out_of_window)
        );
    }

    #[test]
    fn validate_device_request_accepts_valid_request() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        let (page_count, virtual_base) = validate_device_request(0x10000000, 4096, perms).unwrap();
        assert_eq!(page_count, 1);
        assert_eq!(virtual_base, device_window_base + 0x10000000);
    }

    #[test]
    fn validate_device_request_rounds_length_up() {
        let perms = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        let (page_count, _) = validate_device_request(0x10000000, 4097, perms).unwrap();
        assert_eq!(page_count, 2);
    }
}
