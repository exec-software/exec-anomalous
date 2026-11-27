//! Shared physical transaction for explicitly selected mapping replacements.
//! Typed request adapters choose the kind; arbitrary permission masks are not
//! accepted. All calls preserve the enclosing retained-owner safety contract.

use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum replacement_kind {
    execute,
    write,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero(u64),
}

#[derive(Clone, Copy)]
pub(super) enum replacement_step {
    prepared,
    detached,
    changing,
    changed,
    published,
    ready,
    uncertain,
}

impl replacement_kind {
    fn phase(self, step: replacement_step) -> graft_phase {
        use replacement_step::*;
        match (self, step) {
            (Self::execute, prepared) => graft_phase::execute_prepared,
            (Self::execute, detached) => graft_phase::execute_detached,
            (Self::execute, changing) => graft_phase::execute_changing,
            (Self::execute, changed) => graft_phase::execute_changed,
            (Self::execute, published) => graft_phase::execute_published,
            (Self::execute, ready) => graft_phase::execute_ready,
            (Self::execute, uncertain) => graft_phase::execute_uncertain,
            (Self::write, prepared) => graft_phase::write_prepared,
            (Self::write, detached) => graft_phase::write_detached,
            (Self::write, changing) => graft_phase::write_changing,
            (Self::write, changed) => graft_phase::write_changed,
            (Self::write, published) => graft_phase::write_published,
            (Self::write, ready) => graft_phase::write_ready,
            (Self::write, uncertain) => graft_phase::write_uncertain,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), prepared) => graft_phase::zero_prepared,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), detached) => graft_phase::zero_detached,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), changing) => graft_phase::zero_changing,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), changed) => graft_phase::zero_changed,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), published) => graft_phase::zero_published,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), ready) => graft_phase::zero_ready,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            (Self::zero(_), uncertain) => graft_phase::zero_uncertain,
        }
    }

    fn after(
        self,
        before: u64,
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        page: usize,
    ) -> u64 {
        match self {
            Self::execute => before & !paging::no_execute,
            Self::write => before | writable,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            Self::zero(base) => {
                (base + page as u64 * page_size)
                    | present
                    | writable
                    | user_accessible
                    | ownership_marker
                    | paging::no_execute
            }
        }
    }
}

pub(super) struct pending_leaf {
    pub(super) slot: usize,
    pub(super) before: u64,
    pub(super) after: u64,
}

pub(super) struct replacement_progress {
    pub(super) table_index: usize,
    pub(super) first_slot: usize,
    pub(super) page_count: usize,
    pub(super) confirmed: usize,
    pub(super) pending: Option<pending_leaf>,
}

impl replacement_progress {
    pub(super) fn complete(&self) -> bool {
        self.confirmed == self.page_count && self.pending.is_none()
    }

    pub(super) fn contains(&self, table: usize, slot: usize) -> bool {
        table == self.table_index
            && slot >= self.first_slot
            && slot < self.first_slot + self.page_count
    }

    pub(super) fn expected(
        &self,
        kind: replacement_kind,
        table: usize,
        slot: usize,
        before: u64,
        allow_pending: bool,
    ) -> Result<(u64, Option<u64>), graft_error> {
        if table != self.table_index {
            return Ok((before, None));
        }
        if slot >= self.first_slot && slot < self.first_slot + self.confirmed {
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            let after = kind.after(before, slot - self.first_slot);
            #[cfg(not(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            )))]
            let after = kind.after(before);
            return Ok((after, None));
        }
        let alternative =
            if let Some(pending) = self.pending.as_ref().filter(|pending| pending.slot == slot) {
                #[cfg(any(
                    feature = "source_mapping_zero_test",
                    all(
                        feature = "linux_loader_entry_test",
                        not(feature = "source_mapping_execute_test")
                    )
                ))]
                let page = slot
                    .checked_sub(self.first_slot)
                    .filter(|page| *page < self.page_count)
                    .ok_or(graft_error::invalid_geometry)?;
                #[cfg(any(
                    feature = "source_mapping_zero_test",
                    all(
                        feature = "linux_loader_entry_test",
                        not(feature = "source_mapping_execute_test")
                    )
                ))]
                let after = kind.after(pending.before, page);
                #[cfg(not(any(
                    feature = "source_mapping_zero_test",
                    all(
                        feature = "linux_loader_entry_test",
                        not(feature = "source_mapping_execute_test")
                    )
                )))]
                let after = kind.after(pending.before);
                if pending.before & !accessed != before || pending.after != after {
                    return Err(graft_error::invalid_geometry);
                }
                allow_pending.then_some(pending.after & !accessed)
            } else {
                None
            };
        Ok((before, alternative))
    }
}

impl pdpt_graft {
    fn replacement_progress(
        &self,
        kind: replacement_kind,
    ) -> Result<&replacement_progress, graft_error> {
        match kind {
            replacement_kind::execute => self.execute.as_ref().map(|state| &state.progress),
            replacement_kind::write => self.write.as_ref().map(|state| &state.progress),
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            replacement_kind::zero(_) => self.zero.as_ref().map(|state| &state.progress),
        }
        .ok_or(graft_error::invalid_state)
    }

