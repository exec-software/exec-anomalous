//! Device MMIO mapping support.
//!
//! Maps physical device MMIO regions into a dedicated supervisor-only
//! virtual-address window and programs the PAT MSR at boot so that
//! `cache_policy` values in `page_permissions` translate to real hardware
//! cache attributes (write-back, write-combining, write-protected, uncached).
//!
//! The device window occupies the highest 512 GiB of the canonical high half,
//! backed by PML4 entry 511 (virtual base `0xFFFF_8000_0000_0000`).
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
use super::paging::{cache_policy, entries_per_table, page_permissions, page_size, present};
use crate::memory::physical::physical_range;

/// Physical base of the highest 512 GiB PML4 slot (entry 511).
///
/// PML4 entry 511 maps the top 512 GiB of the canonical high half
/// (virtual `0xffff_ff80_0000_0000` … `0xffff_ffff_ffff_ffff`).
const device_window_base: u64 = 0xffff_ff80_0000_0000;

/// PML4 entry used for device MMIO windows.
const device_pml4_index: usize = 511;

/// IA32_PAT MSR (0x274).
const pat_msr: u32 = 0x274;

/// PAT entry indices selected via PWT/PCD (bit 12 / PAT bit clear).
///
/// The kernel leaves the per-entry PAT bit (bit 12) clear on all leaf
/// entries, so cache policy is encoded entirely in PWT (bit 3) and PCD
/// (bit 4). The PAT MSR is programmed so that:
///
/// * PWT=0, PCD=0 → entry 0 → write-back (WB)
/// * PWT=0, PCD=1 → entry 1 → write-combining (WC)
/// * PWT=1, PCD=0 → entry 2 → write-protected (WP) — not used for MMIO
/// * PWT=1, PCD=1 → entry 3 → uncached (UC)
const pat_write_back: u64 = 0x0000_0000_0000_0000; // WB
const pat_write_combining: u64 = 0x0001_0000_0000_0000; // WC
const pat_write_protected: u64 = 0x0002_0000_0000_0000; // WP
const pat_uncached: u64 = 0x0003_0000_0000_0000; // UC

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
    if permissions.user {
        return Err(device_error::invalid_extent);
    }
    if permissions.executable {
        return Err(device_error::invalid_extent);
    }

    let page_count = length.div_ceil(page_size) as usize;

    // Translate permissions into leaf flags, including PWT/PCD.
    // MMIO is always no-execute regardless of the caller's request.
    let mut leaf_perms = permissions;
    leaf_perms.executable = false;
    let leaf_flags = paging::leaf_flags(leaf_perms).ok_or(device_error::invalid_extent)?;
    let _ = leaf_flags; // Validate; actual flags computed by caller.

    // Compute the virtual window offset.
    let virtual_offset = compute_virtual_offset(physical_base)?;
    let virtual_base = device_window_base
        .checked_add(virtual_offset)
        .ok_or(device_error::out_of_window)?;

    Ok((page_count, virtual_base))
}

// ---------------------------------------------------------------------------
// Platform-specific: map_device, unmap_device, initialize_pat
// ---------------------------------------------------------------------------
//
// These functions require the kernel's frame allocator and MSR primitives,
// which are only available under the `platform_probe` feature (or when tests
// select a full build profile that initializes the allocator).

#[cfg(feature = "platform_probe")]
mod platform {
    use super::*;
    use crate::memory::physical::{frame_allocator, frame_purpose};

