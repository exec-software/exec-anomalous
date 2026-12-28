//! One retained caller graft at the 4 GiB directory-pointer slot.
//!
//! Publication alone cannot authorize caller activation. A separate complete
//! composed-tree admission permits hardware A bits and bounded leaf D bits,
//! while the activation owner still proves residency and caller authority.
//! Publication uncertainty and translation invalidation remain distinct gates.

use super::*;
use crate::arch::x86_64::user_copy::{copy_byte_limit, copy_direction, user_copy_error};

const window_base: u64 = 1 << 32;
const window_end: u64 = window_base + (1 << 30);
const parent_slot: usize = 4;
const accessed: u64 = 1 << 5;
const anonymous_end: u64 = window_base + 3 * page_size;

/// Retain which admission contract is being rechecked. Permissions observed
/// in a candidate tree never select or change the contract.
#[derive(Clone, Copy, Eq, PartialEq)]
enum graft_kind {
    source,
    anonymous,
}

struct directory_edge {
    table: u64,
    slot: usize,
    entry: u64,
    permitted: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum graft_phase {
    prepared,
    uncertain,
    published,
    detached,
    withdrawn,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_prepared,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_detached,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_changing,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_changed,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_published,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_ready,
    #[cfg(feature = "linux_loader_entry_test")]
    execute_uncertain,
    #[cfg(feature = "linux_loader_entry_test")]
    write_prepared,
    #[cfg(feature = "linux_loader_entry_test")]
    write_detached,
    #[cfg(feature = "linux_loader_entry_test")]
    write_changing,
    #[cfg(feature = "linux_loader_entry_test")]
    write_changed,
    #[cfg(feature = "linux_loader_entry_test")]
    write_published,
    #[cfg(feature = "linux_loader_entry_test")]
    write_ready,
    #[cfg(feature = "linux_loader_entry_test")]
    write_uncertain,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_prepared,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_detached,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_changing,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_changed,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_published,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_ready,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero_uncertain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum graft_error {
    invalid_state,
    invalid_geometry,
    owner_mismatch,
    active_root,
    mapping(mapping_error),
    publication_unknown,
    withdrawal_unknown,
    #[cfg(feature = "linux_loader_entry_test")]
    replacement_unknown,
}

/// An exact external-reference receipt, never a substitute for either owner.
/// No Drop removes references or frees storage. The runtime owner must fence
/// cleanup before invoking publish and retain that fence through invalidation.
#[must_use = "retain the graft and both owners until withdrawal and invalidation succeed"]
pub(in crate::arch::x86_64) struct pdpt_graft {
    kind: graft_kind,
    caller_tables: physical_range,
    candidate_tables: physical_range,
    candidate_data: physical_range,
    parent_table: u64,
    directory_entry: u64,
    virtual_end: u64,
    populated_end: u64,
    phase: graft_phase,
    hardware_admitted: bool,
    #[cfg(feature = "linux_loader_entry_test")]
    execute: Option<execute::execute_state>,
    #[cfg(feature = "linux_loader_entry_test")]
    write: Option<write::write_state>,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    zero: Option<zero::zero_state>,
    #[cfg(all(
        feature = "linux_loader_entry_test",
        any(
            not(feature = "source_mapping_execute_test"),
            all(test, feature = "source_mapping_zero_test")
        )
    ))]
    readonly: Option<readonly::readonly_state>,
}

/// The single candidate-entry expectation used by inspection, copies and
/// withdrawal. A pending alternative is terminal-only; it never permits use.
struct candidate_expectation {
    exact: u64,
    terminal_alternative: Option<u64>,
    runtime_bits: u64,
    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    strict_alternative: bool,
}

impl candidate_expectation {
    fn matches(&self, actual: u64) -> bool {
        let canonical = actual & !self.runtime_bits;
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let alternative = if self.strict_alternative {
            actual
        } else {
            canonical
        };
        #[cfg(not(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        )))]
        let alternative = canonical;
        canonical == self.exact || self.terminal_alternative == Some(alternative)
    }
}