    fn replacement_progress_mut(
        &mut self,
        kind: replacement_kind,
    ) -> Result<&mut replacement_progress, graft_error> {
        match kind {
            replacement_kind::execute => self.execute.as_mut().map(|state| &mut state.progress),
            replacement_kind::write => self.write.as_mut().map(|state| &mut state.progress),
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            replacement_kind::zero(_) => self.zero.as_mut().map(|state| &mut state.progress),
        }
        .ok_or(graft_error::invalid_state)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_replacement(
        &self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &impl mapping_memory,
        epoch: u64,
        step: replacement_step,
    ) -> Result<(), graft_error> {
        if self.phase != kind.phase(step) || epoch == 0 {
            return Err(graft_error::invalid_state);
        }
        match kind {
            replacement_kind::execute => self.check_execute_metadata(epoch)?,
            replacement_kind::write => self.check_write_metadata(epoch)?,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            replacement_kind::zero(base) => self.check_zero_metadata(epoch, base)?,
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

    /// The typed adapter's ownership/exclusion contract covers every store.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn replacement_detach(
        &mut self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            kind,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::prepared,
        )?;
        self.phase = kind.phase(replacement_step::uncertain);
        // SAFETY: All consumers are barred; both exact owners remain retained.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        // SAFETY: Only the independently owned exact caller edge is addressed.
        if !unsafe { memory.write_entry(self.parent_table, parent_slot, 0) }
            || unsafe { memory.read_entry(self.parent_table, parent_slot) } != Some(0)
        {
            return Err(graft_error::replacement_unknown);
        }
        // SAFETY: Recheck complete detached trees before advancing progress.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = kind.phase(replacement_step::detached);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn replacement_detach_invalidation(
        &mut self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            kind,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::detached,
        )?;
        self.phase = kind.phase(replacement_step::uncertain);
        // SAFETY: The unsafe typed caller asserts actual invalidation completed.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = kind.phase(replacement_step::changing);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn replacement_next_leaf(
        &mut self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            kind,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::changing,
        )?;
        self.phase = kind.phase(replacement_step::uncertain);
        // SAFETY: Complete recorded prefix and both inactive owners are retained.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        let progress = self.replacement_progress(kind)?;
        if progress.pending.is_some() || progress.confirmed >= progress.page_count {
            return Err(graft_error::invalid_state);
        }
        let index = progress.table_index;
        let slot = progress.first_slot + progress.confirmed;
        let table = candidate
            .table_address(index)
            .map_err(graft_error::mapping)?;
        let expected = self.candidate_expectation(candidate, index, slot, false)?;
        // SAFETY: Table address derives from a retained lease, never a read PTE.
        let before = unsafe { memory.read_entry(table, slot) }
            .filter(|actual| expected.matches(*actual))
            .ok_or(graft_error::mapping(mapping_error::read_failed))?;
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let after = kind.after(before, progress.confirmed);
        #[cfg(not(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        )))]
        let after = kind.after(before);
        // A false return can follow an effective store. Retain this one attempt
        // before calling the backend, and retain it if either observation fails.
        self.replacement_progress_mut(kind)?.pending = Some(pending_leaf {
            slot,
            before,
            after,
        });
        // SAFETY: The exact bounded leaf is detached and invalidated. The
        // selected replacement changes only its authorized flags/backing.
        if !unsafe { memory.write_entry(table, slot, after) }
            || unsafe { memory.read_entry(table, slot) } != Some(after)
        {
            return Err(graft_error::replacement_unknown);
        }
        let progress = self.replacement_progress_mut(kind)?;
        progress.confirmed += 1;
        progress.pending = None;
        // SAFETY: Complete readback-confirmed prefix remains exclusively owned.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        self.phase = kind.phase(if self.replacement_progress(kind)?.complete() {
            replacement_step::changed
        } else {
            replacement_step::changing
        });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn replacement_publish(
        &mut self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            kind,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::changed,
        )?;
        self.phase = kind.phase(replacement_step::uncertain);
        // SAFETY: All original owners and complete changed tree remain retained.
        unsafe { self.verify_composition(caller, candidate, memory, false, false) }?;
        // SAFETY: Exact owned caller edge, verified absent before publication.
        if !unsafe { memory.write_entry(self.parent_table, parent_slot, self.directory_entry) }
            || unsafe { memory.read_entry(self.parent_table, parent_slot) }
                != Some(self.directory_entry)
        {
            return Err(graft_error::replacement_unknown);
        }
        // SAFETY: Publication alone cannot select either inactive root.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        self.phase = kind.phase(replacement_step::published);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn replacement_publish_invalidation(
        &mut self,
        kind: replacement_kind,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        self.check_replacement(
            kind,
            caller,
            candidate,
            allocator,
            memory,
            epoch,
            replacement_step::published,
        )?;
        self.phase = kind.phase(replacement_step::uncertain);
        // SAFETY: Typed caller asserts actual invalidation; every consumer stays barred.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }?;
        self.phase = kind.phase(replacement_step::ready);
        Ok(())
    }
}
