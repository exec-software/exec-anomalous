use super::*;
use crate::arch::x86_64::owned_mapping::pdpt_graft::anonymous::{
    anonymous_graft, copy_origin, owners,
};

const base: u64 = window_base + first_write * page_size;
const sibling: u64 = 5 << 30;

fn view<'a>(
    caller: &'a staged_mapping,
    primary: &'a pdpt_graft,
    primary_mapping: &'a staged_mapping,
    anonymous: &'a staged_mapping,
) -> owners<'a> {
    owners {
        caller,
        primary,
        primary_mapping,
        anonymous,
        oldest: None,
        older: None,
    }
}

enum retirement {
    primary_uncertain,
    primary_only,
    protected_caller,
    protected_interpreter,
}

fn with_overlay(
    terminal: retirement,
    run: impl FnOnce(
        &mut staged_mapping,
        &staged_mapping,
        &frame_allocator<'_>,
        &mut memory,
        &mut pdpt_graft,
        &mut anonymous_graft,
        &staged_mapping,
    ),
) {
    exercise_zero(|caller, candidate, allocator, memory, primary, backing| {
        let mut anon = staged_mapping::new(
            mapping_plan::new(
                &[mapping_request {
                    virtual_address: sibling,
                    page_count: 2,
                    permissions: page_permissions {
                        writable: true,
                        ..read_only
                    },
                }],
                &[],
                mapping_budget {
                    data_pages: 2,
                    table_frames: 4,
                },
            )
            .unwrap(),
        );
        // SAFETY: All real leases refer to isolated model RAM. No hardware
        // consumes the modeled translations and every owner survives detach.
        unsafe {
            for _ in 0..zero_pages {
                primary
                    .zero_next_leaf(caller, candidate, allocator, memory, zero_epoch)
                    .unwrap();
            }
            primary
                .publish_zero(caller, candidate, allocator, memory, zero_epoch)
                .unwrap();
            primary
                .confirm_zero_publish_invalidation(caller, candidate, allocator, memory, zero_epoch)
                .unwrap();
            primary
                .verify_zero_ready(caller, candidate, allocator, memory, zero_epoch, backing)
                .unwrap();
            primary
                .commit_zero_use(caller, candidate, memory, zero_epoch)
                .unwrap();
            let before = allocator.accounting();
            anon.build(allocator, memory).unwrap();
            let held = view(caller, primary, candidate, &anon);
            let mut overlay = anonymous_graft::prepare(held, allocator, memory).unwrap();
            overlay.publish(held, allocator, memory).unwrap();
            overlay.admit_hardware_use(held, allocator, memory).unwrap();
            run(
                caller,
                candidate,
                allocator,
                memory,
                primary,
                &mut overlay,
                &anon,
            );
            let held = view(caller, primary, candidate, &anon);
            overlay.detach(held, memory).unwrap();
            overlay.confirm_invalidation(held, memory).unwrap();
            anon.cleanup(allocator, memory).unwrap();
            assert_eq!(allocator.accounting(), before);
            if matches!(terminal, retirement::primary_uncertain) {
                assert!(primary.verify_selection(caller, candidate, memory).is_err());
                return;
            }
            primary
                .verify_hardware_use(caller, candidate, allocator, memory)
                .unwrap();
            if matches!(terminal, retirement::protected_interpreter) {
                let main = caller.observe_caller_readonly(caller_pair, memory).unwrap();
                let mut paths = caller
                    .observe_interpreter_readonly(interpreter, memory)
                    .unwrap();
                for path in &mut paths[..2] {
                    assert_eq!(path[3] & writable, 0);
                    path[3] |= writable;
                }
                assert_eq!(
                    caller.withdraw_interpreter_readonly(interpreter, memory),
                    Ok(paths)
                );
                assert_eq!(
                    caller.observe_caller_readonly(caller_pair, memory),
                    Ok(main)
                );
                primary
                    .verify_hardware_use(caller, candidate, allocator, memory)
                    .unwrap();
            }
            if matches!(
                terminal,
                retirement::protected_caller | retirement::protected_interpreter
            ) {
                // Mirror real retirement. Restore the caller after removing
                // the anonymous edge and before detaching the primary.
                let mut paths = caller.observe_caller_readonly(caller_pair, memory).unwrap();
                assert_eq!(paths[0][3] & writable, 0);
                paths[0][3] |= writable;
                assert_eq!(
                    caller.withdraw_caller_readonly(caller_pair, memory),
                    Ok(paths)
                );
                primary
                    .verify_hardware_use(caller, candidate, allocator, memory)
                    .unwrap();
            }
        }
    });
}

