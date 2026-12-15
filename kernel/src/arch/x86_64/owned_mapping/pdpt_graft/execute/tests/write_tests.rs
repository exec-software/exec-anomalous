use super::*;
use anomalous_veil_protocol::source_mapping_write::source_mapping_write_request;

const write_epoch: u64 = epoch + 1;
const dirty: u64 = 1 << 6;

fn write_request(first: u64, pages: u64) -> source_mapping_write_request {
    let retained = context();
    source_mapping_write_request::decode(
        14,
        retained.binding(),
        retained,
        request(40, 408),
        [
            14,
            1,
            3,
            source_grant,
            source_bytes,
            0x1234,
            window_base + first * page_size,
            pages * page_size,
            first * page_size,
            3,
            0,
            0,
        ],
    )
    .unwrap()
}

unsafe fn prior_rx(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    allocator: &frame_allocator<'_>,
    memory: &mut memory,
    graft: &mut pdpt_graft,
) {
    // SAFETY: Isolated fixture checkpoint for the already independently tested
    // 408-store RX adapter. No real scheduler completion or CPU use is inferred.
    unsafe {
        begin(caller, candidate, allocator, memory, graft);
        seed_prefix(caller, candidate, memory, graft, 408);
        graft
            .publish_execute(caller, candidate, allocator, memory, epoch)
            .unwrap();
        graft
            .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
            .unwrap();
        graft
            .commit_execute_use(caller, candidate, memory, epoch)
            .unwrap();
    }
}

unsafe fn begin_write(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    allocator: &frame_allocator<'_>,
    memory: &mut memory,
    graft: &mut pdpt_graft,
) {
    // SAFETY: Same isolated owners; source/invalidation/scheduler facts are
    // asserted test obligations, never an actual sealed or hardware proof.
    unsafe {
        graft
            .begin_write(
                caller,
                candidate,
                allocator,
                memory,
                context(),
                write_request(526, 6),
                write_epoch,
            )
            .unwrap();
        assert_barred(caller, candidate, memory, graft);
        graft
            .write_detach(caller, candidate, allocator, memory, write_epoch)
            .unwrap();
        graft
            .confirm_write_detach_invalidation(caller, candidate, allocator, memory, write_epoch)
            .unwrap();
    }
}

unsafe fn ready_write(
    caller: &staged_mapping,
    candidate: &staged_mapping,
    allocator: &frame_allocator<'_>,
    memory: &mut memory,
    graft: &mut pdpt_graft,
) {
    // SAFETY: Six real mapping_memory leaf stores/readbacks in private host RAM.
    unsafe {
        for _ in 0..6 {
            graft
                .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                .unwrap();
        }
        graft
            .publish_write(caller, candidate, allocator, memory, write_epoch)
            .unwrap();
        graft
            .confirm_write_publish_invalidation(caller, candidate, allocator, memory, write_epoch)
            .unwrap();
    }
}

