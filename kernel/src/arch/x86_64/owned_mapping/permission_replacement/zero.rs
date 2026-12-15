//! Host-only model of one separately backed zero replacement/population.
//!
//! Consuming the prior model fences its ordinary operations. Immutable borrows
//! retain its complete original backing, the sealed source, the allocator and
//! the fresh bound lease. No physical access, allocation, release, task selection
//! or invalidation occurs here. Byte/tree observations and exclusion facts are
//! supplied assertions, not authenticated hardware receipts. A future adapter
//! must establish them under its own scheduler and architectural authority.

use super::*;
use crate::arch::x86_64::owned_source::sealed_source_reader;
use anomalous_veil_protocol::source_mapping_zero::source_mapping_zero_request;

const _: () = assert!(copy_byte_limit <= page_size as usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct zero_binding {
    previous: model_binding,
    request: source_mapping_zero_request,
    correlation: [u64; 4],
    mutation_epoch: u64,
}

#[derive(Clone, Copy)]
struct zero_byte_observation<'a> {
    retained: byte_observation<'a>,
    fresh: &'a [u8],
}

/// Freeze the previous destination across the excluded transaction, including
/// already admitted writable bytes. After admission those old writable bytes
/// may change again; displaced original bytes and original zero slack remain
/// immutable in the retained original allocation, independently of new storage.
/// The retained byte policy derives that mutable interval from the writable
/// destination. Its separate sealed source offset does not select mutable bytes.
struct zero_byte_model<'a> {
    retained: retained_byte_model<'a>,
    entry_destination: &'a [u8],
}

impl<'a> zero_byte_model<'a> {
    fn new(
        retained: source_mapping_retained_context,
        baseline: &'a [u8],
        entry_destination: &'a [u8],
    ) -> Result<Self, model_error> {
        Ok(Self {
            retained: retained_byte_model::new(retained, baseline)?,
            entry_destination,
        })
    }

    fn verify(
        &self,
        previous: &replacement_model<'_>,
        request: source_mapping_zero_request,
        admitted: bool,
        bytes: zero_byte_observation<'_>,
    ) -> Result<(), model_error> {
        self.retained.verify(previous, bytes.retained)?;
        if bytes.fresh.len() as u64 != request.rounded_byte_length()
            || self.entry_destination.len() != bytes.retained.destination.len()
            || (!admitted
                && (bytes.retained.destination != self.entry_destination
                    || bytes.fresh.iter().any(|byte| *byte != 0)))
        {
            return Err(model_error::bytes);
        }
        Ok(())
    }
}

/// Inert geometry only, never a privileged copy token or physical alias.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct zero_copy_geometry {
    spans: [Option<physical_range>; 2],
}

/// No Clone, Drop cleanup or rollback. The previous model is retained as an
/// immutable history; its original allocation cannot be split or shortened.
struct zero_model<'a, 'ledger> {
    previous: replacement_model<'a>,
    binding: zero_binding,
    _allocator: &'a frame_allocator<'ledger>,
    _source: sealed_source_reader<'a>,
    _fresh: &'a frame_lease,
    fresh_range: physical_range,
    policy: &'a zero_byte_model<'a>,
    first_leaf_word: usize,
    phase: model_phase,
    confirmed_pages: u64,
    pending: Option<model_store>,
    zero_admitted: bool,
}