#[test]
fn readonly_preserves_physical_frames_history_neighbors_and_both_edges() {
    with_overlay(
        retirement::primary_only,
        |caller, candidate, allocator, memory, primary, overlay, anon| {
            let table = candidate
                .table_address(primary.write.as_ref().unwrap().progress.table_index)
                .unwrap();
            let start = paging::indexes(base).table;
            for (page, bits) in [dirty | accessed, accessed, 0, dirty, accessed, dirty]
                .into_iter()
                .enumerate()
            {
                let slot = start + page;
                memory.set(table, slot, memory.get(table, slot) | bits);
            }
            let ledger = allocator.accounting();
            let before = memory.words.clone();
            let writes = memory.writes;
            // SAFETY: This fixture owns the complete excluded, inactive composition.
            unsafe {
                let held = view(caller, primary, candidate, anon);
                let prior = overlay
                    .observe_private_write(held, allocator, memory, base)
                    .unwrap();
                for invalid in [
                    base - page_size,
                    base + 1,
                    base + page_size,
                    zero_base,
                    u64::MAX,
                ] {
                    assert!(
                        primary
                            .protect_readonly(
                                caller, candidate, overlay, anon, allocator, memory, invalid
                            )
                            .is_err()
                    );
                }
                for root in [caller, candidate, anon] {
                    memory.active = root.root_address().unwrap();
                    assert!(
                        primary
                            .protect_readonly(
                                caller, candidate, overlay, anon, allocator, memory, base
                            )
                            .is_err()
                    );
                }
                memory.active = independent_root;
                let adjacent = memory.get(table, start + 4);
                memory.set(table, start + 4, adjacent & !writable);
                assert!(
                    primary
                        .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                        .is_err()
                );
                memory.set(table, start + 4, adjacent);
                assert_eq!(memory.writes, writes);
                assert_eq!(memory.words, before);
                let changed = primary
                    .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                    .unwrap();
                assert_eq!(memory.writes, writes + 4);
                assert_eq!(allocator.accounting(), ledger);
                assert_eq!(
                    memory
                        .words
                        .iter()
                        .zip(&before)
                        .filter(|(a, b)| a != b)
                        .count(),
                    4
                );
                for (page, (mut expected, actual)) in prior.into_iter().zip(changed).enumerate() {
                    if page < 4 {
                        expected[3] &= !writable;
                    }
                    assert_eq!(expected, actual);
                }
                assert!(
                    primary
                        .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                        .is_err()
                );
                let held = view(caller, primary, candidate, anon);
                assert_eq!(
                    overlay
                        .observe_private_write(held, allocator, memory, base)
                        .unwrap(),
                    changed
                );
                for (page, bits) in [
                    (0, dirty),
                    (1, accessed),
                    (2, dirty),
                    (3, writable),
                    (3, page_size),
                    (4, writable),
                    (5, paging::no_execute),
                ] {
                    let slot = start + page;
                    let saved = memory.get(table, slot);
                    memory.set(table, slot, saved ^ bits);
                    assert!(overlay.verify_selection(held, memory).is_err());
                    memory.set(table, slot, saved);
                }
                memory.set(table, start + 2, changed[2][3] | accessed);
                overlay.verify_selection(held, memory).unwrap();
                for current in [false, true] {
                    memory.active = if current {
                        caller.root_address().unwrap()
                    } else {
                        independent_root
                    };
                    let mut copy = |direction, address, length| {
                        let origin = if current {
                            copy_origin::current_caller
                        } else {
                            copy_origin::suspended_under(independent_root)
                        };
                        overlay
                            .preflight_user_copy(held, memory, origin, direction, address, length)
                            .map(|_| ())
                    };
                    for page in 0..6 {
                        let address = base + page * page_size;
                        assert_eq!(copy(copy_direction::from_user, address, 1), Ok(()));
                        let expected = if page < 4 {
                            Err(user_copy_error::permission_denied)
                        } else {
                            Ok(())
                        };
                        assert_eq!(copy(copy_direction::to_user, address, 1), expected);
                    }
                    let seam = base + 4 * page_size - 1;
                    assert_eq!(
                        copy(copy_direction::to_user, seam, 2),
                        Err(user_copy_error::permission_denied)
                    );
                    assert_eq!(copy(copy_direction::from_user, seam, 2), Ok(()));
                    assert_eq!(copy(copy_direction::to_user, zero_base - 1, 2), Ok(()));
                    assert_eq!(copy(copy_direction::to_user, sibling, 1), Ok(()));
                }
                memory.active = independent_root;
            }
        },
    );
}

