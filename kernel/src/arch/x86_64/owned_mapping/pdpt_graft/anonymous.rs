//! Independently owned anonymous directories beside a published graft.
//! Only the new caller PDPT edge changes. The private candidate root never runs.

use super::*;
use crate::arch::x86_64::mapping_plan::user_address_limit;

const dirty: u64 = 1 << 6;
const directory_bytes: u64 = 1 << 30;
const anonymous_permissions: paging::page_permissions = paging::page_permissions {
    user: true,
    writable: true,
    executable: false,
};

#[derive(Clone, Copy)]
pub(in crate::arch::x86_64) struct owners<'a> {
    pub caller: &'a staged_mapping,
    pub primary: &'a pdpt_graft,
    pub primary_mapping: &'a staged_mapping,
    pub anonymous: &'a staged_mapping,
    // Published siblings in admission order. Only the Android fixture may
    // retain both state and guarded stacks beside its newest page.
    #[cfg(any(test, feature = "android_linker_test"))]
    pub oldest: Option<(&'a anonymous_graft, &'a staged_mapping)>,
    pub older: Option<(&'a anonymous_graft, &'a staged_mapping)>,
}

impl<'a> owners<'a> {
    fn predecessors(self) -> impl Iterator<Item = (&'a anonymous_graft, &'a staged_mapping)> {
        [
            #[cfg(any(test, feature = "android_linker_test"))]
            self.oldest,
            self.older,
        ]
        .into_iter()
        .flatten()
    }

    fn independent_root(self, memory: &impl mapping_memory) -> Result<(), graft_error> {
        require_inactive(self.caller, self.primary_mapping, memory)?;
        for (_, older) in self.predecessors() {
            require_inactive(self.caller, older, memory)?;
        }
        require_inactive(self.caller, self.anonymous, memory)
    }

    pub(in crate::arch::x86_64) fn verify_leases(
        self,
        allocator: &frame_allocator<'_>,
    ) -> Result<(), graft_error> {
        for owner in [self.caller, self.primary_mapping, self.anonymous] {
            owner
                .verify_ownership(allocator)
                .map_err(graft_error::mapping)?;
        }
        require_disjoint(self.caller, self.anonymous)?;
        for (_, older) in self.predecessors() {
            older
                .verify_ownership(allocator)
                .map_err(graft_error::mapping)?;
            require_disjoint(self.caller, older)?;
            require_disjoint(self.primary_mapping, older)?;
            require_disjoint(older, self.anonymous)?;
        }
        #[cfg(any(test, feature = "android_linker_test"))]
        if let (Some((_, oldest)), Some((_, older))) = (self.oldest, self.older) {
            require_disjoint(oldest, older)?;
        }
        require_disjoint(self.primary_mapping, self.anonymous)
    }
}

pub(in crate::arch::x86_64) enum copy_origin {
    current_caller,
    suspended_under(u64),
}

#[must_use = "retain all grafts and owners until withdrawal and invalidation succeed"]
pub(in crate::arch::x86_64) struct anonymous_graft {
    window: core::ops::Range<u64>,
    caller_tables: physical_range,
    primary_edge: u64,
    older_edge: Option<u64>,
    tables: physical_range,
    data: physical_range,
    edge: directory_edge,
    phase: graft_phase,
    admitted: bool,
    // The plan and its complete data lease stay intact. Only this prefix of
    // this window is unavailable to hardware and checked copies.
    #[cfg(any(test, feature = "android_linker_test"))]
    guard_pages: u16,
}

impl anonymous_graft {
    pub(in crate::arch::x86_64) const fn phase(&self) -> graft_phase {
        self.phase
    }

