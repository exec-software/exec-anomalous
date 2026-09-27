#![cfg_attr(not(test), allow(dead_code))]

//! Temporary, feature-proof access to allocator-owned RAM through a high alias.
//! The aperture also spans holes and devices; its geometry grants no RAM access.
//! Threshold's borrowed tables remain reserved. Explicitly registered resident
//! roots may share the aperture while a separate session retains their owners.

use core::arch::asm;
use core::ptr;

use super::owned_mapping::mapping_memory;
use super::paging::{self, entries_per_table, huge_page, no_execute, page_size, present, writable};
use super::physical_window::planned_physical_window;
use crate::memory::physical::physical_range;

pub(super) const proof_window_base: u64 = 0xffff_9000_0000_0000;
const window_slot: usize = 288;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;
const bootstrap_table_count: u64 = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum access_error {
    invalid_state,
    unsupported_cpu_state,
    invalid_bootstrap_tree,
    changed_root,
}

/// Non-copyable installation owner. There is deliberately no fallible Drop.
#[must_use = "retain this owner until every dependent stage is cleaned and the alias is removed"]
pub(super) struct bootstrap_physical_access {
    root: u64,
    entry: u64,
    window: Option<planned_physical_window>,
    borrowers: [u64; 2],
}

impl bootstrap_physical_access {
    pub(super) const fn new() -> Self {
        Self {
            root: 0,
            entry: 0,
            window: None,
            borrowers: [0; 2],
        }
    }

    /// Install only into the unused proof slot of the exact Threshold hierarchy.
    ///
    /// # Safety
    /// The BSP exclusively owns bootstrap paging with interrupts disabled. The
    /// six reserved Threshold tables are identity-accessible RAM and remain live
    /// and unmodified throughout this owner's lifetime. No other CPU runs or can
    /// retain translations. The caller must retain this owner on every error.
    pub(super) unsafe fn install(&mut self) -> Result<(), access_error> {
        if self.window.is_some() {
            return Err(access_error::invalid_state);
        }
        if !supported_cpu_state() || !paging::protections_are_enabled() {
            return Err(access_error::unsupported_cpu_state);
        }
        let root = paging::read_cr3();
        // SAFETY: The caller supplies the exclusive, identity-accessible
        // Threshold hierarchy; the validator checks addresses before each read.
        if !validate_bootstrap_tree(root, |table, index| unsafe {
            Some(ptr::read_volatile((table as *const u64).add(index)))
        }) {
            return Err(access_error::invalid_bootstrap_tree);
        }
        let window = planned_physical_window::new(
            physical_range::new(0, paging::identity_map_limit),
            proof_window_base,
        )
        .map_err(|_| access_error::invalid_state)?;
        let entry = (root + page_size) | present | writable | no_execute;
        // Retain installation metadata before the first mutation. Failure below
        // cannot discard the only owner of an installed alias.
        self.root = root;
        self.entry = entry;
        self.window = Some(window);
        // SAFETY: The validated root has an empty proof slot. Its borrowed
        // children are unchanged, and only this new parent receives NX.
        unsafe {
            ptr::write_volatile((root as *mut u64).add(window_slot), entry);
            paging::write_cr3(root);
        }
        if !self.is_current() {
            return Err(access_error::changed_root);
        }
        Ok(())
    }

    /// # Safety
    /// All dependent staging owners must be fully cleaned; no raw pointer or
    /// callback may outlive removal. The install exclusivity contract still holds.
    pub(super) unsafe fn remove(&mut self) -> Result<(), access_error> {
        if !self.is_current() || paging::read_cr3() != self.root || self.borrowers != [0; 2] {
            return Err(access_error::changed_root);
        }
        // SAFETY: This owner is the sole writer of its exact installed slot.
        // PCID/global pages and concurrent processors are excluded.
        unsafe {
            ptr::write_volatile((self.root as *mut u64).add(window_slot), 0);
            paging::write_cr3(self.root);
        }
        // SAFETY: The original reserved root remains live after alias removal.
        if unsafe { ptr::read_volatile((self.root as *const u64).add(window_slot)) } != 0 {
            return Err(access_error::invalid_state);
        }
        self.window = None;
        Ok(())
    }

    pub(super) fn is_current(&self) -> bool {
        let current = paging::read_cr3();
        if self.window.is_none()
            || !self.accepts_root(current)
            || !supported_cpu_state()
            || !paging::protections_are_enabled()
        {
            return false;
        }
        // SAFETY: Installation and registration retain the identical alias in
        // every admitted root. Their unsafe contracts prohibit its mutation.
        // Physical table addresses need not have any low identity mapping.
        let actual = unsafe {
            ptr::read_volatile(((proof_window_base + current) as *const u64).add(window_slot))
        };
        actual & !accessed == self.entry
    }

    pub(super) const fn bootstrap_root(&self) -> u64 {
        self.root
    }

