use super::*;
use crate::arch::x86_64::owned_mapping::zero_backing::{
    zero_backing, zero_backing_error, zero_backing_leases,
};
use crate::arch::x86_64::owned_source::source_memory;
use anomalous_veil_protocol::source_mapping_write::source_mapping_write_request;
use anomalous_veil_protocol::source_mapping_zero::source_mapping_zero_request;

mod readonly_tests;

const caller_pair: u64 = 0x4000_5000;
const interpreter: u64 = 0x6003_6000;
const stack_start: u64 = 0x7fff_0000_0000;
const original_pages: u64 = 520;
const virtual_pages: u64 = 531;
const first_write: u64 = 512;
const first_zero: u64 = 518;
const zero_pages: u64 = 13;
const zero_base: u64 = window_base + first_zero * page_size;
const zero_end: u64 = zero_base + zero_pages * page_size;
const write_epoch: u64 = epoch + 1;
const zero_epoch: u64 = write_epoch + 1;
const dirty: u64 = 1 << 6;

impl memory {
    fn physical_bytes(&mut self, range: physical_range) -> Option<&mut [u8]> {
        let end = usize::try_from(range.end()?).ok()?;
        let start = usize::try_from(range.base).ok()?;
        // SAFETY: Every u64 is initialized. All bytes belong to the exclusive
        // vector borrow, and all callers bounds-check before accessing a span.
        let bytes = unsafe {
            core::slice::from_raw_parts_mut(
                self.words.as_mut_ptr().cast::<u8>(),
                self.words.len() * core::mem::size_of::<u64>(),
            )
        };
        bytes.get_mut(start..end)
    }
}

// SAFETY: Every access checks its complete range against private owned RAM.
unsafe impl source_memory for memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        let Some(bytes) = self.physical_bytes(range) else {
            return false;
        };
        bytes.fill(0);
        bytes.iter().all(|byte| *byte == 0)
    }

    unsafe fn read(&mut self, range: physical_range, destination: &mut [u8]) -> bool {
        let Some(bytes) = self.physical_bytes(range) else {
            return false;
        };
        if bytes.len() != destination.len() {
            return false;
        }
        destination.copy_from_slice(bytes);
        true
    }

    unsafe fn write(&mut self, range: physical_range, source: &[u8]) -> bool {
        let Some(bytes) = self.physical_bytes(range) else {
            return false;
        };
        if bytes.len() != source.len() {
            return false;
        }
        bytes.copy_from_slice(source);
        true
    }
}

