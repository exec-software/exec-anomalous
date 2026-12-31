extern crate std;

use super::*;
use crate::arch::x86_64::mapping_plan::{mapping_budget, mapping_request, reserved_request};
use crate::arch::x86_64::owned_source::{owned_source, source_budget, source_memory};
use crate::arch::x86_64::paging::{cache_policy, page_permissions};
use crate::boot_omen::memory_region;
use crate::identity::{circle_id, task_id};
use anomalous_veil_protocol::source_mapping::source_mapping_request;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_read::{source_binding, source_grant};
use core::num::NonZeroU64;
use std::{vec, vec::Vec};

const frame_count: usize = 2048;
const independent_root: u64 = frame_count as u64 * page_size;
const source_length: u64 = 2_129_424;
const reservation_length: u64 = 2_174_352;
const original_pages: u64 = 520;
const virtual_pages: u64 = 531;
const first_write_page: u64 = 512;
const write_pages: u64 = 6;
const write_source_offset: u64 = 0x1ff000;
const first_zero_page: u64 = first_write_page + write_pages;
const zero_base: u64 = window_base + first_zero_page * page_size;
const zero_length: u64 = 0xcd90;

struct fixture_memory(Vec<u8>);

impl fixture_memory {
    fn clear(&mut self, range: physical_range) -> bool {
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.0.get_mut(range.base as usize..end as usize) else {
            return false;
        };
        bytes.fill(0);
        true
    }
}

// SAFETY: Fixture storage is private bounded RAM, used only to construct and
// clean real retained owners. The zero model never receives this backend.
unsafe impl mapping_memory for fixture_memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }

    unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64> {
        if !table.is_multiple_of(page_size) || index >= entries_per_table {
            return None;
        }
        let start = table as usize + index * 8;
        Some(u64::from_le_bytes(
            self.0.get(start..start + 8)?.try_into().ok()?,
        ))
    }

    unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool {
        if !table.is_multiple_of(page_size) || index >= entries_per_table {
            return false;
        }
        let start = table as usize + index * 8;
        let Some(bytes) = self.0.get_mut(start..start + 8) else {
            return false;
        };
        bytes.copy_from_slice(&value.to_le_bytes());
        true
    }

    fn active_root(&self) -> u64 {
        independent_root
    }
}

// SAFETY: Every read/write checks the complete supplied range against the same
// private fixture allocation. Copied slices never alias that allocation.
unsafe impl source_memory for fixture_memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }

    unsafe fn write(&mut self, range: physical_range, source: &[u8]) -> bool {
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.0.get_mut(range.base as usize..end as usize) else {
            return false;
        };
        if bytes.len() != source.len() {
            return false;
        }
        bytes.copy_from_slice(source);
        true
    }

    unsafe fn read(&mut self, range: physical_range, destination: &mut [u8]) -> bool {
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.0.get(range.base as usize..end as usize) else {
            return false;
        };
        if bytes.len() != destination.len() {
            return false;
        }
        destination.copy_from_slice(bytes);
        true
    }
}

#[derive(Clone)]
struct snapshots {
    caller: Vec<u64>,
    candidate: Vec<u64>,
}

impl snapshots {
    fn observation(&self) -> tree_observation<'_> {
        tree_observation {
            caller: &self.caller,
            candidate: &self.candidate,
        }
    }

    fn apply(&mut self, store: model_store) {
        let words = match store.tree {
            model_tree::caller => &mut self.caller,
            model_tree::candidate => &mut self.candidate,
        };
        assert_eq!(words[store.word], store.before);
        words[store.word] = store.after;
    }
}

struct byte_fixture {
    baseline: Vec<u8>,
    source: Vec<u8>,
    entry_destination: Vec<u8>,
    destination: Vec<u8>,
    fresh: Vec<u8>,
}

impl byte_fixture {
    fn new() -> Self {
        let baseline: Vec<u8> = (0..source_length)
            .map(|offset| (offset % 251) as u8)
            .collect();
        let mut destination = baseline.clone();
        destination.resize(original_pages as usize * page_size as usize, 0);
        Self {
            source: baseline.clone(),
            entry_destination: destination.clone(),
            baseline,
            destination,
            fresh: vec![0; 13 * page_size as usize],
        }
    }

    fn observation(&self) -> zero_byte_observation<'_> {
        zero_byte_observation {
            retained: byte_observation {
                source: &self.source,
                destination: &self.destination,
            },
            fresh: &self.fresh,
        }
    }
}

fn retained() -> source_mapping_retained_context {
    let binding = source_binding::new(source_grant, source_length, 0x1234).unwrap();
    let creation = source_mapping_request::decode(
        11,
        binding,
        [
            11,
            source_grant,
            window_base,
            reservation_length,
            source_length,
            1,
        ],
    )
    .unwrap();
    source_mapping_retained_context::new(
        creation,
        binding,
        source_mapping_handle::new(1, 3).unwrap(),
    )
    .unwrap()
}

fn identity(slot: usize) -> task_identity {
    task_identity::new(
        task_id::try_from_parts(slot, 7).unwrap(),
        circle_id::try_from_parts(slot, 9).unwrap(),
    )
}

fn owner(base: u64, pages: u64, tail: u64) -> staged_mapping {
    let reservations = [reserved_request {
        virtual_address: base + pages * page_size,
        page_count: tail,
    }];
    staged_mapping::new(
        mapping_plan::new(
            &[mapping_request {
                virtual_address: base,
                page_count: pages,
                permissions: page_permissions {
                    user: true,
                    writable: false,
                    executable: false,
                    cache: cache_policy::write_back,
                },
            }],
            if tail == 0 { &[] } else { &reservations },
            mapping_budget {
                data_pages: pages,
                table_frames: 32,
            },
        )
        .unwrap(),
    )
}

fn observe(owner: &staged_mapping, memory: &fixture_memory) -> Vec<u64> {
    let mut words = Vec::new();
    for table in 0..owner.table_count() {
        let start = owner.table_address(table).unwrap() as usize;
        words.extend(
            memory.0[start..start + page_size as usize]
                .chunks_exact(8)
                .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap())),
        );
    }
    words
}

