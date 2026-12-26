//! Reversible reductions on two disjoint caller-owned RW/NX regions.
//! The immutable launch plan supplies all addresses and original permissions.
//! Every composed walk and copy observes the same retained reductions.

use super::*;

const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

// The executable protects one of two pages, the interpreter two of four.
// Only the typed entry points below can choose a region size.
const fn slot<const PAGES: usize>() -> usize {
    match PAGES {
        2 => 0,
        4 => 1,
        _ => unreachable!(),
    }
}

#[derive(Clone, Copy)]
enum progress {
    changing,
    pending(u8),
    admitted,
}

#[derive(Clone, Copy)]
struct reduction {
    base: u64,
    original: [u64; 2],
    // Installation runs forward, restoration backward. At every interruption
    // a read-only prefix and at most one uncertain leaf describe the effect.
    protected: u8,
    phase: progress,
}

#[derive(Default)]
pub(super) struct reductions([Option<reduction>; 2]);

impl reductions {
    pub(super) fn ready(&self) -> bool {
        self.0
            .iter()
            .flatten()
            .all(|state| matches!(state.phase, progress::admitted))
    }

    pub(super) fn is_none(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    pub(super) fn expected(&self, address: u64, planned: u64) -> Result<u64, mapping_error> {
        for (index, state) in self.0.iter().enumerate() {
            let Some(state) = state else { continue };
            let Some(offset) = address.checked_sub(state.base) else {
                continue;
            };
            let page = (offset / page_size) as usize;
            if page > index {
                continue;
            }
            let original = state.original[page];
            if planned & writable == 0 || original & !(accessed | dirty) != planned {
                return Err(mapping_error::entry_mismatch);
            }
            // Retain D even on a now read-only page. Only A may grow there.
            return Ok(if page < usize::from(state.protected) {
                original & !writable
            } else {
                original
            });
        }
        Ok(planned)
    }
}

impl staged_mapping {
    /// Read both executable paths from retained tables under an independent root.
    ///
    /// # Safety
    /// Hold the real inactive caller, its authenticated leases, all installed
    /// grafts and the privileged alias under sole-BSP exclusion throughout.
    pub(in crate::arch::x86_64) unsafe fn observe_caller_readonly(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        // SAFETY: All owners and the active privileged alias remain retained.
        unsafe { self.observe_region(base, memory) }
    }

    /// # Safety
    /// As for observe_caller_readonly. The original paths can also be
    /// observed after both reductions have been withdrawn.
    pub(in crate::arch::x86_64) unsafe fn observe_interpreter_readonly(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 4], mapping_error> {
        // SAFETY: All owners and the active privileged alias remain retained.
        unsafe { self.observe_region(base, memory) }
    }

    unsafe fn observe_region<const PAGES: usize>(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; PAGES], mapping_error> {
        if !self.is_ready() {
            return Err(mapping_error::not_ready);
        }
        // SAFETY: Both owner access and independent root remain authenticated.
        unsafe { self.caller_region(base, memory) }
    }

