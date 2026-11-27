//! One separately backed RW/NX interval in the retained reservation.
//! The backing, original destination and both table owners stay retained
//! through pending stores and verified terminal withdrawal.

use super::replacement::{replacement_kind, replacement_progress, replacement_step};
use super::*;
use crate::arch::x86_64::owned_mapping::zero_backing::zero_backing_leases;
use anomalous_veil_protocol::source_mapping_zero::source_mapping_zero_request;

pub(super) struct zero_state {
    epoch: u64,
    write_epoch: u64,
    request: source_mapping_zero_request,
    fresh: physical_range,
    pub(super) progress: replacement_progress,
    pub(super) admitted: bool,
}

impl zero_state {
    fn kind(&self) -> replacement_kind {
        replacement_kind::zero(self.fresh.base)
    }

    pub(super) fn expected(
        &self,
        table: usize,
        slot: usize,
        original: u64,
        allow_pending: bool,
    ) -> Result<(u64, Option<u64>), graft_error> {
        self.progress
            .expected(self.kind(), table, slot, original, allow_pending)
    }

    pub(super) fn replaced(&self, table: usize, slot: usize) -> bool {
        self.progress.contains(table, slot)
            && slot - self.progress.first_slot < self.progress.confirmed
    }

    fn address_in_interval(&self, address: u64) -> bool {
        (self.request.base()..self.request.base() + self.request.rounded_byte_length())
            .contains(&address)
    }
}