fn permission_ready(model: &mut replacement_model<'_>, trees: &mut snapshots) {
    let binding = model.binding;
    model
        .revoke_selection(binding, independent_root, trees.observation(), true)
        .unwrap();
    let store = model
        .begin_detach(binding, independent_root, trees.observation())
        .unwrap();
    trees.apply(store);
    model
        .finish_detach(binding, independent_root, trees.observation(), true)
        .unwrap();
    model
        .confirm_detach_invalidation(binding, independent_root, trees.observation(), true)
        .unwrap();
    for _ in 0..model.replacement_pages() {
        let store = model
            .begin_leaf_store(binding, independent_root, trees.observation())
            .unwrap();
        trees.apply(store);
        model
            .finish_leaf_store(binding, independent_root, trees.observation(), true)
            .unwrap();
    }
    model
        .verify_replacement(binding, independent_root, trees.observation())
        .unwrap();
    let store = model
        .begin_publish(binding, independent_root, trees.observation())
        .unwrap();
    trees.apply(store);
    model
        .finish_publish(binding, independent_root, trees.observation(), true)
        .unwrap();
    model
        .confirm_publish_invalidation(binding, independent_root, trees.observation(), true)
        .unwrap();
}

fn exercise(
    run: impl FnOnce(
        replacement_model<'_>,
        &mut snapshots,
        &frame_allocator<'_>,
        &owned_source,
        &frame_lease,
        &mut byte_fixture,
    ),
) {
    exercise_pages(13, run);
}

fn exercise_pages(
    fresh_pages: usize,
    run: impl FnOnce(
        replacement_model<'_>,
        &mut snapshots,
        &frame_allocator<'_>,
        &owned_source,
        &frame_lease,
        &mut byte_fixture,
    ),
) {
    exercise_placement(fresh_pages, first_write_page, run);
}

fn exercise_placement(
    fresh_pages: usize,
    write_first: u64,
    run: impl FnOnce(
        replacement_model<'_>,
        &mut snapshots,
        &frame_allocator<'_>,
        &owned_source,
        &frame_lease,
        &mut byte_fixture,
    ),
) {
    let mut ledger = vec![0; frame_count];
    let mut allocator = frame_allocator::initialize(
        &mut ledger,
        &[memory_region {
            base: 0,
            length: frame_count as u64 * page_size,
            kind: 1,
            attributes: 1,
        }],
        &[physical_range::new(0, page_size)],
    )
    .unwrap();
    let initial = allocator.accounting();
    let mut memory = fixture_memory(vec![0xa5; frame_count * page_size as usize]);
    let mut bytes = byte_fixture::new();
    bytes.fresh.resize(fresh_pages * page_size as usize, 0);
    // SAFETY: This fixture acts as the exclusive provisioning controller over
    // its private modeled RAM; no hardware or other task can use these owners.
    let mut source = unsafe {
        owned_source::new_provisioned(
            source_grant,
            source_length,
            source_budget {
                max_bytes: source_length,
                max_pages: original_pages as usize,
            },
        )
    }
    .unwrap();
    let mut caller = owner(0x400000, 1, 0);
    let mut candidate = owner(window_base, original_pages, virtual_pages - original_pages);
    // SAFETY: Exclusive construction in private fixture RAM, no selected owner.
    let mut fresh = unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        candidate.build(&mut allocator, &mut memory).unwrap();
        source.allocate(&mut allocator, &mut memory).unwrap();
        for (index, chunk) in bytes.baseline.chunks(4096).enumerate() {
            source
                .append_provisioned(source_grant, (index * 4096) as u64, chunk, &mut memory)
                .unwrap();
        }
        source.seal_provisioned(source_grant).unwrap();
        allocator
            .allocate_with(fresh_pages, 1, frame_purpose::data, |range| {
                memory.clear(range)
            })
            .unwrap()
    };
    allocator.bind(&fresh).unwrap();
    caller.hardware_used = true;
    let retained = retained();
    let execute = source_mapping_execute_request::decode(
        12,
        retained.binding(),
        retained,
        [
            12,
            1,
            3,
            source_grant,
            source_length,
            0x1234,
            window_base + 40 * page_size,
            393 * page_size,
            40 * page_size,
            5,
            0,
            0,
        ],
    )
    .unwrap();
    let binding = model_binding {
        caller: identity(1),
        veil: identity(2),
        source_origin: source_origin::provisioned(NonZeroU64::new(source_grant).unwrap()),
        retained,
        request: execute,
        write: None,
        caller_root: caller.root_address().unwrap(),
        candidate_root: candidate.root_address().unwrap(),
        graft_hardware_admitted: true,
        correlation: [2, 3, 4, 5],
        mutation_epoch: 1,
    };
    let mut trees = snapshots {
        caller: observe(&caller, &memory),
        candidate: observe(&candidate, &memory),
    };
    let parent = table(&caller, table_level::directory_pointer, 0).unwrap() * entries_per_table
        + parent_slot;
    let directory = table(&candidate, table_level::directory, 4).unwrap();
    trees.caller[parent] = candidate.table_address(directory).unwrap()
        | present
        | writable
        | user_accessible
        | ownership_marker
        | accessed;
    for (index, node) in candidate.plan.tables().iter().enumerate() {
        if matches!(node.level(), table_level::directory | table_level::leaf) {
            for word in
                &mut trees.candidate[index * entries_per_table..(index + 1) * entries_per_table]
            {
                if *word & present != 0 {
                    *word |= accessed;
                }
            }
        }
    }
    let physical_before = memory.0.clone();
    let accounting = allocator.accounting();
    {
        let mut previous = replacement_model::new(
            &caller,
            &candidate,
            binding,
            independent_root,
            trees.observation(),
        )
        .unwrap();
        permission_ready(&mut previous, &mut trees);
        previous
            .complete_model(
                previous.binding,
                independent_root,
                trees.observation(),
                execute.base(),
            )
            .unwrap();
        let write = source_mapping_write_request::decode(
            14,
            retained.binding(),
            retained,
            execute,
            [
                14,
                1,
                3,
                source_grant,
                source_length,
                0x1234,
                window_base + write_first * page_size,
                write_pages * page_size,
                (write_first - 1) * page_size,
                3,
                0,
                0,
            ],
        )
        .unwrap();
        previous
            .begin_write(
                write,
                [2, 3, 6, 7],
                2,
                independent_root,
                trees.observation(),
            )
            .unwrap();
        permission_ready(&mut previous, &mut trees);
        let destination_start = write.destination_offset() as usize;
        let source_start = write.source_offset() as usize;
        let length = write.byte_length() as usize;
        assert_ne!(destination_start, source_start);
        bytes.destination[destination_start..destination_start + length]
            .copy_from_slice(&bytes.baseline[source_start..source_start + length]);
        let policy = retained_byte_model::new(retained, &bytes.baseline).unwrap();
        previous
            .complete_write_model(
                previous.binding,
                independent_root,
                trees.observation(),
                write.base(),
                &policy,
                bytes.observation().retained,
            )
            .unwrap();
        // Real preceding user writes may already have changed these six pages.
        // Their exact transaction-entry bytes must survive zero replacement.
        for byte in &mut bytes.destination[destination_start..destination_start + length] {
            *byte ^= 0x67;
        }
        bytes.entry_destination.clone_from(&bytes.destination);
        for word in &mut trees.candidate[previous.first_leaf_word..previous.first_leaf_word + 6] {
            *word |= dirty;
        }
        run(
            previous, &mut trees, &allocator, &source, &fresh, &mut bytes,
        );
    }
    assert_eq!(memory.0, physical_before, "models never write physical RAM");
    assert_eq!(
        allocator.accounting(),
        accounting,
        "models retain every lease"
    );
    assert_eq!(
        candidate.data_range(0).unwrap().length / page_size,
        original_pages
    );
    assert_eq!(fresh.frame_count(), fresh_pages);
    assert_eq!(
        candidate.plan.reservations().next().unwrap().page_count(),
        virtual_pages - original_pages
    );
    // SAFETY: Only inert snapshots changed; hardware never consumed these
    // owners. Drop immutable model borrows before explicit real fixture cleanup.
    unsafe {
        allocator.unbind(&fresh).unwrap();
        let accounting = allocator.accounting();
        assert!(allocator.release_with(&mut fresh, |_| false).is_err());
        assert_eq!(allocator.accounting(), accounting);
        assert_eq!(fresh.frame_count(), fresh_pages);
        assert!(fresh.range().is_some());
        allocator
            .release_with(&mut fresh, |range| memory.clear(range))
            .unwrap();
        source.cleanup(&mut allocator, &mut memory).unwrap();
        candidate.cleanup(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = false;
        caller.cleanup(&mut allocator, &mut memory).unwrap();
    }
    assert_eq!(allocator.accounting(), initial);
}

