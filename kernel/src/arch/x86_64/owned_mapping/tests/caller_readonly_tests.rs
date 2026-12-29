use super::*;

mod android_tests;
mod interpreter_tests;

const base: u64 = 0x800000;
const independent: u64 = frame_count as u64 * page_size;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

fn exercise(
    run: impl FnOnce(&mut staged_mapping, &mut frame_allocator<'_>, &mut fake_memory, usize),
) {
    let mut ledger = [0; frame_count / 4];
    let mut allocator = allocator(&mut ledger);
    let mut memory = fake_memory::new();
    let mut caller = mixed_owner();
    // SAFETY: Only this fixture accesses the simulated table and DATA leases.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        let root = caller.prepare_activation(&allocator, &mut memory).unwrap();
        memory.active = independent;
        let path = memory.path(root, base).unwrap();
        let leaf = memory
            .word(paging::entry_address(path[2]), paging::indexes(base).table)
            .unwrap();
        let baseline = caller
            .verified_inactive_fingerprint(&allocator, &mut memory)
            .unwrap();
        run(&mut caller, &mut allocator, &mut memory, leaf);
        assert_eq!(
            caller.verified_inactive_fingerprint(&allocator, &mut memory),
            Ok(baseline)
        );
    }
    memory.active = 0;
    finish(&mut caller, &mut allocator, &mut memory);
}

#[test]
fn caller_readonly_preserves_dirty_history_and_neighbor_then_restores_the_launch_fingerprint() {
    for history in [0, accessed, dirty, accessed | dirty] {
        exercise(|caller, allocator, memory, leaf| {
            memory.words[leaf] |= history;
            let original = memory.words.clone();
            let writes = memory.writes;
            let held = allocator.accounting();
            // SAFETY: No concurrent users exist in the isolated RAM model.
            unsafe {
                let mut expected = caller.observe_caller_readonly(base, memory).unwrap();
                expected[0][3] &= !writable;
                assert_eq!(caller.protect_caller_readonly(base, memory), Ok(expected));
                assert_eq!(memory.writes, writes + 1);
                assert_eq!(memory.words[leaf], original[leaf] & !writable);
                assert_eq!(memory.words[leaf + 1], original[leaf + 1]);
                assert_eq!(caller.observe_caller_readonly(base, memory), Ok(expected));
                caller.verify_inactive(allocator, memory).unwrap();
                assert!(caller.protect_caller_readonly(base, memory).is_err());
                assert!(
                    caller
                        .withdraw_caller_readonly(distant_stack, memory)
                        .is_err()
                );
                assert!(
                    caller
                        .observe_caller_readonly(distant_stack, memory)
                        .is_err()
                );
                assert_eq!(
                    caller.cleanup(allocator, memory),
                    Err(mapping_error::not_ready)
                );
                assert_eq!(allocator.accounting(), held);
                for (slot, bits) in [
                    (leaf, writable),
                    (leaf, dirty),
                    (leaf, page_size),
                    (leaf, user_accessible),
                    (leaf, paging::no_execute),
                    (leaf + 1, writable),
                    (leaf + 1, page_size),
                ] {
                    memory.words[slot] ^= bits;
                    assert!(caller.observe_caller_readonly(base, memory).is_err());
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                    assert!(caller.withdraw_caller_readonly(base, memory).is_err());
                    memory.words[slot] ^= bits;
                }
                if history & accessed != 0 {
                    memory.words[leaf] &= !accessed;
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                }
                memory.words[leaf] |= accessed;
                memory.words[leaf + 1] |= accessed | dirty;
                caller.verify_inactive(allocator, memory).unwrap();
                for active in [false, true] {
                    memory.active = if active {
                        caller.root_address().unwrap()
                    } else {
                        independent
                    };
                    let mut probe = |direction, address, count| {
                        if active {
                            caller.preflight_user_copy(memory, direction, address, count)
                        } else {
                            caller.preflight_inactive_user_copy(
                                memory,
                                independent,
                                direction,
                                address,
                                count,
                            )
                        }
                        .map(|_| ())
                    };
                    assert!(probe(copy_direction::from_user, base + page_size - 1, 2).is_ok());
                    assert!(probe(copy_direction::to_user, base + page_size - 1, 2).is_err());
                    assert!(probe(copy_direction::to_user, base + page_size, 32).is_ok());
                }
                assert_eq!(
                    caller.withdraw_caller_readonly(base, memory),
                    Err(mapping_error::active_root)
                );
                memory.active = independent;
                expected[0][3] |= writable | accessed;
                expected[1][3] |= accessed | dirty;
                assert_eq!(caller.withdraw_caller_readonly(base, memory), Ok(expected));
                assert!(caller.withdraw_caller_readonly(base, memory).is_err());
                assert_eq!(memory.writes, writes + 2);
                let mut restored = original;
                restored[leaf] |= accessed;
                restored[leaf + 1] |= accessed | dirty;
                assert_eq!(memory.words, restored);
                assert_eq!(allocator.accounting(), held);
            }
        });
    }
}

