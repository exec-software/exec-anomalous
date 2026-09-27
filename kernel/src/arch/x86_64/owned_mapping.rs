#![cfg_attr(not(test), allow(dead_code))]

//! Retained ownership for a staged, inactive user-only page-table tree.
//!
//! This module never activates its root or borrows supervisor entries. Its
//! root cannot run the kernel. Readiness means only that the owned user tree
//! matched its plan; it is not execution or privileged-access authority.

use super::mapping_plan::{mapping_plan, region_capacity, table_level};
use super::paging::{
    self, entries_per_table, ownership_marker, page_address_mask, page_size, present,
    user_accessible, writable,
};
use crate::memory::physical::{
    frame_allocator, frame_error, frame_lease, frame_purpose, physical_range,
};

/// Independently live privileged access used while the staged root is inactive.
///
/// # Safety
///
/// Implementations must report the actual current root, perform access through
/// a valid privileged mapping with suitable RAM permissions/cacheability, and
/// never switch roots or mutate unrelated storage. Successful clearing means
/// the entire extent was written and read back as zero. Failed writes/clears
/// may modify a prefix; failed reads cannot fabricate successful evidence.
/// Access backing this implementation must survive cleanup of the staged tree.
pub(super) unsafe trait mapping_memory {
    /// # Safety
    /// The caller exclusively owns the entire extent, or is executing the
    /// allocator's synchronous clearing callback. No live consumer may use it.
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool;

    /// # Safety
    /// The caller retains the table frame's live ownership; `index` is below
    /// 512, and the complete page is available through privileged access.
    unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64>;

    /// # Safety
    /// The caller exclusively owns this inactive table frame and bounds
    /// `index` below 512. No hardware walker or other caller may use the tree.
    unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool;