fn request(
    previous: &replacement_model<'_>,
    base: u64,
    length: u64,
) -> source_mapping_zero_request {
    let retained = previous.binding.retained;
    source_mapping_zero_request::decode(
        15,
        retained.binding(),
        retained,
        previous.binding.request,
        previous.binding.write.unwrap().request,
        [
            15,
            1,
            3,
            source_grant,
            source_length,
            0x1234,
            base,
            length,
            3,
            0,
            0,
            0,
        ],
    )
    .unwrap()
}

fn binding(previous: &replacement_model<'_>) -> zero_binding {
    zero_binding {
        previous: previous.binding,
        request: request(previous, zero_base, zero_length),
        correlation: [2, 3, 8, 9],
        mutation_epoch: 3,
    }
}

#[allow(clippy::too_many_arguments)]
fn start<'a, 'ledger>(
    previous: replacement_model<'a>,
    allocator: &'a frame_allocator<'ledger>,
    source: &'a owned_source,
    fresh: &'a frame_lease,
    policy: &'a zero_byte_model<'a>,
    trees: &snapshots,
    bytes: zero_byte_observation<'_>,
) -> zero_model<'a, 'ledger> {
    let binding = binding(&previous);
    let mut slot = Some(previous);
    let model = zero_model::new(
        &mut slot,
        binding,
        allocator,
        source.reader().unwrap(),
        fresh,
        policy,
        independent_root,
        trees.observation(),
        bytes,
    )
    .unwrap();
    assert!(slot.is_none(), "the earlier model must be consumed/fenced");
    model
}

fn detach(model: &mut zero_model<'_, '_>, trees: &mut snapshots) {
    model
        .revoke_selection(model.binding, independent_root, trees.observation(), true)
        .unwrap();
    let store = model
        .begin_detach(model.binding, independent_root, trees.observation())
        .unwrap();
    trees.apply(store);
    model
        .finish_detach(model.binding, independent_root, trees.observation(), true)
        .unwrap();
    model
        .confirm_detach_invalidation(
            model.binding,
            independent_root,
            trees.observation(),
            true,
            true,
        )
        .unwrap();
}

fn one_page(model: &mut zero_model<'_, '_>, trees: &mut snapshots) {
    let store = model
        .begin_leaf_store(model.binding, independent_root, trees.observation())
        .unwrap();
    assert_eq!(store.after, model.new_entry(model.confirmed_pages));
    trees.apply(store);
    model
        .finish_leaf_store(model.binding, independent_root, trees.observation(), true)
        .unwrap();
}

fn ready(model: &mut zero_model<'_, '_>, trees: &mut snapshots) {
    detach(model, trees);
    for _ in 0..model.binding.request.page_count() {
        one_page(model, trees);
    }
    model
        .verify_replacement(model.binding, independent_root, trees.observation())
        .unwrap();
    let store = model
        .begin_publish(model.binding, independent_root, trees.observation())
        .unwrap();
    trees.apply(store);
    model
        .finish_publish(model.binding, independent_root, trees.observation(), true)
        .unwrap();
    model
        .confirm_publish_invalidation(model.binding, independent_root, trees.observation(), true)
        .unwrap();
}

fn complete(model: &mut zero_model<'_, '_>, trees: &snapshots, bytes: zero_byte_observation<'_>) {
    model
        .complete_model(
            model.binding,
            independent_root,
            trees.observation(),
            model.binding.request.base(),
            bytes,
        )
        .unwrap();
}

fn terminal_facts() -> terminal_observation {
    terminal_observation {
        selection_revoked: true,
        all_consumers_quiescent: true,
        edge_detached: true,
        translations_invalidated: true,
    }
}

fn terminal(model: &mut zero_model<'_, '_>, trees: &mut snapshots) {
    model
        .begin_terminal(model.binding, independent_root, true)
        .unwrap();
    trees.caller[model.previous.parent_word] = 0;
    model
        .confirm_terminal(
            model.binding,
            independent_root,
            trees.observation(),
            terminal_facts(),
        )
        .unwrap();
    assert!(model.model_cleanup_permitted());
}

/// Test-only rewind of inert state to explore failures at an already reached
/// transition. It cannot clone a live owner, lease, scheduler or hardware token.
#[derive(Clone, Copy)]
struct checkpoint {
    phase: model_phase,
    confirmed: u64,
    pending: Option<model_store>,
    admitted: bool,
}