fn requests() -> (
    source_mapping_retained_context,
    source_mapping_execute_request,
    source_mapping_write_request,
    source_mapping_zero_request,
) {
    let length = 2_129_424;
    let binding = source_binding::new(source_grant, length, 0x1234).unwrap();
    let creation = source_mapping_request::decode(
        11,
        binding,
        [11, source_grant, window_base, 2_174_352, length, 1],
    )
    .unwrap();
    let retained = source_mapping_retained_context::new(
        creation,
        binding,
        source_mapping_handle::new(1, 3).unwrap(),
    )
    .unwrap();
    let execute = source_mapping_execute_request::decode(
        12,
        binding,
        retained,
        [
            12,
            1,
            3,
            source_grant,
            length,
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
    let write = source_mapping_write_request::decode(
        14,
        binding,
        retained,
        execute,
        [
            14,
            1,
            3,
            source_grant,
            length,
            0x1234,
            window_base + first_write * page_size,
            6 * page_size,
            first_write * page_size,
            3,
            0,
            0,
        ],
    )
    .unwrap();
    let zero = source_mapping_zero_request::decode(
        15,
        binding,
        retained,
        execute,
        write,
        [
            15,
            1,
            3,
            source_grant,
            length,
            0x1234,
            zero_base,
            0xcd90,
            3,
            0,
            0,
            0,
        ],
    )
    .unwrap();
    (retained, execute, write, zero)
}

fn exercise_zero(
    run: impl FnOnce(
        &mut staged_mapping,
        &staged_mapping,
        &mut frame_allocator<'_>,
        &mut memory,
        &mut pdpt_graft,
        &zero_backing_leases,
    ),
) {
    let mut ledger = vec![0; frame_count];
    let mut allocator = allocator(&mut ledger);
    let baseline = allocator.accounting();
    let mut memory = memory::new();
    let mut caller = staged_mapping::new(
        mapping_plan::new(
            &[
                mapping_request {
                    virtual_address: original_base,
                    page_count: 1,
                    permissions: read_only,
                },
                mapping_request {
                    virtual_address: caller_pair,
                    page_count: 2,
                    permissions: page_permissions {
                        writable: true,
                        ..read_only
                    },
                },
                mapping_request {
                    virtual_address: interpreter,
                    page_count: 4,
                    permissions: page_permissions {
                        writable: true,
                        ..read_only
                    },
                },
                mapping_request {
                    virtual_address: stack_start,
                    page_count: 16,
                    permissions: page_permissions {
                        writable: true,
                        ..read_only
                    },
                },
            ],
            &[],
            mapping_budget {
                data_pages: 23,
                table_frames: 10,
            },
        )
        .unwrap(),
    );
    let mut candidate = owner(window_base, original_pages, virtual_pages - original_pages);
    let (retained, execute, write, zero) = requests();
    // SAFETY: This isolated fixture models scheduler/source and invalidation
    // obligations. All physical stores and lease operations use private RAM.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = true;
        let original_tree = caller
            .verified_inactive_fingerprint(&allocator, &mut memory)
            .unwrap();
        candidate.build(&mut allocator, &mut memory).unwrap();
        let mut graft =
            pdpt_graft::prepare(&caller, &candidate, zero_end, &allocator, &mut memory).unwrap();
        graft
            .publish(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        graft
            .admit_hardware_use(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        graft
            .begin_execute(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                retained,
                execute,
                epoch,
            )
            .unwrap();
        graft
            .execute_detach(&caller, &candidate, &allocator, &mut memory, epoch)
            .unwrap();
        graft
            .confirm_execute_detach_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                epoch,
            )
            .unwrap();
        // Seed the already separately checked RX prefix so each zero fault
        // case can independently exercise all thirteen real leaf stores.
        let state = graft.execute.as_mut().unwrap();
        let rx_table = candidate.table_address(state.progress.table_index).unwrap();
        for slot in state.progress.first_slot..state.progress.first_slot + state.progress.page_count
        {
            memory.set(
                rx_table,
                slot,
                memory.get(rx_table, slot) & !paging::no_execute,
            );
        }
        state.progress.confirmed = state.progress.page_count;
        graft.phase = graft_phase::execute_changed;
        graft
            .publish_execute(&caller, &candidate, &allocator, &mut memory, epoch)
            .unwrap();
        graft
            .confirm_execute_publish_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                epoch,
            )
            .unwrap();
        graft
            .commit_execute_use(&caller, &candidate, &mut memory, epoch)
            .unwrap();
        graft
            .begin_write(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                retained,
                write,
                write_epoch,
            )
            .unwrap();
        graft
            .write_detach(&caller, &candidate, &allocator, &mut memory, write_epoch)
            .unwrap();
        graft
            .confirm_write_detach_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                write_epoch,
            )
            .unwrap();
        for _ in 0..write.page_count() {
            graft
                .write_next_leaf(&caller, &candidate, &allocator, &mut memory, write_epoch)
                .unwrap();
        }
        graft
            .publish_write(&caller, &candidate, &allocator, &mut memory, write_epoch)
            .unwrap();
        graft
            .confirm_write_publish_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                write_epoch,
            )
            .unwrap();
        graft
            .commit_write_use(&caller, &candidate, &mut memory, write_epoch)
            .unwrap();
        let original_data = candidate.data_range(0).unwrap();
        let original_bytes = memory.physical_bytes(original_data).unwrap();
        let boundary = first_zero as usize * page_size as usize;
        original_bytes[boundary - 1] = 0x74;
        original_bytes[boundary] = 0x39;
        let preserved = original_bytes.to_vec();
        let mut scratch = ([0; 4096], [0; 4096]);
        let mut backing = zero_backing::new(
            &candidate,
            zero.page_count() as usize,
            0,
            write.destination_offset(),
            write.page_count() as usize,
        )
        .unwrap();
        backing
            .prepare(
                &mut allocator,
                &mut memory,
                (&mut scratch.0, &mut scratch.1),
            )
            .unwrap();
        let mut backing = backing.into_leases();
        assert_eq!(
            graft.begin_zero(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                zero,
                write_epoch,
                &backing
            ),
            Err(graft_error::invalid_state)
        );
        graft
            .begin_zero(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                zero,
                zero_epoch,
                &backing,
            )
            .unwrap();
        assert_barred(&caller, &candidate, &mut memory, &graft);
        assert_eq!(
            graft.zero_next_leaf(&caller, &candidate, &allocator, &mut memory, zero_epoch),
            Err(graft_error::invalid_state)
        );
        graft
            .zero_detach(&caller, &candidate, &allocator, &mut memory, zero_epoch)
            .unwrap();
        assert_eq!(
            graft.zero_next_leaf(&caller, &candidate, &allocator, &mut memory, zero_epoch),
            Err(graft_error::invalid_state)
        );
        graft
            .confirm_zero_detach_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                zero_epoch,
            )
            .unwrap();
        run(
            &mut caller,
            &candidate,
            &mut allocator,
            &mut memory,
            &mut graft,
            &backing,
        );
        assert_eq!(
            memory.physical_bytes(original_data).unwrap(),
            preserved.as_slice()
        );
        assert_eq!(
            backing.cleanup_after_withdrawal(&candidate, &graft, &mut allocator, &mut memory),
            Err(zero_backing_error::invalid_phase)
        );
        finish(&caller, &candidate, &mut memory, &mut graft);
        assert_eq!(
            caller.verified_inactive_fingerprint(&allocator, &mut memory),
            Ok(original_tree)
        );
        assert_eq!(
            backing.cleanup_after_withdrawal(&candidate, &graft, &mut allocator, &mut memory),
            Err(zero_backing_error::invalid_phase)
        );
        candidate.cleanup(&mut allocator, &mut memory).unwrap();
        backing
            .cleanup_after_withdrawal(&candidate, &graft, &mut allocator, &mut memory)
            .unwrap();
        caller.cleanup(&mut allocator, &mut memory).unwrap();
    }
    assert_eq!(allocator.accounting(), baseline);
}