    fn active_root(&self) -> u64;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum mapping_error {
    frame(frame_error),
    not_empty,
    not_ready,
    invalid_plan,
    invalid_lease,
    binding_mismatch,
    active_root,
    write_failed,
    read_failed,
    entry_mismatch,
    clear_failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum stage {
    empty,
    building,
    ready,
    withdrawing,
}

struct retained_lease {
    lease: frame_lease,
    bound: bool,
}

/// Every acquired lease remains here until verified release succeeds.
///
/// There is deliberately no automatic `Drop` cleanup: physical clearing can
/// fail and its ownership must remain inspectable and retryable. The caller
/// must retain this owner after errors until cleanup succeeds. Table storage
/// uses one exact-sized contiguous lease; fragmentation may reject a build.
#[must_use = "retain the mapping owner until verified cleanup succeeds"]
pub(super) struct staged_mapping {
    plan: mapping_plan,
    tables: Option<retained_lease>,
    data: [Option<retained_lease>; region_capacity],
    stage: stage,
    tables_cleared: bool,
}

impl staged_mapping {
    pub(super) fn new(plan: mapping_plan) -> Self {
        Self {
            plan,
            tables: None,
            data: [const { None }; region_capacity],
            stage: stage::empty,
            tables_cleared: false,
        }
    }

    /// The retained root's physical address, including incomplete builds.
    /// This is inspection metadata, never permission to select this root.
    pub(super) fn root_address(&self) -> Option<u64> {
        self.tables.as_ref()?.lease.range().map(|range| range.base)
    }

    /// Physical geometry of the sorted plan region, not an access grant.
    pub(super) fn data_range(&self, region_index: usize) -> Option<physical_range> {
        self.data.get(region_index)?.as_ref()?.lease.range()
    }

    pub(super) fn is_ready(&self) -> bool {
        self.stage == stage::ready
    }

    pub(super) fn retained_leases(&self) -> usize {
        usize::from(self.tables.is_some()) + self.data.iter().filter(|slot| slot.is_some()).count()
    }

    /// Allocate and bind all ownership, populate, then independently read back.
    /// Every rejection retains acquired leases and requires explicit cleanup.
    ///
    /// # Safety
    ///
    /// The allocator must describe actual exclusive RAM that `memory` can
    /// access under its contract. No caller may activate this root or mutate
    /// the allocator, tables, or access mapping during the operation. Geometry
    /// alone, including a physical-window plan, does not establish this contract.
    pub(super) unsafe fn build(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), mapping_error> {
        if self.stage != stage::empty || self.retained_leases() != 0 {
            return Err(mapping_error::not_empty);
        }
        self.stage = stage::building;
        let count = self.plan.tables().len();
        if count == 0 || self.plan.tables()[0].level() != table_level::root {
            return Err(mapping_error::invalid_plan);
        }
        // SAFETY: The caller provides the allocator and privileged-access
        // contracts; callbacks run synchronously before any lease publication.
        let lease = unsafe {
            allocator.allocate_with(count, 1, frame_purpose::page_table, |range| {
                memory.clear_and_verify(range)
            })
        }
        .map_err(mapping_error::frame)?;
        self.tables = Some(retained_lease {
            lease,
            bound: false,
        });
        self.require_inactive(memory)?;
        let tables = self.tables.as_mut().ok_or(mapping_error::invalid_lease)?;
        checked_range(&tables.lease, frame_purpose::page_table, count)?;
        allocator
            .bind(&tables.lease)
            .map_err(mapping_error::frame)?;
        tables.bound = true;

        for (index, region) in self.plan.regions().enumerate() {
            let count = usize::try_from(region.extent().page_count())
                .map_err(|_| mapping_error::invalid_plan)?;
            let slot = self
                .data
                .get_mut(index)
                .ok_or(mapping_error::invalid_plan)?;
            // SAFETY: The same exclusive allocation and access contract covers
            // each complete data extent. Retain it before subsequent checks.
            let lease = unsafe {
                allocator.allocate_with(count, 1, frame_purpose::data, |range| {
                    memory.clear_and_verify(range)
                })
            }
            .map_err(mapping_error::frame)?;
            *slot = Some(retained_lease {
                lease,
                bound: false,
            });
            let owner = slot.as_mut().ok_or(mapping_error::invalid_lease)?;
            checked_range(&owner.lease, frame_purpose::data, count)?;
            allocator.bind(&owner.lease).map_err(mapping_error::frame)?;
            owner.bound = true;
        }
        self.require_inactive(memory)?;
        // Children precede parents. No partially built tree is published, and
        // failed writes may have changed storage, so cleanup uses only leases.
        for table_index in (0..self.plan.tables().len()).rev() {
            let table = self.table_address(table_index)?;
            for entry_index in 0..entries_per_table {
                let expected = self.expected_entry(table_index, entry_index)?;
                if expected != 0 {
                    // SAFETY: This inactive frame is within the retained table
                    // lease, and the loop bounds every entry index.
                    if !unsafe { memory.write_entry(table, entry_index, expected) } {
                        return Err(mapping_error::write_failed);
                    }
                }
            }
        }
        // SAFETY: All ownership and the inactive access contract remain live.
        unsafe { self.verify(allocator, memory) }?;
        self.stage = stage::ready;
        Ok(())
    }

    /// Recheck every entry and ownership binding. Failure withdraws readiness.
    ///
    /// # Safety
    /// The live physical-access and exclusion contracts of `build` still hold.
    pub(super) unsafe fn validate(
        &mut self,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), mapping_error> {
        if !self.is_ready() {
            return Err(mapping_error::not_ready);
        }
        self.stage = stage::building;
        // SAFETY: The caller preserves the same ownership/access contract.
        unsafe { self.verify(allocator, memory) }?;
        self.stage = stage::ready;
        Ok(())
    }

    /// Withdraw and release retained ownership, with retryable partial cleanup.
    ///
    /// Tables are cleared and verified before any data binding is withdrawn.
    /// A slot is removed only after allocator release succeeds. An interrupted
    /// cleanup cannot build or validate until all retained leases are released.
    ///
    /// # Safety
    /// The root has never been active or has been fully detached with no stale
    /// hardware/software consumer. The independent privileged access mapping
    /// remains live while every owned extent is cleared and reclaimed.
    pub(super) unsafe fn cleanup(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), mapping_error> {
        self.require_inactive(memory)?;
        self.check_bindings(allocator)?;
        self.stage = stage::withdrawing;
        if !self.tables_cleared {
            if let Some(tables) = self.tables.as_ref() {
                let range = tables.lease.range().ok_or(mapping_error::invalid_lease)?;
                // SAFETY: The entire inactive private arena is still owned;
                // access is independent and no data has been unbound yet.
                if !unsafe { memory.clear_and_verify(range) } {
                    return Err(mapping_error::clear_failed);
                }
            }
            self.tables_cleared = true;
        }
        for slot in &mut self.data {
            // SAFETY: All private tables are verified zero and cannot name any
            // data. The caller excludes other consumers of retained storage.
            unsafe { release_slot(slot, allocator, memory) }?;
        }
        // SAFETY: The root is inactive, its arena is detached and verified
        // zero, and its privileged access mapping has independent ownership.
        unsafe { release_slot(&mut self.tables, allocator, memory) }?;
        self.tables_cleared = false;
        self.stage = stage::empty;
        Ok(())
    }

    fn require_inactive(&self, memory: &impl mapping_memory) -> Result<(), mapping_error> {
        if self
            .root_address()
            .is_some_and(|root| paging::entry_address(memory.active_root()) == root)
        {
            return Err(mapping_error::active_root);
        }
        Ok(())
    }

    fn check_bindings(&self, allocator: &frame_allocator<'_>) -> Result<(), mapping_error> {
        for owner in self.tables.iter().chain(self.data.iter().flatten()) {
            let bound = allocator
                .is_bound(&owner.lease)
                .map_err(mapping_error::frame)?;
            if bound != owner.bound {
                return Err(mapping_error::binding_mismatch);
            }
        }
        Ok(())
    }

    unsafe fn verify(
        &self,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), mapping_error> {
        self.require_inactive(memory)?;
        self.check_bindings(allocator)?;
        let tables = self.tables.as_ref().ok_or(mapping_error::invalid_lease)?;
        checked_range(
            &tables.lease,
            frame_purpose::page_table,
            self.plan.tables().len(),
        )?;
        if !tables.bound || self.tables_cleared {
            return Err(mapping_error::binding_mismatch);
        }
        for (index, region) in self.plan.regions().enumerate() {
            let owner = self
                .data
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(mapping_error::invalid_lease)?;
            let count = usize::try_from(region.extent().page_count())
                .map_err(|_| mapping_error::invalid_plan)?;
            checked_range(&owner.lease, frame_purpose::data, count)?;
            if !owner.bound {
                return Err(mapping_error::binding_mismatch);
            }
        }
        if self.data.iter().flatten().count() != self.plan.regions().count() {
            return Err(mapping_error::invalid_lease);
        }
        for table_index in 0..self.plan.tables().len() {
            let table = self.table_address(table_index)?;
            for entry_index in 0..entries_per_table {
                let expected = self.expected_entry(table_index, entry_index)?;
                // SAFETY: Table ownership/extent/binding were checked above;
                // the loop bounds each entry. No hardware has used this tree.
                let actual = unsafe { memory.read_entry(table, entry_index) }
                    .ok_or(mapping_error::read_failed)?;
                // This root has never been active, so even A/D additions are
                // unexpected. A future activation owner must define its rules.
                if actual != expected {
                    return Err(mapping_error::entry_mismatch);
                }
            }
        }
        Ok(())
    }

    fn table_address(&self, index: usize) -> Result<u64, mapping_error> {
        if index >= self.plan.tables().len() {
            return Err(mapping_error::invalid_plan);
        }
        let tables = self.tables.as_ref().ok_or(mapping_error::invalid_lease)?;
        let range = checked_range(
            &tables.lease,
            frame_purpose::page_table,
            self.plan.tables().len(),
        )?;
        range
            .base
            .checked_add(
                (index as u64)
                    .checked_mul(page_size)
                    .ok_or(mapping_error::invalid_plan)?,
            )
            .ok_or(mapping_error::invalid_lease)
    }

    fn expected_entry(&self, table_index: usize, entry_index: usize) -> Result<u64, mapping_error> {
        let requirement = self
            .plan
            .tables()
            .get(table_index)
            .ok_or(mapping_error::invalid_plan)?;
        if entry_index >= entries_per_table {
            return Err(mapping_error::invalid_plan);
        }
        let child_level = match requirement.level() {
            table_level::root => Some(table_level::directory_pointer),
            table_level::directory_pointer => Some(table_level::directory),
            table_level::directory => Some(table_level::leaf),
            table_level::leaf => None,
        };
        if let Some(level) = child_level {
            let prefix = requirement
                .prefix()
                .checked_mul(entries_per_table as u64)
                .and_then(|prefix| prefix.checked_add(entry_index as u64))
                .ok_or(mapping_error::invalid_plan)?;
            let Some(child) = self
                .plan
                .tables()
                .iter()
                .position(|node| node.level() == level && node.prefix() == prefix)
            else {
                return Ok(0);
            };
            return Ok(self.table_address(child)?
                | present
                | writable
                | user_accessible
                | ownership_marker);
        }
        let address = requirement
            .prefix()
            .checked_mul(entries_per_table as u64 * page_size)
            .and_then(|base| base.checked_add(entry_index as u64 * page_size))
            .ok_or(mapping_error::invalid_plan)?;
        for (index, region) in self.plan.regions().enumerate() {
            let extent = region.extent();
            if address >= extent.start() && address < extent.end() {
                let range = self.data_range(index).ok_or(mapping_error::invalid_lease)?;
                let physical = range
                    .base
                    .checked_add(address - extent.start())
                    .ok_or(mapping_error::invalid_lease)?;
                let flags =
                    paging::leaf_flags(region.permissions()).ok_or(mapping_error::invalid_plan)?;
                return Ok(physical | flags | ownership_marker);
            }
        }
        Ok(0)
    }
}

fn checked_range(
    lease: &frame_lease,
    purpose: frame_purpose,
    count: usize,
) -> Result<physical_range, mapping_error> {
    let range = lease.range().ok_or(mapping_error::invalid_lease)?;
    let length = (count as u64)
        .checked_mul(page_size)
        .ok_or(mapping_error::invalid_lease)?;
    let end = range.end().ok_or(mapping_error::invalid_lease)?;
    if count == 0
        || lease.purpose() != purpose
        || lease.frame_count() != count
        || range.length != length
        || !range.base.is_multiple_of(page_size)
        || range.base & !page_address_mask != 0
        || (end - 1) & !(page_address_mask | (page_size - 1)) != 0
    {
        return Err(mapping_error::invalid_lease);
    }
    Ok(range)
}

unsafe fn release_slot(
    slot: &mut Option<retained_lease>,
    allocator: &mut frame_allocator<'_>,
    memory: &mut impl mapping_memory,
) -> Result<(), mapping_error> {
    let Some(owner) = slot.as_mut() else {
        return Ok(());
    };
    if owner.bound {
        allocator
            .unbind(&owner.lease)
            .map_err(mapping_error::frame)?;
        owner.bound = false;
    }
    // SAFETY: The caller detached all uses, retains the complete live lease,
    // and provides the backend's exclusive clear/readback contract.
    unsafe { allocator.release_with(&mut owner.lease, |range| memory.clear_and_verify(range)) }
        .map_err(mapping_error::frame)?;
    *slot = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::super::mapping_plan::{
        mapping_budget, mapping_request, reserved_request, table_frame_capacity,
    };
    use super::super::paging::{effective_permissions, page_permissions};
    use super::*;
    use crate::boot_omen::memory_region;
    use std::vec;
    use std::vec::Vec;

    const frame_count: usize = 64;
    const read_execute: page_permissions = page_permissions {
        user: true,
        writable: false,
        executable: true,
    };
    const read_write: page_permissions = page_permissions {
        user: true,
        writable: true,
        executable: false,
    };
    const read_only: page_permissions = page_permissions {
        user: true,
        writable: false,
        executable: false,
    };
    const distant_stack: u64 = 0x0000_4000_0000_0000;

    struct fake_memory {
        words: Vec<u64>,
        active: u64,
        clears: usize,
        reads: usize,
        writes: usize,
        fail_clear: Option<usize>,
        fail_read: Option<usize>,
        fail_write: Option<usize>,
    }

    impl fake_memory {
        fn new() -> Self {
            Self {
                words: vec![0xa5a5_a5a5_a5a5_a5a5; frame_count * entries_per_table],
                active: 0,
                clears: 0,
                reads: 0,
                writes: 0,
                fail_clear: None,
                fail_read: None,
                fail_write: None,
            }
        }

        fn bounds(&self, range: physical_range) -> Option<core::ops::Range<usize>> {
            if !range.base.is_multiple_of(8) || !range.length.is_multiple_of(8) {
                return None;
            }
            let start = usize::try_from(range.base / 8).ok()?;
            let end = usize::try_from(range.end()? / 8).ok()?;
            (start < end && end <= self.words.len()).then_some(start..end)
        }

        fn word(&self, table: u64, index: usize) -> Option<usize> {
            if !table.is_multiple_of(page_size) || index >= entries_per_table {
                return None;
            }
            let offset = usize::try_from(table / 8).ok()?.checked_add(index)?;
            (offset < self.words.len()).then_some(offset)
        }

        fn path(&self, root: u64, address: u64) -> Option<[u64; 4]> {
            let indexes = paging::indexes(address);
            let mut table = root;
            let mut path = [0; 4];
            for (depth, index) in [
                indexes.pml4,
                indexes.directory_pointer,
                indexes.directory,
                indexes.table,
            ]
            .into_iter()
            .enumerate()
            {
                let entry = self.words[self.word(table, index)?];
                if entry & present == 0 {
                    return None;
                }
                path[depth] = entry;
                table = paging::entry_address(entry);
            }
            Some(path)
        }

        fn reset_faults(&mut self) {
            self.fail_clear = None;
            self.fail_read = None;
            self.fail_write = None;
        }
    }

    // SAFETY: The isolated vector models exactly the allocator's physical RAM.
    // No host physical address is dereferenced; every access bounds the vector,
    // successful clearing checks all words, and the active root never changes.
    unsafe impl mapping_memory for fake_memory {
        unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
            self.clears += 1;
            let Some(bounds) = self.bounds(range) else {
                return false;
            };
            if self.fail_clear == Some(self.clears) {
                let middle = bounds.start + (bounds.end - bounds.start) / 2;
                self.words[bounds.start..middle].fill(0);
                return false;
            }
            self.words[bounds.clone()].fill(0);
            self.words[bounds].iter().all(|word| *word == 0)
        }

        unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64> {
            self.reads += 1;
            if self.fail_read == Some(self.reads) {
                return None;
            }
            Some(self.words[self.word(table, index)?])
        }

        unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool {
            self.writes += 1;
            let Some(offset) = self.word(table, index) else {
                return false;
            };
            self.words[offset] = value;
            self.fail_write != Some(self.writes)
        }

        fn active_root(&self) -> u64 {
            self.active
        }
    }

    fn allocator(ledger: &mut [u8]) -> frame_allocator<'_> {
        frame_allocator::initialize(
            ledger,
            &[memory_region {
                base: 0,
                length: frame_count as u64 * page_size,
                kind: 1,
                attributes: 1,
            }],
            &[physical_range::new(0, page_size)],
        )
        .unwrap()
    }

