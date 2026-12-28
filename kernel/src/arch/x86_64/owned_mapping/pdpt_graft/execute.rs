//! Physical-access transaction for one retained RO/NX to RX replacement.
//!
//! This module performs real `mapping_memory` stores/readbacks. Its activation
//! owner supplies native operation and scheduler completion integration and must
//! authenticate the actual immutable source, pending invocation and saved frame;
//! request words, an epoch and an invalidation assertion provide no authority.
//! The ready phase remains barred from copies and root selection. Only the
//! retained activation owner's fresh sealed completion may commit executable
//! use after the exact scheduler reply and complete saved frame commit.

use super::*;
use anomalous_veil_protocol::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};

use super::replacement::{replacement_kind, replacement_progress, replacement_step};

pub(super) struct execute_state {
    pub(super) epoch: u64,
    pub(super) retained: source_mapping_retained_context,
    pub(super) request: source_mapping_execute_request,
    pub(super) progress: replacement_progress,
}

impl execute_state {
    pub(super) fn expected(
        &self,
        table: usize,
        slot: usize,
        original: u64,
        allow_pending: bool,
    ) -> Result<(u64, Option<u64>), graft_error> {
        self.progress.expected(
            replacement_kind::execute,
            table,
            slot,
            original,
            allow_pending,
        )
    }
}