#[cfg(feature = "source_mapping_zero_test")]
#[test]
fn zero_replacement_fences_ready_and_routes_old_fresh_and_formerly_absent_pages() {
    exercise_zero(|caller, candidate, allocator, memory, graft, backing| {
        // SAFETY: Scope and held ownership are established by the harness.
        unsafe {
            for _ in 0..zero_pages {
                graft
                    .zero_next_leaf(caller, candidate, allocator, memory, zero_epoch)
                    .unwrap();
            }
            graft
                .publish_zero(caller, candidate, allocator, memory, zero_epoch)
                .unwrap();
            assert_eq!(
                graft.commit_zero_use(caller, candidate, memory, zero_epoch),
                Err(graft_error::invalid_state)
            );
            graft
                .confirm_zero_publish_invalidation(caller, candidate, allocator, memory, zero_epoch)
                .unwrap();
            assert_barred(caller, candidate, memory, graft);
            graft
                .verify_zero_ready(caller, candidate, allocator, memory, zero_epoch, backing)
                .unwrap();
            let state = graft.zero.as_ref().unwrap();
            let fresh = backing
                .verified_fresh_range(
                    candidate,
                    allocator,
                    first_write * page_size,
                    6,
                    zero_pages as usize,
                )
                .unwrap();
            let table = candidate.table_address(state.progress.table_index).unwrap();
            let first_slot = state.progress.first_slot;
            let first_entry = memory.get(table, first_slot);
            let last = graft
                .observe_execute_path(caller, candidate, memory, zero_end - 1)
                .unwrap();
            assert_eq!(
                paging::entry_address(last[3]),
                fresh.end().unwrap() - page_size
            );
            assert_eq!(
                graft
                    .verify_retained_content(caller, candidate, allocator, memory)
                    .unwrap()
                    .mutable_destination_interval(),
                Some((first_write * page_size, 6 * page_size))
            );
            for forbidden in [accessed, dirty] {
                memory.set(table, first_slot, first_entry | forbidden);
                assert!(
                    graft
                        .verify_zero_ready(
                            caller, candidate, allocator, memory, zero_epoch, backing
                        )
                        .is_err()
                );
            }
            memory.set(table, first_slot, first_entry);
            graft
                .commit_zero_use(caller, candidate, memory, zero_epoch)
                .unwrap();
            memory.set(table, first_slot, first_entry | accessed | dirty);
            let original = candidate.data_range(0).unwrap();
            let copy = graft
                .preflight_inactive_user_copy(
                    caller,
                    candidate,
                    memory,
                    independent_root,
                    copy_direction::to_user,
                    zero_base - 1,
                    2,
                )
                .unwrap();
            assert_eq!(
                copy.ranges(),
                [
                    physical_range::new(original.base + first_zero * page_size - 1, 1),
                    physical_range::new(fresh.base, 1),
                ]
            );
            let tail = graft
                .preflight_inactive_user_copy(
                    caller,
                    candidate,
                    memory,
                    independent_root,
                    copy_direction::to_user,
                    zero_end - 1,
                    1,
                )
                .unwrap();
            assert_eq!(
                tail.ranges(),
                [physical_range::new(fresh.end().unwrap() - 1, 1)]
            );
            assert!(
                graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::from_user,
                        zero_end - 1,
                        2
                    )
                    .is_err()
            );
            memory.set(table, first_slot, first_entry ^ page_size);
            assert!(graft.verify_selection(caller, candidate, memory).is_err());
            memory.set(table, first_slot, first_entry | dirty);
            let ro_base = window_base + (first_write - 1) * page_size;
            assert_eq!(
                graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::to_user,
                        ro_base + page_size - 1,
                        2
                    )
                    .err(),
                Some(user_copy_error::permission_denied)
            );
        }
    });
}

