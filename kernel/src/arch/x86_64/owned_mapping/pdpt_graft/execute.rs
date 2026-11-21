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

struct pending_leaf {
    slot: usize,
    before: u64,
    after: u64,
}

pub(super) struct execute_state {
    epoch: u64,
    // Retain the exact metadata with the transaction; neither value establishes
    // source ownership or authentication of a globally fresh invocation.
    retained: source_mapping_retained_context,
    request: source_mapping_execute_request,
    table_index: usize,
    first_slot: usize,
    confirmed: usize,
    pending: Option<pending_leaf>,
}

impl execute_state {
    pub(super) fn expected(
        &self,
        table: usize,
        slot: usize,
        original: u64,
        allow_pending: bool,
    ) -> Result<(u64, Option<u64>), graft_error> {
        if table != self.table_index {
            return Ok((original, None));
        }
        if slot >= self.first_slot && slot < self.first_slot + self.confirmed {
            return Ok((original & !paging::no_execute, None));
        }
        let alternative =
            if let Some(pending) = self.pending.as_ref().filter(|pending| pending.slot == slot) {
                if pending.before & !accessed != original
                    || pending.after != pending.before & !paging::no_execute
                {
                    return Err(graft_error::invalid_geometry);
                }
                allow_pending.then_some(pending.after & !accessed)
            } else {
                None
            };
        Ok((original, alternative))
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
        if self.phase != graft_phase::published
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
            table_index: index,
            first_slot,
            confirmed: 0,
            pending: None,
        });
        self.phase = graft_phase::execute_prepared;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn check_execute(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &impl mapping_memory,
        epoch: u64,
        phase: graft_phase,
    ) -> Result<(), graft_error> {
        let state = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if self.phase != phase || state.epoch != epoch || epoch == 0 {
            return Err(graft_error::invalid_state);
        }
        if source_mapping_execute_request::decode(
            state.request.sequence(),
            state.retained.binding(),
            state.retained,
            state.request.words(),
        ) != Ok(state.request)
        {
            return Err(graft_error::invalid_geometry);
        }
        self.validate_identity(caller, candidate)?;
        require_inactive(caller, candidate, memory)?;
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        Ok(())
    }

    /// Remove the external edge for reconfiguration, without ending ownership.
    /// Any attempted edge store/readback failure is terminal-only uncertainty.
    ///
    /// # Safety
    /// The full `begin_execute` exclusion/ownership contract remains in force.
    /// No caller or saved continuation can run, even on a failed return. Retain
    /// both owners and source until explicit terminal withdrawal and cleanup.
    pub(in crate::arch::x86_64) unsafe fn execute_detach(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_prepared,
        )?;
        self.phase = graft_phase::execute_uncertain;
        // SAFETY: No consumer is runnable and both exact trees remain retained.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        // SAFETY: Only the independently owned exact caller edge is addressed.
        if !unsafe { memory.write_entry(self.parent_table, parent_slot, 0) }
            || unsafe { memory.read_entry(self.parent_table, parent_slot) } != Some(0)
        {
            return Err(graft_error::replacement_unknown);
        }
        // SAFETY: Verify the entire original caller and unchanged candidate.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = graft_phase::execute_detached;
        Ok(())
    }

    /// Advance only after actual detachment invalidation, never a terminal release.
    ///
    /// # Safety
    /// The `begin_execute` contract holds. An independent root is current and
    /// the activation owner has completed all required invalidation after edge
    /// removal. No stale hardware/software consumer can reach candidate storage.
    /// This method verifies memory; it does not execute an invalidation itself.
    pub(in crate::arch::x86_64) unsafe fn confirm_execute_detach_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_detached,
        )?;
        self.phase = graft_phase::execute_uncertain;
        // SAFETY: Caller asserted completed invalidation with all owners held.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = graft_phase::execute_changing;
        Ok(())
    }

    /// Replace exactly the next leaf and independently read it back. Full trees
    /// are verified before and after; no local table-sized scratch is allocated.
    ///
    /// # Safety
    /// The complete `begin_execute` contract and detached invalidation hold.
    /// All consumers remain revoked and candidate storage is exclusively held.
    /// Failure forbids retry/resume; only terminal detachment may follow.
    pub(in crate::arch::x86_64) unsafe fn execute_next_leaf(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_changing,
        )?;
        self.phase = graft_phase::execute_uncertain;
        // SAFETY: The exact completed prefix is immutable during this check.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        let state = self.execute.as_ref().unwrap();
        if state.pending.is_some() || state.confirmed >= state.request.page_count() as usize {
            return Err(graft_error::invalid_state);
        }
        let index = state.table_index;
        let slot = state.first_slot + state.confirmed;
        let table = candidate
            .table_address(index)
            .map_err(graft_error::mapping)?;
        let expected = self.candidate_expectation(candidate, index, slot, false)?;
        // SAFETY: Address is derived from candidate lease, not an observed PTE.
        let before = unsafe { memory.read_entry(table, slot) }
            .filter(|actual| expected.matches(*actual))
            .ok_or(graft_error::mapping(mapping_error::read_failed))?;
        let after = before & !paging::no_execute;
        // Record before calling the fallible physical backend: false may still
        // mean the store took effect, and readback may fail after a true store.
        self.execute.as_mut().unwrap().pending = Some(pending_leaf {
            slot,
            before,
            after,
        });
        // SAFETY: Detached, invalidated, exclusively owned leaf; only NX changes.
        if !unsafe { memory.write_entry(table, slot, after) }
            || unsafe { memory.read_entry(table, slot) } != Some(after)
        {
            return Err(graft_error::replacement_unknown);
        }
        let state = self.execute.as_mut().unwrap();
        state.confirmed += 1;
        state.pending = None;
        // SAFETY: Known exact store/readback advances only this one-leaf prefix.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = if self.execute.as_ref().unwrap().confirmed
            == self.execute.as_ref().unwrap().request.page_count() as usize
        {
            graft_phase::execute_changed
        } else {
            graft_phase::execute_changing
        };
        Ok(())
    }

    /// Republish the exact edge after complete detached RX-tree verification.
    /// Publication and its following invalidation still grant no consumer use.
    ///
    /// # Safety
    /// The `begin_execute` contract holds. All original owners, source and
    /// allocator bindings remain unchanged and all consumers remain revoked.
    pub(in crate::arch::x86_64) unsafe fn publish_execute(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_changed,
        )?;
        self.phase = graft_phase::execute_uncertain;
        // SAFETY: Complete prefix and every neighbour/private ancestor are held.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        // SAFETY: Exact retained caller slot, verified absent before publication.
        if !unsafe { memory.write_entry(self.parent_table, parent_slot, self.directory_entry) }
            || unsafe { memory.read_entry(self.parent_table, parent_slot) }
                != Some(self.directory_entry)
        {
            return Err(graft_error::replacement_unknown);
        }
        // SAFETY: Publication cannot select either inactive root.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        self.phase = graft_phase::execute_published;
        Ok(())
    }

    /// Record post-publication invalidation and complete verification. The ready
    /// state is deliberately NOT accepted by copies or root-selection validators.
    ///
    /// # Safety
    /// The `begin_execute` contract holds and the activation owner has completed
    /// actual required invalidation after publication under the same exclusion.
    /// All consumers and saved frames remain barred pending a future fresh,
    /// sealed, one-use completion. This method itself performs no invalidation.
    pub(in crate::arch::x86_64) unsafe fn confirm_execute_publish_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_published,
        )?;
        self.phase = graft_phase::execute_uncertain;
        // SAFETY: Both trees and invalidated consumer state are retained.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        self.phase = graft_phase::execute_ready;
        Ok(())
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
        self.check_execute(
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            graft_phase::execute_ready,
        )?;
        let state = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if state.confirmed != state.request.page_count() as usize || state.pending.is_some() {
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
            || state.confirmed != state.request.page_count() as usize
            || state.pending.is_some()
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Activation owner preserves every admitted binding and alias.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    pub(in crate::arch::x86_64) fn committed_execute_contains(&self, address: u64) -> bool {
        self.phase == graft_phase::published
            && self.execute.as_ref().is_some_and(|state| {
                state.pending.is_none()
                    && state.confirmed == state.request.page_count() as usize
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
        if !matches!(
            self.phase,
            graft_phase::execute_ready | graft_phase::published
        ) || self.execute.is_none()
            || address < window_base
            || address >= self.populated_end
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Observe only an exact, completely verified inactive composition.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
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