impl checkpoint {
    fn of(model: &zero_model<'_, '_>) -> Self {
        Self {
            phase: model.phase,
            confirmed: model.confirmed_pages,
            pending: model.pending,
            admitted: model.zero_admitted,
        }
    }
    fn restore(self, model: &mut zero_model<'_, '_>) {
        model.phase = self.phase;
        model.confirmed_pages = self.confirmed;
        model.pending = self.pending;
        model.zero_admitted = self.admitted;
    }
}

#[test]
fn zero_model_retains_533_frames_maps_531_and_preserves_prior_provenance() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let prior_binding = previous.binding;
        let old_data = previous.candidate.data_range(0).unwrap();
        let old_trees = trees.clone();
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        assert_eq!(model.binding.request.first_page(), first_zero_page);
        assert_eq!(model.binding.request.page_count(), 13);
        assert_eq!(model.binding.request.replaced_page_count(), 2);
        assert_eq!(model.binding.request.newly_populated_page_count(), 11);
        assert_eq!(model.binding.request.byte_length(), 52_624);
        assert_eq!(model.binding.request.rounded_byte_length(), 53_248);
        assert_eq!(model.first_leaf_word % entries_per_table, 6);
        assert_eq!(model.previous.binding, prior_binding);
        assert!(model.previous.write_admitted);
        assert_eq!(
            old_data.length / page_size + fresh.frame_count() as u64,
            533
        );
        assert_eq!(
            original_pages + model.binding.request.newly_populated_page_count(),
            virtual_pages
        );
        assert!(!model.model_cleanup_permitted());
        ready(&mut model, trees);
        assert!(!model.zero_admitted);
        for (word, actual) in trees.candidate.iter().copied().enumerate() {
            if (model.first_leaf_word..model.first_leaf_word + 13).contains(&word) {
                let page = word - model.first_leaf_word;
                assert_eq!(actual, model.new_entry(page as u64));
                assert_eq!(
                    paging::entry_address(actual),
                    model.fresh_range.base + page as u64 * page_size
                );
                assert_ne!(actual & paging::no_execute, 0);
                assert_eq!(actual & (accessed | dirty), 0);
                assert_eq!(old_trees.candidate[word] & present != 0, page < 2);
            } else {
                assert_eq!(actual, old_trees.candidate[word]);
            }
        }
        complete(&mut model, trees, bytes.observation());
        assert!(model.zero_admitted);
        assert_eq!(model.previous.candidate.data_range(0), Some(old_data));
        assert_eq!(
            model.previous.binding.write.unwrap().execute_correlation,
            [2, 3, 4, 5]
        );
        assert_eq!(model.previous.binding.correlation, [2, 3, 6, 7]);
        assert_eq!(
            model.complete_model(
                model.binding,
                independent_root,
                trees.observation(),
                zero_base,
                bytes.observation()
            ),
            Err(model_error::phase)
        );
        terminal(&mut model, trees);
        assert!(model.zero_admitted && model.previous.write_admitted);
    });
}

#[test]
fn zero_constructor_rejects_stale_metadata_active_roots_and_preserves_previous_slot() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let binding = binding(&previous);
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut slot = Some(previous);
        for root in [
            0,
            binding.previous.caller_root,
            binding.previous.candidate_root,
        ] {
            let result = zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                root,
                trees.observation(),
                bytes.observation(),
            );
            assert!(matches!(result, Err(model_error::active_root)));
            assert_eq!(slot.as_ref().unwrap().binding, binding.previous);
        }
        let mut stale = [binding; 6];
        stale[0].correlation = binding.previous.correlation;
        stale[1].correlation[0] += 1;
        stale[2].correlation[1] += 1;
        stale[3].mutation_epoch = binding.previous.mutation_epoch;
        stale[4].previous.write.as_mut().unwrap().execute_epoch += 1;
        stale[5]
            .previous
            .write
            .as_mut()
            .unwrap()
            .execute_correlation[2] += 1;
        for bad in stale {
            assert!(matches!(
                zero_model::new(
                    &mut slot,
                    bad,
                    allocator,
                    source.reader().unwrap(),
                    fresh,
                    &policy,
                    independent_root,
                    trees.observation(),
                    bytes.observation()
                ),
                Err(model_error::binding)
            ));
            assert_eq!(slot.as_ref().unwrap().phase, model_phase::completed);
        }
        slot.as_mut().unwrap().phase = model_phase::ready;
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::phase)
        ));
        slot.as_mut().unwrap().phase = model_phase::completed;
        slot.as_mut().unwrap().write_admitted = false;
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::binding)
        ));
        slot.as_mut().unwrap().write_admitted = true;
        let mut hostile = trees.clone();
        hostile.candidate[0] ^= page_size;
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                hostile.observation(),
                bytes.observation()
            ),
            Err(model_error::observation)
        ));
        let mut model = zero_model::new(
            &mut slot,
            binding,
            allocator,
            source.reader().unwrap(),
            fresh,
            &policy,
            independent_root,
            trees.observation(),
            bytes.observation(),
        )
        .unwrap();
        assert!(slot.is_none());
        for bad in stale {
            assert_eq!(
                model.revoke_selection(bad, independent_root, trees.observation(), true),
                Err(model_error::binding)
            );
        }
        terminal(&mut model, trees);
    });
}

