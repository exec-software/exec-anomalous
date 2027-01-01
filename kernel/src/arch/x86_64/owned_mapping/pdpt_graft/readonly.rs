//! Reduce the first four leaves of the six-page private write. Both PDPT
//! edges stay installed under an independent execution root throughout.

use super::anonymous::{anonymous_graft, owners};
use super::*;

const protected_pages: usize = 4;
const private_pages: usize = 6;

pub(super) struct readonly_state {
    table: usize,
    first: usize,
    before: [u64; protected_pages],
    confirmed: usize,
    verified: bool,
}

impl readonly_state {
    pub(super) fn expected(
        &self,
        table: usize,
        slot: usize,
        mut prior: candidate_expectation,
        withdrawing: bool,
    ) -> Result<candidate_expectation, graft_error> {
        if !self.verified && !withdrawing {
            return Err(graft_error::invalid_state);
        }
        if self.table != table || !(self.first..self.first + protected_pages).contains(&slot) {
            return Ok(prior);
        }
        let page = slot - self.first;
        let original = self.before[page];
        if prior.terminal_alternative.is_some()
            || prior.exact & writable == 0
            || !prior.matches(original)
        {
            return Err(graft_error::owner_mismatch);
        }
        // Older A/D bits stay part of the exact word, including a D set while
        // the leaf was writable. Only an additional A is possible after use.
        prior.exact = original;
        prior.runtime_bits = if self.verified {
            accessed & !original
        } else {
            0
        };
        if page < self.confirmed {
            prior.exact &= !writable;
        } else if page == self.confirmed {
            // A failed physical store may have landed. No later store started.
            prior.terminal_alternative = Some(original & !writable);
            prior.strict_alternative = true;
        }
        Ok(prior)
    }
}

impl anonymous_graft {
    /// Read all six caller paths under the two live edges, before or after
    /// protection. Observations never grant selection or source authority.
    ///
    /// # Safety
    /// All owners and the allocator remain retained under sole-BSP exclusion,
    /// with an independent active alias and no concurrent caller or mutation.
    pub(in crate::arch::x86_64) unsafe fn observe_private_write(
        &self,
        view: owners<'_>,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        base: u64,
    ) -> Result<[[u64; 4]; private_pages], graft_error> {
        let primary = view.primary;
        let write = primary.write.as_ref().ok_or(graft_error::invalid_state)?;
        primary.validate_write_metadata(write.epoch)?;
        if !write.admitted
            || !write.populated
            || !write.progress.complete()
            || !primary
                .zero
                .as_ref()
                .is_some_and(|z| z.admitted && z.progress.complete())
        {
            return Err(graft_error::invalid_state);
        }
        if base != write.request.base()
            || write.request.page_count() != private_pages as u64
            || write.progress.table_index
                != table_index(view.primary_mapping, table_level::leaf, base >> 21)?
            || write.progress.first_slot != paging::indexes(base).table
        {
            return Err(graft_error::invalid_geometry);
        }
        view.verify_leases(allocator)?;
        // SAFETY: Authentic leases and inactive roots remain held for the full walk.
        unsafe { self.verify_selection(view, memory) }?;
        let mut paths = [[0; 4]; private_pages];
        for (page, path) in paths.iter_mut().enumerate() {
            let offset = page as u64 * page_size;
            // SAFETY: The authenticated write extent covers all six pages.
            *path = unsafe {
                primary.read_verified_path(view.caller, view.primary_mapping, memory, base + offset)
            }?;
            let permissions = paging::effective_permissions_from_path(path);
            let expected_base =
                primary.candidate_data.base + write.request.destination_offset() + offset;
            if !permissions.present
                || !permissions.user
                || permissions.executable
                || permissions.writable != (primary.readonly.is_none() || page >= protected_pages)
                || paging::entry_address(path[3]) != expected_base
            {
                return Err(graft_error::mapping(mapping_error::entry_mismatch));
            }
        }
        Ok(paths)
    }
}

impl pdpt_graft {
    /// Clear W on exactly four private pages without repopulating their data.
    /// The two adjacent leaves and all other entries must remain unchanged.
    ///
    /// # Safety
    /// Hold the actual prepared reply with every consumer fenced under an
    /// independent active alias. All roots, leases and replacement backing
    /// stay held under sole-BSP IF-clear/NMI-masked exclusion. No PCID or
    /// global translations are enabled. Invalidate after the stores and
    /// recheck the composition before committing or allowing any consumer.
    /// On failure keep use revoked through terminal withdrawal.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn protect_readonly(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        overlay: &anonymous_graft,
        anonymous: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        base: u64,
    ) -> Result<[[u64; 4]; private_pages], graft_error> {
        if self.readonly.is_some() {
            return Err(graft_error::invalid_state);
        }
        let observe = |primary: &Self, memory: &mut _| {
            let view = owners {
                caller,
                primary,
                primary_mapping: candidate,
                anonymous,
                #[cfg(any(test, feature = "android_linker_test"))]
                oldest: None,
                older: None,
            };
            // SAFETY: All active and retained owner bindings stay fixed.
            unsafe { overlay.observe_private_write(view, allocator, memory, base) }
        };
        let mut paths = observe(self, memory)?;
        let table = table_index(candidate, table_level::leaf, base >> 21)?;
        let address = candidate
            .table_address(table)
            .map_err(graft_error::mapping)?;
        let first = paging::indexes(base).table;
        let state = self.readonly.insert(readonly_state {
            table,
            first,
            before: core::array::from_fn(|i| paths[i][3]),
            confirmed: 0,
            verified: false,
        });
        for (page, path) in paths[..protected_pages].iter_mut().enumerate() {
            let slot = first + page;
            path[3] &= !writable;
            // SAFETY: This exact private leaf was just verified under exclusion.
            // Even a false return can change it. Record progress only on readback.
            if !unsafe { memory.write_entry(address, slot, path[3]) }
                || unsafe { memory.read_entry(address, slot) } != Some(path[3])
            {
                return Err(graft_error::replacement_unknown);
            }
            state.confirmed += 1;
        }
        // Enable the exact new expectation for the final walk. External use
        // remains fenced by the prepared reply and the caller's invalidation.
        state.verified = true;
        if observe(self, memory) != Ok(paths) {
            self.readonly.as_mut().unwrap().verified = false;
            return Err(graft_error::replacement_unknown);
        }
        Ok(paths)
    }
}