    /// Bind a fully populated RW/NX candidate built with a verified clear.
    /// No table changes here. Only an empty sibling PDPT slot is eligible.
    ///
    /// # Safety
    /// Retain every owner and its ledger, the independent physical alias,
    /// and an inactive caller under exclusive execution control. If the
    /// primary has replacement backing, its additional leases stay retained.
    pub(in crate::arch::x86_64) unsafe fn prepare(
        owners: owners<'_>,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<Self, graft_error> {
        owners.independent_root(memory)?;
        owners.verify_leases(allocator)?;
        let (window, edge) = Self::geometry(owners)?;
        let graft = Self {
            window,
            caller_tables: owners
                .caller
                .table_range()
                .ok_or(graft_error::owner_mismatch)?,
            primary_edge: owners.primary.directory_entry,
            older_edge: owners.older.map(|(older, _)| older.edge.entry),
            tables: owners
                .anonymous
                .table_range()
                .ok_or(graft_error::owner_mismatch)?,
            data: owners
                .anonymous
                .data_range(0)
                .ok_or(graft_error::owner_mismatch)?,
            edge,
            phase: graft_phase::prepared,
            admitted: false,
            #[cfg(any(test, feature = "android_linker_test"))]
            guard_pages: 0,
        };
        // SAFETY: All inactive retained mapping owners are authenticated.
        unsafe { graft.verify_tables(owners, memory, false) }?;
        Ok(graft)
    }

    fn geometry(
        owners: owners<'_>,
    ) -> Result<(core::ops::Range<u64>, directory_edge), graft_error> {
        let candidate = owners.anonymous;
        let region = candidate
            .plan
            .regions()
            .next()
            .ok_or(graft_error::invalid_geometry)?;
        let window = region.extent().start()..region.extent().end();
        let slot = paging::indexes(window.start).directory_pointer;
        #[cfg(any(test, feature = "android_linker_test"))]
        if owners.oldest.is_some()
            && (owners.primary.kind != graft_kind::anonymous
                || owners
                    .older
                    .is_none_or(|(stack, _)| stack.guard_length() == 0)
                || window.end - window.start != page_size)
        {
            return Err(graft_error::invalid_geometry);
        }
        if !candidate.is_ready()
            || candidate.residency.is_some()
            || candidate.hardware_used
            || candidate.tables_cleared
            || candidate.plan.regions().count() != 1
            || candidate.plan.reservations().next().is_some()
            || region.permissions() != anonymous_permissions
            || window.start == 0
            || window.end > 1 << 39
            || window.start / directory_bytes != (window.end - 1) / directory_bytes
            || slot == parent_slot
            || owners
                .predecessors()
                .any(|(older, _)| older.edge.slot == slot)
            || owners.caller.plan.regions().any(|region| {
                window.start < region.extent().end() && region.extent().start() < window.end
            })
            || owners
                .caller
                .plan
                .reservations()
                .any(|region| window.start < region.end() && region.start() < window.end)
        {
            return Err(graft_error::invalid_geometry);
        }
        let parent = table_index(owners.caller, table_level::directory_pointer, 0)?;
        let private_parent = table_index(candidate, table_level::directory_pointer, 0)?;
        let directory = table_index(candidate, table_level::directory, slot as u64)?;
        let entry = candidate
            .table_address(directory)
            .map_err(graft_error::mapping)?
            | present
            | writable
            | user_accessible
            | ownership_marker;
        if owners
            .caller
            .expected_entry(parent, slot)
            .map_err(graft_error::mapping)?
            != 0
            || candidate
                .expected_entry(private_parent, slot)
                .map_err(graft_error::mapping)?
                != entry
        {
            return Err(graft_error::invalid_geometry);
        }
        Ok((
            window,
            directory_edge {
                table: owners
                    .caller
                    .table_address(parent)
                    .map_err(graft_error::mapping)?,
                slot,
                entry,
                permitted: 0,
            },
        ))
    }