#[test]
fn caller_readonly_requires_an_exact_bound_pair_and_independent_root_before_any_store() {
    exercise(|caller, _, memory, leaf| {
        let writes = memory.writes;
        // SAFETY: Bad observations are simulated without a hardware consumer.
        unsafe {
            for address in [
                0,
                base + 1,
                base + page_size,
                0x400000,
                0x5ff000,
                0x104000,
                1 << 32,
                5 << 30,
                u64::MAX,
            ] {
                assert!(caller.protect_caller_readonly(address, memory).is_err());
            }
            for active in [0, caller.root_address().unwrap() | 3] {
                memory.active = active;
                assert!(caller.protect_caller_readonly(base, memory).is_err());
            }
            memory.active = independent;
            let owner = 2;
            assert_eq!(
                caller.plan.regions().nth(owner).unwrap().extent().start(),
                base
            );
            caller.data[owner].as_mut().unwrap().bound = false;
            assert!(caller.protect_caller_readonly(base, memory).is_err());
            caller.data[owner].as_mut().unwrap().bound = true;
            for (offset, bits) in [(0, page_size), (0, writable), (1, page_size), (1, writable)] {
                memory.words[leaf + offset] ^= bits;
                assert!(caller.protect_caller_readonly(base, memory).is_err());
                memory.words[leaf + offset] ^= bits;
            }
            assert_eq!(memory.writes, writes);
            assert!(caller.caller_readonly.is_none());
        }
    });
}

#[test]
fn caller_readonly_fences_failed_stores_and_every_post_store_read_until_verified_recovery() {
    for restoring in [false, true] {
        for read in 0..=9 {
            exercise(|caller, allocator, memory, leaf| {
                // SAFETY: No processor walks the fault-injected model tables.
                unsafe {
                    if restoring {
                        caller.protect_caller_readonly(base, memory).unwrap();
                        memory.words[leaf] |= accessed;
                    }
                    let before = memory.words[leaf];
                    if read == 0 {
                        memory.fail_write = Some(memory.writes + 1);
                    } else {
                        // Two input paths, then direct readback and both paths.
                        memory.fail_read = Some(memory.reads + 8 + read);
                    }
                    let result = if restoring {
                        caller.withdraw_caller_readonly(base, memory)
                    } else {
                        caller.protect_caller_readonly(base, memory)
                    };
                    assert!(result.is_err());
                    memory.reset_faults();
                    assert!(!caller.is_ready());
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                    assert!(caller.observe_caller_readonly(base, memory).is_err());
                    assert!(
                        caller
                            .preflight_inactive_user_copy(
                                memory,
                                independent,
                                copy_direction::from_user,
                                distant_stack,
                                1
                            )
                            .is_err()
                    );
                    assert!(caller.cleanup(allocator, memory).is_err());
                    let changed = memory.words[leaf];
                    assert_eq!(before ^ changed, writable);
                    for invalid in [changed ^ dirty, changed ^ accessed, changed ^ page_size] {
                        memory.words[leaf] = invalid;
                        assert!(caller.withdraw_caller_readonly(base, memory).is_err());
                        assert!(!caller.is_ready());
                    }
                    memory.words[leaf] = changed;
                    caller.withdraw_caller_readonly(base, memory).unwrap();
                    assert_eq!(memory.words[leaf], before | writable);
                    assert!(caller.is_ready());
                }
            });
        }
    }
}