#[test]
fn zero_constructor_requires_authentic_bound_fresh_data_and_source_lineage() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let binding = binding(&previous);
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut slot = Some(previous);
        let mut other_ledger = vec![0; frame_count];
        let mut other = frame_allocator::initialize(
            &mut other_ledger,
            &[memory_region {
                base: 0,
                length: frame_count as u64 * page_size,
                kind: 1,
                attributes: 1,
            }],
            &[physical_range::new(0, page_size)],
        )
        .unwrap();
        // SAFETY: Only a modeled allocator extent is initialized; no physical
        // access occurs, and this unrelated allocator never enters an owner.
        let mut unrelated =
            unsafe { other.allocate_with(13, 1, frame_purpose::data, |_| true) }.unwrap();
        other.bind(&unrelated).unwrap();
        let mut other_memory = fixture_memory(vec![0xa5; frame_count * page_size as usize]);
        // SAFETY: A separate fixture provisioning controller owns this entire
        // private allocator/RAM pair. Matching copied metadata must not make
        // its sealed source part of the original allocator's retained graph.
        let mut foreign_source = unsafe {
            let mut owner = owned_source::new_provisioned(
                source_grant,
                source_length,
                source_budget {
                    max_bytes: source_length,
                    max_pages: original_pages as usize,
                },
            )
            .unwrap();
            owner.allocate(&mut other, &mut other_memory).unwrap();
            for (index, chunk) in bytes.baseline.chunks(4096).enumerate() {
                owner
                    .append_provisioned(
                        source_grant,
                        (index * 4096) as u64,
                        chunk,
                        &mut other_memory,
                    )
                    .unwrap();
            }
            owner.seal_provisioned(source_grant).unwrap();
            owner
        };
        assert_eq!(foreign_source.origin(), source.origin());
        assert_eq!(foreign_source.grant(), source.grant());
        assert_eq!(foreign_source.length(), source.length());
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                foreign_source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::binding)
        ));
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                &unrelated,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::binding)
        ));
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                &other,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::mapping(_))
        ));
        assert!(slot.is_some());
        let candidate = slot.as_ref().unwrap().candidate;
        let old_table = &candidate.tables.as_ref().unwrap().lease;
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                old_table,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::mapping(_))
        ));
        let caller = slot.as_ref().unwrap().caller;
        let caller_data = &caller.data[0].as_ref().unwrap().lease;
        assert_eq!(allocator.is_bound(caller_data), Ok(true));
        assert_eq!(caller_data.purpose(), frame_purpose::data);
        assert_eq!(caller_data.frame_count(), 1);
        let alias_binding = zero_binding {
            request: request(
                slot.as_ref().unwrap(),
                window_base + 448 * page_size,
                page_size,
            ),
            ..binding
        };
        let mut alias_bytes = bytes.observation();
        alias_bytes.fresh = &alias_bytes.fresh[..page_size as usize];
        // Authentic lineage, purpose and exact size are insufficient: this
        // bound lease already belongs to retained caller storage.
        assert!(matches!(
            zero_model::new(
                &mut slot,
                alias_binding,
                allocator,
                source.reader().unwrap(),
                caller_data,
                &policy,
                independent_root,
                trees.observation(),
                alias_bytes
            ),
            Err(model_error::geometry)
        ));
        assert!(slot.is_some());
        other.unbind(&unrelated).unwrap();
        // SAFETY: These foreign fixture owners were rejected without any
        // model consuming the slot; no hardware ever used their private RAM.
        unsafe {
            other.release_with(&mut unrelated, |_| true).unwrap();
            foreign_source
                .cleanup(&mut other, &mut other_memory)
                .unwrap();
        }
    });
}

#[test]
fn zero_model_checks_physical_independence_with_checked_complete_ranges() {
    for (left, right) in [
        (
            physical_range::new(0x1000, 0xd000),
            physical_range::new(0x2000, 0x1000),
        ),
        (
            physical_range::new(0x1000, 0xd000),
            physical_range::new(0x1000, 0xd000),
        ),
        (
            physical_range::new(0x1000, 0xd000),
            physical_range::new(0, 0x2000),
        ),
        (
            physical_range::new(u64::MAX - 1, 4),
            physical_range::new(0x1000, 0x1000),
        ),
        (
            physical_range::new(0x1000, 0),
            physical_range::new(0x2000, 0x1000),
        ),
    ] {
        assert_eq!(disjoint(left, right), Err(model_error::geometry));
    }
    assert_eq!(
        disjoint(
            physical_range::new(0x1000, 0xd000),
            physical_range::new(0xe000, 0x1000)
        ),
        Ok(())
    );
}

#[test]
fn zero_every_leaf_failure_preserves_exact_prefix_pending_old_or_new_and_all_storage() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        detach(&mut model, trees);
        for page in 0..13 {
            let reached = checkpoint::of(&model);
            let reached_trees = trees.clone();
            for failure in 0..3 {
                reached.restore(&mut model);
                *trees = reached_trees.clone();
                let store = model
                    .begin_leaf_store(model.binding, independent_root, trees.observation())
                    .unwrap();
                assert_eq!(model.pending, Some(store));
                if failure != 0 {
                    trees.apply(store);
                }
                if failure == 2 {
                    trees.candidate[store.word] ^= page_size;
                }
                assert_eq!(
                    model.finish_leaf_store(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        failure == 2
                    ),
                    Err(model_error::uncertainty)
                );
                assert_eq!(model.confirmed_pages, page);
                assert_eq!(model.pending, Some(store));
                assert!(!model.zero_admitted && model.previous.write_admitted);
                assert!(!model.model_cleanup_permitted());
                assert_eq!(
                    model.check_copy(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        copy_direction::from_user,
                        zero_base,
                        1
                    ),
                    Err(model_error::phase)
                );
                assert_eq!(
                    model.begin_leaf_store(model.binding, independent_root, trees.observation()),
                    Err(model_error::phase)
                );
                model
                    .begin_terminal(model.binding, independent_root, true)
                    .unwrap();
                if failure == 2 {
                    assert_eq!(
                        model.confirm_terminal(
                            model.binding,
                            independent_root,
                            trees.observation(),
                            terminal_facts()
                        ),
                        Err(model_error::observation)
                    );
                }
                let uncertain = checkpoint::of(&model);
                for actual in [store.before, store.after] {
                    uncertain.restore(&mut model);
                    trees.candidate[store.word] = actual;
                    assert_eq!(
                        model.confirm_terminal(
                            model.binding,
                            independent_root,
                            trees.observation(),
                            terminal_facts()
                        ),
                        Ok(())
                    );
                    assert!(model.model_cleanup_permitted());
                }
                uncertain.restore(&mut model);
                trees.candidate[store.word] = store.after | dirty;
                assert_eq!(
                    model.confirm_terminal(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        terminal_facts()
                    ),
                    Err(model_error::observation)
                );
                trees.candidate[store.word] = store.before;
                if page + 1 < 13 {
                    let next = store.word + 1;
                    let before = trees.candidate[next];
                    trees.candidate[next] = model.new_entry(page + 1);
                    assert_eq!(
                        model.confirm_terminal(
                            model.binding,
                            independent_root,
                            trees.observation(),
                            terminal_facts()
                        ),
                        Err(model_error::observation)
                    );
                    trees.candidate[next] = before;
                }
            }
            reached.restore(&mut model);
            *trees = reached_trees;
            one_page(&mut model, trees);
        }
        terminal(&mut model, trees);
    });
}