    /// Program the IA32_PAT MSR with fixed, architectural entries.
    ///
    /// Each 8-bit PAT entry is replicated across the 64-bit MSR (8 entries × 8 bits).
    /// The encoding matches the `leaf_flags` translation in `paging.rs`:
    ///
    /// | cache_policy       | PWT | PCD | PAT entry |
    /// |--------------------|-----|-----|-----------|
    /// | write_back         |  0  |  0  | 0 (WB)    |
    /// | write_combining    |  0  |  1  | 1 (WC)    |
    /// | write_protected    |  1  |  0  | 2 (WP)    |
    /// | uncached           |  1  |  1  | 3 (UC)    |
    ///
    /// The PAT bit (bit 12 of each leaf entry) is always clear, so the hardware
    /// selects the entry by PWT/PCD alone — exactly what `leaf_flags` emits.
    ///
    /// Must be called once during early boot, before any device mapping is
    /// installed. Returns `true` if PAT was enabled (NXE-capable CPU).
    pub(crate) fn initialize_pat() -> bool {
        let pat = super::pat_write_back
            | (super::pat_write_combining << 8)
            | (super::pat_write_protected << 16)
            | (super::pat_uncached << 24)
            | (0x0007_0000_0000_0000) // reserved entries 4-7: UC
            | (0x0007_0000_0000)
            | (0x0007_0000)
            | (0x0007);
        // SAFETY: Called once at boot on the BSP with interrupts masked.
        // IA32_PAT is architectural on this CPU (NXE support was verified earlier).
        unsafe {
            paging::write_msr(super::pat_msr, pat);
        }
        // PAT is always enabled on the CPU that reported CPUID Nx. There is no
        // separate enable bit; writing the MSR activates it immediately.
        true
    }

    /// A mapped device MMIO region: the virtual address through which the region
    /// can be accessed and the span of pages mapped.
    #[derive(Debug, Clone, Copy)]
    pub(crate) struct device_region {
        /// Start of the mapped virtual window.
        base: u64,
        /// Number of 4 KiB pages mapped.
        page_count: usize,
    }

    impl device_region {
        /// The virtual address at which the device region is mapped.
        #[must_use]
        pub(crate) const fn base(self) -> u64 {
            self.base
        }

        /// The number of bytes mapped.
        #[must_use]
        pub(crate) const fn length(self) -> usize {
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
        pub(crate) const fn as_ptr(self) -> *mut u8 {
            self.base as *mut u8
        }
    }