impl pdpt_graft {
    /// Validate a separately owned fresh allocation and fence the committed
    /// RX/RW composition. No page-table or data store occurs here.
    ///
    /// # Safety
    /// The activation owner authenticates the actual pending caller, retained
    /// source and sealed reply. It retains both mappings, the exact bound
    /// backing and snapshot, and an independent privileged alias. Source and
    /// both new leases remain independent. Every caller consumer is revoked
    /// under uninterrupted sole-BSP exclusion, with IF clear, NMI masked and
    /// no PCID or global translations. The epoch is globally fresh. Keep the
    /// backing bound through verified terminal detach, invalidation and
    /// candidate table scrubbing, including after uncertain stores.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn begin_zero(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        request: source_mapping_zero_request,
        epoch: u64,
        backing: &zero_backing_leases,
    ) -> Result<(), graft_error> {
        if self.phase != graft_phase::published || !self.hardware_admitted || self.zero.is_some() {
            return Err(graft_error::invalid_state);
        }
        let write = self.zero_predecessor(request, epoch)?;
        let range = backing
            .verified_fresh_range(
                candidate,
                allocator,
                write.request.destination_offset(),
                write.request.page_count() as usize,
                request.page_count() as usize,
            )
            .map_err(|_| graft_error::owner_mismatch)?;
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        let fresh_end = range.end().ok_or(graft_error::invalid_geometry)?;
        for lease in caller.tables.iter().chain(caller.data.iter().flatten()) {
            let extent = lease.lease.range().ok_or(graft_error::owner_mismatch)?;
            if extent.base < fresh_end
                && range.base < extent.end().ok_or(graft_error::owner_mismatch)?
            {
                return Err(graft_error::owner_mismatch);
            }
        }
        // SAFETY: The actual authentic inactive owners and alias stay held.
        unsafe { self.verify_composed(caller, candidate, memory) }?;
        let table = table_index(candidate, table_level::leaf, request.base() >> 21)?;
        let first_slot = paging::indexes(request.base()).table;
        let page_count = request.page_count() as usize;
        if first_slot + page_count > entries_per_table {
            return Err(graft_error::invalid_geometry);
        }
        for page in 0..page_count {
            let old = self
                .candidate_expectation(candidate, table, first_slot + page, false)?
                .exact;
            if page < request.replaced_page_count() as usize {
                if old & !page_address_mask
                    != present | user_accessible | ownership_marker | paging::no_execute
                {
                    return Err(graft_error::invalid_geometry);
                }
            } else if old != 0 {
                return Err(graft_error::invalid_geometry);
            }
        }
        self.zero = Some(zero_state {
            epoch,
            write_epoch: write.epoch,
            request,
            fresh: range,
            progress: replacement_progress {
                table_index: table,
                first_slot,
                page_count,
                confirmed: 0,
                pending: None,
            },
            admitted: false,
        });
        self.phase = graft_phase::zero_prepared;
        Ok(())
    }

    fn zero_predecessor(
        &self,
        request: source_mapping_zero_request,
        epoch: u64,
    ) -> Result<&write::write_state, graft_error> {
        let write = self.write.as_ref().ok_or(graft_error::invalid_state)?;
        self.validate_write_metadata(write.epoch)?;
        if epoch <= write.epoch || !write.admitted || !write.populated || !write.progress.complete()
        {
            return Err(graft_error::invalid_state);
        }
        if source_mapping_zero_request::decode(
            request.sequence(),
            write.retained.binding(),
            write.retained,
            write.request.previous_execute(),
            write.request,
            request.words(),
        ) != Ok(request)
            || request.page_count() == 0
            || request.page_count() > entries_per_table as u64
            || request.base() >> 21 != (request.base() + request.rounded_byte_length() - 1) >> 21
        {
            return Err(graft_error::invalid_geometry);
        }
        Ok(write)
    }

    pub(super) fn check_zero_metadata(
        &self,
        epoch: u64,
        fresh_base: u64,
    ) -> Result<(), graft_error> {
        let state = self.zero.as_ref().ok_or(graft_error::invalid_state)?;
        let write = self.zero_predecessor(state.request, epoch)?;
        if state.epoch != epoch || state.write_epoch != write.epoch || state.admitted {
            return Err(graft_error::invalid_state);
        }
        if state.fresh.base != fresh_base
            || state.fresh.length != state.request.rounded_byte_length()
            || state.progress.page_count != state.request.page_count() as usize
        {
            return Err(graft_error::invalid_geometry);
        }
        Ok(())
    }

    fn zero_kind(&self) -> Result<replacement_kind, graft_error> {
        self.zero
            .as_ref()
            .map(zero_state::kind)
            .ok_or(graft_error::invalid_state)
    }

    /// # Safety
    /// The complete `begin_zero` owner and exclusion contract remains in force.
    pub(in crate::arch::x86_64) unsafe fn zero_detach(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let kind = self.zero_kind()?;
        // SAFETY: Actual retained ownership and consumer fencing stay in force.
        unsafe { self.replacement_detach(kind, caller, candidate, allocator, memory, epoch) }
    }

    /// # Safety
    /// The `begin_zero` contract holds and detachment invalidation has finished.
    pub(in crate::arch::x86_64) unsafe fn confirm_zero_detach_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let kind = self.zero_kind()?;
        // SAFETY: The activation owner has actually invalidated the translations.
        unsafe {
            self.replacement_detach_invalidation(kind, caller, candidate, allocator, memory, epoch)
        }
    }

    /// # Safety
    /// The `begin_zero` contract holds and both roots remain inactive.
    pub(in crate::arch::x86_64) unsafe fn zero_next_leaf(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let kind = self.zero_kind()?;
        // SAFETY: Each selected fresh frame stays bound across the store.
        unsafe { self.replacement_next_leaf(kind, caller, candidate, allocator, memory, epoch) }
    }

    /// # Safety
    /// The `begin_zero` contract holds and both roots remain inactive.
    pub(in crate::arch::x86_64) unsafe fn publish_zero(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let kind = self.zero_kind()?;
        // SAFETY: The activation owner retains and excludes all consumers.
        unsafe { self.replacement_publish(kind, caller, candidate, allocator, memory, epoch) }
    }

    /// # Safety
    /// The `begin_zero` contract holds and publication invalidation has finished.
    pub(in crate::arch::x86_64) unsafe fn confirm_zero_publish_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let kind = self.zero_kind()?;
        // SAFETY: The activation owner has invalidated translations and still
        // excludes every consumer of the new composition.
        unsafe {
            self.replacement_publish_invalidation(kind, caller, candidate, allocator, memory, epoch)
        }
    }

    /// Revalidate the complete ready tree and exact fresh allocation lineage.
    ///
    /// # Safety
    /// The full `begin_zero` owner and exclusion contract remains in force.
    pub(in crate::arch::x86_64) unsafe fn verify_zero_ready(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
        backing: &zero_backing_leases,
    ) -> Result<u64, graft_error> {
        self.check_replacement(
            self.zero_kind()?,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::ready,
        )?;
        let state = self.zero.as_ref().ok_or(graft_error::invalid_state)?;
        let write = state.request.previous_write();
        let range = backing
            .verified_fresh_range(
                candidate,
                allocator,
                write.destination_offset(),
                write.page_count() as usize,
                state.request.page_count() as usize,
            )
            .map_err(|_| graft_error::owner_mismatch)?;
        if range != state.fresh {
            return Err(graft_error::owner_mismatch);
        }
        // SAFETY: Every owner and the exact inactive alias remain held.
        unsafe { self.verify_zero_committable(caller, candidate, memory, epoch) }
    }

    /// # Safety
    /// The activation owner continuously retains the authenticated bindings
    /// established by `verify_zero_ready`. Both roots remain inactive.
    pub(in crate::arch::x86_64) unsafe fn verify_zero_committable(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        self.check_zero_ready_metadata(epoch)?;
        // SAFETY: The physical owner and exclusion contract remain in force.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    fn check_zero_ready_metadata(&self, epoch: u64) -> Result<(), graft_error> {
        let state = self.zero.as_ref().ok_or(graft_error::invalid_state)?;
        if self.phase != graft_phase::zero_ready || !state.progress.complete() {
            return Err(graft_error::invalid_state);
        }
        self.check_zero_metadata(epoch, state.fresh.base)
    }

    /// # Safety
    /// Strict initial bytes and ownership still hold after `verify_zero_ready`.
    /// The activation owner consumed its genuine prepared scheduler reply and
    /// verified the full saved frame before enabling any hardware/software use.
    /// Both roots stay inactive. The mapping and new bound backing remain
    /// retained until verified withdrawal and table scrubbing.
    pub(in crate::arch::x86_64) unsafe fn commit_zero_use(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        // SAFETY: The actual sealed completion establishes the above facts.
        let root = unsafe { self.verify_zero_committable(caller, candidate, memory, epoch) }?;
        self.zero
            .as_mut()
            .ok_or(graft_error::invalid_state)?
            .admitted = true;
        self.phase = graft_phase::published;
        Ok(root)
    }

    pub(super) fn check_current_zero_ready(&self) -> Result<(), graft_error> {
        let epoch = self.zero.as_ref().ok_or(graft_error::invalid_state)?.epoch;
        self.check_zero_ready_metadata(epoch)
    }

    pub(super) fn zero_address_present(&self, address: u64) -> bool {
        self.zero
            .as_ref()
            .is_some_and(|state| state.progress.complete() && state.address_in_interval(address))
    }

    pub(super) fn fresh_copy_address(
        &self,
        address: u64,
        length: usize,
    ) -> Result<Option<u64>, user_copy_error> {
        let Some(state) = self.zero.as_ref() else {
            return Ok(None);
        };
        if !state.address_in_interval(address) {
            return Ok(None);
        }
        if !state.admitted || !state.progress.complete() {
            return Err(user_copy_error::owner_unavailable);
        }
        let offset = address - state.request.base();
        if offset
            .checked_add(length as u64)
            .is_none_or(|end| end > state.fresh.length)
        {
            return Err(user_copy_error::owner_unavailable);
        }
        state
            .fresh
            .base
            .checked_add(offset)
            .map(Some)
            .ok_or(user_copy_error::owner_unavailable)
    }
}
