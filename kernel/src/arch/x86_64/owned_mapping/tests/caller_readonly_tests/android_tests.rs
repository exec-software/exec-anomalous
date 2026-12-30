use super::*;

mod globals;

const android: u64 = 0x6018_0000;
const next_data: u64 = 0x6018_c000;
const relro: mapping_request = mapping_request {
    virtual_address: android,
    page_count: 10,
    permissions: read_write,
};

fn with_android(
    region: mapping_request,
    run: impl FnOnce(&mut staged_mapping, &mut frame_allocator<'_>, &mut fake_memory, usize),
) {
    // A four-page second region also allows exercising the Linux API.
    with_load(
        region,
        mapping_request {
            virtual_address: next_data,
            page_count: 4,
            ..relro
        },
        run,
    );
}

fn with_load(
    region: mapping_request,
    data: mapping_request,
    run: impl FnOnce(&mut staged_mapping, &mut frame_allocator<'_>, &mut fake_memory, usize),
) {
    let mut ledger = [0; frame_count / 4];
    let mut allocator = allocator(&mut ledger);
    let mut memory = fake_memory::new();
    // The ten-page region and the next load share a leaf table.
    let plan = mapping_plan::new(
        &[
            mapping_request {
                virtual_address: base,
                page_count: 2,
                ..relro
            },
            region,
            data,
        ],
        &[],
        mapping_budget {
            data_pages: 2 + region.page_count + data.page_count,
            table_frames: 8,
        },
    )
    .unwrap();
    let mut caller = staged_mapping::new(plan);
    // SAFETY: The allocator and all page tables live in this fixture alone.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = true;
        memory.active = independent;
        let address = region.virtual_address;
        let path = memory
            .path(caller.root_address().unwrap(), address)
            .unwrap();
        let first = memory
            .word(
                paging::entry_address(path[2]),
                paging::indexes(address).table,
            )
            .unwrap();
        let baseline = caller
            .verified_inactive_fingerprint(&allocator, &mut memory)
            .unwrap();
        let accounting = allocator.accounting();
        run(&mut caller, &mut allocator, &mut memory, first);
        assert_eq!(
            caller.verified_inactive_fingerprint(&allocator, &mut memory),
            Ok(baseline)
        );
        assert!(caller.caller_readonly.is_none());
        assert_eq!(allocator.accounting(), accounting);
    }
    memory.active = 0;
    finish(&mut caller, &mut allocator, &mut memory);
}

#[test]
fn android_requires_the_pinned_ten_page_writable_load_and_an_independent_root() {
    for invalid in [
        mapping_request {
            page_count: 9,
            ..relro
        },
        mapping_request {
            page_count: 11,
            ..relro
        },
        mapping_request {
            virtual_address: android + page_size,
            ..relro
        },
        mapping_request {
            permissions: read_only,
            ..relro
        },
        mapping_request {
            permissions: read_execute,
            ..relro
        },
    ] {
        with_android(invalid, |caller, _, memory, _| {
            let writes = memory.writes;
            // SAFETY: No live processor can select these fixture mappings.
            unsafe {
                for address in [android, invalid.virtual_address] {
                    assert!(caller.observe_android_readonly(address, memory).is_err());
                    assert!(caller.protect_android_readonly(address, memory).is_err());
                }
            }
            assert_eq!(memory.writes, writes);
        });
    }
    with_android(relro, |caller, _, memory, first| {
        let writes = memory.writes;
        // SAFETY: Simulated ownership and leaf faults only affect this fixture.
        unsafe {
            for active in [0, caller.root_address().unwrap()] {
                memory.active = active;
                assert!(caller.protect_android_readonly(android, memory).is_err());
            }
            memory.active = independent;
            for page in 0..10 {
                memory.words[first + page] ^= page_size;
                assert!(caller.protect_android_readonly(android, memory).is_err());
                memory.words[first + page] ^= page_size;
            }
            assert_eq!(memory.writes, writes);
            caller.protect_caller_readonly(base, memory).unwrap();
            assert!(caller.protect_android_readonly(android, memory).is_err());
            caller
                .protect_interpreter_readonly(next_data, memory)
                .unwrap();
            assert!(caller.protect_android_readonly(android, memory).is_err());
            caller
                .withdraw_interpreter_readonly(next_data, memory)
                .unwrap();
            caller.withdraw_caller_readonly(base, memory).unwrap();
        }
    });
}

#[test]
fn android_preserves_each_leaf_and_its_hardware_history_without_touching_the_next_load() {
    for rotation in 0..4 {
        with_android(relro, |caller, allocator, memory, first| {
            for page in 0..10 {
                memory.words[first + page] |=
                    [0, accessed, dirty, accessed | dirty][(page + rotation) % 4];
            }
            let mut original = memory.words.clone();
            let writes = memory.writes;
            // SAFETY: Only this fixture can access the simulated RAM and root.
            unsafe {
                let mut expected = caller.observe_android_readonly(android, memory).unwrap();
                for path in &mut expected {
                    path[3] &= !writable;
                }
                assert_eq!(
                    caller.protect_android_readonly(android, memory),
                    Ok(expected)
                );
                assert_eq!(memory.writes, writes + 10);
                assert!(caller.protect_android_readonly(android, memory).is_err());
                assert!(caller.protect_caller_readonly(base, memory).is_err());
                assert!(
                    caller
                        .protect_interpreter_readonly(next_data, memory)
                        .is_err()
                );
                assert!(caller.withdraw_caller_readonly(android, memory).is_err());
                assert!(
                    caller
                        .withdraw_android_readonly(android + page_size, memory)
                        .is_err()
                );
                assert!(caller.cleanup(allocator, memory).is_err());
                caller.verify_inactive(allocator, memory).unwrap();
                for (page, path) in expected.iter_mut().enumerate() {
                    let leaf = first + page;
                    assert_eq!(memory.words[leaf], original[leaf] & !writable);
                    for bits in [
                        dirty,
                        writable,
                        paging::no_execute,
                        user_accessible,
                        page_size,
                    ] {
                        memory.words[leaf] ^= bits;
                        assert!(caller.observe_android_readonly(android, memory).is_err());
                        assert!(caller.withdraw_android_readonly(android, memory).is_err());
                        memory.words[leaf] ^= bits;
                    }
                    memory.words[leaf] |= accessed;
                    original[leaf] |= accessed;
                    path[3] |= accessed;
                }
                assert_eq!(
                    caller.observe_android_readonly(android, memory),
                    Ok(expected)
                );
                for active in [true, false] {
                    memory.active = if active {
                        caller.root_address().unwrap()
                    } else {
                        independent
                    };
                    let mut probe = |direction, address| {
                        if active {
                            caller.preflight_user_copy(memory, direction, address, 1)
                        } else {
                            caller.preflight_inactive_user_copy(
                                memory,
                                independent,
                                direction,
                                address,
                                1,
                            )
                        }
                        .map(|_| ())
                    };
                    for page in 0..10 {
                        let address = android + page * page_size;
                        assert!(probe(copy_direction::from_user, address).is_ok());
                        assert!(probe(copy_direction::to_user, address).is_err());
                    }
                    assert!(probe(copy_direction::to_user, next_data).is_ok());
                }
                for path in &mut expected {
                    path[3] |= writable;
                }
                assert_eq!(
                    caller.withdraw_android_readonly(android, memory),
                    Ok(expected)
                );
                assert_eq!(memory.writes, writes + 20);
                assert_eq!(memory.words, original);
            }
        });
    }
}

#[test]
fn android_interruptions_fence_the_whole_owner_until_exact_recovery() {
    // A failed store can leave the original or the new entry. After ten
    // direct readbacks, the final walk performs four reads for each path.
    let path_reads = 10 * 4;
    for restoring in [false, true] {
        let stores = (1..=10).flat_map(|n| [(n, Some(false)), (n, Some(true))]);
        let reads = (1..=10 + path_reads).map(|n| (n, None));
        for (step, revert_store) in stores.chain(reads) {
            with_android(relro, |caller, allocator, memory, first| {
                // SAFETY: Faults affect only this inactive, simulated root.
                unsafe {
                    memory.words[first + 9] |= dirty;
                    let mut original = memory.words.clone();
                    if restoring {
                        caller.protect_android_readonly(android, memory).unwrap();
                        memory.words[first + 8] |= accessed;
                        original[first + 8] |= accessed;
                    }
                    let writes = memory.writes;
                    let expected_error = if revert_store.is_some() {
                        memory.fail_write = Some(writes + step);
                        mapping_error::write_failed
                    } else {
                        memory.fail_read = Some(memory.reads + path_reads + step);
                        mapping_error::read_failed
                    };
                    let result = if restoring {
                        caller.withdraw_android_readonly(android, memory)
                    } else {
                        caller.protect_android_readonly(android, memory)
                    };
                    assert_eq!(result, Err(expected_error));
                    memory.reset_faults();
                    let written = step.min(10);
                    let page = if restoring { 10 - written } else { written - 1 };
                    if revert_store == Some(true) {
                        memory.words[first + page] ^= writable;
                    }
                    assert!(!caller.is_ready());
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                    assert!(caller.observe_android_readonly(android, memory).is_err());
                    assert!(caller.withdraw_caller_readonly(android, memory).is_err());
                    assert!(caller.cleanup(allocator, memory).is_err());
                    assert!(
                        caller
                            .preflight_inactive_user_copy(
                                memory,
                                independent,
                                copy_direction::from_user,
                                next_data,
                                1
                            )
                            .is_err()
                    );

                    // Only W at the unconfirmed store can be uncertain.
                    for (index, bits) in [
                        (page, accessed),
                        (page, dirty),
                        (page, page_size),
                        ((page + 1) % 10, writable),
                    ] {
                        memory.words[first + index] ^= bits;
                        assert!(caller.withdraw_android_readonly(android, memory).is_err());
                        assert!(!caller.is_ready());
                        memory.words[first + index] ^= bits;
                    }
                    assert_eq!(memory.writes, writes + written);
                    caller.withdraw_android_readonly(android, memory).unwrap();
                    assert!(caller.is_ready());
                    assert_eq!(memory.words, original);
                }
            });
        }
    }
}