    pub(super) fn alias_entry(&self) -> Option<u64> {
        self.window.map(|_| self.entry)
    }

    pub(super) fn bootstrap_stack(&self) -> Option<physical_range> {
        self.window?;
        let base = self.root.checked_add(bootstrap_table_count * page_size)?;
        let end = base.checked_add(64 * 1024)?;
        (end <= 0x30000).then_some(physical_range::new(base, end - base))
    }

    pub(super) fn accepts_root(&self, root: u64) -> bool {
        root != 0 && (root == self.root || self.borrowers.contains(&root))
    }

    /// # Safety
    /// The caller retains exclusive ownership of a completely validated root
    /// and its resident mappings until unregistration. Its alias entry and
    /// borrowed subtree cannot change; only the caller may select this root.
    pub(super) unsafe fn register_root(&mut self, root: u64) -> Result<(), access_error> {
        if paging::read_cr3() != self.root
            || !self.is_current()
            || root == 0
            || !root.is_multiple_of(page_size)
            || root >= paging::identity_map_limit
            || self.accepts_root(root)
        {
            return Err(access_error::invalid_state);
        }
        let slot = self
            .borrowers
            .iter()
            .position(|value| *value == 0)
            .ok_or(access_error::invalid_state)?;
        // SAFETY: Registration's caller owns the root page, and the bootstrap
        // aperture is retained independently of the root under examination.
        if unsafe { self.read_word(root + window_slot as u64 * 8) }
            .is_none_or(|entry| entry & !accessed != self.entry)
        {
            return Err(access_error::invalid_state);
        }
        self.borrowers[slot] = root;
        Ok(())
    }

    /// # Safety
    /// Bootstrap CR3 has been restored and the caller prevents all subsequent
    /// selection or access through this root. No other CPU retains translations.
    pub(super) unsafe fn unregister_root(&mut self, root: u64) -> Result<(), access_error> {
        if paging::read_cr3() != self.root || !self.is_current() {
            return Err(access_error::changed_root);
        }
        let slot = self
            .borrowers
            .iter()
            .position(|value| *value == root && root != 0)
            .ok_or(access_error::invalid_state)?;
        self.borrowers[slot] = 0;
        Ok(())
    }

    fn address(&self, range: physical_range) -> Option<u64> {
        if !self.is_current() {
            return None;
        }
        self.window?
            .plan_virtual_extent(range)
            .ok()
            .map(|extent| extent.base())
    }

    /// # Safety
    /// The caller owns readable RAM covering this aligned word for the operation.
    pub(super) unsafe fn read_word(&self, physical: u64) -> Option<u64> {
        if !physical.is_multiple_of(8) {
            return None;
        }
        let address = self.address(physical_range::new(physical, 8))?;
        // SAFETY: The caller supplies read authority; the complete aligned word
        // is inside this still-installed checked alias.
        Some(unsafe { ptr::read_volatile(address as *const u64) })
    }

    /// # Safety
    /// The caller exclusively owns writable RAM covering this aligned word.
    pub(super) unsafe fn write_word(&self, physical: u64, value: u64) -> bool {
        if !physical.is_multiple_of(8) {
            return false;
        }
        let Some(address) = self.address(physical_range::new(physical, 8)) else {
            return false;
        };
        // SAFETY: The caller supplies exclusive authority for this checked word.
        unsafe { ptr::write_volatile(address as *mut u64, value) };
        true
    }
}

// SAFETY: Every physical operation checks the whole range and current retained
// alias. Its unsafe methods additionally require allocator/lease authority for
// RAM; no references to the whole aperture or unowned physical data are created.
unsafe impl mapping_memory for bootstrap_physical_access {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        if range.length == 0
            || !range.base.is_multiple_of(page_size)
            || !range.length.is_multiple_of(page_size)
        {
            return false;
        }
        let Some(address) = self.address(range) else {
            return false;
        };
        let count = range.length / 8;
        let words = address as *mut u64;
        // SAFETY: The caller grants the whole aligned range exclusively. The
        // loop covers every byte, then verifies it through the same live alias.
        unsafe {
            for i in 0..count {
                ptr::write_volatile(words.add(i as usize), 0);
            }
            for i in 0..count {
                if ptr::read_volatile(words.add(i as usize)) != 0 {
                    return false;
                }
            }
        }
        true
    }

    unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64> {
        let physical = entry_offset(table, index)?;
        // SAFETY: The trait caller owns this table and checked entry.
        unsafe { self.read_word(physical) }
    }

    unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool {
        let Some(physical) = entry_offset(table, index) else {
            return false;
        };
        // SAFETY: The trait caller exclusively owns this table and checked entry.
        unsafe { self.write_word(physical, value) }
    }

    fn active_root(&self) -> u64 {
        paging::entry_address(paging::read_cr3())
    }
}

fn entry_offset(table: u64, index: usize) -> Option<u64> {
    if !table.is_multiple_of(page_size) || index >= entries_per_table {
        return None;
    }
    table.checked_add(index as u64 * 8)
}