impl pdpt_graft {
    /// Fence the admitted composition for one source-backed replacement.
    /// No physical store occurs here. Exactly one leaf table (at most 512 pages)
    /// is supported; original ownership, plans and allocator counts stay intact.
    /// Repeated requests are rejected even after cancellation or withdrawal.
    ///
    /// # Safety
    /// The activation owner authenticates the live suspended caller, sealed
    /// current invocation, full saved frame and genuine immutable source owner.
    /// `retained` must describe that source's exact initialized mapping prefix;
    /// request metadata cannot authenticate bytes or a numeric source grant.
    /// Both mappings and source remain retained, with one authentic allocator,
    /// an independent privileged alias, sole BSP, IF clear/NMI masked, no PCID
    /// or global translations. All current/saved consumers are revoked before
    /// this call and stay barred until a future sealed completion adapter acts.
    /// The nonzero epoch must be globally fresh outside this receipt. Exclude
    /// every owner, allocator, source and table mutation except these methods.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn begin_execute(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        retained: source_mapping_retained_context,
        request: source_mapping_execute_request,
        epoch: u64,
    ) -> Result<(), graft_error> {
        if self.kind != graft_kind::source
            || self.phase != graft_phase::published
            || !self.hardware_admitted
            || self.execute.is_some()
            || epoch == 0
        {
            return Err(graft_error::invalid_state);
        }
        let creation = retained.creation();
        if source_mapping_execute_request::decode(
            request.sequence(),
            retained.binding(),
            retained,
            request.words(),
        ) != Ok(request)
            || creation.base() != window_base
            || creation.base().checked_add(creation.rounded_byte_length()) != Some(self.virtual_end)
            || creation
                .base()
                .checked_add(creation.data_pages() * page_size)
                != Some(self.populated_end)
            || request.page_count() == 0
            || request.page_count() > entries_per_table as u64
            || request.base() >> 21 != (request.base() + request.byte_length() - 1) >> 21
        {
            return Err(graft_error::invalid_geometry);
        }
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        // SAFETY: Both complete inactive owners/source and allocator are held
        // under the caller's uninterrupted exclusion interval.
        unsafe { self.verify_composed(caller, candidate, memory) }?;
        let index = table_index(candidate, table_level::leaf, request.base() >> 21)?;
        let first_slot = paging::indexes(request.base()).table;
        if first_slot + request.page_count() as usize > entries_per_table {
            return Err(graft_error::invalid_geometry);
        }
        self.execute = Some(execute_state {
            epoch,
            retained,
            request,
            progress: replacement_progress {
                table_index: index,
                first_slot,
                page_count: request.page_count() as usize,
                confirmed: 0,
                pending: None,
            },
        });
        self.phase = graft_phase::execute_prepared;
        Ok(())
    }

    pub(super) fn check_execute_metadata(&self, epoch: u64) -> Result<(), graft_error> {
        let state = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if state.epoch != epoch || epoch == 0 || self.write.is_some() {
            return Err(graft_error::invalid_state);
        }
        if source_mapping_execute_request::decode(
            state.request.sequence(),
            state.retained.binding(),
            state.retained,
            state.request.words(),
        ) != Ok(state.request)
            || state.progress.page_count != state.request.page_count() as usize
        {
            return Err(graft_error::invalid_geometry);
        }
        Ok(())
    }

    /// Remove the external edge for reconfiguration; uncertainty remains terminal-only.
    ///
    /// # Safety
    /// The complete `begin_execute` ownership/exclusion contract holds.
    /// No consumer may run, even after a failed store/readback.
    pub(in crate::arch::x86_64) unsafe fn execute_detach(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: The typed caller supplies every retained-owner and invalidation obligation.
        unsafe {
            self.replacement_detach(
                replacement_kind::execute,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Confirm actual detachment invalidation, without terminal release.
    ///
    /// # Safety
    /// The complete `begin_execute` ownership/exclusion contract holds.
    /// Required invalidation has completed after edge removal; no stale consumer remains.
    pub(in crate::arch::x86_64) unsafe fn confirm_execute_detach_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: The typed caller supplies every retained-owner and invalidation obligation.
        unsafe {
            self.replacement_detach_invalidation(
                replacement_kind::execute,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Change exactly the next owned leaf and independently read it back.
    ///
    /// # Safety
    /// The complete `begin_execute` ownership/exclusion contract holds.
    /// Detached invalidation completed; every consumer remains revoked.
    pub(in crate::arch::x86_64) unsafe fn execute_next_leaf(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: The typed caller supplies every retained-owner and invalidation obligation.
        unsafe {
            self.replacement_next_leaf(
                replacement_kind::execute,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Republish the complete verified candidate without admitting execution.
    ///
    /// # Safety
    /// The complete `begin_execute` ownership/exclusion contract holds.
    /// All source/mapping owners remain held and all consumers remain barred.
    pub(in crate::arch::x86_64) unsafe fn publish_execute(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: The typed caller supplies every retained-owner and invalidation obligation.
        unsafe {
            self.replacement_publish(
                replacement_kind::execute,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Confirm actual post-publication invalidation; keep readiness fenced.
    ///
    /// # Safety
    /// The complete `begin_execute` ownership/exclusion contract holds.
    /// Required invalidation completed after publication; sealed completion is still pending.
    pub(in crate::arch::x86_64) unsafe fn confirm_execute_publish_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: The typed caller supplies every retained-owner and invalidation obligation.
        unsafe {
            self.replacement_publish_invalidation(
                replacement_kind::execute,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Recheck a ready transaction while the fresh caller invocation is sealed.
    /// This does not open the consumer gate or consume a scheduler capability.
    ///
    /// # Safety
    /// The activation owner authenticates the fresh pending invocation, exact
    /// source/mapping owners and complete saved frame under the same exclusions
    /// as `begin_execute`. Every binding remains unchanged through reply commit.
    pub(in crate::arch::x86_64) unsafe fn verify_execute_ready(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        self.check_replacement(
            replacement_kind::execute,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::ready,
        )?;
        let state = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if state.progress.confirmed != state.request.page_count() as usize
            || state.progress.pending.is_some()
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Both exact inactive trees/source remain independently retained.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    /// Open selection/copies exactly once after the activation owner's reply.
    /// The numeric epoch cannot establish this completion authority by itself.
    ///
    /// # Safety
    /// A fresh one-use activation-owner ticket from `verify_execute_ready` has
    /// been consumed after the exact sealed scheduler reply and RAX-only saved
    /// frame commit. Authentic allocator/source/owner bindings have not changed
    /// since verification. Sole BSP, IF clear/NMI masked, independent current
    /// root, no PCID/global translations; both invalidations completed already.
    /// Failure leaves all consumers barred and all owners retained for terminal
    /// containment. This method neither commits the scheduler nor selects CR3.
    pub(in crate::arch::x86_64) unsafe fn commit_execute_use(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        // SAFETY: The activation owner preserves the verified bindings through
        // its exact scheduler/frame commit and this final consumer transition.
        let root = unsafe { self.verify_execute_committable(caller, candidate, memory, epoch) }?;
        self.phase = graft_phase::published;
        Ok(root)
    }

    /// Repeat precommit verification without reacquiring allocator ownership.
    ///
    /// # Safety
    /// The authentic allocator/source bindings checked by `verify_execute_ready`
    /// remain continuously retained and unchanged; no allocator operation or
    /// owner mutation intervenes before the exact scheduler reply/frame commit.
    pub(in crate::arch::x86_64) unsafe fn verify_execute_committable(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        let state = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if self.phase != graft_phase::execute_ready
            || state.epoch != epoch
            || epoch == 0
            || state.progress.confirmed != state.request.page_count() as usize
            || state.progress.pending.is_some()
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Activation owner preserves every admitted binding and alias.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    pub(in crate::arch::x86_64) fn committed_execute_contains(&self, address: u64) -> bool {
        self.phase == graft_phase::published
            && self.execute.as_ref().is_some_and(|state| {
                state.progress.pending.is_none()
                    && state.progress.confirmed == state.request.page_count() as usize
                    && address >= state.request.base()
                    && address < state.request.base() + state.request.byte_length()
            })
    }

    /// Read a proof snapshot through the same exact permission resolver. The
    /// addresses returned here are observations, never access capabilities.
    ///
    /// # Safety
    /// All actual owners, source and the independent access alias remain live.
    /// Both roots are inactive under sole-BSP IF-clear/NMI-masked exclusion.
    /// The observer may not mutate source, tables or execution state afterward.
    pub(in crate::arch::x86_64) unsafe fn observe_execute_path(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        address: u64,
    ) -> Result<[u64; 4], graft_error> {
        let observable_phase = matches!(
            self.phase,
            graft_phase::execute_ready | graft_phase::write_ready | graft_phase::published
        );
        let populated = address < self.populated_end;
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let observable_phase = observable_phase || self.phase == graft_phase::zero_ready;
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let populated = populated || self.zero_address_present(address);
        if !observable_phase || self.execute.is_none() || address < window_base || !populated {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Observe only an exact, completely verified inactive composition.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        // SAFETY: The preceding walk verified every owner and the full tree.
        unsafe { self.read_verified_path(caller, candidate, memory, address) }
    }

    /// # Safety
    /// A full walk (including any sibling edge) verified these inactive owners.
    /// The address belongs to the candidate. Keep the same exclusion in force.
    pub(super) unsafe fn read_verified_path(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        address: u64,
    ) -> Result<[u64; 4], graft_error> {
        let indexes = paging::indexes(address);
        let mut path = [0; 4];
        for (depth, (owner, level, prefix, slot)) in [
            (caller, table_level::root, 0, indexes.pml4),
            (caller, table_level::directory_pointer, 0, parent_slot),
            (candidate, table_level::directory, 4, indexes.directory),
            (candidate, table_level::leaf, address >> 21, indexes.table),
        ]
        .into_iter()
        .enumerate()
        {
            let index = table_index(owner, level, prefix)?;
            let table = owner.table_address(index).map_err(graft_error::mapping)?;
            // SAFETY: The complete check above derives every address from a
            // retained lease, without following an observed parent pointer.
            path[depth] = unsafe { memory.read_entry(table, slot) }
                .ok_or(graft_error::mapping(mapping_error::read_failed))?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests;
