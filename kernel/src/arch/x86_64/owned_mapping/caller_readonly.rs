//! One reversible reduction on the first page of a caller-owned RW/NX pair.
//! The launch plan stays immutable. Both the copy walk and every composed
//! tree derive their effective leaf from this retained owner.

use super::*;

const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

#[derive(Clone, Copy)]
pub(super) struct reduction {
    pub(super) base: u64,
    original: u64,
    pub(super) uncertain: bool,
}

impl reduction {
    pub(super) fn expected(self, planned: u64) -> Result<u64, mapping_error> {
        if planned & writable == 0 || self.original & !(accessed | dirty) != planned {
            return Err(mapping_error::entry_mismatch);
        }
        // Retain D even on a now read-only page. Only A may subsequently grow.
        Ok(self.original & !writable)
    }
}

impl staged_mapping {
    /// Read both paths from retained tables under an independent root.
    ///
    /// # Safety
    /// Hold the real inactive caller, its authenticated leases, all installed
    /// grafts and the privileged alias under sole-BSP exclusion throughout.
    pub(in crate::arch::x86_64) unsafe fn observe_caller_readonly(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        if !self.is_ready() {
            return Err(mapping_error::not_ready);
        }
        // SAFETY: All owners and the active privileged alias remain retained.
        unsafe { self.caller_pair(base, memory) }
    }

    // Also used to inspect a failed store under terminal exclusion. An
    // uncertain reduction cannot authorize selection or ordinary preflight.
    unsafe fn caller_pair(
        &self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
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
        let permissions = region.permissions();
        if region.extent().page_count() != 2
            || !permissions.user
            || !permissions.writable
            || permissions.executable
            || self.caller_readonly.is_some_and(|state| state.base != base)
        {
            return Err(mapping_error::invalid_plan);
        }
        let data = self.data_range(index).ok_or(mapping_error::invalid_lease)?;
        let mut paths = [[0; 4]; 2];
        for (page, path) in paths.iter_mut().enumerate() {
            let offset = page as u64 * page_size;
            // SAFETY: The checked two-page extent belongs to this exact plan.
            *path = unsafe { self.verified_user_path(memory, base + offset) }?;
            let permissions = paging::effective_permissions_from_path(path);
            if !permissions.present
                || !permissions.user
                || permissions.executable
                || permissions.writable != (page != 0 || self.caller_readonly.is_none())
                || paging::entry_address(path[3]) != data.base + offset
            {
                return Err(mapping_error::entry_mismatch);
            }
        }
        Ok(paths)
    }

    /// Clear W only on the named first leaf. Returns both post-store paths.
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
        if self.caller_readonly.is_some() {
            return Err(mapping_error::not_ready);
        }
        // SAFETY: The suspended caller's ownership and tables stay fixed.
        let mut paths = unsafe { self.observe_caller_readonly(base, memory) }?;
        self.caller_readonly = Some(reduction {
            base,
            original: paths[0][3],
            uncertain: true,
        });
        paths[0][3] &= !writable;
        // SAFETY: The parent and leaf were just authenticated under exclusion.
        unsafe { Self::store_caller_leaf(base, memory, &paths) }?;
        // SAFETY: No task or hardware walker can intervene between observations.
        if unsafe { self.caller_pair(base, memory) }? != paths {
            return Err(mapping_error::entry_mismatch);
        }
        self.caller_readonly.as_mut().unwrap().uncertain = false;
        Ok(paths)
    }

    /// Remove the reduction once the caller can never run again. A failed
    /// store may have left either exact word and can only be retried here.
    ///
    /// # Safety
    /// Maintain the observation contract and irrevocable caller exclusion.
    /// Invalidate and verify the restored composition before releasing owners.
    pub(in crate::arch::x86_64) unsafe fn withdraw_caller_readonly(
        &mut self,
        base: u64,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        let state = self
            .caller_readonly
            .filter(|state| state.base == base)
            .ok_or(mapping_error::not_ready)?;
        // SAFETY: All leases remain live and the caller is permanently blocked.
        let mut paths = match unsafe { self.caller_pair(base, memory) } {
            Ok(paths) => paths,
            // A failed installation or restoration may already have left the
            // original writable word. Verify it exactly without a second store.
            Err(mapping_error::entry_mismatch) if state.uncertain => {
                // SAFETY: Terminal exclusion persists through both reads.
                return unsafe { self.confirm_caller_restored(state, None, memory) };
            }
            Err(error) => return Err(error),
        };
        paths[0][3] |= writable;
        if state.uncertain && paths[0][3] != state.original {
            return Err(mapping_error::entry_mismatch);
        }
        // Preserve any A acquired during admitted use for both retry outcomes.
        let restoring = reduction {
            base,
            original: paths[0][3],
            uncertain: true,
        };
        self.caller_readonly = Some(restoring);
        // SAFETY: Only the previously authenticated leaf can be written.
        unsafe { Self::store_caller_leaf(base, memory, &paths) }?;
        // SAFETY: The same exclusive owner spans the complete readback.
        unsafe { self.confirm_caller_restored(restoring, Some(paths), memory) }
    }

    unsafe fn confirm_caller_restored(
        &mut self,
        state: reduction,
        expected: Option<[[u64; 4]; 2]>,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], mapping_error> {
        // Under this exclusive borrow, verify against the unmodified plan.
        // Reinstall the fence on every failure, even after a successful store.
        self.caller_readonly = None;
        // SAFETY: The owner remains inactive and inaccessible to consumers.
        let result = unsafe { self.caller_pair(state.base, memory) }.and_then(|paths| {
            if paths[0][3] != state.original || expected.is_some_and(|prior| paths != prior) {
                return Err(mapping_error::entry_mismatch);
            }
            Ok(paths)
        });
        if result.is_err() {
            self.caller_readonly = Some(state);
        }
        result
    }

    unsafe fn store_caller_leaf(
        base: u64,
        memory: &mut impl mapping_memory,
        paths: &[[u64; 4]; 2],
    ) -> Result<(), mapping_error> {
        // The directory word was matched against the retained table lease
        // during the preceding walk. No observed unverified edge is followed.
        let table = paging::entry_address(paths[0][2]);
        let slot = paging::indexes(base).table;
        let entry = paths[0][3];
        // SAFETY: The exact inactive table and slot remain exclusively held.
        if !unsafe { memory.write_entry(table, slot, entry) } {
            return Err(mapping_error::write_failed);
        }
        // SAFETY: The same lease remains bound through the independent read.
        if unsafe { memory.read_entry(table, slot) }.ok_or(mapping_error::read_failed)? != entry {
            return Err(mapping_error::entry_mismatch);
        }
        Ok(())
    }
}