impl pdpt_graft {
    /// Inspect complete retained trees and derive the sole permitted edge.
    /// Full virtual ownership includes the candidate's exact absent tail.
    ///
    /// # Safety
    /// The activation owner authenticates the blocked caller and immutable
    /// source, retains both mappings and their independent physical alias, and
    /// excludes interrupts, NMI, other CPUs and owner mutation. Neither root is
    /// current. No pointer or receipt permits dropping or cleaning either owner.
    pub(in crate::arch::x86_64) unsafe fn prepare(
        caller: &staged_mapping,
        candidate: &staged_mapping,
        virtual_end: u64,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<Self, graft_error> {
        // SAFETY: The source and both inactive owners remain retained as above.
        unsafe {
            Self::prepare_kind(
                caller,
                candidate,
                graft_kind::source,
                virtual_end,
                allocator,
                memory,
            )
        }
    }

    /// Bind a standalone, fully populated three-page user RW/NX mapping.
    /// The private root stays inactive even while the caller uses its leaves.
    ///
    /// # Safety
    /// The activation owner authenticates the blocked caller and a freshly
    /// cleared anonymous candidate. Retain both owners and their independent
    /// physical alias under exclusive execution control with both roots
    /// inactive. Fence cleanup through withdrawal and invalidation.
    #[cfg(any(test, feature = "android_linker_test"))]
    pub(in crate::arch::x86_64) unsafe fn prepare_anonymous(
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<Self, graft_error> {
        // SAFETY: The caller retains the two inactive owners and their alias.
        unsafe {
            Self::prepare_kind(
                caller,
                candidate,
                graft_kind::anonymous,
                anonymous_end,
                allocator,
                memory,
            )
        }
    }

    /// # Safety
    /// Both inactive owners and their backing satisfy the selected constructor's
    /// retention and exclusion contract for the entire inspection.
    unsafe fn prepare_kind(
        caller: &staged_mapping,
        candidate: &staged_mapping,
        kind: graft_kind,
        virtual_end: u64,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<Self, graft_error> {
        let populated_end = validate_geometry(caller, candidate, kind, virtual_end)?;
        require_inactive(caller, candidate, memory)?;
        // SAFETY: Both complete inactive owners and the allocator remain live.
        unsafe { caller.verify(allocator, memory) }.map_err(graft_error::mapping)?;
        // SAFETY: The same exclusion and retained access cover this private tree.
        unsafe { candidate.verify(allocator, memory) }.map_err(graft_error::mapping)?;
        let parent_index = table_index(caller, table_level::directory_pointer, 0)?;
        let candidate_parent = table_index(candidate, table_level::directory_pointer, 0)?;
        let directory = table_index(candidate, table_level::directory, 4)?;
        if caller
            .expected_entry(parent_index, parent_slot)
            .map_err(graft_error::mapping)?
            != 0
        {
            return Err(graft_error::invalid_geometry);
        }
        let directory_entry = candidate
            .expected_entry(candidate_parent, parent_slot)
            .map_err(graft_error::mapping)?;
        let expected = candidate
            .table_address(directory)
            .map_err(graft_error::mapping)?
            | present
            | writable
            | user_accessible
            | ownership_marker;
        if directory_entry != expected {
            return Err(graft_error::invalid_geometry);
        }
        Ok(Self {
            kind,
            caller_tables: caller.table_range().ok_or(graft_error::owner_mismatch)?,
            candidate_tables: candidate.table_range().ok_or(graft_error::owner_mismatch)?,
            candidate_data: candidate.data_range(0).ok_or(graft_error::owner_mismatch)?,
            parent_table: caller
                .table_address(parent_index)
                .map_err(graft_error::mapping)?,
            directory_entry,
            virtual_end,
            populated_end,
            phase: graft_phase::prepared,
            hardware_admitted: false,
            #[cfg(feature = "linux_loader_entry_test")]
            execute: None,
            #[cfg(feature = "linux_loader_entry_test")]
            write: None,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            zero: None,
            #[cfg(all(
                feature = "linux_loader_entry_test",
                any(
                    not(feature = "source_mapping_execute_test"),
                    all(test, feature = "source_mapping_zero_test")
                )
            ))]
            readonly: None,
        })
    }

    pub(in crate::arch::x86_64) const fn phase(&self) -> graft_phase {
        self.phase
    }

    pub(in crate::arch::x86_64) const fn parent_table_address(&self) -> u64 {
        self.parent_table
    }

    pub(in crate::arch::x86_64) const fn installed_entry(&self) -> u64 {
        self.directory_entry
    }

    pub(in crate::arch::x86_64) const fn hardware_admitted(&self) -> bool {
        self.hardware_admitted
    }

    /// Publish exactly one edge after repeating the complete preflight.
    /// Any failed store/readback is uncertain, including false-after-write.
    ///
    /// # Safety
    /// The prepare contract still holds, and all fallible logical ownership and
    /// circle admission has completed. A surrounding runtime owner is already
    /// uncertain before entry to this method. The caller cannot resume, and the
    /// candidate cannot be cleaned, after any attempted external table store.
    pub(in crate::arch::x86_64) unsafe fn publish(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if self.phase != graft_phase::prepared {
            return Err(graft_error::invalid_state);
        }
        self.validate_identity(caller, candidate)?;
        require_inactive(caller, candidate, memory)?;
        // SAFETY: Recheck both unchanged trees immediately before the store.
        unsafe { caller.verify(allocator, memory) }.map_err(graft_error::mapping)?;
        // SAFETY: Candidate ownership and initialized backing remain retained.
        unsafe { candidate.verify(allocator, memory) }.map_err(graft_error::mapping)?;
        self.phase = graft_phase::uncertain;
        // SAFETY: The exact caller-owned parent frame is inactive, exclusively
        // retained and independently verified zero at the bounded slot.
        if !unsafe { memory.write_entry(self.parent_table, parent_slot, self.directory_entry) } {
            return Err(graft_error::publication_unknown);
        }
        // SAFETY: Read back through the same retained independent physical alias.
        if unsafe { memory.read_entry(self.parent_table, parent_slot) }
            != Some(self.directory_entry)
        {
            return Err(graft_error::publication_unknown);
        }
        self.phase = graft_phase::published;
        Ok(())
    }

