// Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
// SPDX-License-Identifier: MIT

use super::*;

const globals_base: u64 = 0x6019_8000;
const data_load: mapping_request = mapping_request {
    virtual_address: next_data,
    page_count: 29,
    ..relro
};

// Both loads share a leaf table in this fixture.
const data_offset: usize = ((next_data - android) / page_size) as usize;
const globals_offset: usize = ((globals_base - android) / page_size) as usize;

#[test]
fn globals_require_the_exact_writable_load_and_prior_android_relro() {
    for invalid in [
        mapping_request {
            page_count: 28,
            ..data_load
        },
        mapping_request {
            page_count: 30,
            ..data_load
        },
        mapping_request {
            virtual_address: next_data + page_size,
            ..data_load
        },
        mapping_request {
            virtual_address: globals_base,
            page_count: 4,
            ..data_load
        },
        mapping_request {
            permissions: read_only,
            ..data_load
        },
        mapping_request {
            permissions: read_execute,
            ..data_load
        },
    ] {
        with_load(relro, invalid, |caller, _, memory, _| {
            // SAFETY: No processor can select the isolated fixture root.
            unsafe {
                caller.protect_android_readonly(android, memory).unwrap();
                let writes = memory.writes;
                assert!(
                    caller
                        .observe_android_globals(globals_base, memory)
                        .is_err()
                );
                assert!(
                    caller
                        .protect_android_globals(globals_base, memory)
                        .is_err()
                );
                assert_eq!(memory.writes, writes);
                caller.withdraw_android_readonly(android, memory).unwrap();
            }
        });
    }

    with_load(relro, data_load, |caller, _, memory, first| {
        // SAFETY: All changes are confined to the simulated inactive root.
        unsafe {
            assert!(
                caller
                    .observe_android_globals(globals_base, memory)
                    .is_err()
            );
            assert!(
                caller
                    .protect_android_globals(globals_base, memory)
                    .is_err()
            );
            caller.protect_caller_readonly(base, memory).unwrap();
            assert!(
                caller
                    .protect_android_globals(globals_base, memory)
                    .is_err()
            );
            caller.withdraw_caller_readonly(base, memory).unwrap();
            caller.protect_android_readonly(android, memory).unwrap();
            let writes = memory.writes;
            for address in [
                android,
                next_data,
                globals_base - page_size,
                globals_base + 1,
                globals_base + page_size,
                u64::MAX,
            ] {
                assert!(caller.protect_android_globals(address, memory).is_err());
            }
            for active in [0, caller.root_address().unwrap()] {
                memory.active = active;
                assert!(
                    caller
                        .protect_android_globals(globals_base, memory)
                        .is_err()
                );
            }
            memory.active = independent;
            for leaf in (0..10).chain(data_offset..data_offset + 29) {
                memory.words[first + leaf] ^= page_size;
                assert!(
                    caller
                        .protect_android_globals(globals_base, memory)
                        .is_err()
                );
                memory.words[first + leaf] ^= page_size;
            }
            assert_eq!(memory.writes, writes);
            caller.withdraw_android_readonly(android, memory).unwrap();
        }
    });
}

