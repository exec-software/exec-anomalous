//! Physical RW/NX replacement over a disjoint initialized private prefix.
//! Readiness remains fenced until an actual sealed owner commits the reply.
//! Metadata validates shape/correlation, never source or scheduler authority.

use super::replacement::{replacement_kind, replacement_progress, replacement_step};
use super::*;
use anomalous_veil_protocol::source_mapping_execute::source_mapping_retained_context;
use anomalous_veil_protocol::source_mapping_write::source_mapping_write_request;

pub(super) struct write_state {
    pub(super) epoch: u64,
    pub(super) execute_epoch: u64,
    pub(super) retained: source_mapping_retained_context,
    pub(super) request: source_mapping_write_request,
    pub(super) progress: replacement_progress,
    // Historical use, independent of later detachment/withdrawal. Only the
    // sealed activation owner's exact completion may admit actual use.
    pub(super) admitted: bool,
    // Shifted source bytes must be copied and read back before any W leaf.
    pub(super) populated: bool,
}

impl write_state {
    pub(super) fn expected(
        &self,
        table: usize,
        slot: usize,
        before: u64,
        allow_pending: bool,
    ) -> Result<(u64, Option<u64>), graft_error> {
        self.progress
            .expected(replacement_kind::write, table, slot, before, allow_pending)
    }

    pub(super) fn permits_dirty(&self, table: usize, slot: usize) -> bool {
        self.admitted && self.progress.complete() && self.progress.contains(table, slot)
    }
}

/// A verified borrowed composition for a separately authenticated source read.
/// It carries no ownership transfer and cannot be made from numeric extents.
/// The caller must preserve the physical alias, root and excluded state while
/// consuming this view; no allocator or mapping mutation can borrow these owners.
pub(in crate::arch::x86_64) struct retained_content_view<'a, 'ledger> {
    graft: &'a pdpt_graft,
    caller: &'a staged_mapping,
    candidate: &'a staged_mapping,
    allocator: &'a frame_allocator<'ledger>,
    retained: source_mapping_retained_context,
}

impl<'a, 'ledger> retained_content_view<'a, 'ledger> {
    pub(in crate::arch::x86_64) fn mapping(&self) -> &'a staged_mapping {
        self.candidate
    }
    pub(in crate::arch::x86_64) fn caller_mapping(&self) -> &'a staged_mapping {
        self.caller
    }
    pub(in crate::arch::x86_64) fn allocator(&self) -> &'a frame_allocator<'ledger> {
        self.allocator
    }
    pub(in crate::arch::x86_64) fn retained_context(&self) -> source_mapping_retained_context {
        self.retained
    }

    /// Initialized replacement coordinates, distinct from later mutable admission.
    pub(in crate::arch::x86_64) fn initialized_replacement(
        &self,
    ) -> Option<source_mapping_write_request> {
        self.graft
            .write
            .as_ref()
            .filter(|state| state.populated)
            .map(|state| state.request)
    }

    pub(in crate::arch::x86_64) fn pending_replacement(
        &self,
    ) -> Option<source_mapping_write_request> {
        self.graft
            .write
            .as_ref()
            .filter(|state| !state.populated)
            .map(|state| state.request)
    }

    /// Offset and length derive solely from retained admitted state. The source
    /// itself is always immutable, including this destination's mutable window.
    pub(in crate::arch::x86_64) fn mutable_destination_interval(&self) -> Option<(u64, u64)> {
        self.graft
            .write
            .as_ref()
            .filter(|state| state.admitted && state.progress.complete())
            .map(|state| {
                (
                    state.request.destination_offset(),
                    state.request.byte_length(),
                )
            })
    }
}

