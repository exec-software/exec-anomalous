extern crate std;

mod write_tests;
#[cfg(any(
    feature = "source_mapping_zero_test",
    not(feature = "source_mapping_execute_test")
))]
mod zero_tests;

use super::*;
use crate::arch::x86_64::mapping_plan::{mapping_budget, mapping_request, reserved_request};
use crate::arch::x86_64::paging::page_permissions;
use crate::boot_omen::memory_region;
use anomalous_veil_protocol::source_mapping::source_mapping_request;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_read::{source_binding, source_grant};
use std::{vec, vec::Vec};

const frame_count: usize = 768;
const independent_root: u64 = frame_count as u64 * page_size;
const source_bytes: u64 = 2_190_608;
const original_base: u64 = 0x400000;
const epoch: u64 = 19;
const read_only: page_permissions = page_permissions {
    user: true,
    writable: false,
    executable: false,
};

#[derive(Clone, Copy)]
enum store_failure {
    none,
    before,
    after,
    readback,
}

struct memory {
    words: Vec<u64>,
    active: u64,
    writes: usize,
    failure: store_failure,
    fail_next_read: bool,
}

impl memory {
    fn new() -> Self {
        Self {
            words: vec![0xa5; frame_count * entries_per_table],
            active: independent_root,
            writes: 0,
            failure: store_failure::none,
            fail_next_read: false,
        }
    }

    fn index(&self, table: u64, slot: usize) -> Option<usize> {
        let word = usize::try_from(table / 8).ok()?.checked_add(slot)?;
        (table.is_multiple_of(page_size) && slot < entries_per_table && word < self.words.len())
            .then_some(word)
    }

    fn get(&self, table: u64, slot: usize) -> u64 {
        self.words[self.index(table, slot).unwrap()]
    }

    fn set(&mut self, table: u64, slot: usize, value: u64) {
        let index = self.index(table, slot).unwrap();
        self.words[index] = value;
    }
}

// SAFETY: Owned physical extents are bounded indexes in private simulated RAM.
// Fault modes model no-write failure, false-after-store and missing readback.
// No test selects a real CR3, executes RX bytes or performs a TLB invalidation.
unsafe impl mapping_memory for memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        let Some(end) = range.end() else { return false };
        if !range.base.is_multiple_of(8)
            || !end.is_multiple_of(8)
            || end > self.words.len() as u64 * 8
        {
            return false;
        }
        self.words[(range.base / 8) as usize..(end / 8) as usize].fill(0);
        true
    }

    unsafe fn read_entry(&mut self, table: u64, slot: usize) -> Option<u64> {
        if core::mem::take(&mut self.fail_next_read) {
            return None;
        }
        self.words.get(self.index(table, slot)?).copied()
    }

    unsafe fn write_entry(&mut self, table: u64, slot: usize, value: u64) -> bool {
        self.writes += 1;
        let failure = core::mem::replace(&mut self.failure, store_failure::none);
        if matches!(failure, store_failure::before) {
            return false;
        }
        let Some(index) = self.index(table, slot) else {
            return false;
        };
        self.words[index] = value;
        self.fail_next_read = matches!(failure, store_failure::readback);
        !matches!(failure, store_failure::after)
    }

    fn active_root(&self) -> u64 {
        self.active
    }
}

fn allocator(ledger: &mut [u8]) -> frame_allocator<'_> {
    let count = ledger.len();
    frame_allocator::initialize(
        ledger,
        &[memory_region {
            base: 0,
            length: count as u64 * page_size,
            kind: 1,
            attributes: 1,
        }],
        &[physical_range::new(0, page_size)],
    )
    .unwrap()
}

fn owner(base: u64, pages: u64, tail: u64) -> staged_mapping {
    let tail = [reserved_request {
        virtual_address: base + pages * page_size,
        page_count: tail,
    }];
    staged_mapping::new(
        mapping_plan::new(
            &[mapping_request {
                virtual_address: base,
                page_count: pages,
                permissions: read_only,
            }],
            if tail[0].page_count == 0 { &[] } else { &tail },
            mapping_budget {
                data_pages: pages,
                table_frames: 32,
            },
        )
        .unwrap(),
    )
}

fn context() -> source_mapping_retained_context {
    let binding = source_binding::new(source_grant, source_bytes, 0x1234).unwrap();
    let creation = source_mapping_request::decode(
        11,
        binding,
        [11, source_grant, window_base, 2_231_696, source_bytes, 1],
    )
    .unwrap();
    source_mapping_retained_context::new(
        creation,
        binding,
        source_mapping_handle::new(1, 3).unwrap(),
    )
    .unwrap()
}