#[test]
fn zero_detach_and_invalidation_require_quiescence_before_any_leaf_store() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        assert_eq!(
            model.revoke_selection(model.binding, independent_root, trees.observation(), false),
            Err(model_error::observation)
        );
        assert_eq!(
            model.begin_leaf_store(model.binding, independent_root, trees.observation()),
            Err(model_error::phase)
        );
        model
            .revoke_selection(model.binding, independent_root, trees.observation(), true)
            .unwrap();
        let reached = checkpoint::of(&model);
        let before = trees.clone();
        for changed in [false, true] {
            reached.restore(&mut model);
            *trees = before.clone();
            let store = model
                .begin_detach(model.binding, independent_root, trees.observation())
                .unwrap();
            if changed {
                trees.apply(store);
            }
            assert_eq!(
                model.finish_detach(model.binding, independent_root, trees.observation(), false),
                Err(model_error::uncertainty)
            );
            assert_eq!(model.confirmed_pages, 0);
            assert!(!model.model_cleanup_permitted());
            terminal(&mut model, trees);
        }
        reached.restore(&mut model);
        *trees = before;
        let store = model
            .begin_detach(model.binding, independent_root, trees.observation())
            .unwrap();
        trees.apply(store);
        model
            .finish_detach(model.binding, independent_root, trees.observation(), true)
            .unwrap();
        let detached = checkpoint::of(&model);
        for (invalidated, quiescent) in [(false, true), (true, false), (false, false)] {
            detached.restore(&mut model);
            assert_eq!(
                model.confirm_detach_invalidation(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    invalidated,
                    quiescent
                ),
                Err(model_error::uncertainty)
            );
            assert_eq!(
                model.begin_leaf_store(model.binding, independent_root, trees.observation()),
                Err(model_error::phase)
            );
            assert_eq!(model.confirmed_pages, 0);
            terminal(&mut model, trees);
        }
    });
}

#[test]
fn zero_publication_and_completion_keep_use_closed_on_every_failed_observation() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        detach(&mut model, trees);
        for _ in 0..13 {
            one_page(&mut model, trees);
        }
        assert_eq!(
            model.begin_publish(model.binding, independent_root, trees.observation()),
            Err(model_error::phase)
        );
        model
            .verify_replacement(model.binding, independent_root, trees.observation())
            .unwrap();
        let verified = checkpoint::of(&model);
        let before = trees.clone();
        for changed in [false, true] {
            verified.restore(&mut model);
            *trees = before.clone();
            let store = model
                .begin_publish(model.binding, independent_root, trees.observation())
                .unwrap();
            if changed {
                trees.apply(store);
            }
            assert_eq!(
                model.finish_publish(model.binding, independent_root, trees.observation(), false),
                Err(model_error::uncertainty)
            );
            assert!(!model.zero_admitted && !model.model_cleanup_permitted());
            terminal(&mut model, trees);
        }
        verified.restore(&mut model);
        *trees = before;
        let store = model
            .begin_publish(model.binding, independent_root, trees.observation())
            .unwrap();
        trees.apply(store);
        model
            .finish_publish(model.binding, independent_root, trees.observation(), true)
            .unwrap();
        let published = checkpoint::of(&model);
        assert_eq!(
            model.complete_model(
                model.binding,
                independent_root,
                trees.observation(),
                zero_base,
                bytes.observation()
            ),
            Err(model_error::phase)
        );
        assert_eq!(
            model.confirm_publish_invalidation(
                model.binding,
                independent_root,
                trees.observation(),
                false
            ),
            Err(model_error::uncertainty)
        );
        published.restore(&mut model);
        model
            .confirm_publish_invalidation(
                model.binding,
                independent_root,
                trees.observation(),
                true,
            )
            .unwrap();
        assert_eq!(
            model.complete_model(
                model.binding,
                independent_root,
                trees.observation(),
                zero_base + page_size,
                bytes.observation()
            ),
            Err(model_error::result)
        );
        assert!(!model.zero_admitted);
        complete(&mut model, trees, bytes.observation());
        terminal(&mut model, trees);
    });
}

#[test]
fn zero_initial_content_gate_covers_each_fresh_page_rounded_tail_and_frozen_old_write() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        ready(&mut model, trees);
        let state = checkpoint::of(&model);
        for offset in (0..13)
            .map(|page| page * page_size as usize)
            .chain([zero_length as usize, 13 * page_size as usize - 1])
        {
            state.restore(&mut model);
            bytes.fresh[offset] = 1;
            assert_eq!(
                model.complete_model(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    zero_base,
                    bytes.observation()
                ),
                Err(model_error::bytes)
            );
            assert!(!model.zero_admitted);
            bytes.fresh[offset] = 0;
        }
        // Old writable bytes remain frozen across this transaction even though
        // the earlier admitted write permits them after ordinary use resumes.
        for offset in [
            first_write_page as usize * page_size as usize,
            first_zero_page as usize * page_size as usize - 1,
            first_zero_page as usize * page_size as usize,
            source_length as usize,
            original_pages as usize * page_size as usize - 1,
        ] {
            state.restore(&mut model);
            bytes.destination[offset] ^= 1;
            assert_eq!(
                model.complete_model(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    zero_base,
                    bytes.observation()
                ),
                Err(model_error::bytes)
            );
            bytes.destination[offset] ^= 1;
        }
        state.restore(&mut model);
        bytes.source[first_zero_page as usize * page_size as usize] ^= 1;
        assert_eq!(
            model.complete_model(
                model.binding,
                independent_root,
                trees.observation(),
                zero_base,
                bytes.observation()
            ),
            Err(model_error::bytes)
        );
        bytes.source[first_zero_page as usize * page_size as usize] ^= 1;
        state.restore(&mut model);
        complete(&mut model, trees, bytes.observation());
        terminal(&mut model, trees);
    });
}