impl pdpt_graft {
    /// Fence one subsequent RO/NX to RW/NX transaction after committed RX.
    /// No allocation or physical mutation occurs until later methods. Only one
    /// fully initialized, disjoint interval within one leaf table is supported.
    ///
    /// # Safety
    /// The activation owner authenticates the fresh suspended caller, complete
    /// saved frame, genuine immutable source and exclusive private destination.
    /// Both mappings and source remain retained under one authentic allocator,
    /// independent alias, sole-BSP IF-clear/NMI-masked exclusion, no PCID/global
    /// translations. It has revoked all consumers before entry and keeps them
    /// barred through uncertainty and readiness. The nonzero epoch is globally
    /// fresh outside this receipt. Shape metadata establishes none of those facts.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn begin_write(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        retained: source_mapping_retained_context,
        request: source_mapping_write_request,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let execute = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if self.phase != graft_phase::published
            || !self.hardware_admitted
            || self.write.is_some()
            || !execute.progress.complete()
            || epoch <= execute.epoch
        {
            return Err(graft_error::invalid_state);
        }
        if retained != execute.retained
            || request.previous_execute() != execute.request
            || source_mapping_write_request::decode(
                request.sequence(),
                retained.binding(),
                retained,
                execute.request,
                request.words(),
            ) != Ok(request)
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
        // SAFETY: Authentic original owners, allocator and source remain held.
        unsafe { self.verify_composed(caller, candidate, memory) }?;
        let index = table_index(candidate, table_level::leaf, request.base() >> 21)?;
        let first_slot = paging::indexes(request.base()).table;
        if first_slot + request.page_count() as usize > entries_per_table {
            return Err(graft_error::invalid_geometry);
        }
        self.write = Some(write_state {
            epoch,
            execute_epoch: execute.epoch,
            retained,
            request,
            progress: replacement_progress {
                table_index: index,
                first_slot,
                page_count: request.page_count() as usize,
                confirmed: 0,
                pending: None,
            },
            admitted: false,
            populated: request.source_offset() == request.destination_offset(),
        });
        self.phase = graft_phase::write_prepared;
        Ok(())
    }

    pub(super) fn check_write_metadata(&self, epoch: u64) -> Result<(), graft_error> {
        if self.write.as_ref().is_some_and(|state| state.admitted) {
            return Err(graft_error::invalid_state);
        }
        self.validate_write_metadata(epoch)
    }

    pub(super) fn validate_write_metadata(&self, epoch: u64) -> Result<(), graft_error> {
        let state = self.write.as_ref().ok_or(graft_error::invalid_state)?;
        let execute = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if state.epoch != epoch
            || epoch == 0
            || state.execute_epoch != execute.epoch
            || epoch <= execute.epoch
            || !execute.progress.complete()
        {
            return Err(graft_error::invalid_state);
        }
        if state.retained != execute.retained
            || state.request.previous_execute() != execute.request
            || source_mapping_write_request::decode(
                state.request.sequence(),
                state.retained.binding(),
                state.retained,
                execute.request,
                state.request.words(),
            ) != Ok(state.request)
            || state.progress.page_count != state.request.page_count() as usize
        {
            return Err(graft_error::invalid_geometry);
        }
        Ok(())
    }

    /// Advance the bounded write transaction while retaining both owners.
    ///
    /// # Safety
    /// The complete `begin_write` ownership/exclusion contract remains in force.
    /// All consumers remain revoked after every possible edge-store outcome.
    pub(in crate::arch::x86_64) unsafe fn write_detach(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: Typed caller establishes actual lifetime and invalidation obligations.
        unsafe {
            self.replacement_detach(
                replacement_kind::write,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Advance the bounded write transaction while retaining both owners.
    ///
    /// # Safety
    /// The complete `begin_write` ownership/exclusion contract remains in force.
    /// Actual detachment invalidation has completed; no stale consumer remains.
    pub(in crate::arch::x86_64) unsafe fn confirm_write_detach_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: Typed caller establishes actual lifetime and invalidation obligations.
        unsafe {
            self.replacement_detach_invalidation(
                replacement_kind::write,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Initialize shifted source bytes only after the parent is detached and its
    /// translations invalidated. Copy authority is confined to the existing
    /// private candidate, never the sealed source or executable interval.
    ///
    /// # Safety
    /// The complete begin_write exclusion/ownership contract remains in force.
    /// The independently authenticated source and both scratch buffers remain
    /// disjoint from all caller/candidate allocations. A failed physical copy
    /// quarantines the retained transaction; it does not roll back bytes.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn populate_write_source(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut (impl mapping_memory + crate::arch::x86_64::owned_source::source_memory),
        reader: &crate::arch::x86_64::owned_source::sealed_source_reader<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            replacement_kind::write,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::changing,
        )?;
        let state = self.write.as_ref().ok_or(graft_error::invalid_state)?;
        if state.populated || state.progress.confirmed != 0 || state.progress.pending.is_some() {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Detached owner composition and all genuine leases remain held.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        let view = retained_content_view {
            graft: self,
            caller,
            candidate,
            allocator,
            retained: state.retained,
        };
        // SAFETY: The typed view binds the fully checked inactive transaction;
        // the source adapter preflights complete original bytes before writing.
        let result = unsafe {
            crate::arch::x86_64::runtime_source_mapping::retained::populate_retained_write(
                view, reader, memory, scratch,
            )
        };
        if result.is_err() {
            self.phase = graft_phase::write_uncertain;
            return Err(graft_error::replacement_unknown);
        }
        self.write
            .as_mut()
            .ok_or(graft_error::invalid_state)?
            .populated = true;
        Ok(())
    }

    /// Advance the bounded write transaction while retaining both owners.
    ///
    /// # Safety
    /// The complete `begin_write` ownership/exclusion contract remains in force.
    /// Detached invalidation completed; only the next owned W bit may change.
    pub(in crate::arch::x86_64) unsafe fn write_next_leaf(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        if !self.write.as_ref().is_some_and(|state| state.populated) {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Typed caller establishes actual lifetime and invalidation obligations.
        unsafe {
            self.replacement_next_leaf(
                replacement_kind::write,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Advance the bounded write transaction while retaining both owners.
    ///
    /// # Safety
    /// The complete `begin_write` ownership/exclusion contract remains in force.
    /// All six/source-selected leaves are verified; publication cannot admit use.
    pub(in crate::arch::x86_64) unsafe fn publish_write(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: Typed caller establishes actual lifetime and invalidation obligations.
        unsafe {
            self.replacement_publish(
                replacement_kind::write,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Advance the bounded write transaction while retaining both owners.
    ///
    /// # Safety
    /// The complete `begin_write` ownership/exclusion contract remains in force.
    /// Actual post-publication invalidation completed; readiness remains fenced.
    pub(in crate::arch::x86_64) unsafe fn confirm_write_publish_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        // SAFETY: Typed caller establishes actual lifetime and invalidation obligations.
        unsafe {
            self.replacement_publish_invalidation(
                replacement_kind::write,
                caller,
                candidate,
                allocator,
                memory,
                epoch,
            )
        }
    }

    /// Verify complete ready permissions while retaining every consumer fence.
    ///
    /// # Safety
    /// The full `begin_write` contract remains in force, including actual
    /// invalidation and revoked consumers. This grants no copy/root authority.
    pub(in crate::arch::x86_64) unsafe fn verify_write_ready(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        self.check_replacement(
            replacement_kind::write,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::ready,
        )?;
        if !self
            .write
            .as_ref()
            .is_some_and(|state| state.populated && state.progress.complete())
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: Every owner and exact composed tree remains inactive and retained.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    /// Repeat complete verification while the sealed owner retains its genuine
    /// allocator and source bindings without an intervening allocation/dispatch.
    ///
    /// # Safety
    /// All authentic ownership/source bindings and the complete saved frame
    /// checked by `verify_write_ready` remain continuously retained. No owner,
    /// allocator, table, alias or consumer state can change before exact commit.
    pub(in crate::arch::x86_64) unsafe fn verify_write_committable(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::write_ready {
            return Err(graft_error::invalid_state);
        }
        self.check_write_metadata(epoch)?;
        if !self
            .write
            .as_ref()
            .is_some_and(|state| state.populated && state.progress.complete())
        {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: The sealed owner preserves every authentic retained binding.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    /// Open consumers after the actual sealed reply and RAX-only frame commit.
    /// The epoch alone is correlation, never this completion authority.
    ///
    /// # Safety
    /// The activation owner consumed its actual prepared scheduler reply and
    /// private one-use full-frame ticket, verified RAX alone changed, and held
    /// source/allocator/mapping/alias bindings continuously since complete
    /// ready and strict initial-byte verification. Sole BSP, IF clear/NMI masked,
    /// independent current root, no PCID/global translations; both required
    /// invalidations completed. Failure keeps all owners retained and bars any
    /// caller selection. This method creates no scheduler or byte authority.
    pub(in crate::arch::x86_64) unsafe fn commit_write_use(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<u64, graft_error> {
        // SAFETY: Actual sealed owner establishes all precommit bindings above.
        let root = unsafe { self.verify_write_committable(caller, candidate, memory, epoch) }?;
        self.write
            .as_mut()
            .ok_or(graft_error::invalid_state)?
            .admitted = true;
        self.phase = graft_phase::published;
        Ok(root)
    }

    /// Create a private view only after complete same-allocator/tree validation.
    /// Byte equality is deliberately checked by the separate source adapter.
    ///
    /// # Safety
    /// Caller, candidate and source lifetimes, independent physical alias and
    /// sole-BSP IF/NMI exclusion remain live until the view is consumed. No root
    /// selection, physical mutation, allocator mutation or invalidation may
    /// intervene. Both roots stay inactive. Terminal phases are observations
    /// only and do not reopen consumers or grant any right to release a lease.
    pub(in crate::arch::x86_64) unsafe fn verify_retained_content<'a, 'ledger>(
        &'a self,
        caller: &'a staged_mapping,
        candidate: &'a staged_mapping,
        allocator: &'a frame_allocator<'ledger>,
        memory: &mut impl mapping_memory,
    ) -> Result<retained_content_view<'a, 'ledger>, graft_error> {
        let execute = self.execute.as_ref().ok_or(graft_error::invalid_state)?;
        if !self.hardware_admitted || !execute.progress.complete() {
            return Err(graft_error::invalid_state);
        }
        if let Some(write) = self.write.as_ref() {
            self.validate_write_metadata(write.epoch)?;
            if write.admitted && !write.progress.complete() {
                return Err(graft_error::invalid_state);
            }
        }
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        let (published, pending) = match self.phase {
            graft_phase::published => (true, false),
            graft_phase::write_ready => {
                let write = self.write.as_ref().ok_or(graft_error::invalid_state)?;
                self.check_write_metadata(write.epoch)?;
                if !write.progress.complete() {
                    return Err(graft_error::invalid_state);
                }
                (true, false)
            }
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            graft_phase::zero_ready => {
                self.check_current_zero_ready()?;
                (true, false)
            }
            graft_phase::detached | graft_phase::withdrawn => (false, true),
            _ => return Err(graft_error::invalid_state),
        };
        // SAFETY: Exact owner-derived tree validation precedes the borrowed view.
        unsafe { self.verify_composition(caller, candidate, memory, published, pending) }?;
        Ok(retained_content_view {
            graft: self,
            caller,
            candidate,
            allocator,
            retained: execute.retained,
        })
    }
}

#[cfg(test)]
#[path = "../../runtime_source_mapping/retained/tests.rs"]
mod retained_byte_tests;