    /// Admit hardware use of the exact published subtree, without selecting a
    /// root. The private candidate PML4/PDPT are never selected and remain exact.
    /// Admission permits hardware updates on reachable entries after success even
    /// if the activation owner subsequently cancels before running the caller.
    ///
    /// # Safety
    /// Both complete owners, backing, alias and circle attachment remain live.
    /// The authenticated caller is blocked and both roots are inactive under
    /// sole-BSP, IF-clear/NMI-masked exclusion. The activation owner separately
    /// proves the caller's supervisor residency, CPU state and saved frame. It
    /// prevents all cleanup until that caller and all saved continuations are
    /// quiescent, the exact graft is detached and translations are invalidated.
    pub(in crate::arch::x86_64) unsafe fn admit_hardware_use(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::published || self.hardware_admitted {
            return Err(graft_error::invalid_state);
        }
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        // SAFETY: The caller retains both complete inactive trees and backing.
        let root = unsafe { self.verify_composed(caller, candidate, memory) }?;
        self.hardware_admitted = true;
        Ok(root)
    }

    /// Revalidate the complete admitted composition before another selection.
    /// This preserves the same ownership and narrow hardware-bit policy.
    ///
    /// # Safety
    /// The complete admission contract still holds. The caller and candidate
    /// roots are inactive, and neither may be selected until this check succeeds.
    pub(in crate::arch::x86_64) unsafe fn verify_hardware_use(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        allocator: &frame_allocator<'_>,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::published || !self.hardware_admitted {
            return Err(graft_error::invalid_state);
        }
        caller
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        candidate
            .verify_ownership(allocator)
            .map_err(graft_error::mapping)?;
        // SAFETY: The activation owner retains the same inactive composition.
        unsafe { self.verify_composed(caller, candidate, memory) }
    }

    /// Repeat complete tree and retained-lease checks without an allocator borrow.
    ///
    /// # Safety
    /// The activation owner preserves every allocator binding from successful
    /// admission through this sole-BSP exclusion interval. Both roots remain
    /// inactive, with live backing, aliases, owner identities and circle admission.
    /// No allocator or owner mutation may intervene before root selection.
    pub(in crate::arch::x86_64) unsafe fn verify_selection(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        if self.phase != graft_phase::published || !self.hardware_admitted {
            return Err(graft_error::invalid_state);
        }
        // SAFETY: The activation owner preserves the admitted allocator bindings.
        unsafe { self.verify_composed(caller, candidate, memory) }
    }

    /// Remove the exact external edge, with retry after uncertain progress.
    /// This alone does not permit cleanup; invalidation remains a separate gate.
    ///
    /// # Safety
    /// Both owners and their alias remain live, the caller and every possible
    /// continuation are barred from execution and both roots are inactive.
    /// Admitted hardware use may have added A to this exact edge. No owner,
    /// table or logical attachment can change before invalidation completes.
    pub(in crate::arch::x86_64) unsafe fn detach(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if !self.can_begin_terminal() {
            return Err(graft_error::invalid_state);
        }
        self.phase = graft_phase::uncertain;
        self.validate_identity(caller, candidate)?;
        require_inactive(caller, candidate, memory)?;
        // SAFETY: Only the recorded caller-owned parent is inspected; no actual
        // PTE value can select a different address for subsequent access.
        match unsafe { memory.read_entry(self.parent_table, parent_slot) } {
            Some(0) => {
                // SAFETY: An earlier uncertain attempt may have removed the
                // edge, but retained candidate entries still require validation.
                unsafe { self.verify_candidate(candidate, memory, true) }?;
            }
            Some(entry) if self.matches_external_entry(entry) => {
                // SAFETY: Every candidate table remains owned and inactive;
                // only admitted entries may contain hardware A/D additions.
                unsafe { self.verify_candidate(candidate, memory, true) }?;
                // SAFETY: All consumers are blocked and the entry is our exact
                // retained reference. False may still have stored zero.
                if !unsafe { memory.write_entry(self.parent_table, parent_slot, 0) } {
                    return Err(graft_error::withdrawal_unknown);
                }
                // SAFETY: The complete parent remains live until confirmation.
                if unsafe { memory.read_entry(self.parent_table, parent_slot) } != Some(0) {
                    return Err(graft_error::withdrawal_unknown);
                }
            }
            _ => return Err(graft_error::withdrawal_unknown),
        }
        // SAFETY: The original caller tree and the exact recorded candidate
        // mixture must both be valid before terminal detachment is confirmed.
        unsafe { self.verify_composition(caller, candidate, memory, false, true) }?;
        self.phase = graft_phase::detached;
        Ok(())
    }

    /// Record the activation owner's completed translation/consumer withdrawal.
    /// A successful return is the prerequisite for runtime confirm_withdrawal.
    ///
    /// # Safety
    /// No external consumer or saved continuation may reach this candidate.
    /// The exact edge is detached, and required TLB invalidation has completed.
    /// In the present sole-BSP proof, no PCID or global translations exist and
    /// caller withdrawal has selected an independent root, then invalidated all
    /// prior non-global translations after detach. The caller and every saved
    /// continuation remain barred until cleanup ends. Reloading only a different
    /// PCID would not suffice; this contract does not admit SMP shootdowns.
    pub(in crate::arch::x86_64) unsafe fn confirm_invalidation(
        &mut self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<(), graft_error> {
        if self.phase != graft_phase::detached {
            return Err(graft_error::invalid_state);
        }
        self.phase = graft_phase::uncertain;
        self.validate_identity(caller, candidate)?;
        require_inactive(caller, candidate, memory)?;
        // SAFETY: No consumer can run between the final check and confirmation.
        if unsafe { memory.read_entry(self.parent_table, parent_slot) } != Some(0) {
            return Err(graft_error::withdrawal_unknown);
        }
        // SAFETY: All consumers remain barred; inspect both retained trees
        // again, including any one pending old/new leaf, before release advice.
        unsafe { self.verify_composition(caller, candidate, memory, false, true) }?;
        self.phase = graft_phase::withdrawn;
        Ok(())
    }

    fn can_begin_terminal(&self) -> bool {
        match self.phase {
            graft_phase::published | graft_phase::uncertain | graft_phase::detached => true,
            #[cfg(feature = "linux_loader_entry_test")]
            graft_phase::execute_prepared
            | graft_phase::execute_detached
            | graft_phase::execute_changing
            | graft_phase::execute_changed
            | graft_phase::execute_published
            | graft_phase::execute_ready
            | graft_phase::execute_uncertain
            | graft_phase::write_prepared
            | graft_phase::write_detached
            | graft_phase::write_changing
            | graft_phase::write_changed
            | graft_phase::write_published
            | graft_phase::write_ready
            | graft_phase::write_uncertain => true,
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            graft_phase::zero_prepared
            | graft_phase::zero_detached
            | graft_phase::zero_changing
            | graft_phase::zero_changed
            | graft_phase::zero_published
            | graft_phase::zero_ready
            | graft_phase::zero_uncertain => true,
            _ => false,
        }
    }

    /// Compose ordinary caller regions and the owned runtime prefix. Each page
    /// is checked before any copy; crossing into an absent tail never exposes a
    /// successful prefix. Both owners and this receipt remain borrowed.
    ///
    /// # Safety
    /// The activation owner authenticates both retained tasks, saved caller
    /// frame and current veil root/stack under one sole-BSP exclusion interval.
    /// The caller remains inactive; no owner, table, alias or attachment changes
    /// until the returned physical spans have been consumed.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn preflight_inactive_user_copy<'a>(
        &'a self,
        caller: &'a staged_mapping,
        candidate: &'a staged_mapping,
        memory: &mut impl mapping_memory,
        current_root: u64,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<checked_copy_spans<'a>, user_copy_error> {
        if current_root == 0
            || memory.active_root() != current_root
            || require_inactive(caller, candidate, memory).is_err()
        {
            return Err(user_copy_error::owner_unavailable);
        }
        // SAFETY: The authenticated veil owns the current root and excludes
        // caller execution until all returned physical spans are consumed.
        unsafe {
            self.preflight_composed_user_copy(caller, candidate, memory, direction, address, length)
        }
    }

    /// Compose both retained owners while the exact admitted caller is current.
    /// Every touched translation is checked before any byte can be exposed.
    ///
    /// # Safety
    /// The activation owner authenticates the exact current caller task, frame,
    /// circle and privileged stack. Both owners, backing and physical alias are
    /// retained under sole-BSP IF-clear/NMI-masked exclusion until the spans are
    /// consumed. No allocator, alias, table or attachment mutation may intervene.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::arch::x86_64) unsafe fn preflight_user_copy<'a>(
        &'a self,
        caller: &'a staged_mapping,
        candidate: &'a staged_mapping,
        memory: &mut impl mapping_memory,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<checked_copy_spans<'a>, user_copy_error> {
        if !self.hardware_admitted
            || caller.root_address() != Some(memory.active_root())
            || candidate.root_address() == Some(memory.active_root())
        {
            return Err(user_copy_error::owner_unavailable);
        }
        // SAFETY: The current root is the authenticated retained caller, and
        // the same excluded lifetime protects both owners and the graft.
        unsafe {
            self.preflight_composed_user_copy(caller, candidate, memory, direction, address, length)
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn preflight_composed_user_copy<'a>(
        &'a self,
        caller: &'a staged_mapping,
        candidate: &'a staged_mapping,
        memory: &mut impl mapping_memory,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<checked_copy_spans<'a>, user_copy_error> {
        if self.phase != graft_phase::published
            || self.validate_identity(caller, candidate).is_err()
        {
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
        if address >= super::super::mapping_plan::user_address_limit
            || end > super::super::mapping_plan::user_address_limit
        {
            return Err(user_copy_error::non_user_address);
        }
        // SAFETY: Refuse a known-bad external edge before reading any other
        // table. This exact caller-owned address never follows an observed PTE.
        if !unsafe { memory.read_entry(self.parent_table, parent_slot) }
            .is_some_and(|entry| self.matches_external_entry(entry))
        {
            return Err(user_copy_error::translation_mismatch);
        }
        // SAFETY: The public entry point authenticated either the current
        // caller root or its inactive owner beneath an independent current root.
        // Complete composition must hold even outside the requested paths,
        // including absent entries and private candidate ancestry. This reads
        // only retained table frames and does not rehash or copy source bytes.
        unsafe { self.verify_composition_trees(caller, candidate, memory, true, false) }
            .map_err(|_| user_copy_error::translation_mismatch)?;
        let mut result = checked_copy_spans {
            ranges: [physical_range::new(0, 0); copy_span_capacity],
            count: 0,
            _owner: caller,
            _additional_owner: Some(candidate),
            _graft: Some(self),
        };
        let mut cursor = address;
        while cursor < end {
            let next = end.min((cursor & !(page_size - 1)) + page_size);
            let count = (next - cursor) as usize;
            let range = if cursor >= window_base && cursor < self.virtual_end {
                // SAFETY: The same caller/veil exclusion covers both owners.
                unsafe {
                    self.preflight_candidate_page(
                        caller, candidate, memory, direction, cursor, count,
                    )
                }?
            } else {
                // SAFETY: The public entry point authenticated either the exact
                // current caller or its suspended copy authority. The original
                // owner validates its paths; none of them use the graft edge.
                let spans =
                    unsafe { caller.preflight_owned_user_copy(memory, direction, cursor, count) }?;
                if spans.ranges().len() != 1 {
                    return Err(user_copy_error::translation_mismatch);
                }
                spans.ranges()[0]
            };
            let slot = result
                .ranges
                .get_mut(result.count)
                .ok_or(user_copy_error::too_large)?;
            *slot = range;
            result.count += 1;
            cursor = next;
        }
        Ok(result)
    }

    fn validate_identity(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
    ) -> Result<(), graft_error> {
        if validate_geometry(caller, candidate, self.kind, self.virtual_end)? != self.populated_end
            || caller.table_range() != Some(self.caller_tables)
            || candidate.table_range() != Some(self.candidate_tables)
            || candidate.data_range(0) != Some(self.candidate_data)
        {
            return Err(graft_error::owner_mismatch);
        }
        let parent = table_index(caller, table_level::directory_pointer, 0)?;
        let directory = table_index(candidate, table_level::directory, 4)?;
        if caller.table_address(parent).map_err(graft_error::mapping)? != self.parent_table
            || caller
                .expected_entry(parent, parent_slot)
                .map_err(graft_error::mapping)?
                != 0
            || candidate
                .table_address(directory)
                .map_err(graft_error::mapping)?
                | present
                | writable
                | user_accessible
                | ownership_marker
                != self.directory_entry
        {
            return Err(graft_error::owner_mismatch);
        }
        Ok(())
    }

    fn external_runtime_bits(&self) -> u64 {
        if self.hardware_admitted { accessed } else { 0 }
    }

    fn matches_external_entry(&self, actual: u64) -> bool {
        actual & !self.external_runtime_bits() == self.directory_entry
    }

    fn external_edge(&self) -> directory_edge {
        directory_edge {
            table: self.parent_table,
            slot: parent_slot,
            entry: self.directory_entry,
            permitted: self.external_runtime_bits(),
        }
    }

    fn candidate_runtime_bits(
        &self,
        candidate: &staged_mapping,
        table_index: usize,
        slot: usize,
        expected: u64,
    ) -> u64 {
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        if let Some(state) = self
            .zero
            .as_ref()
            .filter(|state| state.replaced(table_index, slot))
        {
            // No hardware can have observed the new leaf before its actual
            // scheduler completion. After admission its exact RW/NX flags
            // permit only these two architectural leaf updates.
            return if state.admitted {
                accessed | (1 << 6)
            } else {
                0
            };
        }
        if self.hardware_admitted
            && expected & present != 0
            && candidate
                .plan
                .tables()
                .get(table_index)
                .is_some_and(|node| {
                    matches!(node.level(), table_level::directory | table_level::leaf)
                })
        {
            let permits_dirty = self.kind == graft_kind::anonymous;
            #[cfg(feature = "linux_loader_entry_test")]
            let permits_dirty = permits_dirty
                || self
                    .write
                    .as_ref()
                    .is_some_and(|state| state.permits_dirty(table_index, slot));
            #[cfg(not(feature = "linux_loader_entry_test"))]
            let _ = slot;
            if permits_dirty
                && expected & writable != 0
                && expected & paging::no_execute != 0
                && candidate.plan.tables()[table_index].level() == table_level::leaf
            {
                accessed | (1 << 6)
            } else {
                accessed
            }
        } else {
            0
        }
    }

    fn candidate_expectation(
        &self,
        candidate: &staged_mapping,
        index: usize,
        slot: usize,
        allow_pending: bool,
    ) -> Result<candidate_expectation, graft_error> {
        let original = candidate
            .expected_entry(index, slot)
            .map_err(graft_error::mapping)?;
        self.adjust_candidate_entry(candidate, index, slot, original, allow_pending)
    }

    fn adjust_candidate_entry(
        &self,
        candidate: &staged_mapping,
        index: usize,
        slot: usize,
        original: u64,
        allow_pending: bool,
    ) -> Result<candidate_expectation, graft_error> {
        #[cfg(feature = "linux_loader_entry_test")]
        let (exact, terminal_alternative) = if let Some(state) = self.execute.as_ref() {
            state.expected(index, slot, original, allow_pending)?
        } else {
            (original, None)
        };
        #[cfg(feature = "linux_loader_entry_test")]
        let (exact, terminal_alternative) = if let Some(state) = self.write.as_ref() {
            // Write preparation requires the exact prior RX transaction complete;
            // its earlier uncertain alternative can never coexist with this one.
            if terminal_alternative.is_some() {
                return Err(graft_error::invalid_state);
            }
            state.expected(index, slot, exact, allow_pending)?
        } else {
            (exact, terminal_alternative)
        };
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let (exact, terminal_alternative, strict_alternative) =
            if let Some(state) = self.zero.as_ref() {
                // Earlier complete replacement histories cannot contribute a
                // second uncertain leaf to this terminal observation.
                if terminal_alternative.is_some() {
                    return Err(graft_error::invalid_state);
                }
                let (exact, alternative) = state.expected(index, slot, exact, allow_pending)?;
                (exact, alternative, alternative.is_some())
            } else {
                (exact, terminal_alternative, false)
            };
        #[cfg(not(feature = "linux_loader_entry_test"))]
        let (exact, terminal_alternative) = {
            let _ = allow_pending;
            (original, None)
        };
        let expected = candidate_expectation {
            exact,
            terminal_alternative,
            runtime_bits: self.candidate_runtime_bits(candidate, index, slot, exact),
            #[cfg(any(
                feature = "source_mapping_zero_test",
                all(
                    feature = "linux_loader_entry_test",
                    not(feature = "source_mapping_execute_test")
                )
            ))]
            strict_alternative,
        };
        #[cfg(all(
            feature = "linux_loader_entry_test",
            any(
                not(feature = "source_mapping_execute_test"),
                all(test, feature = "source_mapping_zero_test")
            )
        ))]
        if let Some(protection) = &self.readonly {
            return protection.expected(index, slot, expected, allow_pending);
        }
        Ok(expected)
    }

    unsafe fn verify_candidate(
        &self,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        allow_pending: bool,
    ) -> Result<(), graft_error> {
        candidate
            .verify_lease_geometry()
            .map_err(graft_error::mapping)?;
        for index in 0..candidate.table_count() {
            let table = candidate
                .table_address(index)
                .map_err(graft_error::mapping)?;
            for (slot, baseline) in candidate.expected_table(index).enumerate() {
                let expected = self.adjust_candidate_entry(
                    candidate,
                    index,
                    slot,
                    baseline.map_err(graft_error::mapping)?,
                    allow_pending,
                )?;
                // SAFETY: The address comes from the retained candidate lease;
                // no observed parent value selects a subsequent table address.
                let actual = unsafe { memory.read_entry(table, slot) }
                    .ok_or(graft_error::mapping(mapping_error::read_failed))?;
                if !expected.matches(actual) {
                    return Err(graft_error::mapping(mapping_error::entry_mismatch));
                }
            }
        }
        Ok(())
    }

    unsafe fn verify_composed(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Result<u64, graft_error> {
        // SAFETY: The caller preserves the complete retained composition.
        unsafe { self.verify_composition(caller, candidate, memory, true, false) }
    }

    unsafe fn verify_composition(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        published: bool,
        allow_pending: bool,
    ) -> Result<u64, graft_error> {
        self.validate_identity(caller, candidate)?;
        require_inactive(caller, candidate, memory)?;
        // SAFETY: This caller requires both roots inactive. Copy preflight uses
        // the same observer after separately authenticating its current root.
        unsafe {
            self.verify_composition_trees(caller, candidate, memory, published, allow_pending)
        }
    }

    /// Inspect all retained entries independently of current-root mode. The
    /// calling entry point must authenticate either two inactive roots or the
    /// exact admitted current caller; the private candidate root is never current.
    /// Actual ownership, physical alias and sole-BSP exclusion remain retained.
    unsafe fn verify_composition_trees(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        published: bool,
        allow_pending: bool,
    ) -> Result<u64, graft_error> {
        self.validate_identity(caller, candidate)?;
        // SAFETY: Both complete owners and the authenticated current-root mode
        // remain retained; geometry is checked independently of actual entries.
        unsafe { self.verify_candidate(candidate, memory, allow_pending) }?;
        let external = self.external_edge();
        let edges = if published {
            core::slice::from_ref(&external)
        } else {
            &[]
        };
        // SAFETY: The exact edge has been authenticated against both owners.
        unsafe { verify_caller_tree(caller, memory, edges) }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn preflight_candidate_page(
        &self,
        caller: &staged_mapping,
        candidate: &staged_mapping,
        memory: &mut impl mapping_memory,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<physical_range, user_copy_error> {
        #[cfg(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        ))]
        let fresh = self.fresh_copy_address(address, length)?;
        #[cfg(not(any(
            feature = "source_mapping_zero_test",
            all(
                feature = "linux_loader_entry_test",
                not(feature = "source_mapping_execute_test")
            )
        )))]
        let fresh = None;
        let physical = if let Some(physical) = fresh {
            physical
        } else {
            // The initial plan establishes original geometry only.
            // Permissions come from the exact composed path below.
            let plan =
                copy_plan::new(candidate.plan(), copy_direction::from_user, address, length)?;
            let span = plan.spans().first().ok_or(user_copy_error::unmapped)?;
            if plan.spans().len() != 1 || span.region != 0 {
                return Err(user_copy_error::translation_mismatch);
            }
            let data = candidate.data[0]
                .as_ref()
                .ok_or(user_copy_error::owner_unavailable)?;
            let pages = (self.populated_end - window_base) / page_size;
            let range = checked_range(&data.lease, frame_purpose::data, pages as usize)
                .map_err(|_| user_copy_error::owner_unavailable)?;
            if !data.bound || range != self.candidate_data {
                return Err(user_copy_error::owner_unavailable);
            }
            let physical = range
                .base
                .checked_add(span.region_offset)
                .ok_or(user_copy_error::owner_unavailable)?;
            if span
                .region_offset
                .checked_add(length as u64)
                .is_none_or(|end| end > range.length)
            {
                return Err(user_copy_error::owner_unavailable);
            }
            physical
        };
        let indexes = paging::indexes(address);
        let mut path = [0; 4];
        let mut expected_path = [0; 4];
        for (depth, (owner, level, prefix, slot)) in [
            (caller, table_level::root, 0, indexes.pml4),
            (caller, table_level::directory_pointer, 0, parent_slot),
            (candidate, table_level::directory, 4, indexes.directory),
            (candidate, table_level::leaf, address >> 21, indexes.table),
        ]
        .into_iter()
        .enumerate()
        {
            let index = table_index(owner, level, prefix)
                .map_err(|_| user_copy_error::translation_mismatch)?;
            let table = owner
                .table_address(index)
                .map_err(|_| user_copy_error::owner_unavailable)?;
            let (expected, permitted) = if depth == 1 {
                (self.directory_entry, self.external_runtime_bits())
            } else if depth >= 2 {
                let entry = self
                    .candidate_expectation(candidate, index, slot, false)
                    .map_err(|_| user_copy_error::owner_unavailable)?;
                (entry.exact, entry.runtime_bits)
            } else {
                let word = owner
                    .expected_entry(index, slot)
                    .map_err(|_| user_copy_error::owner_unavailable)?;
                (word, owner.permitted_runtime_bits(index, word))
            };
            // SAFETY: Every table address derives from one retained lease and
            // an immutable plan descriptor, never the preceding actual entry.
            let actual = unsafe { memory.read_entry(table, slot) }
                .ok_or(user_copy_error::access_unavailable)?;
            if expected & present == 0 || actual & !permitted != expected {
                return Err(user_copy_error::translation_mismatch);
            }
            path[depth] = actual;
            expected_path[depth] = expected;
        }
        let permissions = paging::effective_permissions_from_path(&path);
        if !permissions.present
            || !permissions.user
            || permissions != paging::effective_permissions_from_path(&expected_path)
            || paging::entry_address(path[3]) != physical & !(page_size - 1)
        {
            return Err(user_copy_error::translation_mismatch);
        }
        if direction == copy_direction::to_user && (!permissions.writable || permissions.executable)
        {
            return Err(user_copy_error::permission_denied);
        }
        Ok(physical_range::new(physical, length as u64))
    }
}