    // Also used for terminal readback. A changing or pending reduction never
    // authorizes ordinary observation, selection or preflight.
    unsafe fn caller_region<const PAGES: usize>(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; PAGES], mapping_error> {
        self.require_inactive(memory)?;
        if self.stage != stage::ready
            || !self.hardware_used
            || paging::entry_address(memory.active_root()) == 0
        {
            return Err(mapping_error::not_ready);
        }
        self.verify_lease_geometry()?;
        let (index, region) = self
            .plan
            .regions()
            .enumerate()
            .find(|(_, region)| region.extent().start() == base)
            .ok_or(mapping_error::invalid_plan)?;
        let state = self.caller_readonly.0[slot::<PAGES>()];
        let permissions = region.permissions();
        if region.extent().page_count() != PAGES as u64
            || !permissions.user
            || !permissions.writable
            || permissions.executable
            || state.is_some_and(|state| state.base != base)
        {
            return Err(mapping_error::invalid_plan);
        }
        let data = self.data_range(index).ok_or(mapping_error::invalid_lease)?;
        if PAGES == 4 && !self.caller_readonly.is_none() {
            let main = self.caller_readonly.0[0]
                .filter(|prior| matches!(prior.phase, progress::admitted))
                .ok_or(mapping_error::not_ready)?;
            // SAFETY: The exact two-page plan region is disjoint by construction.
            // Recheck both of its paths even during interpreter withdrawal.
            let prior = unsafe { self.caller_region::<2>(main.base, memory) }?;
            let first = paging::entry_address(prior[0][3]);
            if data.base < first + 2 * page_size && first < data.base + data.length {
                return Err(mapping_error::invalid_lease);
            }
        }
        let mut paths = [[0; 4]; PAGES];
        for (page, path) in paths.iter_mut().enumerate() {
            let offset = page as u64 * page_size;
            // SAFETY: The entire checked extent belongs to this exact plan.
            *path = unsafe { self.verified_user_path(memory, base + offset) }?;
            let permissions = paging::effective_permissions_from_path(path);
            let protected = state.is_some_and(|state| page < usize::from(state.protected));
            if !permissions.present
                || !permissions.user
                || permissions.executable
                || permissions.writable == protected
                || paging::entry_address(path[3]) != data.base + offset
            {
                return Err(mapping_error::entry_mismatch);
            }
            // Only admitted use allows any hardware additions to the prefix.
            if let Some(state) = state
                && !matches!(state.phase, progress::admitted)
                && page < PAGES / 2
                && path[3] | writable != state.original[page]
            {
                return Err(mapping_error::entry_mismatch);
            }
        }
        Ok(paths)
    }

    /// Clear W only on the executable's first leaf.
    ///
    /// # Safety
    /// As for observe_caller_readonly, with all consumers fenced under the
    /// actual prepared reply. Revalidate the composition and invalidate
    /// translations before allowing any caller use. On failure retain the
    /// fence and owners through terminal withdrawal.
    pub(in crate::arch::x86_64) unsafe fn protect_caller_readonly(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        // SAFETY: The prepared reply fences every consumer.
        unsafe { self.protect_region(base, memory) }
    }

    /// Clear W on exactly the interpreter's first two leaves.
    ///
    /// # Safety
    /// As for protect_caller_readonly, with the executable reduction retained.
    pub(in crate::arch::x86_64) unsafe fn protect_interpreter_readonly(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 4], mapping_error> {
        // SAFETY: The prepared reply fences every consumer.
        unsafe { self.protect_region(base, memory) }
    }

    unsafe fn protect_region<const PAGES: usize>(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; PAGES], mapping_error> {
        let index = slot::<PAGES>();
        if self.caller_readonly.0[index].is_some()
            || (PAGES == 4 && self.caller_readonly.0[0].is_none())
        {
            return Err(mapping_error::not_ready);
        }
        // SAFETY: The suspended caller's ownership and tables stay fixed.
        let paths = unsafe { self.observe_region::<PAGES>(base, memory) }?;
        self.caller_readonly.0[index] = Some(reduction {
            base,
            original: [paths[0][3], paths[1][3]],
            protected: 0,
            phase: progress::changing,
        });
        // SAFETY: Every destination and both original words were authenticated.
        unsafe { self.change_prefix(paths, memory, false) }
    }

    /// Restore the executable after all later changes have been withdrawn.
    ///
    /// # Safety
    /// Maintain the observation contract and irrevocable caller exclusion.
    /// Invalidate and verify the restored composition before releasing owners.
    pub(in crate::arch::x86_64) unsafe fn withdraw_caller_readonly(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        if self.caller_readonly.0[1].is_some() {
            return Err(mapping_error::not_ready);
        }
        // SAFETY: All leases remain live and the caller is permanently blocked.
        unsafe { self.withdraw_region(base, memory) }
    }

    /// # Safety
    /// As for withdraw_caller_readonly. Keep the executable reduction in place.
    pub(in crate::arch::x86_64) unsafe fn withdraw_interpreter_readonly(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 4], mapping_error> {
        // SAFETY: All leases remain live and the caller is permanently blocked.
        unsafe { self.withdraw_region(base, memory) }
    }