fn supported_cpu_state() -> bool {
    let cr4: u64;
    let flags: u64;
    // SAFETY: This feature is a CPL0 BSP proof; flags are restored unchanged.
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        asm!("pushfq", "pop {}", out(reg) flags, options(preserves_flags));
    }
    // Four-level paging, no global translations/PCID, SMEP/SMAP, protection
    // keys or CET, and no interrupt-driven mutation during this CPL0 proof.
    cr4 & ((1 << 7)
        | (1 << 12)
        | (1 << 17)
        | (1 << 20)
        | (1 << 21)
        | (1 << 22)
        | (1 << 23)
        | (1 << 24))
        == 0
        && flags & (1 << 9) == 0
}

/// Pure validation of the exact six-page Threshold layout, before any mutation.
fn validate_bootstrap_tree<F>(root: u64, mut read: F) -> bool
where
    F: FnMut(u64, usize) -> Option<u64>,
{
    if root == 0
        || !root.is_multiple_of(page_size)
        || root
            .checked_add(bootstrap_table_count * page_size)
            .is_none_or(|end| end > 0x100000)
    {
        return false;
    }
    for i in 0..entries_per_table {
        let expected = if i == 0 {
            (root + page_size) | present | writable
        } else {
            0
        };
        let Some(actual) = read(root, i) else {
            return false;
        };
        if actual & !(if i == 0 { accessed } else { 0 }) != expected {
            return false;
        }
    }
    for i in 0..entries_per_table {
        let expected = if i < 4 {
            (root + (2 + i as u64) * page_size) | present | writable
        } else {
            0
        };
        let Some(actual) = read(root + page_size, i) else {
            return false;
        };
        if actual & !(if i < 4 { accessed } else { 0 }) != expected {
            return false;
        }
    }
    for branch in 0..4 {
        for i in 0..entries_per_table {
            let expected =
                (((branch * entries_per_table + i) as u64) << 21) | present | writable | huge_page;
            let Some(actual) = read(root + (2 + branch as u64) * page_size, i) else {
                return false;
            };
            if actual & !(accessed | dirty) != expected {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    const root: u64 = 0x20000;
    fn fixture() -> Vec<[u64; entries_per_table]> {
        let mut tables = vec![[0; entries_per_table]; 6];
        tables[0][0] = (root + page_size) | present | writable | accessed;
        for branch in 0..4 {
            tables[1][branch] = (root + (2 + branch as u64) * page_size) | present | writable;
            for i in 0..entries_per_table {
                tables[2 + branch][i] = (((branch * entries_per_table + i) as u64) << 21)
                    | present
                    | writable
                    | huge_page
                    | accessed
                    | dirty;
            }
        }
        tables
    }
    fn valid(tables: &[[u64; entries_per_table]]) -> bool {
        validate_bootstrap_tree(root, |table, i| {
            tables
                .get(((table - root) / page_size) as usize)
                .map(|t| t[i])
        })
    }
    #[test]
    fn exact_bootstrap_tree_accepts_only_architectural_access_bits() {
        assert!(valid(&fixture()));
        for (table, index, bit) in [
            (0, 0, dirty),
            (1, 0, huge_page),
            (2, 0, 1 << 8),
            (5, 511, no_execute),
            (4, 33, 1 << 2),
            (3, 4, 1 << 3),
        ] {
            let mut tables = fixture();
            tables[table][index] |= bit;
            assert!(!valid(&tables));
        }
    }
    #[test]
    fn occupied_window_extra_branches_wrong_targets_and_holes_are_rejected() {
        for (table, index) in [(0, window_slot), (0, 1), (1, 4), (1, 511)] {
            let mut tables = fixture();
            tables[table][index] = present;
            assert!(!valid(&tables));
        }
        for (table, index) in [(0, 0), (1, 3), (2, 0), (5, 511)] {
            let mut tables = fixture();
            tables[table][index] ^= page_size;
            assert!(!valid(&tables));
            tables[table][index] = 0;
            assert!(!valid(&tables));
        }
    }
    #[test]
    fn every_read_failure_and_bad_root_reject_without_accessing_outside_tables() {
        let tables = fixture();
        for stop in [0, 511, 512, 1023, 1024, 3071] {
            let mut count = 0;
            assert!(!validate_bootstrap_tree(root, |table, i| {
                count += 1;
                if count == stop + 1 {
                    return None;
                }
                Some(tables[((table - root) / page_size) as usize][i])
            }));
        }
        for bad in [0, 1, 0xfb000, u64::MAX & !(page_size - 1)] {
            assert!(!validate_bootstrap_tree(bad, |_, _| panic!(
                "invalid root read"
            )));
        }
        assert_eq!(entry_offset(root, 511), Some(root + 4088));
        assert_eq!(entry_offset(root, 512), None);
        assert_eq!(entry_offset(root + 1, 0), None);
    }
}