    /// Map a physical device MMIO region into the device mapping window.
    ///
    /// The region is mapped supervisor-only (never user-accessible) with no
    /// execute (MMIO must not be fetched as instructions). The caller selects
    /// the cache policy via `page_permissions.cache`; the PAT entries programmed
    /// by `initialize_pat` translate this into the correct PWT/PCD attributes.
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
    pub(crate) fn map_device(
        physical_base: u64,
        length: u64,
        permissions: page_permissions,
    ) -> Result<device_region, device_error> {
        let (page_count, virtual_base) =
            super::validate_device_request(physical_base, length, permissions)?;

        // Translate permissions into leaf flags, including PWT/PCD.
        // MMIO is always no-execute regardless of the caller's request.
        let mut leaf_perms = permissions;
        leaf_perms.executable = false;
        let leaf_flags = paging::leaf_flags(leaf_perms).ok_or(device_error::invalid_extent)?;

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
    /// Does not flush the TLB entry for the unmapped range; the caller should
    /// issue an INVLPG or reload CR3.
    ///
    /// # Safety
    ///
    /// The caller must ensure no concurrent access to the unmapped region occurs
    /// after this function returns.
    pub(crate) unsafe fn unmap_device(region: device_region) -> Result<(), device_error> {
        let physical_base = region.base.wrapping_sub(super::device_window_base);
        let page_count = region.page_count;

        let result = crate::memory::with_frame_allocator(|allocator| {
            remove_device_mapping(allocator, physical_base, page_count)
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

        for page in 0..page_count {
            let vaddr = virtual_base + page as u64 * page_size;
            let paddr = physical_base + page as u64 * page_size;

            let pml4_entry = super::device_pml4_index;
            let pdpt_entry = paging::indexes(vaddr).directory_pointer;
            let pd_entry = paging::indexes(vaddr).directory;
            let pt_entry = paging::indexes(vaddr).table;

            // Walk from PML4 to PDPT.
            let pdpt_phys = get_or_create_table(allocator, pml4, pml4_entry, paging::present)?;
            let pdpt = map_physical_to_identity(pdpt_phys)?;

            // Walk from PDPT to PD.
            let pd_phys = get_or_create_table(allocator, pdpt, pdpt_entry, paging::present)?;
            let pd = map_physical_to_identity(pd_phys)?;

            // Walk from PD to PT.
            let pt_phys = get_or_create_table(allocator, pd, pd_entry, paging::present)?;
            let pt = map_physical_to_identity(pt_phys)?;

            // Write the leaf entry with device physical address and cache flags.
            let leaf_entry = paddr | leaf_flags;
            unsafe {
                write_table_entry(pt, pt_entry, leaf_entry)?;
            }
        }

        // Flush TLB for the mapped range. A full CR3 reload is simplest and
        // correct; the caller will likely reload maps anyway.
        // SAFETY: Reloading CR3 with the same root flushes non-global entries.
        unsafe {
            paging::write_cr3(cr3);
        }

        Ok(())
    }

    /// Remove leaf entries for a device region, leaving intermediate tables intact.
    fn remove_device_mapping(
        allocator: &mut frame_allocator<'_>,
        physical_base: u64,
        page_count: usize,
    ) -> Result<(), device_error> {
        let virtual_base = super::device_window_base + physical_base;

        for page in 0..page_count {
            let vaddr = virtual_base + page as u64 * page_size;

            let pml4_entry = super::device_pml4_index;
            let pdpt_entry = paging::indexes(vaddr).directory_pointer;
            let pd_entry = paging::indexes(vaddr).directory;
            let pt_entry = paging::indexes(vaddr).table;

            let cr3 = paging::read_cr3();
            let pml4 = map_physical_to_identity(cr3 & paging::page_address_mask)?;

            let _ = allocator; // Borrow checker: allocator is available for validation.
            if let Some(pdpt_phys) = get_table_entry(pml4, pml4_entry) {
                let pdpt = map_physical_to_identity(pdpt_phys & paging::page_address_mask)?;
                if let Some(pd_phys) = get_table_entry(pdpt, pdpt_entry) {
                    let pd = map_physical_to_identity(pd_phys & paging::page_address_mask)?;
                    if let Some(pt_phys) = get_table_entry(pd, pd_entry) {
                        let pt = map_physical_to_identity(pt_phys & paging::page_address_mask)?;
                        unsafe {
                            clear_table_entry(pt, pt_entry)?;
                        }
                    }
                }
            }
        }

        // Flush TLB entries.
        unsafe {
            paging::write_cr3(paging::read_cr3());
        }

        Ok(())
    }

    /// Get the physical address from a table entry if the present bit is set.
    fn get_table_entry(table: u64, entry_index: usize) -> Option<u64> {
        if entry_index >= entries_per_table {
            return None;
        }
        // SAFETY: The caller provides the identity-mapped physical address of a
        // valid page table frame. The entry index is range-checked above.
        let entry = unsafe { read_table_entry(table, entry_index) };
        if entry & present != 0 {
            Some(entry & paging::page_address_mask)
        } else {
            None
        }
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

    /// Clear (zero) an entry in an identity-mapped page table frame.
    ///
    /// # Safety
    ///
    /// Same safety contract as `write_table_entry`.
    unsafe fn clear_table_entry(table: u64, entry_index: usize) -> Result<(), device_error> {
        write_table_entry(table, entry_index, 0)
    }

    /// Get the physical address of the next-level table from a parent entry,
    /// or allocate a new one if the entry is not present.
    fn get_or_create_table(
        allocator: &mut frame_allocator<'_>,
        parent_table: u64,
        entry_index: usize,
        parent_flags: u64,
    ) -> Result<u64, device_error> {
        if entry_index >= entries_per_table {
            return Err(device_error::invalid_extent);
        }

        // Read the existing entry.
        let existing = unsafe { read_table_entry(parent_table, entry_index) };
        if existing & present != 0 {
            return Ok(existing & paging::page_address_mask);
        }

        // Allocate a new table frame.
        // SAFETY: The callback has exclusive writable access to the
        // allocator-supplied range and clears it.
        let lease = unsafe {
            allocator.allocate_with(1, 1, frame_purpose::page_table, |range| unsafe {
                clear_and_verify_frame(range)
            })
        }
        .map_err(|_| device_error::out_of_memory)?;

        let table_phys = lease.range().ok_or(device_error::out_of_memory)?.base;

        // Install the new table's physical address in the parent entry.
        let new_entry = table_phys | parent_flags;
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

#[cfg(feature = "platform_probe")]
pub(crate) use platform::{device_region, initialize_pat, map_device, unmap_device};

#[cfg(test)]
mod tests {
    use super::*;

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