struct fail_store<'a> {
    memory: &'a mut memory,
    index: usize,
    failure: store_failure,
}

// SAFETY: Delegate only to the private fixture and inject its existing failure
// modes at the requested store. No other address or value is substituted.
unsafe impl mapping_memory for fail_store<'_> {
    unsafe fn clear_and_verify(&mut self, _: physical_range) -> bool {
        panic!("permission reduction cannot clear storage")
    }

    unsafe fn read_entry(&mut self, table: u64, slot: usize) -> Option<u64> {
        // SAFETY: Same bounded model access as the wrapped memory implementation.
        let word = unsafe { self.memory.read_entry(table, slot) };
        if matches!(self.failure, store_failure::none) && self.memory.writes == self.index {
            // Preserve the final leaf readback but interrupt the following full walk.
            self.memory.fail_next_read = true;
            self.index = usize::MAX;
        }
        word
    }

    unsafe fn write_entry(&mut self, table: u64, slot: usize, word: u64) -> bool {
        if self.memory.writes == self.index {
            self.memory.failure = self.failure;
        }
        // SAFETY: Forward the same exact excluded table owned by the fixture.
        unsafe { self.memory.write_entry(table, slot, word) }
    }

    fn active_root(&self) -> u64 {
        self.memory.active
    }
}

#[test]
fn readonly_uncertain_store_forbids_use_and_limits_withdrawal_to_one_pending_word() {
    let stores = (0..4).flat_map(|page| {
        [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ]
        .map(|failure| (page, failure))
    });
    for (page, failure) in stores.chain([(4, store_failure::none)]) {
        with_overlay(
            retirement::primary_uncertain,
            |caller, candidate, allocator, memory, primary, overlay, anon| {
                let index = memory.writes + page;
                let mut fault = fail_store {
                    memory,
                    index,
                    failure,
                };
                // SAFETY: The entire isolated fixture stays inactive until teardown.
                unsafe {
                    assert_eq!(
                        primary.protect_readonly(
                            caller, candidate, overlay, anon, allocator, &mut fault, base
                        ),
                        Err(graft_error::replacement_unknown)
                    );
                    assert_eq!(memory.writes, index + usize::from(page < 4));
                    let held = view(caller, primary, candidate, anon);
                    assert!(overlay.verify_selection(held, memory).is_err());
                    assert!(
                        overlay
                            .preflight_user_copy(
                                held,
                                memory,
                                copy_origin::suspended_under(independent_root),
                                copy_direction::from_user,
                                base,
                                1
                            )
                            .is_err()
                    );
                    let table = candidate
                        .table_address(primary.write.as_ref().unwrap().progress.table_index)
                        .unwrap();
                    let start = paging::indexes(base).table;
                    for i in 0..4 {
                        let actual = memory.get(table, start + i);
                        let written =
                            i < page || (i == page && !matches!(failure, store_failure::before));
                        assert_eq!(actual & writable == 0, written);
                        for bits in [dirty, accessed, writable] {
                            memory.set(table, start + i, actual ^ bits);
                            assert_eq!(
                                primary.verify_candidate(candidate, memory, true).is_ok(),
                                i == page && bits == writable
                            );
                            memory.set(table, start + i, actual);
                        }
                    }
                }
            },
        );
    }
}