/// Validate every base entry with only the independently identified external
/// edges overlaid. An edge must name a distinct baseline-zero entry in a
/// retained PDPT; actual PTEs never influence checked addresses or policy.
unsafe fn verify_caller_tree(
    caller: &staged_mapping,
    memory: &mut impl mapping_memory,
    edges: &[directory_edge],
) -> Result<u64, graft_error> {
    caller
        .verify_lease_geometry()
        .map_err(graft_error::mapping)?;
    let mut matched = 0;
    for index in 0..caller.table_count() {
        let table = caller.table_address(index).map_err(graft_error::mapping)?;
        for (slot, baseline) in caller.expected_table(index).enumerate() {
            let baseline = baseline.map_err(graft_error::mapping)?;
            let (expected, permitted) = if let Some(edge) = edges
                .iter()
                .find(|edge| edge.table == table && edge.slot == slot)
            {
                if baseline != 0
                    || caller.plan.tables()[index].level() != table_level::directory_pointer
                {
                    return Err(graft_error::invalid_geometry);
                }
                matched += 1;
                (edge.entry, edge.permitted)
            } else {
                (baseline, caller.permitted_runtime_bits(index, baseline))
            };
            // SAFETY: The address derives only from the retained base lease.
            let actual = unsafe { memory.read_entry(table, slot) }
                .ok_or(graft_error::mapping(mapping_error::read_failed))?;
            if actual & !permitted != expected {
                return Err(graft_error::mapping(mapping_error::entry_mismatch));
            }
        }
    }
    if matched != edges.len() {
        return Err(graft_error::invalid_geometry);
    }
    caller.root_address().ok_or(graft_error::owner_mismatch)
}