    unsafe fn withdraw_region<const PAGES: usize>(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; PAGES], mapping_error> {
        let index = slot::<PAGES>();
        let state = self.caller_readonly.0[index]
            .filter(|state| state.base == base)
            .ok_or(mapping_error::not_ready)?;
        // SAFETY: The caller is permanently fenced. Only the one interrupted
        // store may have either outcome; no other leaf is reinterpreted.
        if let progress::pending(page) = state.phase {
            unsafe { self.resolve_pending(index, page, memory) }?;
        }
        // SAFETY: Authenticate every current entry before the first restoration.
        let paths = unsafe { self.caller_region::<PAGES>(base, memory) }?;
        let state = self.caller_readonly.0[index].as_mut().unwrap();
        // Include any A acquired during admitted use in both retry outcomes.
        for (saved, path) in state.original.iter_mut().zip(&paths[..PAGES / 2]) {
            *saved = path[3] | writable;
        }
        state.phase = progress::changing;
        // SAFETY: The owner is retained until the entire original tree returns.
        unsafe { self.change_prefix(paths, memory, true) }
    }

    unsafe fn resolve_pending(
        &mut self,
        index: usize,
        page: u8,
        memory: &mut impl mapping_memory,
    ) -> Result<(), mapping_error> {
        self.require_inactive(memory)?;
        if self.stage != stage::ready || paging::entry_address(memory.active_root()) == 0 {
            return Err(mapping_error::not_ready);
        }
        self.verify_lease_geometry()?;
        let state = self.caller_readonly.0[index].unwrap();
        let address = state.base + u64::from(page) * page_size;
        let table = self
            .plan
            .tables()
            .iter()
            .position(|node| node.level() == table_level::leaf && node.prefix() == address >> 21)
            .ok_or(mapping_error::invalid_plan)?;
        let table = self.table_address(table)?;
        // SAFETY: Derive the exact failed location solely from retained leases.
        let actual = unsafe { memory.read_entry(table, paging::indexes(address).table) }
            .ok_or(mapping_error::read_failed)?;
        let original = state.original[usize::from(page)];
        let protected = if actual == original {
            page
        } else if actual == original & !writable {
            page + 1
        } else {
            return Err(mapping_error::entry_mismatch);
        };
        self.caller_readonly.0[index] = Some(reduction {
            protected,
            phase: progress::changing,
            ..state
        });
        Ok(())
    }

    unsafe fn change_prefix<const PAGES: usize>(
        &mut self,
        mut paths: [[u64; 4]; PAGES],
        memory: &mut impl mapping_memory,
        restoring: bool,
    ) -> Result<[[u64; 4]; PAGES], mapping_error> {
        let index = slot::<PAGES>();
        let state = self.caller_readonly.0[index].as_mut().unwrap();
        let base = state.base;
        let target = if restoring { 0 } else { (PAGES / 2) as u8 };
        while state.protected != target {
            let page = if restoring {
                state.protected - 1
            } else {
                state.protected
            };
            let path = &mut paths[usize::from(page)];
            let table = paging::entry_address(path[2]);
            let entry = paging::indexes(base + u64::from(page) * page_size).table;
            path[3] ^= writable;
            state.phase = progress::pending(page);
            // SAFETY: The directory word matched the owned lease. This exact
            // inactive table and slot are retained through independent readback.
            if !unsafe { memory.write_entry(table, entry, path[3]) } {
                return Err(mapping_error::write_failed);
            }
            if unsafe { memory.read_entry(table, entry) }.ok_or(mapping_error::read_failed)?
                != path[3]
            {
                return Err(mapping_error::entry_mismatch);
            }
            state.protected = if restoring { page } else { page + 1 };
            state.phase = progress::changing;
        }
        // SAFETY: No hardware walker or consumer can intervene after the stores.
        if unsafe { self.caller_region::<PAGES>(base, memory) }? != paths {
            return Err(mapping_error::entry_mismatch);
        }
        if restoring {
            self.caller_readonly.0[index] = None;
        } else {
            self.caller_readonly.0[index].as_mut().unwrap().phase = progress::admitted;
        }
        Ok(paths)
    }
}