#[test]
fn caller_readonly_composes_with_both_grafts_and_preserves_the_prior_reduction() {
    with_overlay(
        retirement::protected_caller,
        |caller, candidate, allocator, memory, primary, overlay, anon| {
            // SAFETY: Simulated inactive RAM, no aliases or live hardware walkers.
            unsafe {
                let private = primary
                    .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                    .unwrap();
                let before = caller.observe_caller_readonly(caller_pair, memory).unwrap();
                let table = paging::entry_address(before[0][2]);
                let slot = paging::indexes(caller_pair).table;
                memory.set(table, slot, before[0][3] | accessed | dirty);
                let ready = caller.observe_caller_readonly(caller_pair, memory).unwrap();
                let changed = caller.protect_caller_readonly(caller_pair, memory).unwrap();
                assert_eq!(changed[0][3], ready[0][3] & !writable);
                assert_eq!(changed[1], ready[1]);
                let held = view(caller, primary, candidate, anon);
                assert_eq!(
                    overlay.observe_private_write(held, allocator, memory, base),
                    Ok(private)
                );
                for (index, bits) in [(0, dirty), (0, writable), (1, writable)] {
                    let entry = changed[index][3];
                    memory.set(table, slot + index, entry ^ bits);
                    assert!(overlay.verify_selection(held, memory).is_err());
                    assert!(
                        overlay
                            .preflight_user_copy(
                                held,
                                memory,
                                copy_origin::suspended_under(independent_root),
                                copy_direction::from_user,
                                sibling,
                                1,
                            )
                            .is_err()
                    );
                    memory.set(table, slot + index, entry);
                }
                for current in [false, true] {
                    memory.active = if current {
                        caller.root_address().unwrap()
                    } else {
                        independent_root
                    };
                    let mut probe = |direction, address| {
                        let origin = if current {
                            copy_origin::current_caller
                        } else {
                            copy_origin::suspended_under(independent_root)
                        };
                        overlay
                            .preflight_user_copy(held, memory, origin, direction, address, 2)
                            .is_ok()
                    };
                    for (address, may_write) in [
                        (caller_pair, false),
                        (caller_pair + page_size - 1, false),
                        (caller_pair + page_size, true),
                        (base, false),
                        (base + 4 * page_size, true),
                        (zero_base, true),
                        (sibling, true),
                    ] {
                        assert!(probe(copy_direction::from_user, address));
                        assert_eq!(probe(copy_direction::to_user, address), may_write);
                    }
                }
                memory.active = independent_root;
                assert_eq!(
                    caller.observe_caller_readonly(caller_pair, memory),
                    Ok(changed)
                );
                assert_eq!(
                    overlay.observe_private_write(held, allocator, memory, base),
                    Ok(private)
                );
            }
        },
    );
}

#[test]
fn caller_readonly_uncertain_store_blocks_even_unrelated_graft_access_until_withdrawal() {
    for restoring in [false, true] {
        for failure in [
            store_failure::before,
            store_failure::after,
            store_failure::readback,
        ] {
            with_overlay(
                retirement::primary_only,
                |caller, candidate, allocator, memory, primary, overlay, anon| {
                    // SAFETY: Stores are interrupted only in the private simulated RAM.
                    unsafe {
                        primary
                            .protect_readonly(
                                caller, candidate, overlay, anon, allocator, memory, base,
                            )
                            .unwrap();
                        let before = caller.observe_caller_readonly(caller_pair, memory).unwrap();
                        if restoring {
                            caller.protect_caller_readonly(caller_pair, memory).unwrap();
                        }
                        memory.failure = failure;
                        let result = if restoring {
                            caller.withdraw_caller_readonly(caller_pair, memory)
                        } else {
                            caller.protect_caller_readonly(caller_pair, memory)
                        };
                        assert!(result.is_err());
                        let held = view(caller, primary, candidate, anon);
                        assert!(overlay.verify_selection(held, memory).is_err());
                        for address in [original_base, caller_pair, base, zero_base, sibling] {
                            assert!(
                                overlay
                                    .preflight_user_copy(
                                        held,
                                        memory,
                                        copy_origin::suspended_under(independent_root),
                                        copy_direction::from_user,
                                        address,
                                        1,
                                    )
                                    .is_err()
                            );
                        }
                        assert_eq!(
                            caller.withdraw_caller_readonly(caller_pair, memory),
                            Ok(before)
                        );
                        overlay
                            .verify_selection(view(caller, primary, candidate, anon), memory)
                            .unwrap();
                    }
                },
            );
        }
    }
}