fn table_index(
    owner: &staged_mapping,
    level: table_level,
    prefix: u64,
) -> Result<usize, graft_error> {
    owner
        .plan
        .tables()
        .iter()
        .position(|node| node.level() == level && node.prefix() == prefix)
        .ok_or(graft_error::invalid_geometry)
}

fn require_inactive(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    memory: &impl mapping_memory,
) -> Result<(), graft_error> {
    let current = paging::entry_address(memory.active_root());
    if current == 0
        || caller.root_address() == Some(current)
        || candidate.root_address() == Some(current)
    {
        return Err(graft_error::active_root);
    }
    Ok(())
}

fn validate_geometry(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    kind: graft_kind,
    virtual_end: u64,
) -> Result<u64, graft_error> {
    if !caller.is_ready()
        || !caller.hardware_used
        || caller.tables_cleared
        || !candidate.is_ready()
        || candidate.hardware_used
        || candidate.tables_cleared
        || candidate.residency.is_some()
        || virtual_end <= window_base
        || virtual_end > window_end
        || !virtual_end.is_multiple_of(page_size)
    {
        return Err(graft_error::invalid_geometry);
    }
    for owner in [caller, candidate] {
        let tables = owner.tables.as_ref().ok_or(graft_error::owner_mismatch)?;
        checked_range(
            &tables.lease,
            frame_purpose::page_table,
            owner.table_count(),
        )
        .map_err(graft_error::mapping)?;
        if !tables.bound || owner.data.iter().flatten().any(|data| !data.bound) {
            return Err(graft_error::owner_mismatch);
        }
    }
    require_disjoint(caller, candidate)?;
    let region = candidate
        .plan
        .regions()
        .next()
        .ok_or(graft_error::invalid_geometry)?;
    let populated_end = region.extent().end();
    // The anonymous slot has an unmapped guard on both sides. The rest of
    // this PDPT slot is empty by construction. Its lower neighbor belongs
    // to the original tree and must be checked independently.
    let lower_bound = match kind {
        graft_kind::anonymous => window_base - page_size,
        graft_kind::source => window_base,
    };
    if candidate.plan.regions().count() != 1
        || candidate.data.iter().flatten().count() != 1
        || region.extent().start() != window_base
        || populated_end > virtual_end
        || !region.permissions().user
        || region.permissions().writable != (kind == graft_kind::anonymous)
        || region.permissions().executable
        || (kind == graft_kind::anonymous
            && (virtual_end != anonymous_end || populated_end != anonymous_end))
        || caller.plan.regions().any(|region| {
            region.extent().start() < virtual_end && lower_bound < region.extent().end()
        })
        || caller
            .plan
            .reservations()
            .any(|region| region.start() < virtual_end && window_base < region.end())
    {
        return Err(graft_error::invalid_geometry);
    }
    let tail = candidate.plan.reservations().next();
    if candidate.plan.reservations().count() != usize::from(populated_end < virtual_end)
        || tail.is_some_and(|tail| tail.start() != populated_end || tail.end() != virtual_end)
    {
        return Err(graft_error::invalid_geometry);
    }
    Ok(populated_end)
}