#[test]
fn write_actual_six_leaf_adapter_preserves_rx_data_leases_and_fences_ready_state() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: All hardware/scheduler assertions below are test-only; the
        // physical backend reads and writes only this fixture's owned vector.
        unsafe {
            prior_rx(caller, candidate, allocator, memory, graft);
            let before = memory.words.clone();
            let writes = memory.writes;
            let rx_epoch = graft.execute.as_ref().unwrap().epoch;
            begin_write(caller, candidate, allocator, memory, graft);
            let state = graft.write.as_ref().unwrap();
            assert_eq!(state.progress.first_slot, 14);
            assert_eq!(state.progress.page_count, 6);
            assert_eq!(state.execute_epoch, rx_epoch);
            for count in 0..6 {
                graft
                    .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                    .unwrap();
                assert_eq!(graft.write.as_ref().unwrap().progress.confirmed, count + 1);
                assert!(graft.write.as_ref().unwrap().progress.pending.is_none());
                assert_barred(caller, candidate, memory, graft);
            }
            graft
                .publish_write(caller, candidate, allocator, memory, write_epoch)
                .unwrap();
            assert_eq!(
                graft.commit_write_use(caller, candidate, memory, write_epoch),
                Err(graft_error::invalid_state)
            );
            graft
                .confirm_write_publish_invalidation(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    write_epoch,
                )
                .unwrap();
            assert_eq!(memory.writes - writes, 8);
            assert_eq!(graft.phase(), graft_phase::write_ready);
            assert_barred(caller, candidate, memory, graft);
            assert_eq!(
                graft.verify_write_ready(caller, candidate, allocator, memory, write_epoch),
                caller.root_address().ok_or(graft_error::owner_mismatch)
            );
            let state = graft.write.as_ref().unwrap();
            let first =
                candidate.table_address(state.progress.table_index).unwrap() as usize / 8 + 14;
            let parent = graft.parent_table as usize / 8 + parent_slot;
            for (word, (old, actual)) in before.iter().zip(&memory.words).enumerate() {
                if word == parent {
                    assert_eq!(*actual, graft.directory_entry);
                } else {
                    assert_eq!(
                        *old ^ *actual,
                        if (first..first + 6).contains(&word) {
                            writable
                        } else {
                            0
                        }
                    );
                }
            }
            let view = graft
                .verify_retained_content(caller, candidate, allocator, memory)
                .unwrap();
            assert_eq!(view.mutable_destination_interval(), None);
            assert_eq!(view.retained_context(), context());
            assert_eq!(view.mapping().data_range(0), candidate.data_range(0));
            let root = graft
                .commit_write_use(caller, candidate, memory, write_epoch)
                .unwrap();
            assert_eq!(Some(root), caller.root_address());
            assert_eq!(graft.verify_selection(caller, candidate, memory), Ok(root));
            assert!(graft.committed_execute_contains(window_base + 40 * page_size));
            assert!(!graft.committed_execute_contains(window_base + 526 * page_size));
            assert_eq!(graft.execute.as_ref().unwrap().epoch, rx_epoch);
            assert_eq!(
                graft.commit_write_use(caller, candidate, memory, write_epoch),
                Err(graft_error::invalid_state)
            );
            let view = graft
                .verify_retained_content(caller, candidate, allocator, memory)
                .unwrap();
            assert_eq!(
                view.mutable_destination_interval(),
                Some((526 * page_size, 6 * page_size))
            );
            finish(caller, candidate, memory, graft);
            let view = graft
                .verify_retained_content(caller, candidate, allocator, memory)
                .unwrap();
            assert_eq!(
                view.mutable_destination_interval(),
                Some((526 * page_size, 6 * page_size))
            );
        }
    });
}

#[test]
fn write_all_six_leaf_failures_retain_exact_progress_and_terminal_only_alternative() {
    for position in 0..6 {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            exercise(|caller, candidate, allocator, memory, graft| {
                // SAFETY: Independent fixture per actual backend failure.
                unsafe {
                    prior_rx(caller, candidate, allocator, memory, graft);
                    begin_write(caller, candidate, allocator, memory, graft);
                    for _ in 0..position {
                        graft
                            .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                            .unwrap();
                    }
                    memory.failure = failure;
                    assert_eq!(
                        graft.write_next_leaf(caller, candidate, allocator, memory, write_epoch),
                        Err(graft_error::replacement_unknown)
                    );
                    assert_eq!(graft.phase(), graft_phase::write_uncertain);
                    let state = graft.write.as_ref().unwrap();
                    assert_eq!(state.progress.confirmed, position);
                    let pending = state.progress.pending.as_ref().unwrap();
                    assert_eq!(pending.slot, 14 + position);
                    assert_eq!(pending.after ^ pending.before, writable);
                    let table = candidate.table_address(state.progress.table_index).unwrap();
                    let slot = pending.slot;
                    assert_eq!(
                        memory.get(table, slot),
                        if matches!(failure, store_failure::before) {
                            pending.before
                        } else {
                            pending.after
                        }
                    );
                    let writes = memory.writes;
                    assert_eq!(
                        graft.write_next_leaf(caller, candidate, allocator, memory, write_epoch),
                        Err(graft_error::invalid_state)
                    );
                    assert_eq!(
                        graft.commit_write_use(caller, candidate, memory, write_epoch),
                        Err(graft_error::invalid_state)
                    );
                    assert_eq!(memory.writes, writes);
                    assert_barred(caller, candidate, memory, graft);
                    let original = memory.get(table, slot);
                    memory.set(table, slot, original | dirty);
                    assert!(
                        graft
                            .verify_composition(caller, candidate, memory, false, true)
                            .is_err()
                    );
                    memory.set(table, slot, original);
                    let next = memory.get(table, slot + 1);
                    memory.set(table, slot + 1, next | writable);
                    assert!(
                        graft
                            .verify_composition(caller, candidate, memory, false, true)
                            .is_err()
                    );
                    memory.set(table, slot + 1, next);
                    finish(caller, candidate, memory, graft);
                }
            });
        }
    }
}

