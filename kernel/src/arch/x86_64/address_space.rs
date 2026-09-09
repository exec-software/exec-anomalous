#![cfg_attr(not(test), allow(dead_code))]

use core::ptr;

use super::paging::{
    self, effective_permissions, entries_per_table, huge_page, no_execute, ownership_marker,
    page_address_mask, page_permissions, page_size, present, user_accessible, writable,
};
use crate::memory::physical::{
    frame_allocator, frame_error, frame_lease, frame_purpose, physical_range,
};

const private_table_frame_count: usize = 4;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum address_space_error {
    frame(frame_error),
    invalid_kernel_root,
    unsafe_kernel_branch,
    invalid_table_extent,
    invalid_virtual_address,
    kernel_branch_reserved,
    invalid_data_lease,
    write_execute,
    mapping_exists,
    mapping_missing,
    mapping_mismatch,
    corrupt_tables,
    active_root,
    activation_failed,
    rollback_failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct mapping_evidence {
    pub virtual_address: u64,
    pub physical_address: u64,
    pub permissions: effective_permissions,
}

#[derive(Clone, Copy)]
struct mapped_page {
    virtual_address: u64,
    physical_range: physical_range,
    permissions: page_permissions,
}

/// One allocator-backed x86-64 root with one deliberately bounded mapping.
///
/// The root borrows only the active kernel's PML4 entry zero. Its four-frame
/// table lease owns the root and the three tables beneath the managed mapping.
/// The mapped data lease stays with the caller but is marked bound in the
/// physical allocator until `unmap_owned` succeeds.
pub(super) struct address_space {
    table_lease: frame_lease,
    borrowed_kernel_entry: u64,
    mapping: Option<mapped_page>,
}

impl address_space {
    pub(super) fn create<F>(
        allocator: &mut frame_allocator<'_>,
        kernel_cr3: u64,
        mut clear_and_verify: F,
    ) -> Result<Self, address_space_error>
    where
        F: FnMut(physical_range) -> bool,
    {
        let kernel_root = paging::entry_address(kernel_cr3);
        if kernel_root == 0
            || kernel_root & (page_size - 1) != 0
            || kernel_root >= paging::identity_map_limit
            || paging::entry_address(paging::read_cr3()) != kernel_root
        {
            return Err(address_space_error::invalid_kernel_root);
        }
        // SAFETY: The active root is page aligned, below the identity limit,
        // and remains live while the new root borrows its first entry.
        let kernel_entry = unsafe { read_table_entry(kernel_root, 0) };
        let kernel_branch = paging::entry_address(kernel_entry);
        if kernel_entry & present == 0
            || kernel_entry & user_accessible != 0
            || kernel_entry & huge_page != 0
            || kernel_entry & no_execute != 0
            || kernel_entry & !(page_address_mask | 0x0fff) != 0
            || kernel_branch == 0
            || kernel_branch >= paging::identity_map_limit
        {
            return Err(address_space_error::unsafe_kernel_branch);
        }
        let borrowed_kernel_entry = kernel_entry & !ownership_marker;

        let mut table_lease = allocator
            .allocate_with(
                private_table_frame_count,
                1,
                frame_purpose::page_table,
                &mut clear_and_verify,
            )
            .map_err(address_space_error::frame)?;
        let Some(table_range) = table_lease.range() else {
            if allocator
                .release_with(&mut table_lease, &mut clear_and_verify)
                .is_err()
            {
                return Err(address_space_error::rollback_failed);
            }
            return Err(address_space_error::invalid_table_extent);
        };
        if table_range.length != private_table_frame_count as u64 * page_size
            || table_range.base & (page_size - 1) != 0
            || table_range
                .end()
                .is_none_or(|end| end > paging::identity_map_limit)
        {
            if allocator
                .release_with(&mut table_lease, &mut clear_and_verify)
                .is_err()
            {
                return Err(address_space_error::rollback_failed);
            }
            return Err(address_space_error::invalid_table_extent);
        }
        if let Err(error) = allocator.bind(&table_lease) {
            if allocator
                .release_with(&mut table_lease, &mut clear_and_verify)
                .is_err()
            {
                return Err(address_space_error::rollback_failed);
            }
            return Err(address_space_error::frame(error));
        }

        // SAFETY: The allocator returned four exclusive, cleared table frames.
        unsafe { write_table_entry(table_range.base, 0, borrowed_kernel_entry) };
        Ok(Self {
            table_lease,
            borrowed_kernel_entry,
            mapping: None,
        })
    }

    pub(super) fn root_address(&self) -> Result<u64, address_space_error> {
        self.table_address(0)
    }

    pub(super) fn map_owned(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        virtual_address: u64,
        data_lease: &frame_lease,
        permissions: page_permissions,
    ) -> Result<(), address_space_error> {
        if self.mapping.is_some() {
            return Err(address_space_error::mapping_exists);
        }
        validate_virtual_mapping(virtual_address, data_lease, permissions)?;
        let data_range = data_lease
            .range()
            .ok_or(address_space_error::invalid_data_lease)?;

        let indexes = paging::indexes(virtual_address);
        let root = self.table_address(0)?;
        let directory_pointer = self.table_address(1)?;
        let directory = self.table_address(2)?;
        let table = self.table_address(3)?;
        let parent_flags = branch_flags(permissions);
        let leaf_flags = paging::leaf_flags(permissions)
            .ok_or(address_space_error::write_execute)?
            | ownership_marker;
        if !allocator
            .is_bound(&self.table_lease)
            .map_err(address_space_error::frame)?
            || !self.empty_tables_are_valid()?
        {
            return Err(address_space_error::corrupt_tables);
        }
        allocator
            .bind(data_lease)
            .map_err(address_space_error::frame)?;

        // SAFETY: All four frames are exclusively table-owned, inactive, and
        // identity mapped. Validation rejected the borrowed PML4 branch.
        unsafe {
            write_table_entry(root, indexes.pml4, directory_pointer | parent_flags);
            write_table_entry(
                directory_pointer,
                indexes.directory_pointer,
                directory | parent_flags,
            );
            write_table_entry(directory, indexes.directory, table | parent_flags);
            write_table_entry(table, indexes.table, data_range.base | leaf_flags);
        }
        self.mapping = Some(mapped_page {
            virtual_address,
            physical_range: data_range,
            permissions,
        });
        Ok(())
    }

    pub(super) fn validate_mapping(&self) -> Result<mapping_evidence, address_space_error> {
        let mapping = self.mapping.ok_or(address_space_error::mapping_missing)?;
        let indexes = paging::indexes(mapping.virtual_address);
        let root = self.table_address(0)?;
        let directory_pointer = self.table_address(1)?;
        let directory = self.table_address(2)?;
        let table = self.table_address(3)?;
        let parent_flags = branch_flags(mapping.permissions);
        let leaf_flags = paging::leaf_flags(mapping.permissions)
            .ok_or(address_space_error::write_execute)?
            | ownership_marker;

        // SAFETY: The live table lease owns four identity-mapped frames.
        let path = unsafe {
            [
                read_table_entry(root, indexes.pml4),
                read_table_entry(directory_pointer, indexes.directory_pointer),
                read_table_entry(directory, indexes.directory),
                read_table_entry(table, indexes.table),
            ]
        };
        if !entry_matches(path[0], directory_pointer | parent_flags, accessed)
            || !entry_matches(path[1], directory | parent_flags, accessed)
            || !entry_matches(path[2], table | parent_flags, accessed)
            || !entry_matches(
                path[3],
                mapping.physical_range.base | leaf_flags,
                accessed | dirty,
            )
        {
            return Err(address_space_error::corrupt_tables);
        }
        // SAFETY: The root frame belongs to this address space.
        if !entry_matches(
            unsafe { read_table_entry(root, 0) },
            self.borrowed_kernel_entry,
            accessed,
        ) || !self.only_expected_entries_are_present(indexes)?
        {
            return Err(address_space_error::corrupt_tables);
        }
        let permissions = paging::effective_permissions_from_path(&path);
        let expected_permissions = effective_permissions {
            present: true,
            user: mapping.permissions.user,
            writable: mapping.permissions.writable,
            executable: mapping.permissions.executable,
        };
        if permissions != expected_permissions {
            return Err(address_space_error::corrupt_tables);
        }
        Ok(mapping_evidence {
            virtual_address: mapping.virtual_address,
            physical_address: mapping.physical_range.base,
            permissions,
        })
    }

    /// Activate this validated root on the bootstrap processor.
    ///
    /// # Safety
    ///
    /// The borrowed kernel branch must remain live, the caller must prevent
    /// concurrent access to CR3 and the address space, and teardown must select
    /// another root before unmapping or destroying this one.
    pub(super) unsafe fn activate(&self) -> Result<(), address_space_error> {
        if !paging::protections_are_enabled() {
            return Err(address_space_error::activation_failed);
        }
        self.validate_mapping()?;
        let root = self.root_address()?;
        // SAFETY: Validation proved the low executing branch and owned mapping.
        unsafe { paging::write_cr3(root) };
        if paging::entry_address(paging::read_cr3()) != root {
            return Err(address_space_error::activation_failed);
        }
        Ok(())
    }

    pub(super) fn unmap_owned(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        data_lease: &frame_lease,
    ) -> Result<(), address_space_error> {
        if self.is_active()? {
            return Err(address_space_error::active_root);
        }
        let mapping = self.mapping.ok_or(address_space_error::mapping_missing)?;
        if data_lease.range() != Some(mapping.physical_range)
            || data_lease.purpose() != frame_purpose::data
            || !allocator
                .is_bound(data_lease)
                .map_err(address_space_error::frame)?
        {
            return Err(address_space_error::mapping_mismatch);
        }
        self.validate_mapping()?;

        let indexes = paging::indexes(mapping.virtual_address);
        let root = self.table_address(0)?;
        let directory_pointer = self.table_address(1)?;
        let directory = self.table_address(2)?;
        let table = self.table_address(3)?;
        let parent_flags = branch_flags(mapping.permissions);
        let leaf_flags = paging::leaf_flags(mapping.permissions)
            .ok_or(address_space_error::write_execute)?
            | ownership_marker;
        // SAFETY: The root is inactive and all four tables are exclusively
        // owned. With no concurrency, clearing the path completes withdrawal.
        unsafe {
            write_table_entry(root, indexes.pml4, 0);
            write_table_entry(directory_pointer, indexes.directory_pointer, 0);
            write_table_entry(directory, indexes.directory, 0);
            write_table_entry(table, indexes.table, 0);
        }
        if let Err(error) = allocator.unbind(data_lease) {
            // SAFETY: No ownership changed when unbinding failed. Restore the
            // exact inactive path before returning the still-bound mapping.
            unsafe {
                write_table_entry(
                    table,
                    indexes.table,
                    mapping.physical_range.base | leaf_flags,
                );
                write_table_entry(directory, indexes.directory, table | parent_flags);
                write_table_entry(
                    directory_pointer,
                    indexes.directory_pointer,
                    directory | parent_flags,
                );
                write_table_entry(root, indexes.pml4, directory_pointer | parent_flags);
            }
            return Err(address_space_error::frame(error));
        }
        self.mapping = None;
        Ok(())
    }

    pub(super) fn destroy<F>(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        mut clear_and_verify: F,
    ) -> Result<(), address_space_error>
    where
        F: FnMut(physical_range) -> bool,
    {
        if self.is_active()? {
            return Err(address_space_error::active_root);
        }
        if self.mapping.is_some() {
            return Err(address_space_error::mapping_exists);
        }
        if !allocator
            .is_bound(&self.table_lease)
            .map_err(address_space_error::frame)?
            || !self.empty_tables_are_valid()?
        {
            return Err(address_space_error::corrupt_tables);
        }
        let tables = [
            self.table_address(0)?,
            self.table_address(1)?,
            self.table_address(2)?,
            self.table_address(3)?,
        ];
        // SAFETY: The root is inactive and its table lease is still live.
        unsafe { write_table_entry(tables[0], 0, 0) };
        if let Err(error) = allocator.unbind(&self.table_lease) {
            // SAFETY: Failed unbinding preserved the bound table lease.
            unsafe { write_table_entry(tables[0], 0, self.borrowed_kernel_entry) };
            return Err(address_space_error::frame(error));
        }
        if let Err(error) = allocator.release_with(&mut self.table_lease, &mut clear_and_verify) {
            if allocator.bind(&self.table_lease).is_err() {
                return Err(address_space_error::rollback_failed);
            }
            // SAFETY: Failed release preserved the exclusive live lease. Its
            // callback may have cleared any prefix, so reconstruct all frames.
            unsafe { initialize_empty_tables(tables, self.borrowed_kernel_entry) };
            if !self.empty_tables_are_valid()? {
                return Err(address_space_error::rollback_failed);
            }
            return Err(address_space_error::frame(error));
        }
        Ok(())
    }

    fn table_address(&self, offset: usize) -> Result<u64, address_space_error> {
        if offset >= private_table_frame_count
            || self.table_lease.purpose() != frame_purpose::page_table
        {
            return Err(address_space_error::invalid_table_extent);
        }
        let range = self
            .table_lease
            .range()
            .ok_or(address_space_error::invalid_table_extent)?;
        range
            .base
            .checked_add(offset as u64 * page_size)
            .filter(|address| *address < paging::identity_map_limit)
            .ok_or(address_space_error::invalid_table_extent)
    }

    fn is_active(&self) -> Result<bool, address_space_error> {
        Ok(paging::entry_address(paging::read_cr3()) == self.root_address()?)
    }

    fn empty_tables_are_valid(&self) -> Result<bool, address_space_error> {
        for offset in 0..private_table_frame_count {
            let table = self.table_address(offset)?;
            for index in 0..entries_per_table {
                let expected = if offset == 0 && index == 0 {
                    self.borrowed_kernel_entry
                } else {
                    0
                };
                // SAFETY: Every table is covered by the live table lease.
                let permitted_runtime_bits = if offset == 0 && index == 0 {
                    accessed
                } else {
                    0
                };
                if !entry_matches(
                    unsafe { read_table_entry(table, index) },
                    expected,
                    permitted_runtime_bits,
                ) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn only_expected_entries_are_present(
        &self,
        indexes: paging::page_indexes,
    ) -> Result<bool, address_space_error> {
        let tables = [
            (self.table_address(0)?, Some(0), indexes.pml4),
            (self.table_address(1)?, None, indexes.directory_pointer),
            (self.table_address(2)?, None, indexes.directory),
            (self.table_address(3)?, None, indexes.table),
        ];
        for (table, borrowed, owned) in tables {
            for index in 0..entries_per_table {
                if Some(index) == borrowed || index == owned {
                    continue;
                }
                // SAFETY: Every table is covered by the live table lease.
                if unsafe { read_table_entry(table, index) } != 0 {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

const fn branch_flags(permissions: page_permissions) -> u64 {
    let mut flags = present | writable | ownership_marker;
    if permissions.user {
        flags |= user_accessible;
    }
    flags
}

const fn entry_matches(actual: u64, expected: u64, permitted_runtime_bits: u64) -> bool {
    (actual ^ expected) & !permitted_runtime_bits == 0
}

fn validate_virtual_mapping(
    virtual_address: u64,
    lease: &frame_lease,
    permissions: page_permissions,
) -> Result<(), address_space_error> {
    if !paging::is_canonical(virtual_address) || virtual_address & (page_size - 1) != 0 {
        return Err(address_space_error::invalid_virtual_address);
    }
    if paging::indexes(virtual_address).pml4 == 0 {
        return Err(address_space_error::kernel_branch_reserved);
    }
    if permissions.writable && permissions.executable {
        return Err(address_space_error::write_execute);
    }
    let range = lease
        .range()
        .ok_or(address_space_error::invalid_data_lease)?;
    if lease.purpose() != frame_purpose::data
        || lease.frame_count() != 1
        || range.base & (page_size - 1) != 0
        || range.length != page_size
        || range
            .end()
            .is_none_or(|end| end > paging::identity_map_limit)
    {
        return Err(address_space_error::invalid_data_lease);
    }
    Ok(())
}

unsafe fn initialize_empty_tables(
    table_addresses: [u64; private_table_frame_count],
    borrowed_kernel_entry: u64,
) {
    for table in table_addresses {
        for index in 0..entries_per_table {
            // SAFETY: The caller exclusively owns all supplied table frames.
            unsafe { write_table_entry(table, index, 0) };
        }
    }
    // SAFETY: The first supplied frame is the exclusively owned root.
    unsafe { write_table_entry(table_addresses[0], 0, borrowed_kernel_entry) };
}

unsafe fn read_table_entry(table_address: u64, index: usize) -> u64 {
    debug_assert!(table_address & (page_size - 1) == 0);
    debug_assert!(index < entries_per_table);
    // SAFETY: The caller owns or borrows an identity-mapped page-table frame
    // and bounds the index to its 512 u64 entries.
    unsafe { ptr::read_volatile((table_address as *const u64).add(index)) }
}

unsafe fn write_table_entry(table_address: u64, index: usize, value: u64) {
    debug_assert!(table_address & (page_size - 1) == 0);
    debug_assert!(index < entries_per_table);
    debug_assert!(value & !(page_address_mask | no_execute | 0x0fff) == 0);
    // SAFETY: The caller exclusively owns an identity-mapped page-table frame
    // and bounds the index to its 512 u64 entries.
    unsafe { ptr::write_volatile((table_address as *mut u64).add(index), value) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_omen::memory_region;

    #[test]
    fn managed_mapping_validation_rejects_unsafe_shapes() {
        let mut ledger = [0; 4];
        let regions = [memory_region {
            base: 0,
            length: 16 * page_size,
            kind: 1,
            attributes: 1,
        }];
        let mut allocator = frame_allocator::initialize(&mut ledger, &regions, &[]).unwrap();
        let data = allocator
            .allocate_with(1, 1, frame_purpose::data, |_| true)
            .unwrap();
        let table = allocator
            .allocate_with(1, 1, frame_purpose::page_table, |_| true)
            .unwrap();
        let two_frames = allocator
            .allocate_with(2, 1, frame_purpose::data, |_| true)
            .unwrap();
        assert_eq!(
            validate_virtual_mapping(
                0x0000_5000_0000_0000,
                &data,
                page_permissions::supervisor_read_write,
            ),
            Ok(())
        );
        assert_eq!(
            validate_virtual_mapping(
                0x0000_5000_0000_0001,
                &data,
                page_permissions::supervisor_read_write,
            ),
            Err(address_space_error::invalid_virtual_address)
        );
        assert_eq!(
            validate_virtual_mapping(0x1000, &data, page_permissions::supervisor_read_write),
            Err(address_space_error::kernel_branch_reserved)
        );
        assert_eq!(
            validate_virtual_mapping(
                0x0000_5000_0000_0000,
                &data,
                page_permissions {
                    user: false,
                    writable: true,
                    executable: true,
                },
            ),
            Err(address_space_error::write_execute)
        );
        assert_eq!(
            validate_virtual_mapping(
                0x0000_5000_0000_0000,
                &table,
                page_permissions::supervisor_read_write,
            ),
            Err(address_space_error::invalid_data_lease)
        );
        assert_eq!(
            validate_virtual_mapping(
                0x0000_5000_0000_0000,
                &two_frames,
                page_permissions::supervisor_read_write,
            ),
            Err(address_space_error::invalid_data_lease)
        );
    }

    #[test]
    fn branch_flags_preserve_requested_user_restriction() {
        let supervisor = page_permissions::supervisor_read_write;
        assert_eq!(branch_flags(supervisor) & user_accessible, 0);

        let user = page_permissions {
            user: true,
            writable: false,
            executable: true,
        };
        let path = [
            branch_flags(user),
            branch_flags(user),
            branch_flags(user),
            paging::leaf_flags(user).unwrap() | ownership_marker,
        ];
        assert_eq!(
            paging::effective_permissions_from_path(&path),
            effective_permissions {
                present: true,
                user: true,
                writable: false,
                executable: true,
            }
        );

        let expected = 0x2000 | present | writable | ownership_marker;
        assert!(entry_matches(expected | accessed, expected, accessed));
        assert!(entry_matches(
            expected | accessed | dirty,
            expected,
            accessed | dirty
        ));
        assert!(!entry_matches(
            expected | user_accessible,
            expected,
            accessed
        ));
        assert!(!entry_matches(0x3000 | present, expected, accessed | dirty));
    }
}