    fn verify_identity(&self, owners: owners<'_>) -> Result<directory_edge, graft_error> {
        if owners.primary.phase != graft_phase::published || !owners.primary.hardware_admitted {
            return Err(graft_error::invalid_state);
        }
        owners
            .primary
            .validate_identity(owners.caller, owners.primary_mapping)?;
        let mut previous = None;
        for (older, mapping) in owners.predecessors() {
            if older.phase != graft_phase::published || !older.admitted {
                return Err(graft_error::invalid_state);
            }
            // Each admitted graft binds its immediate predecessor. Replay
            // that chain from the primary to reject omissions and reordering.
            older.verify_edge(owners {
                anonymous: mapping,
                #[cfg(any(test, feature = "android_linker_test"))]
                oldest: None,
                older: previous,
                ..owners
            })?;
            previous = Some((older, mapping));
        }
        self.verify_edge(owners)
    }

    fn verify_edge(&self, owners: owners<'_>) -> Result<directory_edge, graft_error> {
        let (window, edge) = Self::geometry(owners)?;
        if window != self.window
            || edge.table != self.edge.table
            || edge.slot != self.edge.slot
            || edge.entry != self.edge.entry
            || owners.caller.table_range() != Some(self.caller_tables)
            || owners.primary.directory_entry != self.primary_edge
            || owners.older.map(|(older, _)| older.edge.entry) != self.older_edge
            || owners.anonymous.table_range() != Some(self.tables)
            || owners.anonymous.data_range(0) != Some(self.data)
        {
            return Err(graft_error::owner_mismatch);
        }
        Ok(edge)
    }

    unsafe fn verify_tables(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
        installed: bool,
    ) -> Result<u64, graft_error> {
        let edge = self.verify_identity(owners)?;
        // Only withdrawal of an admitted sibling may encounter an interrupted
        // reduction of the primary's private write permissions. Selection and
        // copies must always see the complete, confirmed primary.
        let withdrawing = self.admitted && self.phase == graft_phase::uncertain;
        // SAFETY: Every owned candidate remains held throughout this full walk.
        unsafe {
            owners
                .primary
                .verify_candidate(owners.primary_mapping, memory, withdrawing)?;
            self.verify_anonymous_tables(owners.anonymous, memory)?;
        }
        let primary = owners.primary.external_edge();
        let current = directory_edge {
            permitted: if self.admitted { accessed } else { 0 },
            ..edge
        };
        let installed = usize::from(installed);
        if let Some((older, mapping)) = owners.older {
            // SAFETY: The older edge was independently authenticated above.
            // Its full resident subtree stays live even during withdrawal.
            unsafe { older.verify_anonymous_tables(mapping, memory) }?;
            let previous = directory_edge {
                permitted: accessed,
                ..older.edge
            };
            #[cfg(any(test, feature = "android_linker_test"))]
            if let Some((oldest, mapping)) = owners.oldest {
                // SAFETY: The first sibling is also authenticated and retained.
                unsafe { oldest.verify_anonymous_tables(mapping, memory) }?;
                let first = directory_edge {
                    permitted: accessed,
                    ..oldest.edge
                };
                let edges = [primary, first, previous, current];
                // SAFETY: Only the current edge may be absent.
                return unsafe {
                    verify_caller_tree(owners.caller, memory, &edges[..3 + installed])
                };
            }
            let edges = [primary, previous, current];
            // SAFETY: Only the current edge may be absent in this composition.
            unsafe { verify_caller_tree(owners.caller, memory, &edges[..2 + installed]) }
        } else {
            let edges = [primary, current];
            // SAFETY: Both edge identities derive from the retained owners.
            unsafe { verify_caller_tree(owners.caller, memory, &edges[..1 + installed]) }
        }
    }