#[test]
fn write_edge_store_and_readback_failures_never_reopen_consumers() {
    for publication in [false, true] {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            exercise(|caller, candidate, allocator, memory, graft| {
                // SAFETY: Isolated allocator and simulated inactive roots.
                unsafe {
                    prior_rx(caller, candidate, allocator, memory, graft);
                    graft
                        .begin_write(
                            caller,
                            candidate,
                            allocator,
                            memory,
                            context(),
                            write_request(526, 6),
                            write_epoch,
                        )
                        .unwrap();
                    if publication {
                        graft
                            .write_detach(caller, candidate, allocator, memory, write_epoch)
                            .unwrap();
                        graft
                            .confirm_write_detach_invalidation(
                                caller,
                                candidate,
                                allocator,
                                memory,
                                write_epoch,
                            )
                            .unwrap();
                        for _ in 0..6 {
                            graft
                                .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                                .unwrap();
                        }
                    }
                    memory.failure = failure;
                    let result = if publication {
                        graft.publish_write(caller, candidate, allocator, memory, write_epoch)
                    } else {
                        graft.write_detach(caller, candidate, allocator, memory, write_epoch)
                    };
                    assert_eq!(result, Err(graft_error::replacement_unknown));
                    assert_eq!(graft.phase(), graft_phase::write_uncertain);
                    assert_barred(caller, candidate, memory, graft);
                    finish(caller, candidate, memory, graft);
                }
            });
        }
    }
}

