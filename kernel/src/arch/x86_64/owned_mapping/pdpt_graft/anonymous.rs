//! One independently owned anonymous directory beside a published graft.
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
}

impl owners<'_> {
    fn independent_root(self, memory: &impl mapping_memory) -> Result<(), graft_error> {
        require_inactive(self.caller, self.primary_mapping, memory)?;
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
        require_disjoint(self.primary_mapping, self.anonymous)
    }
}

pub(in crate::arch::x86_64) enum copy_origin {
    current_caller,
    suspended_under(u64),
}

#[must_use = "retain both grafts and all owners until withdrawal and invalidation succeed"]
pub(in crate::arch::x86_64) struct anonymous_graft {
    window: core::ops::Range<u64>,
    caller_tables: physical_range,
    primary_edge: u64,
    tables: physical_range,
    data: physical_range,
    edge: directory_edge,
    phase: graft_phase,
    admitted: bool,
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
        };
        // SAFETY: All three inactive retained mapping owners are authenticated.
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
        let (window, edge) = Self::geometry(owners)?;
        if window != self.window
            || edge.table != self.edge.table
            || edge.slot != self.edge.slot
            || edge.entry != self.edge.entry
            || owners.caller.table_range() != Some(self.caller_tables)
            || owners.primary.directory_entry != self.primary_edge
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
        // SAFETY: Both owned candidates remain held throughout this full walk.
        unsafe {
            owners
                .primary
                .verify_candidate(owners.primary_mapping, memory, withdrawing)
        }?;
        let candidate = owners.anonymous;
        candidate
            .verify_lease_geometry()
            .map_err(graft_error::mapping)?;
        for (index, node) in candidate.plan.tables().iter().enumerate() {
            let table = candidate
                .table_address(index)
                .map_err(graft_error::mapping)?;
            for slot in 0..entries_per_table {
                let expected = candidate
                    .expected_entry(index, slot)
                    .map_err(graft_error::mapping)?;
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
        let edges = [
            owners.primary.external_edge(),
            directory_edge {
                permitted: if self.admitted { accessed } else { 0 },
                ..edge
            },
        ];
        // SAFETY: Both edge identities were derived from the retained owners.
        unsafe { verify_caller_tree(owners.caller, memory, &edges[..1 + usize::from(installed)]) }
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
        // SAFETY: Both candidates and the caller remain inactive and owned.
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
        // SAFETY: The same excluded owners remain live through path observation.
        unsafe { self.verify_selection(owners, memory) }?;
        let mut paths = [[0; 4]; 2];
        for (page, path) in paths.iter_mut().enumerate() {
            let address = self.window.start + page as u64 * page_size;
            let indexes = paging::indexes(address);
            for (word, (mapping, level, prefix, slot)) in path.iter_mut().zip([
                (owners.caller, table_level::root, 0, indexes.pml4),
                (
                    owners.caller,
                    table_level::directory_pointer,
                    0,
                    self.edge.slot,
                ),
                (
                    owners.anonymous,
                    table_level::directory,
                    address >> 30,
                    indexes.directory,
                ),
                (
                    owners.anonymous,
                    table_level::leaf,
                    address >> 21,
                    indexes.table,
                ),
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
            let range = if self.window.contains(&cursor) {
                // The independent full walk proved an exact, bounded RW/NX
                // path to every planned private data page, with no other PTEs.
                physical_range::new(self.data.base + (cursor - self.window.start), count as u64)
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