#[test]
fn interpreter_readonly_preserves_the_previous_two_reductions_and_both_grafts() {
    with_overlay(
        retirement::protected_interpreter,
        |caller, candidate, allocator, memory, primary, overlay, anon| {
            // SAFETY: The whole composition stays owned by the isolated RAM fixture.
            unsafe {
                let private = primary
                    .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                    .unwrap();
                let main = caller.protect_caller_readonly(caller_pair, memory).unwrap();
                let before = caller
                    .observe_interpreter_readonly(interpreter, memory)
                    .unwrap();
                let table = paging::entry_address(before[0][2]);
                let first = paging::indexes(interpreter).table;
                memory.set(table, first, before[0][3] | dirty | accessed);
                let paths = caller
                    .protect_interpreter_readonly(interpreter, memory)
                    .unwrap();
                assert_eq!(
                    caller.observe_caller_readonly(caller_pair, memory),
                    Ok(main)
                );
                let held = view(caller, primary, candidate, anon);
                assert_eq!(
                    overlay.observe_private_write(held, allocator, memory, base),
                    Ok(private)
                );
                for (index, bits) in [
                    (0, dirty),
                    (1, dirty),
                    (1, writable),
                    (2, writable),
                    (3, page_size),
                ] {
                    let entry = paths[index][3];
                    memory.set(table, first + index, entry ^ bits);
                    assert!(overlay.verify_selection(held, memory).is_err());
                    assert!(
                        overlay
                            .preflight_user_copy(
                                held,
                                memory,
                                copy_origin::suspended_under(independent_root),
                                copy_direction::from_user,
                                base,
                                1
                            )
                            .is_err()
                    );
                    memory.set(table, first + index, entry);
                }
                for current in [false, true] {
                    memory.active = if current {
                        caller.root_address().unwrap()
                    } else {
                        independent_root
                    };
                    for (address, may_write) in [
                        (caller_pair, false),
                        (caller_pair + page_size, true),
                        (interpreter, false),
                        (interpreter + page_size, false),
                        (interpreter + 2 * page_size - 1, false),
                        (interpreter + 2 * page_size, true),
                        (interpreter + 3 * page_size, true),
                        (base, false),
                        (base + 4 * page_size, true),
                        (zero_base, true),
                        (sibling, true),
                    ] {
                        for direction in [copy_direction::from_user, copy_direction::to_user] {
                            let origin = if current {
                                copy_origin::current_caller
                            } else {
                                copy_origin::suspended_under(independent_root)
                            };
                            let allowed = overlay
                                .preflight_user_copy(held, memory, origin, direction, address, 2)
                                .is_ok();
                            assert_eq!(
                                allowed,
                                may_write || direction == copy_direction::from_user
                            );
                        }
                    }
                }
                memory.active = independent_root;
                overlay.verify_selection(held, memory).unwrap();
            }
        },
    );
}

#[test]
fn interpreter_readonly_store_failures_fence_every_owner_until_terminal_recovery() {
    for restoring in [false, true] {
        for store in 0..2 {
            for failure in [
                store_failure::before,
                store_failure::after,
                store_failure::readback,
            ] {
                with_overlay(
                    retirement::protected_caller,
                    |caller, candidate, allocator, memory, primary, overlay, anon| {
                        // SAFETY: Fault injection is limited to simulated, inactive tables.
                        unsafe {
                            primary
                                .protect_readonly(
                                    caller, candidate, overlay, anon, allocator, memory, base,
                                )
                                .unwrap();
                            let main = caller.protect_caller_readonly(caller_pair, memory).unwrap();
                            let before = caller
                                .observe_interpreter_readonly(interpreter, memory)
                                .unwrap();
                            if restoring {
                                caller
                                    .protect_interpreter_readonly(interpreter, memory)
                                    .unwrap();
                            }
                            let index = memory.writes + store;
                            let mut fault = fail_store {
                                memory,
                                index,
                                failure,
                            };
                            let result = if restoring {
                                caller.withdraw_interpreter_readonly(interpreter, &mut fault)
                            } else {
                                caller.protect_interpreter_readonly(interpreter, &mut fault)
                            };
                            assert!(result.is_err());
                            assert_eq!(memory.writes, index + 1);
                            let completed =
                                store + usize::from(!matches!(failure, store_failure::before));
                            let protected = if restoring { 2 - completed } else { completed };
                            for (page, path) in before.iter().enumerate() {
                                let word = memory.get(
                                    paging::entry_address(path[2]),
                                    paging::indexes(interpreter + page as u64 * page_size).table,
                                );
                                assert_eq!(
                                    word,
                                    if page < protected {
                                        path[3] & !writable
                                    } else {
                                        path[3]
                                    }
                                );
                            }
                            assert!(
                                caller
                                    .withdraw_caller_readonly(caller_pair, memory)
                                    .is_err()
                            );
                            let held = view(caller, primary, candidate, anon);
                            assert!(overlay.verify_selection(held, memory).is_err());
                            for address in [
                                caller_pair,
                                interpreter,
                                original_base,
                                base,
                                zero_base,
                                sibling,
                            ] {
                                assert!(
                                    overlay
                                        .preflight_user_copy(
                                            held,
                                            memory,
                                            copy_origin::suspended_under(independent_root),
                                            copy_direction::from_user,
                                            address,
                                            1
                                        )
                                        .is_err()
                                );
                            }
                            assert_eq!(
                                caller.withdraw_interpreter_readonly(interpreter, memory),
                                Ok(before)
                            );
                            assert_eq!(
                                caller.observe_caller_readonly(caller_pair, memory),
                                Ok(main)
                            );
                            overlay
                                .verify_selection(view(caller, primary, candidate, anon), memory)
                                .unwrap();
                        }
                    },
                );
            }
        }
    }
}