/// Different allocator lineages can contain equal physical addresses. Every
/// caller/candidate table and data extent must be disjoint independently of
/// their roots, virtual exclusions and per-owner lease geometry.
fn require_disjoint(
    caller: &staged_mapping,
    candidate: &staged_mapping,
) -> Result<(), graft_error> {
    for left in caller.tables.iter().chain(caller.data.iter().flatten()) {
        let left = left.lease.range().ok_or(graft_error::owner_mismatch)?;
        let end = left.end().ok_or(graft_error::invalid_geometry)?;
        for right in candidate
            .tables
            .iter()
            .chain(candidate.data.iter().flatten())
        {
            let right = right.lease.range().ok_or(graft_error::owner_mismatch)?;
            let right_end = right.end().ok_or(graft_error::invalid_geometry)?;
            if left.base < right_end && right.base < end {
                return Err(graft_error::invalid_geometry);
            }
        }
    }
    Ok(())
}

#[cfg(feature = "linux_loader_entry_test")]
mod execute;
#[cfg(feature = "linux_loader_entry_test")]
mod replacement;
#[cfg(feature = "linux_loader_entry_test")]
mod write;
#[cfg(feature = "linux_loader_entry_test")]
pub(in crate::arch::x86_64) use write::retained_content_view;
#[cfg(all(
    feature = "linux_loader_entry_test",
    any(
        not(feature = "source_mapping_execute_test"),
        all(test, feature = "source_mapping_zero_test")
    )
))]
mod readonly;
#[cfg(any(
    feature = "source_mapping_zero_test",
    all(
        feature = "linux_loader_entry_test",
        not(feature = "source_mapping_execute_test")
    )
))]
mod zero;

#[cfg(any(
    test,
    all(
        feature = "linux_loader_entry_test",
        not(feature = "source_mapping_execute_test")
    )
))]
pub(in crate::arch::x86_64) mod anonymous;
#[cfg(test)]
mod tests;