#[test]
fn write_requires_committed_rx_fresh_epoch_matching_context_and_inactive_owners() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: Rejection probes must leave physical RAM and ownership unchanged.
        unsafe {
            let writes = memory.writes;
            assert_eq!(
                graft.begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    write_request(526, 6),
                    write_epoch
                ),
                Err(graft_error::invalid_state)
            );
            assert_eq!(memory.writes, writes);
            prior_rx(caller, candidate, allocator, memory, graft);
            let before = memory.words.clone();
            for stale in [0, epoch - 1, epoch] {
                assert_eq!(
                    graft.begin_write(
                        caller,
                        candidate,
                        allocator,
                        memory,
                        context(),
                        write_request(526, 6),
                        stale
                    ),
                    Err(graft_error::invalid_state)
                );
            }
            for root in [
                0,
                caller.root_address().unwrap(),
                candidate.root_address().unwrap(),
            ] {
                memory.active = root;
                assert_eq!(
                    graft.begin_write(
                        caller,
                        candidate,
                        allocator,
                        memory,
                        context(),
                        write_request(526, 6),
                        write_epoch
                    ),
                    Err(graft_error::active_root)
                );
            }
            memory.active = independent_root;
            assert_eq!(
                graft.begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    write_request(500, 30),
                    write_epoch
                ),
                Err(graft_error::invalid_geometry)
            );
            let altered = source_mapping_retained_context::new(
                context().creation(),
                context().binding(),
                source_mapping_handle::new(2, 3).unwrap(),
            )
            .unwrap();
            assert_eq!(
                graft.begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    altered,
                    write_request(526, 6),
                    write_epoch
                ),
                Err(graft_error::invalid_geometry)
            );
            assert_eq!(memory.words, before);
            begin_write(caller, candidate, allocator, memory, graft);
            let writes = memory.writes;
            assert_eq!(
                graft.write_next_leaf(caller, candidate, allocator, memory, write_epoch + 1),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.execute_next_leaf(caller, candidate, allocator, memory, epoch),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                graft.begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    write_request(526, 6),
                    write_epoch + 1
                ),
                Err(graft_error::invalid_state)
            );
            assert_eq!(memory.writes, writes);
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn write_dirty_requires_admission_and_remains_valid_through_terminal_withdrawal() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: Test-only simulation of completed scheduler/frame and byte
        // obligations; this proves the physical permission observer, not hardware.
        unsafe {
            prior_rx(caller, candidate, allocator, memory, graft);
            begin_write(caller, candidate, allocator, memory, graft);
            graft
                .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                .unwrap();
            let table = candidate
                .table_address(graft.write.as_ref().unwrap().progress.table_index)
                .unwrap();
            let original = memory.get(table, 14);
            memory.set(table, 14, original | dirty);
            assert!(
                graft
                    .verify_composition(caller, candidate, memory, false, false)
                    .is_err()
            );
            memory.set(table, 14, original);
            for _ in 1..6 {
                graft
                    .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                    .unwrap();
            }
            graft
                .publish_write(caller, candidate, allocator, memory, write_epoch)
                .unwrap();
            memory.set(table, 14, original | dirty);
            assert!(
                graft
                    .verify_composition(caller, candidate, memory, true, false)
                    .is_err()
            );
            memory.set(table, 14, original);
            graft
                .confirm_write_publish_invalidation(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    write_epoch,
                )
                .unwrap();
            memory.set(table, 14, original | dirty);
            assert!(
                graft
                    .verify_write_ready(caller, candidate, allocator, memory, write_epoch)
                    .is_err()
            );
            assert!(
                graft
                    .commit_write_use(caller, candidate, memory, write_epoch)
                    .is_err()
            );
            memory.set(table, 14, original);
            graft
                .commit_write_use(caller, candidate, memory, write_epoch)
                .unwrap();
            for slot in 14..20 {
                memory.set(table, slot, memory.get(table, slot) | dirty);
            }
            assert_eq!(
                graft.verify_selection(caller, candidate, memory),
                caller.root_address().ok_or(graft_error::owner_mismatch)
            );
            for index in 0..candidate.table_count() {
                let physical = candidate.table_address(index).unwrap();
                for slot in 0..entries_per_table {
                    let previous = memory.get(physical, slot);
                    memory.set(physical, slot, previous | dirty);
                    assert_eq!(
                        graft.verify_selection(caller, candidate, memory).is_ok(),
                        physical == table && (14..20).contains(&slot)
                    );
                    memory.set(physical, slot, previous);
                }
            }
            let edge = memory.get(graft.parent_table, parent_slot);
            memory.set(graft.parent_table, parent_slot, edge | dirty);
            assert!(graft.verify_selection(caller, candidate, memory).is_err());
            memory.set(graft.parent_table, parent_slot, edge);
            finish(caller, candidate, memory, graft);
            assert!(graft.write.as_ref().unwrap().admitted);
            assert_barred(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn write_copy_preflight_checks_entire_range_and_preserves_rx_and_ro_denials() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: Checked spans borrow genuine staged owners in simulated RAM.
        // No bytes are copied and every error returns no successful prefix.
        unsafe {
            prior_rx(caller, candidate, allocator, memory, graft);
            begin_write(caller, candidate, allocator, memory, graft);
            ready_write(caller, candidate, allocator, memory, graft);
            assert_barred(caller, candidate, memory, graft);
            graft
                .commit_write_use(caller, candidate, memory, write_epoch)
                .unwrap();
            let base = window_base + 526 * page_size;
            let data = candidate.data_range(0).unwrap();
            for (address, length, allowed) in [
                (base, 1, true),
                (base + page_size - 1, 2, true),
                (base + 6 * page_size - 1, 1, true),
                (base - 1, 2, false),
                (base + 6 * page_size - 1, 2, false),
                (window_base + 40 * page_size, 1, false),
                (window_base + 448 * page_size - 1, 2, false),
            ] {
                let reads = graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::from_user,
                        address,
                        length,
                    )
                    .unwrap();
                assert_eq!(reads.ranges()[0].base, data.base + address - window_base);
                let writes = graft.preflight_inactive_user_copy(
                    caller,
                    candidate,
                    memory,
                    independent_root,
                    copy_direction::to_user,
                    address,
                    length,
                );
                assert_eq!(writes.is_ok(), allowed);
                if !allowed {
                    assert_eq!(writes.err(), Some(user_copy_error::permission_denied));
                }
            }
            assert_eq!(
                graft
                    .preflight_inactive_user_copy(
                        caller,
                        candidate,
                        memory,
                        independent_root,
                        copy_direction::from_user,
                        window_base + 535 * page_size - 1,
                        2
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
                        copy_direction::to_user,
                        base,
                        4096
                    )
                    .is_ok()
            );
            memory.active = independent_root;
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn write_copy_preflight_rejects_unrelated_tree_corruption_without_spans_or_effects() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: All addresses refer to retained isolated fixture allocations.
        // Both entry points authenticate their respective simulated root mode;
        // corruptions are restored only after proving preflight made no changes.
        unsafe {
            prior_rx(caller, candidate, allocator, memory, graft);
            begin_write(caller, candidate, allocator, memory, graft);
            ready_write(caller, candidate, allocator, memory, graft);
            graft
                .commit_write_use(caller, candidate, memory, write_epoch)
                .unwrap();
            let address = window_base + 526 * page_size;
            let first_leaf = candidate
                .table_address(
                    table_index(candidate, table_level::leaf, window_base >> 21).unwrap(),
                )
                .unwrap();
            let write_leaf = candidate
                .table_address(graft.write.as_ref().unwrap().progress.table_index)
                .unwrap();
            let private_pdpt = candidate
                .table_address(table_index(candidate, table_level::directory_pointer, 0).unwrap())
                .unwrap();
            for current in [independent_root, caller.root_address().unwrap()] {
                memory.active = current;
                for direction in [copy_direction::from_user, copy_direction::to_user] {
                    let valid = if current == independent_root {
                        graft.preflight_inactive_user_copy(
                            caller, candidate, memory, current, direction, address, 1,
                        )
                    } else {
                        graft.preflight_user_copy(caller, candidate, memory, direction, address, 1)
                    };
                    assert_eq!(valid.unwrap().ranges().len(), 1);
                    for (table, slot, bit) in [
                        (first_leaf, 40, writable), // Unrequested RX leaf.
                        (write_leaf, 8, writable),  // Unrequested RO leaf (page 520).
                        (write_leaf, 23, present),  // First absent tail page (535).
                        (candidate.root_address().unwrap(), 511, present),
                        (private_pdpt, parent_slot, dirty),
                        (caller.root_address().unwrap(), 511, present),
                    ] {
                        let original = memory.get(table, slot);
                        memory.set(table, slot, original ^ bit);
                        let before = memory.words.clone();
                        let writes = memory.writes;
                        let result = if current == independent_root {
                            graft.preflight_inactive_user_copy(
                                caller, candidate, memory, current, direction, address, 1,
                            )
                        } else {
                            graft.preflight_user_copy(
                                caller, candidate, memory, direction, address, 1,
                            )
                        };
                        assert_eq!(result.err(), Some(user_copy_error::translation_mismatch));
                        assert_eq!(memory.writes, writes);
                        assert_eq!(memory.words, before);
                        memory.set(table, slot, original);
                    }
                }
            }
            memory.active = independent_root;
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn write_cannot_begin_from_rx_ready_before_actual_execute_use_commit() {
    exercise(|caller, candidate, allocator, memory, graft| {
        // SAFETY: This fixture deliberately stops after RX readiness and before
        // its simulated scheduler completion. Shape and complete PTEs alone
        // must not make the subsequent write transaction admissible.
        unsafe {
            begin(caller, candidate, allocator, memory, graft);
            seed_prefix(caller, candidate, memory, graft, 408);
            graft
                .publish_execute(caller, candidate, allocator, memory, epoch)
                .unwrap();
            graft
                .confirm_execute_publish_invalidation(caller, candidate, allocator, memory, epoch)
                .unwrap();
            let before = memory.words.clone();
            let writes = memory.writes;
            assert_eq!(
                graft.begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    write_request(526, 6),
                    write_epoch
                ),
                Err(graft_error::invalid_state)
            );
            assert!(graft.write.is_none());
            assert_eq!(graft.phase(), graft_phase::execute_ready);
            assert_eq!(memory.writes, writes);
            assert_eq!(memory.words, before);
            graft
                .commit_execute_use(caller, candidate, memory, epoch)
                .unwrap();
            graft
                .begin_write(
                    caller,
                    candidate,
                    allocator,
                    memory,
                    context(),
                    write_request(526, 6),
                    write_epoch,
                )
                .unwrap();
            finish(caller, candidate, memory, graft);
        }
    });
}

#[test]
fn write_invalidation_and_ready_verification_require_full_current_trees() {
    for after_publish in [false, true] {
        exercise(|caller, candidate, allocator, memory, graft| {
            // SAFETY: Corruption is isolated to an owned test table and restored
            // only to demonstrate terminal containment of the retained owner.
            unsafe {
                prior_rx(caller, candidate, allocator, memory, graft);
                graft
                    .begin_write(
                        caller,
                        candidate,
                        allocator,
                        memory,
                        context(),
                        write_request(526, 6),
                        write_epoch,
                    )
                    .unwrap();
                graft
                    .write_detach(caller, candidate, allocator, memory, write_epoch)
                    .unwrap();
                assert_eq!(
                    graft.write_next_leaf(caller, candidate, allocator, memory, write_epoch),
                    Err(graft_error::invalid_state)
                );
                if after_publish {
                    graft
                        .confirm_write_detach_invalidation(
                            caller,
                            candidate,
                            allocator,
                            memory,
                            write_epoch,
                        )
                        .unwrap();
                    for _ in 0..6 {
                        graft
                            .write_next_leaf(caller, candidate, allocator, memory, write_epoch)
                            .unwrap();
                    }
                    graft
                        .publish_write(caller, candidate, allocator, memory, write_epoch)
                        .unwrap();
                }
                let table = candidate.root_address().unwrap();
                memory.set(table, 511, present);
                let result = if after_publish {
                    graft.confirm_write_publish_invalidation(
                        caller,
                        candidate,
                        allocator,
                        memory,
                        write_epoch,
                    )
                } else {
                    graft.confirm_write_detach_invalidation(
                        caller,
                        candidate,
                        allocator,
                        memory,
                        write_epoch,
                    )
                };
                assert!(result.is_err());
                assert_eq!(graft.phase(), graft_phase::write_uncertain);
                assert_barred(caller, candidate, memory, graft);
                assert!(graft.detach(caller, candidate, memory).is_err());
                memory.set(table, 511, 0);
                finish(caller, candidate, memory, graft);
            }
        });
    }
}