    unsafe fn verify_anonymous_tables(
        &self,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        candidate
            .verify_lease_geometry()
            .map_err(graft_error::mapping)?;
        for (index, node) in candidate.plan.tables().iter().enumerate() {
            let table = candidate
                .table_address(index)
                .map_err(graft_error::mapping)?;
            for (slot, baseline) in candidate.expected_table(index).enumerate() {
                let expected = baseline.map_err(graft_error::mapping)?;
                #[cfg(any(test, feature = "android_linker_test"))]
                let expected = if self.guard_pages != 0
                    && node.level() == table_level::leaf
                    && self.guarded((node.prefix() << 21) | (slot as u64 * page_size))
                {
                    // An absent entry must be exactly zero, including A/D.
                    0
                } else {
                    expected
                };
                let allowed = if self.admitted && expected & present != 0 {
                    match node.level() {
                        table_level::directory => accessed,
                        table_level::leaf => accessed | dirty,
                        table_level::root | table_level::directory_pointer => 0,
                    }
                } else {
                    0
                };
                // SAFETY: Every address derives from the retained private owner.
                let actual = unsafe { memory.read_entry(table, slot) }
                    .ok_or(graft_error::mapping(mapping_error::read_failed))?;
                if actual & !allowed != expected {
                    return Err(graft_error::mapping(mapping_error::entry_mismatch));
                }
            }
        }
        Ok(())
    }