#[cfg(feature = "source_mapping_zero_test")]
#[test]
fn zero_each_uncertain_store_checks_exact_prefix_and_terminal_leaf() {
    for position in 0..zero_pages as usize {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            exercise_zero(|caller, candidate, allocator, memory, graft, backing| {
                // SAFETY: No real hardware can select either simulated root.
                unsafe {
                    for _ in 0..position {
                        graft
                            .zero_next_leaf(caller, candidate, allocator, memory, zero_epoch)
                            .unwrap();
                    }
                    memory.failure = failure;
                    assert_eq!(
                        graft.zero_next_leaf(caller, candidate, allocator, memory, zero_epoch),
                        Err(graft_error::replacement_unknown)
                    );
                    assert_eq!(graft.phase(), graft_phase::zero_uncertain);
                    assert_barred(caller, candidate, memory, graft);
                    let state = graft.zero.as_ref().unwrap();
                    assert_eq!(state.progress.confirmed, position);
                    let pending = state.progress.pending.as_ref().unwrap();
                    assert_eq!(pending.slot, state.progress.first_slot + position);
                    let fresh = backing
                        .verified_fresh_range(
                            candidate,
                            allocator,
                            first_write * page_size,
                            6,
                            zero_pages as usize,
                        )
                        .unwrap();
                    assert_eq!(
                        paging::entry_address(pending.after),
                        fresh.base + position as u64 * page_size
                    );
                    let table = candidate.table_address(state.progress.table_index).unwrap();
                    let seen = memory.get(table, pending.slot);
                    assert_eq!(
                        seen,
                        if matches!(failure, store_failure::before) {
                            pending.before
                        } else {
                            pending.after
                        }
                    );
                    memory.set(table, pending.slot, pending.after | accessed);
                    assert!(
                        graft
                            .verify_composition(caller, candidate, memory, false, true)
                            .is_err()
                    );
                    memory.set(table, pending.slot, seen);
                    assert!(
                        graft
                            .verify_composition(caller, candidate, memory, false, true)
                            .is_ok()
                    );
                }
            });
        }
    }
}

#[cfg(feature = "source_mapping_zero_test")]
#[test]
fn zero_uncertain_parent_publication_retains_fresh_leaves_until_terminal_scrub() {
    for failure in [
        store_failure::before,
        store_failure::after,
        store_failure::readback,
    ] {
        exercise_zero(|caller, candidate, allocator, memory, graft, _| {
            // SAFETY: Actual exclusive mappings and backing stay owned in the
            // test harness, which completes terminal withdrawal and scrubbing.
            unsafe {
                for _ in 0..zero_pages {
                    graft
                        .zero_next_leaf(caller, candidate, allocator, memory, zero_epoch)
                        .unwrap();
                }
                memory.failure = failure;
                assert_eq!(
                    graft.publish_zero(caller, candidate, allocator, memory, zero_epoch),
                    Err(graft_error::replacement_unknown)
                );
                assert_eq!(graft.phase(), graft_phase::zero_uncertain);
                assert_eq!(
                    memory.get(graft.parent_table, parent_slot),
                    if matches!(failure, store_failure::before) {
                        0
                    } else {
                        graft.directory_entry
                    }
                );
                assert!(
                    graft.zero.as_ref().unwrap().progress.complete()
                        && !graft.zero.as_ref().unwrap().admitted
                );
                assert_barred(caller, candidate, memory, graft);
            }
        });
    }
}