#[test]
fn globals_can_be_reopened_then_protected_again_without_losing_history_or_relro() {
    with_load(relro, data_load, |caller, allocator, memory, first| {
        let globals = first + globals_offset;
        memory.words[globals + 1] |= dirty;
        memory.words[globals + 2] |= accessed;
        memory.words[globals + 3] |= accessed | dirty;
        // SAFETY: The fixture retains every lease and there is no hardware walker.
        unsafe {
            let relro_paths = caller.protect_android_readonly(android, memory).unwrap();
            let mut original = memory.words.clone();
            let writes = memory.writes;
            for pass in 0..2 {
                let before = caller
                    .observe_android_globals(globals_base, memory)
                    .unwrap();
                let mut expected = before;
                for path in &mut expected {
                    path[3] &= !writable;
                }
                assert_eq!(
                    caller.protect_android_globals(globals_base, memory),
                    Ok(expected)
                );
                assert_eq!(
                    caller.observe_android_readonly(android, memory),
                    Ok(relro_paths)
                );
                assert!(caller.withdraw_android_readonly(android, memory).is_err());
                assert!(
                    caller
                        .withdraw_interpreter_readonly(globals_base, memory)
                        .is_err()
                );
                assert!(
                    caller
                        .withdraw_android_globals(globals_base + page_size, memory)
                        .is_err()
                );
                assert!(
                    caller
                        .protect_android_globals(globals_base, memory)
                        .is_err()
                );
                assert!(caller.cleanup(allocator, memory).is_err());
                caller.verify_inactive(allocator, memory).unwrap();
                for leaf in (0..10).chain(data_offset..data_offset + 29) {
                    let index = first + leaf;
                    let protected = (globals..globals + 4).contains(&index);
                    let bits = if protected { writable } else { 0 };
                    assert_eq!(memory.words[index], original[index] ^ bits);
                    memory.words[index] ^= writable;
                    assert!(
                        caller
                            .withdraw_android_globals(globals_base, memory)
                            .is_err()
                    );
                    memory.words[index] ^= writable;
                }
                for active in [true, false] {
                    memory.active = if active {
                        caller.root_address().unwrap()
                    } else {
                        independent
                    };
                    let mut check = |direction, address| {
                        if active {
                            caller.preflight_user_copy(
                                memory,
                                direction,
                                address,
                                page_size as usize,
                            )
                        } else {
                            caller.preflight_inactive_user_copy(
                                memory,
                                independent,
                                direction,
                                address,
                                page_size as usize,
                            )
                        }
                        .is_ok()
                    };
                    for page in 0..29 {
                        let address = next_data + page * page_size;
                        assert!(check(copy_direction::from_user, address));
                        assert_eq!(
                            check(copy_direction::to_user, address),
                            !(12..16).contains(&page)
                        );
                    }
                }
                // A may grow during protected use. D may only grow in
                // the writable interval between the two reductions.
                memory.words[globals] |= accessed;
                original[globals] |= accessed;
                expected[0][3] |= accessed;
                memory.words[globals] ^= dirty;
                assert!(
                    caller
                        .withdraw_android_globals(globals_base, memory)
                        .is_err()
                );
                memory.words[globals] ^= dirty;
                for path in &mut expected {
                    path[3] |= writable;
                }
                assert_eq!(
                    caller.withdraw_android_globals(globals_base, memory),
                    Ok(expected)
                );
                assert_eq!(memory.words, original);
                assert_eq!(memory.writes, writes + (pass + 1) * 8);
                assert_eq!(
                    caller.observe_android_readonly(android, memory),
                    Ok(relro_paths)
                );
                for index in 0..4 {
                    caller
                        .preflight_inactive_user_copy(
                            memory,
                            independent,
                            copy_direction::to_user,
                            globals_base + index * page_size,
                            page_size as usize,
                        )
                        .unwrap();
                }
                memory.words[globals] |= dirty;
                original[globals] |= dirty;
            }
            caller.withdraw_android_readonly(android, memory).unwrap();
        }
    });
}

#[test]
fn globals_interruptions_keep_relro_installed_and_fence_until_recovered() {
    let path_reads = (10 + 29) * 4;
    for restoring in [false, true] {
        let stores = (1..=4).flat_map(|n| [(n, Some(false)), (n, Some(true))]);
        let reads = (1..=4 + path_reads).map(|n| (n, None));
        for (step, revert_store) in stores.chain(reads) {
            with_load(relro, data_load, |caller, allocator, memory, first| {
                let globals = first + globals_offset;
                // SAFETY: Interrupted stores affect only the isolated table model.
                unsafe {
                    let prior = caller.protect_android_readonly(android, memory).unwrap();
                    memory.words[globals + 3] |= dirty;
                    let mut original = memory.words.clone();
                    if restoring {
                        caller
                            .protect_android_globals(globals_base, memory)
                            .unwrap();
                        memory.words[globals] |= accessed;
                        original[globals] |= accessed;
                    }
                    let writes = memory.writes;
                    let error = if revert_store.is_some() {
                        memory.fail_write = Some(writes + step);
                        mapping_error::write_failed
                    } else {
                        memory.fail_read = Some(memory.reads + path_reads + step);
                        mapping_error::read_failed
                    };
                    let result = if restoring {
                        caller.withdraw_android_globals(globals_base, memory)
                    } else {
                        caller.protect_android_globals(globals_base, memory)
                    };
                    assert_eq!(result, Err(error));
                    memory.reset_faults();
                    let written = step.min(4);
                    let page = if restoring { 4 - written } else { written - 1 };
                    if revert_store == Some(true) {
                        memory.words[globals + page] ^= writable;
                    }
                    assert!(!caller.is_ready());
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                    assert!(
                        caller
                            .observe_android_globals(globals_base, memory)
                            .is_err()
                    );
                    assert!(caller.withdraw_android_readonly(android, memory).is_err());
                    assert!(caller.cleanup(allocator, memory).is_err());
                    for (leaf, bits) in [
                        (globals + page, dirty),
                        (globals + (page + 1) % 4, writable),
                        (first, writable),
                    ] {
                        memory.words[leaf] ^= bits;
                        assert!(
                            caller
                                .withdraw_android_globals(globals_base, memory)
                                .is_err()
                        );
                        assert!(!caller.is_ready());
                        memory.words[leaf] ^= bits;
                    }
                    assert_eq!(memory.writes, writes + written);
                    caller
                        .withdraw_android_globals(globals_base, memory)
                        .unwrap();
                    assert!(caller.is_ready());
                    assert_eq!(memory.words, original);
                    assert_eq!(caller.observe_android_readonly(android, memory), Ok(prior));
                    caller.withdraw_android_readonly(android, memory).unwrap();
                }
            });
        }
    }
}