    fn plan() -> mapping_plan {
        mapping_plan::new(
            &[
                mapping_request {
                    virtual_address: distant_stack,
                    page_count: 2,
                    permissions: read_write,
                },
                mapping_request {
                    virtual_address: 0x400000,
                    page_count: 1,
                    permissions: read_execute,
                },
                mapping_request {
                    virtual_address: 0x1ff000,
                    page_count: 2,
                    permissions: read_write,
                },
                mapping_request {
                    virtual_address: 0x40003000,
                    page_count: 1,
                    permissions: read_only,
                },
            ],
            &[reserved_request {
                virtual_address: 0x40002000,
                page_count: 1,
            }],
            mapping_budget {
                data_pages: 6,
                table_frames: table_frame_capacity,
            },
        )
        .unwrap()
    }

    fn small_plan() -> mapping_plan {
        mapping_plan::new(
            &[mapping_request {
                virtual_address: 0x400000,
                page_count: 1,
                permissions: read_execute,
            }],
            &[],
            mapping_budget {
                data_pages: 1,
                table_frames: 4,
            },
        )
        .unwrap()
    }

    fn assert_retained(owner: &staged_mapping, allocator: &frame_allocator<'_>) {
        assert_eq!(
            owner.retained_leases(),
            allocator.accounting().active_leases
        );
        for retained in owner.tables.iter().chain(owner.data.iter().flatten()) {
            assert!(retained.lease.range().is_some());
            assert_eq!(allocator.is_bound(&retained.lease), Ok(retained.bound));
        }
    }