impl<'a, 'ledger> zero_model<'a, 'ledger> {
    /// On every rejection the caller still owns its exact previous model. Only
    /// successful validation consumes the slot. Numeric binding fields never
    /// substitute for real retained lease/source lineage validation.
    #[allow(clippy::too_many_arguments)]
    fn new(
        previous_slot: &mut Option<replacement_model<'a>>,
        binding: zero_binding,
        allocator: &'a frame_allocator<'ledger>,
        source: sealed_source_reader<'a>,
        fresh: &'a frame_lease,
        policy: &'a zero_byte_model<'a>,
        active_root: u64,
        trees: tree_observation<'_>,
        bytes: zero_byte_observation<'_>,
    ) -> Result<Self, model_error> {
        let previous = previous_slot.as_ref().ok_or(model_error::phase)?;
        previous.check_binding(binding.previous, active_root)?;
        previous.require(model_phase::completed)?;
        let write = previous.binding.write.ok_or(model_error::binding)?;
        let request = binding.request;
        if !previous.write_admitted
            || previous.pending.is_some()
            || previous.confirmed_pages != write.request.page_count()
            || binding.correlation[0] != previous.binding.correlation[0]
            || binding.correlation[1] != previous.binding.correlation[1]
            || binding.correlation[2] <= previous.binding.correlation[2]
            || binding.mutation_epoch <= previous.binding.mutation_epoch
            || source.origin() != previous.binding.source_origin
            || source.grant() != previous.binding.retained.binding().grant()
            || source.length() != previous.binding.retained.binding().length()
            || source_mapping_zero_request::decode(
                request.sequence(),
                previous.binding.retained.binding(),
                previous.binding.retained,
                previous.binding.request,
                write.request,
                request.words(),
            ) != Ok(request)
        {
            return Err(model_error::binding);
        }
        // This first model uses one already retained leaf table. The protocol
        // may describe wider intervals; it does not promise model admission.
        if request.page_count() == 0
            || request.page_count() > entries_per_table as u64
            || request.base() >> 21 != (request.base() + request.rounded_byte_length() - 1) >> 21
        {
            return Err(model_error::geometry);
        }
        previous
            .caller
            .verify_ownership(allocator)
            .map_err(model_error::mapping)?;
        previous
            .candidate
            .verify_ownership(allocator)
            .map_err(model_error::mapping)?;
        let source_range = source
            .verified_retained_range(allocator)
            .map_err(|_| model_error::binding)?;
        let fresh_range = checked_range(fresh, frame_purpose::data, request.page_count() as usize)
            .map_err(model_error::mapping)?;
        if allocator.is_bound(fresh) != Ok(true) {
            return Err(model_error::binding);
        }
        disjoint(source_range, fresh_range)?;
        for owner in [previous.caller, previous.candidate] {
            for retained in owner.tables.iter().chain(owner.data.iter().flatten()) {
                let range = retained.lease.range().ok_or(model_error::geometry)?;
                disjoint(range, fresh_range)?;
                disjoint(range, source_range)?;
            }
        }
        previous.verify(trees, true, previous.confirmed_pages, false)?;
        policy.verify(previous, request, false, bytes)?;
        let leaf = table(previous.candidate, table_level::leaf, request.base() >> 21)?;
        let first_leaf_word = leaf * entries_per_table + paging::indexes(request.base()).table;
        // The immutable plan must agree with each backed/absent predecessor,
        // independently of arithmetic in the decoded inert protocol request.
        for page in 0..request.page_count() {
            let word = first_leaf_word + page as usize;
            let original = previous
                .candidate
                .expected_entry(word / entries_per_table, word % entries_per_table)
                .map_err(model_error::mapping)?;
            if (page < request.replaced_page_count()
                && (original & present == 0
                    || original & writable != 0
                    || original & paging::no_execute == 0))
                || (page >= request.replaced_page_count() && original != 0)
            {
                return Err(model_error::geometry);
            }
        }
        let previous = previous_slot.take().ok_or(model_error::phase)?;
        Ok(Self {
            previous,
            binding,
            _allocator: allocator,
            _source: source,
            _fresh: fresh,
            fresh_range,
            policy,
            first_leaf_word,
            phase: model_phase::prepared,
            confirmed_pages: 0,
            pending: None,
            zero_admitted: false,
        })
    }

    fn check_binding(&self, binding: zero_binding, active_root: u64) -> Result<(), model_error> {
        if binding != self.binding {
            return Err(model_error::binding);
        }
        self.previous.check_binding(binding.previous, active_root)
    }

    fn require(&self, phase: model_phase) -> Result<(), model_error> {
        if self.phase == phase {
            Ok(())
        } else {
            Err(model_error::phase)
        }
    }