    /// # Safety
    /// Same ownership as prepare. All possible callers are blocked. The outer
    /// runtime owner is fenced before the first store, including if it fails.
    pub(in crate::arch::x86_64) unsafe fn publish(
        &mut self,
        owners: owners<'_>,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if self.phase != graft_phase::prepared {
            return Err(graft_error::invalid_state);
        }
        owners.independent_root(memory)?;
        owners.verify_leases(allocator)?;
        // SAFETY: No concurrent publication or change to any owner is possible.
        unsafe { self.verify_tables(owners, memory, false) }?;
        self.phase = graft_phase::uncertain;
        if !unsafe { memory.write_entry(self.edge.table, self.edge.slot, self.edge.entry) }
            || unsafe { self.verify_tables(owners, memory, true) }.is_err()
        {
            return Err(graft_error::publication_unknown);
        }
        self.phase = graft_phase::published;
        Ok(())
    }

    /// # Safety
    /// The exact caller and root remain blocked until its separate prepared
    /// scheduler reply commits. This operation acquires no selection authority.
    pub(in crate::arch::x86_64) unsafe fn admit_hardware_use(
        &mut self,
        owners: owners<'_>,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::published || self.admitted {
            return Err(graft_error::invalid_state);
        }
        owners.independent_root(memory)?;
        owners.verify_leases(allocator)?;
        // SAFETY: Every candidate and the caller remain inactive and owned.
        let root = unsafe { self.verify_tables(owners, memory, true) }?;
        self.admitted = true;
        Ok(root)
    }

    /// # Safety
    /// The activation owner proves the pending scheduler reply committed and
    /// preserves every admitted allocator binding and supervisor mapping.
    pub(in crate::arch::x86_64) unsafe fn verify_selection(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::published || !self.admitted {
            return Err(graft_error::invalid_state);
        }
        owners.independent_root(memory)?;
        // SAFETY: Every involved root is inactive and the admission remains live.
        unsafe { self.verify_tables(owners, memory, true) }
    }

    #[cfg(any(test, feature = "android_linker_test"))]
    pub(in crate::arch::x86_64) fn guard_length(&self) -> u64 {
        u64::from(self.guard_pages) * page_size
    }

    #[cfg(any(test, feature = "android_linker_test"))]
    fn guarded(&self, address: u64) -> bool {
        address >= self.window.start && address - self.window.start < self.guard_length()
    }

    /// Remove a page-aligned prefix of the newest allocation from its one
    /// leaf table. Keep every lease and the original data offsets. A failed
    /// store or flush fences the caller, even if the word was already cleared.
    ///
    /// # Safety
    /// The caller and every consumer are stopped under dispatch exclusion.
    /// The invalidator must flush all cached translations on the sole BSP
    /// and preserve the independent privileged alias and current root.
    #[cfg(any(test, feature = "android_linker_test"))]
    pub(in crate::arch::x86_64) unsafe fn guard_prefix<M: mapping_memory>(
        &mut self,
        owners: owners<'_>,
        allocator: &frame_allocator<'_>,
        memory: &mut M,
        [address, bytes]: [u64; 2],
        invalidate: impl FnOnce(&mut M) -> bool,
    ) -> Result<(), graft_error> {
        if self.guard_pages != 0 || self.phase != graft_phase::published || !self.admitted {
            return Err(graft_error::invalid_state);
        }
        // This operation is only admitted on the second sibling of an
        // anonymous primary. It cannot overlap a file permission change.
        if owners.primary.kind != graft_kind::anonymous
            || owners.older.is_none()
            || owners.oldest.is_some()
            || address != self.window.start
            || bytes == 0
            || !bytes.is_multiple_of(page_size)
            || bytes >= self.window.end - self.window.start
            || address >> 21 != (address + bytes - 1) >> 21
        {
            return Err(graft_error::invalid_geometry);
        }
        owners.verify_leases(allocator)?;
        // SAFETY: The whole inactive tree is pinned until after invalidation.
        unsafe { self.verify_selection(owners, memory) }?;
        let node = table_index(owners.anonymous, table_level::leaf, address >> 21)?;
        let table = owners
            .anonymous
            .table_address(node)
            .map_err(graft_error::mapping)?;
        let first = paging::indexes(address).table;
        let pages = (bytes / page_size) as usize;
        self.phase = graft_phase::uncertain;
        for slot in first..first + pages {
            // SAFETY: The preflight proves each slot belongs to this owner.
            // All selected pages reside in the same verified leaf table.
            if !unsafe { memory.write_entry(table, slot, 0) } {
                // Preserve the exact cleared prefix for terminal withdrawal
                // if a reported failure nevertheless stored the zero.
                if unsafe { memory.read_entry(table, slot) } == Some(0) {
                    self.guard_pages += 1;
                }
                return Err(graft_error::publication_unknown);
            }
            self.guard_pages += 1;
        }
        if !invalidate(memory) {
            return Err(graft_error::publication_unknown);
        }
        owners.independent_root(memory)?;
        // SAFETY: Every owner survives the flush. Check every absent guard
        // leaf and all remaining mappings before lifting the selection fence.
        unsafe { self.verify_tables(owners, memory, true) }?;
        self.phase = graft_phase::published;
        Ok(())
    }

    /// # Safety
    /// All owner bindings and inactive roots remain held under the same
    /// exclusion interval as `verify_selection` or terminal withdrawal.
    pub(in crate::arch::x86_64) unsafe fn observe_parent(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        owners.independent_root(memory)?;
        let edge = self.verify_identity(owners)?;
        // SAFETY: This is the exact independently identified live caller slot.
        unsafe { memory.read_entry(edge.table, edge.slot) }
            .ok_or(graft_error::mapping(mapping_error::read_failed))
    }

    /// Return only an offset. A single observed leaf must cover all bytes,
    /// even when the adjacent leaf also belongs to the same DATA lease.
    /// The caller must still verify the live owners and page-table paths.
    pub(in crate::arch::x86_64) fn single_page_offset(
        &self,
        address: u64,
        length: u64,
        alignment: u64,
    ) -> Option<u64> {
        if length == 0 || !alignment.is_power_of_two() || !address.is_multiple_of(alignment) {
            return None;
        }
        #[cfg(any(test, feature = "android_linker_test"))]
        if self.guarded(address) {
            return None;
        }
        let offset = address.checked_sub(self.window.start)?;
        let end = address.checked_add(length)?;
        (end <= self.window.end && address / page_size == (end - 1) / page_size).then_some(offset)
    }

    /// # Safety
    /// All inputs satisfy selection verification. The supplied pages belong to
    /// the prepared anonymous extent and have no other backing owner.
    pub(in crate::arch::x86_64) unsafe fn observe_two_pages(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], graft_error> {
        if self.window.end - self.window.start != 2 * page_size {
            return Err(graft_error::invalid_geometry);
        }
        // SAFETY: Both pages are endpoints of this exact two-page extent.
        unsafe { self.observe_endpoints(owners, memory) }
    }

    /// # Safety
    /// Retain the same owners and inactive roots as selection verification.
    /// Thread state remains in the first anonymous allocation after a second
    /// one is admitted. Only the newest composition may validate its paths.
    pub(in crate::arch::x86_64) unsafe fn observe_thread_pages(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], graft_error> {
        let Some((older, mapping)) = owners.predecessors().next() else {
            // SAFETY: Only the two thread pages have been attached.
            return unsafe { self.observe_two_pages(owners, memory) };
        };
        if older.window.end - older.window.start != 2 * page_size {
            return Err(graft_error::invalid_geometry);
        }
        // SAFETY: Verify every retained anonymous tree before reading either.
        unsafe { self.verify_selection(owners, memory) }?;
        // SAFETY: The authenticated older allocation owns both endpoints.
        unsafe { older.read_endpoints(owners.caller, mapping, memory) }
    }

    /// # Safety
    /// Retain the same owners and inactive roots as selection verification.
    /// Endpoint observations follow a complete walk of every page.
    pub(in crate::arch::x86_64) unsafe fn observe_endpoints(
        &self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], graft_error> {
        // SAFETY: The same excluded owners remain live through path observation.
        unsafe { self.verify_selection(owners, memory) }?;
        // SAFETY: The latest anonymous allocation owns these endpoints.
        unsafe { self.read_endpoints(owners.caller, owners.anonymous, memory) }
    }

    unsafe fn read_endpoints(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<[[u64; 4]; 2], graft_error> {
        let mut paths = [[0; 4]; 2];
        for (path, address) in paths
            .iter_mut()
            .zip([self.window.start, self.window.end - page_size])
        {
            let indexes = paging::indexes(address);
            for (word, (mapping, level, prefix, slot)) in path.iter_mut().zip([
                (caller, table_level::root, 0, indexes.pml4),
                (caller, table_level::directory_pointer, 0, self.edge.slot),
                (
                    candidate,
                    table_level::directory,
                    address >> 30,
                    indexes.directory,
                ),
                (candidate, table_level::leaf, address >> 21, indexes.table),
            ]) {
                let node = table_index(mapping, level, prefix)?;
                let table = mapping.table_address(node).map_err(graft_error::mapping)?;
                // SAFETY: Read only the validated tables derived from retained owners.
                *word = unsafe { memory.read_entry(table, slot) }
                    .ok_or(graft_error::mapping(mapping_error::read_failed))?;
            }
        }
        Ok(paths)
    }

    /// # Safety
    /// The caller and every saved continuation are fenced and all owned roots
    /// are inactive. No storage may be reclaimed until invalidation completes.
    pub(in crate::arch::x86_64) unsafe fn detach(
        &mut self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if !matches!(
            self.phase,
            graft_phase::published | graft_phase::uncertain | graft_phase::detached
        ) {
            return Err(graft_error::invalid_state);
        }
        self.phase = graft_phase::uncertain;
        owners.independent_root(memory)?;
        self.verify_identity(owners)?;
        // SAFETY: Only the exact retained caller slot is read. The expected
        // words never depend on any addresses obtained from the hardware tree.
        let installed = match unsafe { memory.read_entry(self.edge.table, self.edge.slot) } {
            Some(0) => false,
            Some(word) if word & !(if self.admitted { accessed } else { 0 }) == self.edge.entry => {
                true
            }
            _ => return Err(graft_error::withdrawal_unknown),
        };
        // SAFETY: Recheck the complete composition before any store. A failed
        // earlier attempt may have removed the exact saved edge already.
        unsafe { self.verify_tables(owners, memory, installed) }?;
        if installed && !unsafe { memory.write_entry(self.edge.table, self.edge.slot, 0) } {
            return Err(graft_error::withdrawal_unknown);
        }
        // SAFETY: Complete restoration here preserves the still-published primary.
        unsafe { self.verify_tables(owners, memory, false) }?;
        self.phase = graft_phase::detached;
        Ok(())
    }

    /// # Safety
    /// The execution owner has invalidated all externally reachable and cached
    /// translations after detach, and every potential consumer stays fenced.
    pub(in crate::arch::x86_64) unsafe fn confirm_invalidation(
        &mut self,
        owners: owners<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if self.phase != graft_phase::detached {
            return Err(graft_error::invalid_state);
        }
        self.phase = graft_phase::uncertain;
        owners.independent_root(memory)?;
        // SAFETY: The caller remains inactive across the post-flush readback.
        unsafe { self.verify_tables(owners, memory, false) }?;
        self.phase = graft_phase::withdrawn;
        Ok(())
    }

    /// # Safety
    /// Current-root mode, caller authority and all owner lifetimes are already
    /// proven. Hold them exclusively until every checked physical span is used.
    pub(in crate::arch::x86_64) unsafe fn preflight_user_copy<'a>(
        &'a self,
        owners: owners<'a>,
        memory: &mut impl mapping_memory,
        origin: copy_origin,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<checked_copy_spans<'a>, user_copy_error> {
        let active = memory.active_root();
        let origin_matches = match origin {
            copy_origin::current_caller => {
                active != 0 && owners.caller.root_address() == Some(active)
            }
            copy_origin::suspended_under(root) => {
                active == root && owners.independent_root(memory).is_ok()
            }
        };
        if self.phase != graft_phase::published || !self.admitted || !origin_matches {
            return Err(user_copy_error::owner_unavailable);
        }
        if length == 0 {
            return Err(user_copy_error::empty);
        }
        if length > copy_byte_limit {
            return Err(user_copy_error::too_large);
        }
        let end = address
            .checked_add(length as u64)
            .ok_or(user_copy_error::address_overflow)?;
        if end > user_address_limit {
            return Err(user_copy_error::non_user_address);
        }
        // SAFETY: This includes every positive and absent entry before making
        // any span available. Root mode and ownership stay fixed throughout.
        unsafe { self.verify_tables(owners, memory, true) }
            .map_err(|_| user_copy_error::translation_mismatch)?;
        let mut result = checked_copy_spans {
            ranges: [physical_range::new(0, 0); copy_span_capacity],
            count: 0,
            _owner: owners.caller,
            _additional_owner: Some(owners.primary_mapping),
            _graft: Some(owners.primary),
        };
        let mut cursor = address;
        while cursor < end {
            let next = end.min((cursor & !(page_size - 1)) + page_size);
            let count = (next - cursor) as usize;
            let anonymous = if self.window.contains(&cursor) {
                Some(self)
            } else {
                owners
                    .predecessors()
                    .map(|(older, _)| older)
                    .find(|older| older.window.contains(&cursor))
            };
            let range = if let Some(graft) = anonymous {
                #[cfg(any(test, feature = "android_linker_test"))]
                if graft.guarded(cursor) {
                    return Err(user_copy_error::permission_denied);
                }
                // The full walk proved the planned RW/NX path to this page.
                // Guarding a prefix never renumbers physical data offsets.
                physical_range::new(
                    graft.data.base + (cursor - graft.window.start),
                    count as u64,
                )
            } else if (window_base..owners.primary.virtual_end).contains(&cursor) {
                // SAFETY: The same full preflight established the primary owner.
                unsafe {
                    owners.primary.preflight_candidate_page(
                        owners.caller,
                        owners.primary_mapping,
                        memory,
                        direction,
                        cursor,
                        count,
                    )
                }?
            } else {
                // SAFETY: The exact original caller's checked copy contract holds.
                let spans = unsafe {
                    owners
                        .caller
                        .preflight_owned_user_copy(memory, direction, cursor, count)
                }?;
                spans.ranges()[0]
            };
            *result
                .ranges
                .get_mut(result.count)
                .ok_or(user_copy_error::too_large)? = range;
            result.count += 1;
            cursor = next;
        }
        Ok(result)
    }
}