    fn finish(
        owner: &mut staged_mapping,
        allocator: &mut frame_allocator<'_>,
        memory: &mut fake_memory,
    ) {
        memory.reset_faults();
        // SAFETY: The isolated backing vector implements the exact allocator
        // extents and no consumer has activated or retained this staged tree.
        unsafe { owner.cleanup(allocator, memory) }.unwrap();
        assert_eq!(owner.retained_leases(), 0);
        assert_eq!(owner.root_address(), None);
        assert!(!owner.is_ready());
        assert_eq!(allocator.accounting().active_leases, 0);
        assert_eq!(allocator.accounting().bound_leases, 0);
        assert_eq!(allocator.accounting().free, frame_count - 1);
        assert_eq!(memory.active, 0);
    }

    #[test]
    fn multiple_branches_preserve_exact_leaf_permissions_and_absent_gaps() {
        let mut ledger = [0; frame_count / 4];
        let mut allocator = allocator(&mut ledger);
        let baseline = allocator.accounting();
        let mut memory = fake_memory::new();
        let mut owner = staged_mapping::new(plan());
        // SAFETY: Logical physical RAM is the isolated fake-memory vector.
        unsafe { owner.build(&mut allocator, &mut memory) }.unwrap();
        assert!(owner.is_ready());
        assert_eq!(owner.retained_leases(), 5);
        assert_retained(&owner, &allocator);
        let root = owner.root_address().unwrap();
        let table_range = owner.tables.as_ref().unwrap().lease.range().unwrap();
        let mut released_ranges = vec![table_range];
        for (region_index, region) in owner.plan.regions().enumerate() {
            let data = owner.data_range(region_index).unwrap();
            released_ranges.push(data);
            for page in 0..region.extent().page_count() {
                let address = region.extent().start() + page * page_size;
                let path = memory
                    .path(root, address)
                    .expect("independent complete walk");
                assert_eq!(paging::entry_address(path[3]), data.base + page * page_size);
                assert_eq!(
                    paging::effective_permissions_from_path(&path),
                    effective_permissions {
                        present: true,
                        user: true,
                        writable: region.permissions().writable,
                        executable: region.permissions().executable,
                    }
                );
            }
        }
        for gap in [
            0,
            0x1fe000,
            0x201000,
            0x401000,
            0x40002000,
            distant_stack - page_size,
            distant_stack + 2 * page_size,
            0xffff_9000_0000_0000,
        ] {
            assert!(memory.path(root, gap).is_none(), "gap {gap:x}");
        }
        // SAFETY: Ownership and the isolated inactive model remain unchanged.
        unsafe { owner.validate(&allocator, &mut memory) }.unwrap();
        finish(&mut owner, &mut allocator, &mut memory);
        assert_eq!(allocator.accounting(), baseline);
        for range in released_ranges {
            assert!(
                memory.words[memory.bounds(range).unwrap()]
                    .iter()
                    .all(|word| *word == 0)
            );
        }
        // Reusing the owner requires successful complete cleanup first.
        // SAFETY: All old resources were released; the same model remains live.
        unsafe { owner.build(&mut allocator, &mut memory) }.unwrap();
        finish(&mut owner, &mut allocator, &mut memory);
    }