fn request(first: u64, pages: u64) -> source_mapping_execute_request {
    let retained = context();
    source_mapping_execute_request::decode(
        12,
        retained.binding(),
        retained,
        [
            12,
            1,
            3,
            source_grant,
            source_bytes,
            0x1234,
            window_base + first * page_size,
            pages * page_size,
            first * page_size,
            5,
            0,
            0,
        ],
    )
    .unwrap()
}

fn exercise(
    run: impl FnOnce(
        &staged_mapping,
        &staged_mapping,
        &mut frame_allocator<'_>,
        &mut memory,
        &mut pdpt_graft,
    ),
) {
    let mut ledger = vec![0; frame_count];
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut memory = memory::new();
    let mut caller = owner(original_base, 1, 0);
    let mut candidate = owner(window_base, 535, 10);
    // SAFETY: Isolated real allocator/owners with simulated RAM; the zeroed
    // source-backed data is retained for all tests. Source authentication and
    // actual invalidation are external assertions, not tested hardware facts.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = true;
        candidate.build(&mut allocator, &mut memory).unwrap();
        let original_regions: Vec<_> = caller.plan.regions().collect();
        let candidate_regions: Vec<_> = candidate.plan.regions().collect();
        let original_tables = caller.plan.tables().to_vec();
        let candidate_tables = candidate.plan.tables().to_vec();
        let data = candidate.data_range(0).unwrap();
        let owned = allocator.accounting();
        let mut graft = pdpt_graft::prepare(
            &caller,
            &candidate,
            window_base + 545 * page_size,
            &allocator,
            &mut memory,
        )
        .unwrap();
        graft
            .publish(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        graft
            .admit_hardware_use(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        // Only previously admitted graft-visible entries may carry Accessed.
        memory.set(
            graft.parent_table,
            parent_slot,
            graft.directory_entry | accessed,
        );
        for (index, node) in candidate.plan.tables().iter().enumerate() {
            if matches!(node.level(), table_level::directory | table_level::leaf) {
                let table = candidate.table_address(index).unwrap();
                for slot in 0..entries_per_table {
                    let value = memory.get(table, slot);
                    if value & present != 0 {
                        memory.set(table, slot, value | accessed);
                    }
                }
            }
        }
        run(&caller, &candidate, &mut allocator, &mut memory, &mut graft);
        assert_eq!(allocator.accounting(), owned);
        assert_eq!(caller.plan.regions().collect::<Vec<_>>(), original_regions);
        assert_eq!(
            candidate.plan.regions().collect::<Vec<_>>(),
            candidate_regions
        );
        assert_eq!(caller.plan.tables(), original_tables);
        assert_eq!(candidate.plan.tables(), candidate_tables);
        assert_eq!(candidate.data_range(0), Some(data));
        assert_eq!(graft.phase, graft_phase::withdrawn);
        caller.verify_inactive(&allocator, &mut memory).unwrap();
        candidate.cleanup(&mut allocator, &mut memory).unwrap();
        caller.cleanup(&mut allocator, &mut memory).unwrap();
    }
    assert_eq!(allocator.accounting(), initial);
}

unsafe fn begin(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    allocator: &frame_allocator<'_>,
    memory: &mut memory,
    graft: &mut pdpt_graft,
) {
    // SAFETY: Test owns every simulated consumer and all real mapping leases.
    unsafe {
        graft
            .begin_execute(
                caller,
                candidate,
                allocator,
                memory,
                context(),
                request(40, 408),
                epoch,
            )
            .unwrap();
        graft
            .execute_detach(caller, candidate, allocator, memory, epoch)
            .unwrap();
        graft
            .confirm_execute_detach_invalidation(caller, candidate, allocator, memory, epoch)
            .unwrap();
    }
}

unsafe fn finish(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    memory: &mut memory,
    graft: &mut pdpt_graft,
) {
    // SAFETY: All simulated consumers are barred; terminal withdrawal resolves
    // the exact recorded mixture before the caller releases any mapping lease.
    unsafe {
        graft.detach(caller, candidate, memory).unwrap();
        assert_eq!(graft.phase, graft_phase::detached);
        graft
            .confirm_invalidation(caller, candidate, memory)
            .unwrap();
    }
}

fn assert_barred(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    memory: &mut memory,
    graft: &pdpt_graft,
) {
    // SAFETY: These are rejection probes on isolated simulated roots.
    unsafe {
        assert_eq!(
            graft.verify_selection(caller, candidate, memory),
            Err(graft_error::invalid_state)
        );
        assert_eq!(
            graft
                .preflight_inactive_user_copy(
                    caller,
                    candidate,
                    memory,
                    independent_root,
                    copy_direction::from_user,
                    original_base,
                    1
                )
                .err(),
            Some(user_copy_error::owner_unavailable)
        );
        assert_eq!(
            graft
                .preflight_inactive_user_copy(
                    caller,
                    candidate,
                    memory,
                    independent_root,
                    copy_direction::from_user,
                    window_base + 40 * page_size,
                    1
                )
                .err(),
            Some(user_copy_error::owner_unavailable)
        );
        memory.active = caller.root_address().unwrap();
        assert_eq!(
            graft
                .preflight_user_copy(
                    caller,
                    candidate,
                    memory,
                    copy_direction::from_user,
                    window_base + 40 * page_size,
                    1
                )
                .err(),
            Some(user_copy_error::owner_unavailable)
        );
        memory.active = independent_root;
    }
}

// Build a valid inert checkpoint to exercise each failure position without
// quadratic successful-prefix repetition. Only this test fixture seeds receipt
// progress; the successful test below executes all 408 actual adapter stores.
// Full tree verification immediately validates every seeded checkpoint.
unsafe fn seed_prefix(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    memory: &mut memory,
    graft: &mut pdpt_graft,
    count: usize,
) {
    let state = graft.execute.as_mut().unwrap();
    let table = candidate.table_address(state.progress.table_index).unwrap();
    for offset in 0..count {
        let slot = state.progress.first_slot + offset;
        memory.set(table, slot, memory.get(table, slot) & !paging::no_execute);
    }
    state.progress.confirmed = count;
    graft.phase = if count == 408 {
        graft_phase::execute_changed
    } else {
        graft_phase::execute_changing
    };
    // SAFETY: This is a simulated checkpoint, with no live hardware use.
    unsafe { graft.verify_composition(caller, candidate, memory, false, false) }.unwrap();
}

#[test]
fn execute_actual_408_page_transaction_preserves_owners_and_fences_consumers() {
    exercise(|caller, candidate, allocator, memory, graft| {
        let before = memory.words.clone();
        let writes = memory.writes;
        // SAFETY: The exercise retains all owners and excludes every consumer.
        unsafe {
            begin(caller, candidate, allocator, memory, graft);
            assert_barred(caller, candidate, memory, graft);
            for count in 0..408 {
                graft
                    .execute_next_leaf(caller, candidate, allocator, memory, epoch)
                    .unwrap();
                assert_eq!(
                    graft.execute.as_ref().unwrap().progress.confirmed,
                    count + 1
                );
                assert!(graft.execute.as_ref().unwrap().progress.pending.is_none());
            }
            assert_barred(caller, candidate, memory, graft);
            graft
                .publish_execute(caller, candidate, allocator, memory, epoch)
                .unwrap();
            assert_barred(caller, candidate, memory, graft);
            graft
                .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
                .unwrap();
            assert_eq!(graft.phase, graft_phase::execute_ready);
            assert_barred(caller, candidate, memory, graft);
            assert_eq!(memory.writes - writes, 410);
            let state = graft.execute.as_ref().unwrap();
            let table = candidate.table_address(state.progress.table_index).unwrap();
            for (word, (actual, original)) in memory.words.iter().zip(&before).enumerate() {
                let first = (table / 8) as usize + state.progress.first_slot;
                let edge = (graft.parent_table / 8) as usize + parent_slot;
                let expected = if word >= first && word < first + 408 {
                    original & !paging::no_execute
                } else if word == edge {
                    graft.directory_entry
                } else {
                    *original
                };
                assert_eq!(*actual, expected);
            }
            assert_eq!(
                graft.begin_execute(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    request(40, 408),
                    epoch + 1
                ),
                Err(graft_error::invalid_state)
            );
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn execute_all_leaf_store_failures_keep_exact_pending_progress_and_terminal_release() {
    for position in 0..408 {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            exercise(|caller, candidate, allocator, memory, graft| {
                // SAFETY: Each failure branch has its own allocator and RAM,
                // with exact partial state independently verified before fault.
                unsafe {
                    begin(caller, candidate, allocator, memory, graft);
                    seed_prefix(caller, candidate, memory, graft, position);
                    memory.failure = failure;
                    assert_eq!(
                        graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                        Err(graft_error::replacement_unknown)
                    );
                    assert_eq!(graft.phase, graft_phase::execute_uncertain);
                    let state = graft.execute.as_ref().unwrap();
                    assert_eq!(state.progress.confirmed, position);
                    let pending = state.progress.pending.as_ref().unwrap();
                    assert_eq!(pending.slot, 40 + position);
                    assert_eq!(pending.after, pending.before & !paging::no_execute);
                    let table = candidate.table_address(state.progress.table_index).unwrap();
                    assert_eq!(
                        memory.get(table, pending.slot),
                        if matches!(failure, store_failure::before) {
                            pending.before
                        } else {
                            pending.after
                        }
                    );
                    let writes = memory.writes;
                    assert_eq!(
                        graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                        Err(graft_error::invalid_state)
                    );
                    assert_eq!(memory.writes, writes);
                    assert_barred(caller, candidate, memory, graft);
                    finish(caller, candidate, memory, graft);
                }
            });
        }
    }
}

#[test]
fn execute_edge_store_and_readback_failures_remain_terminal_only() {
    for publish in [false, true] {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            exercise(|caller, candidate, allocator, memory, graft| {
                // SAFETY: Isolated owners, original and reconfigured edges both
                // remain explicitly owned through every failed store/readback.
                unsafe {
                    graft
                        .begin_execute(
                            caller,
                            candidate,
                            allocator,
                            memory,
                            context(),
                            request(40, 408),
                            epoch,
                        )
                        .unwrap();
                    if publish {
                        graft
                            .execute_detach(caller, candidate, allocator, memory, epoch)
                            .unwrap();
                        graft
                            .confirm_execute_detach_invalidation(
                                caller, candidate, allocator, memory, epoch,
                            )
                            .unwrap();
                        seed_prefix(caller, candidate, memory, graft, 408);
                    }
                    memory.failure = failure;
                    let result = if publish {
                        graft.publish_execute(caller, candidate, allocator, memory, epoch)
                    } else {
                        graft.execute_detach(caller, candidate, allocator, memory, epoch)
                    };
                    assert_eq!(result, Err(graft_error::replacement_unknown));
                    assert_eq!(graft.phase, graft_phase::execute_uncertain);
                    assert_barred(caller, candidate, memory, graft);
                    finish(caller, candidate, memory, graft);
                }
            });
        }
    }
}

#[test]
fn execute_wrong_epoch_phase_owner_allocator_and_active_root_do_not_mutate() {
    exercise(|caller, candidate, allocator, memory, graft| {
        let mut foreign_ledger = vec![0; frame_count];
        let foreign = self::allocator(&mut foreign_ledger);
        let other_candidate = owner(window_base, 535, 10);
        // SAFETY: Rejection probes use no actual hardware or unrelated storage.
        unsafe {
            assert_eq!(
                graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.begin_execute(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    request(40, 408),
                    0
                ),
                Err(graft_error::invalid_state)
            );
            assert!(
                graft
                    .begin_execute(
                        caller,
                        candidate,
                        &foreign,
                        memory,
                        context(),
                        request(40, 408),
                        epoch
                    )
                    .is_err()
            );
            begin(caller, candidate, allocator, memory, graft);
            let before = memory.words.clone();
            let writes = memory.writes;
            assert_eq!(
                graft.execute_next_leaf(caller, candidate, allocator, memory, epoch + 1),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.publish_execute(caller, candidate, allocator, memory, epoch),
                Err(graft_error::invalid_state)
            );
            assert!(
                graft
                    .execute_next_leaf(caller, &other_candidate, allocator, memory, epoch)
                    .is_err()
            );
            assert!(
                graft
                    .execute_next_leaf(caller, candidate, &foreign, memory, epoch)
                    .is_err()
            );
            for active in [
                0,
                caller.root_address().unwrap(),
                candidate.root_address().unwrap(),
            ] {
                memory.active = active;
                assert_eq!(
                    graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                    Err(graft_error::active_root)
                );
            }
            memory.active = independent_root;
            assert_eq!(graft.phase, graft_phase::execute_changing);
            assert_eq!(memory.words, before);
            assert_eq!(memory.writes, writes);
            graft
                .execute_next_leaf(caller, candidate, allocator, memory, epoch)
                .unwrap();
            finish(caller, candidate, memory, graft);
            assert_eq!(
                graft.begin_execute(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    request(40, 408),
                    epoch + 1
                ),
                Err(graft_error::invalid_state)
            );
        }
    });
}

#[test]
fn execute_request_context_bounds_and_single_table_limit_are_checked_before_effects() {
    exercise(|caller, candidate, allocator, memory, graft| {
        let retained = context();
        let wrong_handle = source_mapping_retained_context::new(
            retained.creation(),
            retained.binding(),
            source_mapping_handle::new(2, 3).unwrap(),
        )
        .unwrap();
        let creation = source_mapping_request::decode(
            11,
            retained.binding(),
            [
                11,
                source_grant,
                window_base,
                2_231_696 + page_size,
                source_bytes,
                1,
            ],
        )
        .unwrap();
        let wrong_end =
            source_mapping_retained_context::new(creation, retained.binding(), retained.handle())
                .unwrap();
        let writes = memory.writes;
        let before = memory.words.clone();
        // SAFETY: Invalid metadata is inert; genuine test leases remain held.
        unsafe {
            for (retained, request) in [
                (wrong_handle, request(40, 408)),
                (wrong_end, request(40, 408)),
                (retained, request(500, 20)),
                (retained, request(0, 513)),
            ] {
                assert_eq!(
                    graft.begin_execute(
                        caller, candidate, allocator, memory, retained, request, epoch
                    ),
                    Err(graft_error::invalid_geometry)
                );
                assert_eq!(graft.phase, graft_phase::published);
                assert!(graft.execute.is_none());
            }
            // The last source page contains padding, so the inert contract must
            // already refuse executable coverage even though backing exists.
            let mut words = request(40, 408).words();
            words[6] = window_base + 534 * page_size;
            words[7] = page_size;
            words[8] = 534 * page_size;
            assert!(
                source_mapping_execute_request::decode(12, retained.binding(), retained, words)
                    .is_err()
            );
            assert_eq!(memory.words, before);
            assert_eq!(memory.writes, writes);
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn execute_terminal_requires_exact_partial_prefix_pending_neighbor_and_private_ancestry() {
    for corruption in 0..8 {
        exercise(|caller, candidate, allocator, memory, graft| {
            // SAFETY: The corruption is isolated simulated RAM and restored
            // only after proving cleanup remains refused with all leases held.
            unsafe {
                begin(caller, candidate, allocator, memory, graft);
                seed_prefix(caller, candidate, memory, graft, 203);
                memory.failure = store_failure::after;
                assert_eq!(
                    graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                    Err(graft_error::replacement_unknown)
                );
                let state = graft.execute.as_ref().unwrap();
                let leaf = candidate.table_address(state.progress.table_index).unwrap();
                let (table, slot, altered) = match corruption {
                    0 => (leaf, 40, memory.get(leaf, 40) | paging::no_execute), // confirmed prefix reverted
                    1 => (leaf, 244, memory.get(leaf, 244) & !paging::no_execute), // untouched next leaf changed
                    2 => (leaf, 243, memory.get(leaf, 243) | writable), // pending is neither exact old nor new
                    3 => (leaf, 39, memory.get(leaf, 39) & !paging::no_execute), // neighbour
                    4 => {
                        let root = candidate.root_address().unwrap();
                        (root, 0, memory.get(root, 0) | accessed) // private ancestry cannot acquire A
                    }
                    5 => {
                        let leaf = caller
                            .table_address(
                                table_index(caller, table_level::leaf, original_base >> 21)
                                    .unwrap(),
                            )
                            .unwrap();
                        (leaf, 511, present | user_accessible | ownership_marker)
                    }
                    6 => (leaf, 243, memory.get(leaf, 243) ^ page_size), // wrong physical page
                    _ => (leaf, 243, memory.get(leaf, 243) | (1 << 6)),  // Dirty is never admitted
                };
                let original = memory.get(table, slot);
                memory.set(table, slot, altered);
                assert!(graft.detach(caller, candidate, memory).is_err());
                assert_eq!(graft.phase, graft_phase::uncertain);
                assert!(graft.execute.as_ref().unwrap().progress.pending.is_some());
                assert_eq!(
                    graft.confirm_invalidation(caller, candidate, memory),
                    Err(graft_error::invalid_state)
                );
                assert_barred(caller, candidate, memory, graft);
                memory.set(table, slot, original);
                finish(caller, candidate, memory, graft);
            }
        });
    }
}

#[test]
fn execute_ready_resolver_reads_rx_and_preserves_exact_neighbor_permissions() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: Every tree is isolated model RAM; no runnable caller exists.
        unsafe {
            begin(caller, candidate, allocator, memory, graft);
            seed_prefix(caller, candidate, memory, graft, 408);
            graft
                .publish_execute(caller, candidate, allocator, memory, epoch)
                .unwrap();
            graft
                .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
                .unwrap();
            assert_barred(caller, candidate, memory, graft);
            // TEST-ONLY admitted view. This bypass is consumer semantic coverage,
            // not evidence of a sealed completion or a live RX transaction. It
            // deliberately bypasses the activation owner's completion adapter.
            graft.phase = graft_phase::published;
            assert_eq!(
                graft.verify_selection(caller, candidate, memory),
                caller.root_address().ok_or(graft_error::owner_mismatch)
            );
            let data = candidate.data_range(0).unwrap();
            for first in [39, 40, 447, 448] {
                let address = window_base + first * page_size;
                let spans = graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::from_user,
                        address - 3,
                        9,
                    )
                    .unwrap();
                assert_eq!(spans.ranges().len(), 2);
                assert_eq!(
                    spans.ranges()[0],
                    physical_range::new(data.base + first * page_size - 3, 3)
                );
                assert_eq!(
                    spans.ranges()[1],
                    physical_range::new(data.base + first * page_size, 6)
                );
                assert_eq!(
                    graft
                        .preflight_inactive_user_copy(
                            caller,
                            candidate,
                            memory,
                            independent_root,
                            copy_direction::to_user,
                            address,
                            1
                        )
                        .err(),
                    Some(user_copy_error::permission_denied)
                );
            }
            assert_eq!(
                graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::from_user,
                        window_base + 535 * page_size - 3,
                        9
                    )
                    .err(),
                Some(user_copy_error::unmapped)
            );
            memory.active = caller.root_address().unwrap();
            assert!(
                graft
                    .preflight_user_copy(
                        caller,
                        candidate,
                        memory,
                        copy_direction::from_user,
                        window_base + 40 * page_size,
                        1
                    )
                    .is_ok()
            );
            memory.active = independent_root;
            let state = graft.execute.as_ref().unwrap();
            let table = candidate.table_address(state.progress.table_index).unwrap();
            for (slot, mask) in [
                (39, paging::no_execute),
                (40, paging::no_execute),
                (447, writable),
                (448, paging::no_execute),
            ] {
                let original = memory.get(table, slot);
                memory.set(table, slot, original ^ mask);
                assert_eq!(
                    graft.verify_selection(caller, candidate, memory),
                    Err(graft_error::mapping(mapping_error::entry_mismatch))
                );
                assert_eq!(
                    graft
                        .preflight_inactive_user_copy(
                            caller,
                            candidate,
                            memory,
                            independent_root,
                            copy_direction::from_user,
                            window_base + slot as u64 * page_size,
                            1
                        )
                        .err(),
                    Some(user_copy_error::translation_mismatch)
                );
                memory.set(table, slot, original);
            }
            graft.phase = graft_phase::execute_ready;
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn execute_invalidation_requires_full_trees_and_cannot_be_replayed() {
    for publish in [false, true] {
        for failure in 0..3 {
            exercise(|caller, candidate, allocator, memory, graft| {
                // SAFETY: Only synthetic contents change; no hardware claim is
                // inferred from these explicitly unsafe invalidation assertions.
                unsafe {
                    graft
                        .begin_execute(
                            caller,
                            candidate,
                            allocator,
                            memory,
                            context(),
                            request(40, 408),
                            epoch,
                        )
                        .unwrap();
                    graft
                        .execute_detach(caller, candidate, allocator, memory, epoch)
                        .unwrap();
                    if publish {
                        graft
                            .confirm_execute_detach_invalidation(
                                caller, candidate, allocator, memory, epoch,
                            )
                            .unwrap();
                        assert_eq!(
                            graft.confirm_execute_detach_invalidation(
                                caller, candidate, allocator, memory, epoch
                            ),
                            Err(graft_error::invalid_state)
                        );
                        seed_prefix(caller, candidate, memory, graft, 408);
                        graft
                            .publish_execute(caller, candidate, allocator, memory, epoch)
                            .unwrap();
                    }
                    let table = if failure == 1 {
                        caller.root_address().unwrap()
                    } else {
                        candidate.root_address().unwrap()
                    };
                    if failure == 2 {
                        memory.fail_next_read = true;
                    } else {
                        memory.set(table, 511, present);
                    }
                    let result = if publish {
                        graft.confirm_execute_publish_invalidation(
                            caller, candidate, allocator, memory, epoch,
                        )
                    } else {
                        graft.confirm_execute_detach_invalidation(
                            caller, candidate, allocator, memory, epoch,
                        )
                    };
                    assert_eq!(
                        result,
                        Err(graft_error::mapping(if failure == 2 {
                            mapping_error::read_failed
                        } else {
                            mapping_error::entry_mismatch
                        }))
                    );
                    assert_eq!(graft.phase, graft_phase::execute_uncertain);
                    assert_barred(caller, candidate, memory, graft);
                    if failure != 2 {
                        memory.set(table, 511, 0);
                    }
                    finish(caller, candidate, memory, graft);
                }
            });
        }
    }
}

#[test]
fn execute_cross_owner_overlap_is_rejected_for_distinct_allocator_lineages_and_roots() {
    exercise(|caller, candidate, allocator, memory, graft| {
        let mut foreign_ledger = vec![0; frame_count];
        let mut foreign = frame_allocator::initialize(
            &mut foreign_ledger,
            &[memory_region {
                base: 0,
                length: frame_count as u64 * page_size,
                kind: 1,
                attributes: 1,
            }],
            &[physical_range::new(0, 2 * page_size)],
        )
        .unwrap();
        let initial = foreign.accounting();
        let mut other_memory = self::memory::new();
        let mut other_candidate = owner(window_base, 535, 10);
        // SAFETY: Foreign allocator uses separate simulated RAM. Its physical
        // address labels overlap the caller and cannot form one real composition.
        unsafe {
            other_candidate
                .build(&mut foreign, &mut other_memory)
                .unwrap();
            assert_ne!(caller.root_address(), other_candidate.root_address());
            caller.verify_lease_geometry().unwrap();
            other_candidate.verify_lease_geometry().unwrap();
            assert_eq!(
                require_disjoint(caller, &other_candidate),
                Err(graft_error::invalid_geometry)
            );
            let writes = memory.writes;
            assert!(matches!(
                pdpt_graft::prepare(
                    caller,
                    &other_candidate,
                    window_base + 545 * page_size,
                    allocator,
                    memory
                ),
                Err(graft_error::invalid_geometry)
            ));
            assert_eq!(memory.writes, writes);
            other_candidate
                .cleanup(&mut foreign, &mut other_memory)
                .unwrap();
            assert_eq!(foreign.accounting(), initial);
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn execute_runtime_owner_cannot_release_during_uncertainty_or_ready_state() {
    use crate::arch::x86_64::runtime_mapping::{
        publication_result, runtime_budget, runtime_error, runtime_mapping, runtime_phase,
        runtime_plan, runtime_request,
    };
    for uncertain in [false, true] {
        let mut ledger = vec![0; frame_count];
        let mut allocator = allocator(&mut ledger);
        let initial = allocator.accounting();
        let mut memory = memory::new();
        let mut caller = owner(original_base, 1, 0);
        let plan = runtime_plan::new(
            caller.plan(),
            runtime_request {
                virtual_address: window_base,
                byte_length: 2_231_696,
                populated_byte_length: source_bytes,
                permissions: read_only,
            },
            runtime_budget {
                virtual_pages: 545,
                data_pages: 535,
                table_frames: 32,
            },
        )
        .unwrap();
        let mut runtime = runtime_mapping::new(plan, 42u64);
        // SAFETY: Model RAM is initially cleared by the genuine allocator.
        // Numeric backing is a lifecycle witness; this test does not authenticate
        // an actual source controller or simulate a scheduler completion.
        unsafe {
            caller.build(&mut allocator, &mut memory).unwrap();
            caller.hardware_used = true;
            runtime
                .prepare(&mut allocator, &mut memory, |mapping, _, memory| {
                    let data = mapping.data_range(0).unwrap();
                    memory.words[(data.base / 8) as usize..(data.end().unwrap() / 8) as usize]
                        .iter()
                        .all(|word| *word == 0)
                })
                .unwrap();
            let mut graft = pdpt_graft::prepare(
                &caller,
                runtime.mapping(),
                runtime.geometry().end(),
                &allocator,
                &mut memory,
            )
            .unwrap();
            runtime
                .publish(|mapping, _, _| {
                    graft
                        .publish(&caller, mapping, &allocator, &mut memory)
                        .unwrap();
                    publication_result::published
                })
                .unwrap();
            graft
                .admit_hardware_use(&caller, runtime.mapping(), &allocator, &mut memory)
                .unwrap();
            let owned = allocator.accounting();
            begin(
                &caller,
                runtime.mapping(),
                &allocator,
                &mut memory,
                &mut graft,
            );
            assert_eq!(
                runtime.cleanup(&mut allocator, &mut memory),
                Err(runtime_error::invalid_phase)
            );
            seed_prefix(
                &caller,
                runtime.mapping(),
                &mut memory,
                &mut graft,
                if uncertain { 203 } else { 408 },
            );
            if uncertain {
                memory.failure = store_failure::after;
                assert_eq!(
                    graft.execute_next_leaf(
                        &caller,
                        runtime.mapping(),
                        &allocator,
                        &mut memory,
                        epoch
                    ),
                    Err(graft_error::replacement_unknown)
                );
            } else {
                graft
                    .publish_execute(&caller, runtime.mapping(), &allocator, &mut memory, epoch)
                    .unwrap();
                graft
                    .confirm_execute_publish_invalidation(
                        &caller,
                        runtime.mapping(),
                        &allocator,
                        &mut memory,
                        epoch,
                    )
                    .unwrap();
            }
            assert_eq!(runtime.phase(), runtime_phase::published);
            assert_eq!(
                runtime.cleanup(&mut allocator, &mut memory),
                Err(runtime_error::invalid_phase)
            );
            runtime = match runtime.into_backing() {
                Err(retained) => retained,
                Ok(_) => panic!("source witness escaped before withdrawal"),
            };
            assert_eq!(allocator.accounting(), owned);
            graft
                .detach(&caller, runtime.mapping(), &mut memory)
                .unwrap();
            assert_eq!(
                runtime.cleanup(&mut allocator, &mut memory),
                Err(runtime_error::invalid_phase)
            );
            // Simulated invalidation remains an explicit unsafe caller assertion;
            // no hardware or saved-continuation fact is inferred by this test.
            graft
                .confirm_invalidation(&caller, runtime.mapping(), &mut memory)
                .unwrap();
            runtime.confirm_withdrawal().unwrap();
            runtime.cleanup(&mut allocator, &mut memory).unwrap();
            assert_eq!(runtime.into_backing().ok(), Some(42));
            caller.cleanup(&mut allocator, &mut memory).unwrap();
        }
        assert_eq!(allocator.accounting(), initial);
    }
}

#[test]
fn execute_verified_commit_opens_consumer_gate_once_with_exact_epoch_and_rx_bounds() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: This models the activation owner's already committed scheduler
        // reply/frame; it proves the graft gate, not a live scheduler capability.
        unsafe {
            begin(caller, candidate, allocator, memory, graft);
            assert_eq!(
                graft.commit_execute_use(caller, candidate, memory, epoch),
                Err(graft_error::invalid_state)
            );
            seed_prefix(caller, candidate, memory, graft, 408);
            graft
                .publish_execute(caller, candidate, allocator, memory, epoch)
                .unwrap();
            assert_eq!(
                graft.commit_execute_use(caller, candidate, memory, epoch),
                Err(graft_error::invalid_state)
            );
            graft
                .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
                .unwrap();
            assert_barred(caller, candidate, memory, graft);
            assert_eq!(
                graft.verify_execute_ready(caller, candidate, allocator, memory, epoch + 1),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.verify_execute_ready(caller, candidate, allocator, memory, epoch),
                caller.root_address().ok_or(graft_error::owner_mismatch)
            );
            assert_barred(caller, candidate, memory, graft);
            assert_eq!(
                graft.commit_execute_use(caller, candidate, memory, epoch + 1),
                Err(graft_error::invalid_state)
            );
            assert!(!graft.committed_execute_contains(window_base + 40 * page_size));
            let root = graft
                .commit_execute_use(caller, candidate, memory, epoch)
                .unwrap();
            assert_eq!(Some(root), caller.root_address());
            assert_eq!(graft.verify_selection(caller, candidate, memory), Ok(root));
            for (address, expected) in [
                (window_base + 40 * page_size - 1, false),
                (window_base + 40 * page_size, true),
                (window_base + 448 * page_size - 1, true),
                (window_base + 448 * page_size, false),
                (window_base + 534 * page_size, false),
                (window_base + 535 * page_size, false),
            ] {
                assert_eq!(graft.committed_execute_contains(address), expected);
            }
            assert_eq!(
                graft.commit_execute_use(caller, candidate, memory, epoch),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.verify_execute_ready(caller, candidate, allocator, memory, epoch),
                Err(graft_error::invalid_state)
            );
            finish(caller, candidate, memory, graft);
            assert!(!graft.committed_execute_contains(window_base + 40 * page_size));
        }
    });
}

#[test]
fn execute_completion_refuses_altered_full_tree_and_active_roots_without_opening_gate() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: Rejection probes retain all owners and use isolated RAM.
        unsafe {
            begin(caller, candidate, allocator, memory, graft);
            seed_prefix(caller, candidate, memory, graft, 408);
            graft
                .publish_execute(caller, candidate, allocator, memory, epoch)
                .unwrap();
            graft
                .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
                .unwrap();
            let table = candidate.root_address().unwrap();
            memory.set(table, 511, present);
            assert_eq!(
                graft.commit_execute_use(caller, candidate, memory, epoch),
                Err(graft_error::mapping(mapping_error::entry_mismatch))
            );
            assert_eq!(graft.phase(), graft_phase::execute_ready);
            assert_barred(caller, candidate, memory, graft);
            memory.set(table, 511, 0);
            for active in [
                0,
                caller.root_address().unwrap(),
                candidate.root_address().unwrap(),
            ] {
                memory.active = active;
                assert_eq!(
                    graft.commit_execute_use(caller, candidate, memory, epoch),
                    Err(graft_error::active_root)
                );
                assert!(!graft.committed_execute_contains(window_base + 40 * page_size));
            }
            memory.active = independent_root;
            finish(caller, candidate, memory, graft);
        }
    });
}