#[test]
fn zero_after_admission_all_fresh_bytes_mutable_but_displaced_original_and_source_stay_exact() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        ready(&mut model, trees);
        complete(&mut model, trees, bytes.observation());
        bytes.fresh.fill(0xd5);
        bytes.destination[first_write_page as usize * page_size as usize
            ..first_zero_page as usize * page_size as usize]
            .fill(0x91);
        assert_eq!(
            model.inspect_bytes(
                model.binding,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Ok(())
        );
        assert_ne!(
            bytes.fresh[zero_length as usize], 0,
            "rounded tail is anonymous mutable storage after admission"
        );
        let state = checkpoint::of(&model);
        for offset in [
            0,
            40 * page_size as usize,
            write_source_offset as usize,
            first_zero_page as usize * page_size as usize,
            (original_pages as usize - 1) * page_size as usize,
            source_length as usize,
            original_pages as usize * page_size as usize - 1,
        ] {
            state.restore(&mut model);
            bytes.destination[offset] ^= 1;
            assert_eq!(
                model.inspect_bytes(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    bytes.observation()
                ),
                Err(model_error::bytes)
            );
            assert!(model.zero_admitted && model.previous.write_admitted);
            assert!(!model.model_cleanup_permitted());
            bytes.destination[offset] ^= 1;
        }
        state.restore(&mut model);
        bytes.source[first_write_page as usize * page_size as usize] ^= 1;
        assert_eq!(
            model.inspect_bytes(
                model.binding,
                independent_root,
                trees.observation(),
                bytes.observation()
            ),
            Err(model_error::bytes)
        );
        // Cleanup is a separate exact-translation predicate, never a claim of
        // successful computation or restored source integrity.
        terminal(&mut model, trees);
    });
}

#[test]
fn zero_dirty_requires_own_admission_and_whole_tree_checks_every_untouched_word() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        ready(&mut model, trees);
        for page in 0..13 {
            let word = model.first_leaf_word + page;
            trees.candidate[word] |= dirty;
            assert_eq!(
                model.verify(trees.observation(), true, 13, false),
                Err(model_error::observation)
            );
            trees.candidate[word] &= !dirty;
        }
        complete(&mut model, trees, bytes.observation());
        for word in &mut trees.candidate[model.first_leaf_word..model.first_leaf_word + 13] {
            *word |= accessed | dirty;
        }
        assert_eq!(model.verify(trees.observation(), true, 13, false), Ok(()));
        for word in 0..trees.candidate.len() {
            let before = trees.candidate[word];
            trees.candidate[word] ^= page_size;
            assert_eq!(
                model.verify(trees.observation(), true, 13, false),
                Err(model_error::observation),
                "PFN/absent corruption at {word}"
            );
            trees.candidate[word] = before;
            let prior_rw = (model.previous.first_leaf_word..model.previous.first_leaf_word + 6)
                .contains(&word);
            let fresh_rw = (model.first_leaf_word..model.first_leaf_word + 13).contains(&word);
            trees.candidate[word] |= dirty;
            assert_eq!(
                model.verify(trees.observation(), true, 13, false).is_ok(),
                prior_rw || fresh_rw,
                "Dirty eligibility at {word}"
            );
            trees.candidate[word] = before;
        }
        for word in 0..trees.caller.len() {
            trees.caller[word] ^= page_size;
            assert_eq!(
                model.verify(trees.observation(), true, 13, false),
                Err(model_error::observation)
            );
            trees.caller[word] ^= page_size;
        }
        let execute = model.previous.binding.request;
        let execute_word = table(
            model.previous.candidate,
            table_level::leaf,
            execute.base() >> 21,
        )
        .unwrap()
            * entries_per_table
            + paging::indexes(execute.base()).table;
        for (word, permission_bit) in [
            (model.first_leaf_word, writable),
            (model.first_leaf_word + 12, paging::no_execute),
            (execute_word, writable),
        ] {
            // Fresh leaves must remain RW/NX and previous RX must remain
            // nonwritable, even when every physical frame number is correct.
            trees.candidate[word] ^= permission_bit;
            assert_eq!(
                model.verify(trees.observation(), true, 13, false),
                Err(model_error::observation)
            );
            for direction in [copy_direction::from_user, copy_direction::to_user] {
                assert_eq!(
                    model.check_copy(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        direction,
                        zero_base,
                        1
                    ),
                    Err(model_error::observation)
                );
            }
            trees.candidate[word] ^= permission_bit;
        }
        terminal(&mut model, trees);
        assert!(model.zero_admitted && model.previous.write_admitted);
    });
}

#[test]
fn zero_copy_preflight_routes_old_and_fresh_pages_and_rejects_partial_or_outside_requests() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let old_range = previous.candidate.data_range(0).unwrap();
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        ready(&mut model, trees);
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::to_user,
                zero_base,
                1
            ),
            Err(model_error::phase)
        );
        complete(&mut model, trees, bytes.observation());
        let crossing = model
            .check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::to_user,
                zero_base - 1,
                2,
            )
            .unwrap();
        assert_eq!(
            crossing.spans,
            [
                Some(physical_range::new(
                    old_range.base + first_zero_page * page_size - 1,
                    1
                )),
                Some(physical_range::new(model.fresh_range.base, 1))
            ]
        );
        for page in 0..13 {
            let copy = model
                .check_copy(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    copy_direction::to_user,
                    zero_base + page * page_size,
                    page_size as usize,
                )
                .unwrap();
            assert_eq!(
                copy.spans,
                [
                    Some(physical_range::new(
                        model.fresh_range.base + page * page_size,
                        page_size
                    )),
                    None
                ]
            );
        }
        for direction in [copy_direction::from_user, copy_direction::to_user] {
            assert!(
                model
                    .check_copy(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        direction,
                        window_base + virtual_pages * page_size - 1,
                        1
                    )
                    .is_ok()
            );
            for (address, length) in [
                (window_base - 1, 2),
                (zero_base, 0),
                (zero_base, copy_byte_limit + 1),
                (window_base + virtual_pages * page_size - 1, 2),
                (u64::MAX, 2),
            ] {
                assert_eq!(
                    model.check_copy(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        direction,
                        address,
                        length
                    ),
                    Err(model_error::bounds)
                );
            }
        }
        for address in [
            window_base,
            window_base + 40 * page_size,
            window_base + first_write_page * page_size - 1,
        ] {
            assert!(
                model
                    .check_copy(
                        model.binding,
                        independent_root,
                        trees.observation(),
                        copy_direction::from_user,
                        address,
                        2
                    )
                    .is_ok()
            );
            assert_eq!(
                model.check_copy(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    copy_direction::to_user,
                    address,
                    2
                ),
                Err(model_error::permission)
            );
        }
        terminal(&mut model, trees);
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::from_user,
                zero_base,
                1
            ),
            Err(model_error::phase)
        );
    });
}