    #[test]
    fn each_allocation_clear_failure_retains_every_preceding_owner() {
        for failure in 1..=5 {
            let mut ledger = [0; frame_count / 4];
            let mut allocator = allocator(&mut ledger);
            let mut memory = fake_memory::new();
            memory.fail_clear = Some(failure);
            let mut owner = staged_mapping::new(plan());
            // SAFETY: Injected partial clear never reports verified success.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::frame(frame_error::clearing_failed))
            );
            assert!(!owner.is_ready());
            assert_eq!(owner.retained_leases(), failure - 1);
            assert_retained(&owner, &allocator);
            let accounting = allocator.accounting();
            // SAFETY: This rejects before allocation; it cannot lose owners.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::not_empty)
            );
            assert_eq!(allocator.accounting(), accounting);
            finish(&mut owner, &mut allocator, &mut memory);
        }
    }

    #[test]
    fn allocation_exhaustion_at_each_resource_boundary_retains_partial_build() {
        let geometry = plan();
        let mut preceding_frames = geometry.tables().len();
        let mut capacities = vec![preceding_frames - 1];
        for region in geometry.regions() {
            capacities.push(preceding_frames);
            preceding_frames += region.extent().page_count() as usize;
        }
        for free_frames in capacities {
            let mut ledger = [0; frame_count / 4];
            let end = (free_frames as u64 + 1) * page_size;
            let mut allocator = frame_allocator::initialize(
                &mut ledger,
                &[memory_region {
                    base: page_size,
                    length: free_frames as u64 * page_size,
                    kind: 1,
                    attributes: 1,
                }],
                &[],
            )
            .unwrap();
            let baseline = allocator.accounting();
            let mut memory = fake_memory::new();
            let mut owner = staged_mapping::new(plan());
            // SAFETY: Only the represented modeled RAM is allocatable.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::frame(frame_error::out_of_memory))
            );
            assert!(!owner.is_ready());
            assert_retained(&owner, &allocator);
            for lease in owner.tables.iter().chain(owner.data.iter().flatten()) {
                assert!(lease.lease.range().unwrap().end().unwrap() <= end);
            }
            // SAFETY: The failed build was never active or published.
            unsafe { owner.cleanup(&mut allocator, &mut memory) }.unwrap();
            assert_eq!(allocator.accounting(), baseline);
            assert_eq!(owner.retained_leases(), 0);
        }
    }

    #[test]
    fn every_population_write_failure_remains_owned_and_retryable() {
        let mut ledger = [0; frame_count / 4];
        let mut allocator = allocator(&mut ledger);
        let mut memory = fake_memory::new();
        let mut owner = staged_mapping::new(plan());
        // SAFETY: The isolated vector models exclusive physical RAM.
        unsafe { owner.build(&mut allocator, &mut memory) }.unwrap();
        let writes = memory.writes;
        finish(&mut owner, &mut allocator, &mut memory);
        for failure in 1..=writes {
            memory.writes = 0;
            memory.fail_write = Some(failure);
            // SAFETY: Injected failure writes the entry then reports failure,
            // testing that unknown partial population retains all ownership.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::write_failed)
            );
            assert!(!owner.is_ready());
            assert_eq!(owner.retained_leases(), 5);
            assert_retained(&owner, &allocator);
            finish(&mut owner, &mut allocator, &mut memory);
        }
    }

    #[test]
    fn every_readback_position_is_fallible_without_losing_ownership() {
        let mut ledger = [0; frame_count / 4];
        let mut allocator = allocator(&mut ledger);
        let mut memory = fake_memory::new();
        let mut owner = staged_mapping::new(small_plan());
        for failure in 1..=4 * entries_per_table {
            memory.reads = 0;
            memory.fail_read = Some(failure);
            // SAFETY: This bounded model fails exactly one read of the four
            // private frames while retaining exclusive vector-backed storage.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::read_failed)
            );
            assert!(!owner.is_ready());
            assert_eq!(owner.retained_leases(), 2);
            assert_retained(&owner, &allocator);
            finish(&mut owner, &mut allocator, &mut memory);
        }
    }

    #[test]
    fn each_cleanup_clear_failure_keeps_remaining_leases_for_retry() {
        // One arena detachment, four data releases, and one table release.
        for failure in 1..=6 {
            let mut ledger = [0; frame_count / 4];
            let mut allocator = allocator(&mut ledger);
            let mut memory = fake_memory::new();
            let mut owner = staged_mapping::new(plan());
            // SAFETY: Exclusive vector-backed logical RAM; root stays inactive.
            unsafe { owner.build(&mut allocator, &mut memory) }.unwrap();
            memory.fail_clear = Some(memory.clears + failure);
            // SAFETY: The incomplete wipe reports failure and cannot free its
            // extent. Cleanup must preserve its handle even after unbinding.
            let error = unsafe { owner.cleanup(&mut allocator, &mut memory) }.unwrap_err();
            assert_eq!(
                error,
                if failure == 1 {
                    mapping_error::clear_failed
                } else {
                    mapping_error::frame(frame_error::clearing_failed)
                }
            );
            assert!(!owner.is_ready());
            assert_retained(&owner, &allocator);
            assert_eq!(
                owner.retained_leases(),
                if failure <= 2 { 5 } else { 7 - failure }
            );
            // SAFETY: Both operations reject the incomplete cleanup phase.
            assert_eq!(
                unsafe { owner.build(&mut allocator, &mut memory) },
                Err(mapping_error::not_empty)
            );
            // SAFETY: Readiness was withdrawn before clearing began.
            assert_eq!(
                unsafe { owner.validate(&allocator, &mut memory) },
                Err(mapping_error::not_ready)
            );
            finish(&mut owner, &mut allocator, &mut memory);
        }
    }

    #[test]
    fn foreign_allocator_and_active_root_preflight_do_not_mutate_storage() {
        let mut first_ledger = [0; frame_count / 4];
        let mut second_ledger = [0; frame_count / 4];
        let mut first = allocator(&mut first_ledger);
        let mut second = allocator(&mut second_ledger);
        let mut memory = fake_memory::new();
        let mut owner = staged_mapping::new(small_plan());
        // SAFETY: Only the first allocator's model is used to own this tree.
        unsafe { owner.build(&mut first, &mut memory) }.unwrap();
        let before = memory.words.clone();
        let accounting = first.accounting();
        // SAFETY: The foreign allocator must be rejected before physical access.
        assert_eq!(
            unsafe { owner.cleanup(&mut second, &mut memory) },
            Err(mapping_error::frame(frame_error::foreign_lease))
        );
        assert_eq!(memory.words, before);
        assert_eq!(first.accounting(), accounting);
        memory.active = owner.root_address().unwrap();
        // SAFETY: No real CPU selects this root; the model exercises rejection
        // before destructive access when the backend reports it as active.
        assert_eq!(
            unsafe { owner.cleanup(&mut first, &mut memory) },
            Err(mapping_error::active_root)
        );
        assert_eq!(memory.words, before);
        assert_eq!(first.accounting(), accounting);
        memory.active = 0;
        finish(&mut owner, &mut first, &mut memory);
    }

    #[test]
    fn unexpected_entries_wrong_targets_and_permission_changes_withdraw_readiness() {
        for probe in 0..5 {
            let mut ledger = [0; frame_count / 4];
            let mut allocator = allocator(&mut ledger);
            let mut memory = fake_memory::new();
            let mut owner = staged_mapping::new(small_plan());
            // SAFETY: The fake memory models exclusive inactive owned RAM.
            unsafe { owner.build(&mut allocator, &mut memory) }.unwrap();
            let root = owner.root_address().unwrap();
            let leaf = owner.table_address(3).unwrap();
            let (table, index, mask) = match probe {
                0 => (root, entries_per_table - 1, present),
                1 => (leaf, 0, writable),
                2 => (leaf, 0, page_size),
                3 => (leaf, 0, 1 << 5), // A/D is unexpected in an inactive tree.
                _ => (leaf, 1, present),
            };
            let offset = memory.word(table, index).unwrap();
            memory.words[offset] ^= mask;
            // SAFETY: Corrupt bytes remain within owned vector-backed frames.
            assert_eq!(
                unsafe { owner.validate(&allocator, &mut memory) },
                Err(mapping_error::entry_mismatch)
            );
            assert!(!owner.is_ready());
            assert_retained(&owner, &allocator);
            finish(&mut owner, &mut allocator, &mut memory);
        }
    }
}