    fn quarantine(&mut self) -> Result<(), model_error> {
        self.phase = model_phase::quarantined;
        Err(model_error::uncertainty)
    }

    fn new_entry(&self, page: u64) -> u64 {
        (self.fresh_range.base + page * page_size)
            | present
            | writable
            | user_accessible
            | paging::no_execute
            | ownership_marker
    }

    fn previous_entry(&self, word: usize) -> Result<(u64, bool), model_error> {
        let original = self
            .previous
            .candidate
            .expected_entry(word / entries_per_table, word % entries_per_table)
            .map_err(model_error::mapping)?;
        let before = self.previous.before_entry(word, original);
        let prior_write = (self.previous.first_leaf_word
            ..self.previous.first_leaf_word + self.previous.confirmed_pages as usize)
            .contains(&word);
        Ok((
            if prior_write {
                before | writable
            } else {
                before
            },
            prior_write,
        ))
    }

    fn revoke_selection(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        observed_revoked: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::prepared)?;
        self.verify(trees, true, 0, false)?;
        if !observed_revoked {
            return Err(model_error::observation);
        }
        self.phase = model_phase::revoked;
        Ok(())
    }

    fn begin_detach(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
    ) -> Result<model_store, model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::revoked)?;
        self.verify(trees, true, 0, false)?;
        self.phase = model_phase::detaching;
        Ok(model_store {
            tree: model_tree::caller,
            word: self.previous.parent_word,
            before: trees.caller[self.previous.parent_word],
            after: 0,
        })
    }

    fn finish_detach(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        store_reported_success: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::detaching)?;
        if !store_reported_success || self.verify(trees, false, 0, false).is_err() {
            return self.quarantine();
        }
        self.phase = model_phase::detached;
        Ok(())
    }

    fn confirm_detach_invalidation(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        observed_invalidated: bool,
        // All consumers, not merely the independently selected root, must be
        // quiescent before the first replacement/population store is possible.
        observed_quiescent: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::detached)?;
        if !observed_invalidated
            || !observed_quiescent
            || self.verify(trees, false, 0, false).is_err()
        {
            return self.quarantine();
        }
        self.phase = model_phase::changing;
        Ok(())
    }

    fn begin_leaf_store(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
    ) -> Result<model_store, model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::changing)?;
        self.verify(trees, false, self.confirmed_pages, false)?;
        let word = self.first_leaf_word + self.confirmed_pages as usize;
        let store = model_store {
            tree: model_tree::candidate,
            word,
            before: trees.candidate[word],
            after: self.new_entry(self.confirmed_pages),
        };
        self.pending = Some(store);
        self.phase = model_phase::storing;
        Ok(store)
    }

    fn finish_leaf_store(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        store_reported_success: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::storing)?;
        let store = self.pending.ok_or(model_error::phase)?;
        if !store_reported_success
            || trees.candidate.get(store.word) != Some(&store.after)
            || self
                .verify(trees, false, self.confirmed_pages + 1, false)
                .is_err()
        {
            return self.quarantine();
        }
        self.confirmed_pages += 1;
        self.pending = None;
        self.phase = if self.confirmed_pages == self.binding.request.page_count() {
            model_phase::changed
        } else {
            model_phase::changing
        };
        Ok(())
    }

    fn verify_replacement(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::changed)?;
        if self
            .verify(trees, false, self.confirmed_pages, false)
            .is_err()
        {
            return self.quarantine();
        }
        self.phase = model_phase::verified;
        Ok(())
    }

    fn begin_publish(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
    ) -> Result<model_store, model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::verified)?;
        if self
            .verify(trees, false, self.confirmed_pages, false)
            .is_err()
        {
            self.phase = model_phase::quarantined;
            return Err(model_error::uncertainty);
        }
        self.phase = model_phase::publishing;
        Ok(model_store {
            tree: model_tree::caller,
            word: self.previous.parent_word,
            before: 0,
            after: self.previous.installed_entry,
        })
    }

    fn finish_publish(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        store_reported_success: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::publishing)?;
        if !store_reported_success
            || trees.caller.get(self.previous.parent_word) != Some(&self.previous.installed_entry)
            || self
                .verify(trees, true, self.confirmed_pages, false)
                .is_err()
        {
            return self.quarantine();
        }
        self.phase = model_phase::published;
        Ok(())
    }

    fn confirm_publish_invalidation(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        observed_invalidated: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::published)?;
        if !observed_invalidated
            || self
                .verify(trees, true, self.confirmed_pages, false)
                .is_err()
        {
            return self.quarantine();
        }
        self.phase = model_phase::ready;
        Ok(())
    }

    /// Initial zeroing includes every rounded byte, including the final page
    /// slack. Only this exact successful completion admits writable use/Dirty.
    fn complete_model(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        result: u64,
        bytes: zero_byte_observation<'_>,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::ready)?;
        if result != self.binding.request.base() {
            return Err(model_error::result);
        }
        if self
            .verify(trees, true, self.confirmed_pages, false)
            .is_err()
        {
            return self.quarantine();
        }
        if self
            .policy
            .verify(&self.previous, self.binding.request, false, bytes)
            .is_err()
        {
            self.phase = model_phase::quarantined;
            return Err(model_error::bytes);
        }
        self.zero_admitted = true;
        self.phase = model_phase::completed;
        Ok(())
    }

    fn inspect_bytes(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        bytes: zero_byte_observation<'_>,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::completed)?;
        if !self.zero_admitted {
            return Err(model_error::phase);
        }
        if self
            .verify(trees, true, self.confirmed_pages, false)
            .is_err()
        {
            return self.quarantine();
        }
        if self
            .policy
            .verify(&self.previous, self.binding.request, true, bytes)
            .is_err()
        {
            self.phase = model_phase::quarantined;
            return Err(model_error::bytes);
        }
        Ok(())
    }

    /// Complete preflight before returning any inert spans. A crossing copy
    /// routes old and fresh storage separately; original physical contiguity
    /// must not be extended into the new owner or an unpopulated reservation.
    #[allow(clippy::too_many_arguments)]
    fn check_copy(
        &self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Result<zero_copy_geometry, model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::completed)?;
        if !self.zero_admitted {
            return Err(model_error::phase);
        }
        self.verify(trees, true, self.confirmed_pages, false)?;
        let end = address
            .checked_add(length as u64)
            .ok_or(model_error::bounds)?;
        let creation = self.previous.binding.retained.creation();
        let virtual_end = window_base + creation.rounded_byte_length();
        if length == 0 || length > copy_byte_limit || address < window_base || end > virtual_end {
            return Err(model_error::bounds);
        }
        let request = self.binding.request;
        let write = self
            .previous
            .binding
            .write
            .ok_or(model_error::binding)?
            .request;
        let original = self
            .previous
            .candidate
            .data_range(0)
            .ok_or(model_error::geometry)?;
        let mut spans = [None; 2];
        let mut cursor = address;
        for span in &mut spans {
            if cursor == end {
                break;
            }
            let page_end = (cursor & !(page_size - 1)) + page_size;
            let part_end = page_end.min(end);
            let fresh =
                cursor >= request.base() && cursor < request.base() + request.rounded_byte_length();
            let physical = if fresh {
                self.fresh_range.base + cursor - request.base()
            } else if cursor < window_base + original.length {
                original.base + cursor - window_base
            } else {
                return Err(model_error::bounds);
            };
            if direction == copy_direction::to_user
                && !fresh
                && !(self.previous.write_admitted
                    && cursor >= write.base()
                    && part_end <= write.base() + write.byte_length())
            {
                return Err(model_error::permission);
            }
            *span = Some(physical_range::new(physical, part_end - cursor));
            cursor = part_end;
        }
        if cursor != end {
            return Err(model_error::bounds);
        }
        Ok(zero_copy_geometry { spans })
    }

    fn begin_terminal(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        observed_revoked: bool,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        if matches!(
            self.phase,
            model_phase::terminal_pending | model_phase::terminal_quiescent
        ) {
            return Err(model_error::phase);
        }
        if !observed_revoked {
            return Err(model_error::observation);
        }
        self.phase = model_phase::terminal_pending;
        Ok(())
    }

    fn confirm_terminal(
        &mut self,
        binding: zero_binding,
        active_root: u64,
        trees: tree_observation<'_>,
        facts: terminal_observation,
    ) -> Result<(), model_error> {
        self.check_binding(binding, active_root)?;
        self.require(model_phase::terminal_pending)?;
        if !facts.selection_revoked
            || !facts.all_consumers_quiescent
            || !facts.edge_detached
            || !facts.translations_invalidated
        {
            return Err(model_error::observation);
        }
        // The only indeterminate leaf is the recorded attempted store. Either
        // exact old or exact new backing are acceptable for terminal clearing;
        // all confirmed leaves, untouched neighbors and ancestry stay exact.
        self.verify(trees, false, self.confirmed_pages, self.pending.is_some())?;
        self.phase = model_phase::terminal_quiescent;
        Ok(())
    }

    fn model_cleanup_permitted(&self) -> bool {
        // This is solely the exact-translation withdrawal/resource predicate.
        // It does not certify source integrity, successful computation or a
        // live allocator release. Byte inspection is a separate conjunction.
        self.phase == model_phase::terminal_quiescent
    }

    fn verify(
        &self,
        trees: tree_observation<'_>,
        published: bool,
        replaced_pages: u64,
        allow_pending: bool,
    ) -> Result<(), model_error> {
        let caller = self.previous.caller;
        let candidate = self.previous.candidate;
        if trees.caller.len() != caller.table_count() * entries_per_table
            || trees.candidate.len() != candidate.table_count() * entries_per_table
            || replaced_pages > self.binding.request.page_count()
        {
            return Err(model_error::observation);
        }
        for (word, actual) in trees.caller.iter().copied().enumerate() {
            let table = word / entries_per_table;
            let expected = if word == self.previous.parent_word && published {
                self.previous.installed_entry
            } else {
                caller
                    .expected_entry(table, word % entries_per_table)
                    .map_err(model_error::mapping)?
            };
            let allowed = if word == self.previous.parent_word {
                if published { accessed } else { 0 }
            } else {
                caller.permitted_runtime_bits(table, expected)
            };
            if actual & !allowed != expected {
                return Err(model_error::observation);
            }
        }
        for (word, actual) in trees.candidate.iter().copied().enumerate() {
            let node = candidate.plan.tables()[word / entries_per_table];
            let (before, prior_write) = self.previous_entry(word)?;
            let page = word
                .checked_sub(self.first_leaf_word)
                .map(|page| page as u64);
            let replaced = page.is_some_and(|page| page < replaced_pages);
            let expected = if replaced {
                self.new_entry(page.unwrap())
            } else {
                before
            };
            let pending_new = allow_pending
                && self.pending.is_some_and(|pending| {
                    pending.word == word
                        && pending.tree == model_tree::candidate
                        && pending.before & !accessed == before
                        && page == Some(self.confirmed_pages)
                        && pending.after == self.new_entry(self.confirmed_pages)
                        && actual & !accessed == pending.after
                });
            let allowed = if expected & present != 0
                && matches!(node.level(), table_level::directory | table_level::leaf)
            {
                accessed
                    | if node.level() == table_level::leaf
                        && (prior_write || (replaced && self.zero_admitted))
                    {
                        dirty
                    } else {
                        0
                    }
            } else {
                0
            };
            if actual & !allowed != expected && !pending_new {
                return Err(model_error::observation);
            }
        }
        Ok(())
    }
}

fn disjoint(left: physical_range, right: physical_range) -> Result<(), model_error> {
    let left_end = left.end().ok_or(model_error::geometry)?;
    let right_end = right.end().ok_or(model_error::geometry)?;
    if left.length == 0 || right.length == 0 || (left.base < right_end && right.base < left_end) {
        Err(model_error::geometry)
    } else {
        Ok(())
    }
}

mod tests;