#[test]
fn zero_terminal_requires_all_facts_and_exact_absence_before_cleanup() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut model = start(
            previous,
            allocator,
            source,
            fresh,
            &policy,
            trees,
            bytes.observation(),
        );
        ready(&mut model, trees);
        complete(&mut model, trees, bytes.observation());
        assert_eq!(
            model.begin_terminal(model.binding, independent_root, false),
            Err(model_error::observation)
        );
        model
            .begin_terminal(model.binding, independent_root, true)
            .unwrap();
        assert_eq!(
            model.confirm_terminal(
                model.binding,
                independent_root,
                trees.observation(),
                terminal_facts()
            ),
            Err(model_error::observation)
        );
        trees.caller[model.previous.parent_word] = 0;
        for missing in 0..4 {
            let mut facts = terminal_facts();
            match missing {
                0 => facts.selection_revoked = false,
                1 => facts.all_consumers_quiescent = false,
                2 => facts.edge_detached = false,
                _ => facts.translations_invalidated = false,
            }
            assert_eq!(
                model.confirm_terminal(model.binding, independent_root, trees.observation(), facts),
                Err(model_error::observation)
            );
            assert!(!model.model_cleanup_permitted());
        }
        model
            .confirm_terminal(
                model.binding,
                independent_root,
                trees.observation(),
                terminal_facts(),
            )
            .unwrap();
        assert!(model.model_cleanup_permitted());
        assert_eq!(
            model.confirm_terminal(
                model.binding,
                independent_root,
                trees.observation(),
                terminal_facts()
            ),
            Err(model_error::phase)
        );
    });
}

#[test]
fn zero_generic_ro_and_absent_models_preserve_unmapped_holes_and_nonzero_neighbors() {
    for (first, pages, replaced, added) in [
        (448, 13, 13, 0),
        (original_pages, 11, 0, 11),
        (original_pages + 1, 10, 0, 10),
    ] {
        exercise_pages(pages, |previous, trees, allocator, source, fresh, bytes| {
            let request = request(
                &previous,
                window_base + first * page_size,
                pages as u64 * page_size,
            );
            assert_eq!(request.replaced_page_count(), replaced);
            assert_eq!(request.newly_populated_page_count(), added);
            let binding = zero_binding {
                request,
                ..binding(&previous)
            };
            let policy =
                zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination)
                    .unwrap();
            let mut slot = Some(previous);
            let mut model = zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                bytes.observation(),
            )
            .unwrap();
            ready(&mut model, trees);
            complete(&mut model, trees, bytes.observation());
            if first == 448 {
                let upper = request.base() + request.rounded_byte_length();
                let copy = model
                    .check_copy(
                        binding,
                        independent_root,
                        trees.observation(),
                        copy_direction::from_user,
                        upper - 1,
                        2,
                    )
                    .unwrap();
                let original = model.previous.candidate.data_range(0).unwrap();
                assert_eq!(
                    copy.spans,
                    [
                        Some(physical_range::new(
                            model.fresh_range.base + request.rounded_byte_length() - 1,
                            1
                        )),
                        Some(physical_range::new(
                            original.base + (first + pages as u64) * page_size,
                            1
                        ))
                    ]
                );
                assert_eq!(
                    model.check_copy(
                        binding,
                        independent_root,
                        trees.observation(),
                        copy_direction::to_user,
                        upper - 1,
                        2
                    ),
                    Err(model_error::permission)
                );
                assert_eq!(
                    model.check_copy(
                        binding,
                        independent_root,
                        trees.observation(),
                        copy_direction::from_user,
                        window_base + original_pages * page_size - 1,
                        2
                    ),
                    Err(model_error::bounds)
                );
            } else if first == original_pages + 1 {
                // A remaining hole before the newly populated range is not
                // silently included in a numerical maximum populated bound.
                for direction in [copy_direction::from_user, copy_direction::to_user] {
                    assert!(
                        model
                            .check_copy(
                                binding,
                                independent_root,
                                trees.observation(),
                                direction,
                                window_base + original_pages * page_size - 1,
                                2
                            )
                            .is_err()
                    );
                    assert_eq!(
                        model.check_copy(
                            binding,
                            independent_root,
                            trees.observation(),
                            direction,
                            request.base() - 1,
                            2
                        ),
                        Err(model_error::bounds)
                    );
                }
            }
            terminal(&mut model, trees);
        });
    }
}

#[test]
fn zero_constructor_rejects_nonzero_and_short_fresh_backing() {
    exercise(|previous, trees, allocator, source, fresh, bytes| {
        let binding = binding(&previous);
        let policy =
            zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination).unwrap();
        let mut slot = Some(previous);
        for offset in [0, zero_length as usize, 13 * page_size as usize - 1] {
            bytes.fresh[offset] = 1;
            assert!(matches!(
                zero_model::new(
                    &mut slot,
                    binding,
                    allocator,
                    source.reader().unwrap(),
                    fresh,
                    &policy,
                    independent_root,
                    trees.observation(),
                    bytes.observation()
                ),
                Err(model_error::bytes)
            ));
            assert_eq!(slot.as_ref().unwrap().phase, model_phase::completed);
            bytes.fresh[offset] = 0;
        }
        let mut short = bytes.observation();
        short.fresh = &short.fresh[..short.fresh.len() - 1];
        assert!(matches!(
            zero_model::new(
                &mut slot,
                binding,
                allocator,
                source.reader().unwrap(),
                fresh,
                &policy,
                independent_root,
                trees.observation(),
                short
            ),
            Err(model_error::bytes)
        ));
        assert!(slot.is_some());
    });
}

#[test]
fn zero_constructor_rejects_leaf_table_crossing_after_decode() {
    // The actual pinned writable interval occupies the first pages of the
    // second table. Move the synthetic predecessor earlier so the protocol
    // accepts the requested cross-table range and the owner model rejects it.
    exercise_placement(
        13,
        480,
        |previous, trees, allocator, source, fresh, bytes| {
            let policy =
                zero_byte_model::new(retained(), &bytes.baseline, &bytes.entry_destination)
                    .unwrap();
            let bad = zero_binding {
                request: request(&previous, window_base + 500 * page_size, 13 * page_size),
                ..binding(&previous)
            };
            let mut slot = Some(previous);
            assert!(matches!(
                zero_model::new(
                    &mut slot,
                    bad,
                    allocator,
                    source.reader().unwrap(),
                    fresh,
                    &policy,
                    independent_root,
                    trees.observation(),
                    bytes.observation()
                ),
                Err(model_error::geometry)
            ));
            assert!(slot.is_some());
        },
    );
}