#[test]
fn suspended_stack_output_uses_the_original_high_branch_with_all_reductions_live() {
    const output: u64 = 0x7fff_0000_faa0;
    with_overlay(
        retirement::protected_interpreter,
        |caller, candidate, allocator, memory, primary, overlay, anon| {
            // SAFETY: The caller cannot run. Every alias in this fixture is an
            // index into exclusive simulated RAM, retained through retirement.
            unsafe {
                primary
                    .protect_readonly(caller, candidate, overlay, anon, allocator, memory, base)
                    .unwrap();
                caller.protect_caller_readonly(caller_pair, memory).unwrap();
                let protected = caller
                    .protect_interpreter_readonly(interpreter, memory)
                    .unwrap();
                let held = view(caller, primary, candidate, anon);
                let stack = caller.data_range(3).unwrap();
                assert_eq!(stack.length, 16 * page_size);
                let expected = physical_range::new(stack.base + (output - stack_start), 16);
                let table = caller
                    .table_address(table_index(caller, table_level::leaf, output >> 21).unwrap())
                    .unwrap();
                let slot = paging::indexes(output).table;
                let original = memory.get(table, slot) | accessed | dirty;
                memory.set(table, slot, original);
                let check = |memory: &mut memory, address, direction| {
                    overlay.preflight_user_copy(
                        held,
                        memory,
                        copy_origin::suspended_under(independent_root),
                        direction,
                        address,
                        16,
                    )
                };
                for invalid in [
                    output + 8192,
                    stack_start - 8,
                    stack_start + stack.length - 8,
                ] {
                    assert!(check(memory, invalid, copy_direction::to_user).is_err());
                }
                memory.active = caller.root_address().unwrap();
                assert!(check(memory, output, copy_direction::to_user).is_err());
                memory.active = independent_root;
                // A writable alias to a protected frame is still the wrong
                // stack lease. Reject it before exposing even the first byte.
                for forged in [original & !writable, protected[0][3] | writable] {
                    memory.set(table, slot, forged);
                    assert!(check(memory, output, copy_direction::to_user).is_err());
                }
                memory.set(table, slot, original);
                let guard = physical_range::new(expected.base - 8, 32);
                memory.physical_bytes(guard).unwrap().fill(0xa5);
                let spans = check(memory, output, copy_direction::to_user).unwrap();
                assert_eq!(spans.ranges(), &[expected]);
                let mut limits = [0; 16];
                for word in limits.chunks_exact_mut(8) {
                    word.copy_from_slice(&stack.length.to_le_bytes());
                }
                assert!(source_memory::write(memory, spans.ranges()[0], &limits));
                let spans = check(memory, output, copy_direction::from_user).unwrap();
                let mut observed = [0; 16];
                assert!(source_memory::read(
                    memory,
                    spans.ranges()[0],
                    &mut observed
                ));
                assert_eq!(observed, limits);
                let bytes = memory.physical_bytes(guard).unwrap();
                assert_eq!(bytes[..8], [0xa5; 8]);
                assert_eq!(bytes[24..], [0xa5; 8]);
                overlay.verify_selection(held, memory).unwrap();
            }
        },
    );
}
