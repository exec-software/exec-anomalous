use super::*;

// Put the two protected leaves in different tables so a second store cannot
// rely on the first table or a non-wrapping slot index.
const interpreter: u64 = 0x9ff000;

fn with_interpreter(
    run: impl FnOnce(&mut staged_mapping, &mut frame_allocator<'_>, &mut fake_memory, [usize; 6]),
) {
    let mut ledger = [0; frame_count / 4];
    let mut allocator = allocator(&mut ledger);
    let mut memory = fake_memory::new();
    let plan = mapping_plan::new(
        &[
            mapping_request {
                virtual_address: base,
                page_count: 2,
                permissions: read_write,
            },
            mapping_request {
                virtual_address: interpreter,
                page_count: 4,
                permissions: read_write,
            },
        ],
        &[],
        mapping_budget {
            data_pages: 6,
            table_frames: 5,
        },
    )
    .unwrap();
    let mut caller = staged_mapping::new(plan);
    // SAFETY: Only isolated simulated RAM is used. No hardware selects this root.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = true;
        memory.active = independent;
        let root = caller.root_address().unwrap();
        let leaves = core::array::from_fn(|index| {
            let address = if index < 2 {
                base + index as u64 * page_size
            } else {
                interpreter + (index - 2) as u64 * page_size
            };
            let path = memory.path(root, address).unwrap();
            memory
                .word(
                    paging::entry_address(path[2]),
                    paging::indexes(address).table,
                )
                .unwrap()
        });
        let baseline = caller
            .verified_inactive_fingerprint(&allocator, &mut memory)
            .unwrap();
        let accounting = allocator.accounting();
        run(&mut caller, &mut allocator, &mut memory, leaves);
        assert!(caller.caller_readonly.is_none());
        assert_eq!(
            caller.verified_inactive_fingerprint(&allocator, &mut memory),
            Ok(baseline)
        );
        assert_eq!(allocator.accounting(), accounting);
    }
    memory.active = 0;
    finish(&mut caller, &mut allocator, &mut memory);
}

#[test]
fn interpreter_readonly_requires_the_prior_executable_and_preserves_both_histories() {
    with_interpreter(|caller, allocator, memory, leaves| {
        let writes = memory.writes;
        memory.words[leaves[0]] |= dirty;
        memory.words[leaves[2]] |= dirty | accessed;
        let original = memory.words.clone();
        // SAFETY: All owners survive until withdrawal in the isolated fixture.
        unsafe {
            assert!(
                caller
                    .protect_interpreter_readonly(interpreter, memory)
                    .is_err()
            );
            assert!(caller.protect_caller_readonly(interpreter, memory).is_err());
            let main = caller.protect_caller_readonly(base, memory).unwrap();
            for invalid in [
                base,
                base + page_size,
                interpreter + 1,
                interpreter + page_size,
                u64::MAX,
            ] {
                assert!(
                    caller
                        .protect_interpreter_readonly(invalid, memory)
                        .is_err()
                );
            }
            for (index, bits) in [
                (0, dirty),
                (1, writable),
                (2, page_size),
                (3, writable),
                (5, page_size),
            ] {
                memory.words[leaves[index]] ^= bits;
                assert!(
                    caller
                        .protect_interpreter_readonly(interpreter, memory)
                        .is_err()
                );
                memory.words[leaves[index]] ^= bits;
            }
            assert_eq!(memory.writes, writes + 1);
            let mut expected = caller
                .observe_interpreter_readonly(interpreter, memory)
                .unwrap();
            for path in &mut expected[..2] {
                path[3] &= !writable;
            }
            assert_eq!(
                caller.protect_interpreter_readonly(interpreter, memory),
                Ok(expected)
            );
            assert_eq!(caller.observe_caller_readonly(base, memory), Ok(main));
            assert!(
                caller
                    .protect_interpreter_readonly(interpreter, memory)
                    .is_err()
            );
            assert!(caller.withdraw_caller_readonly(base, memory).is_err());
            assert!(caller.withdraw_interpreter_readonly(base, memory).is_err());
            assert!(caller.cleanup(allocator, memory).is_err());
            assert_eq!(memory.writes, writes + 3);
            for (index, bits) in [
                (0, writable),
                (0, dirty),
                (1, writable),
                (2, accessed),
                (2, dirty),
                (2, writable),
                (3, dirty),
                (3, page_size),
                (3, writable),
                (4, writable),
                (5, paging::no_execute),
            ] {
                memory.words[leaves[index]] ^= bits;
                assert!(
                    caller
                        .observe_interpreter_readonly(interpreter, memory)
                        .is_err()
                );
                assert!(caller.verify_inactive(allocator, memory).is_err());
                assert!(
                    caller
                        .withdraw_interpreter_readonly(interpreter, memory)
                        .is_err()
                );
                memory.words[leaves[index]] ^= bits;
            }
            memory.words[leaves[3]] |= accessed;
            memory.words[leaves[4]] |= dirty;
            expected[1][3] |= accessed;
            expected[2][3] |= dirty;
            assert_eq!(
                caller.observe_interpreter_readonly(interpreter, memory),
                Ok(expected)
            );
            caller.verify_inactive(allocator, memory).unwrap();
            for path in &mut expected[..2] {
                path[3] |= writable;
            }
            assert_eq!(
                caller.withdraw_interpreter_readonly(interpreter, memory),
                Ok(expected)
            );
            assert_eq!(caller.observe_caller_readonly(base, memory), Ok(main));
            assert!(
                caller
                    .withdraw_interpreter_readonly(interpreter, memory)
                    .is_err()
            );
            caller.withdraw_caller_readonly(base, memory).unwrap();
            assert_eq!(
                caller.observe_interpreter_readonly(interpreter, memory),
                Ok(expected)
            );
            assert_eq!(memory.writes, writes + 6);
            let mut restored = original;
            restored[leaves[3]] |= accessed;
            restored[leaves[4]] |= dirty;
            assert_eq!(memory.words, restored);
        }
    });
}

#[test]
fn interpreter_readonly_interruptions_keep_only_the_pending_store_ambiguous() {
    // Two executable paths and four interpreter paths are checked before
    // either store. Fail every direct readback and every final walk read.
    let path_reads = 6 * 4;
    for restoring in [false, true] {
        for read in 1..=2 + path_reads {
            with_interpreter(|caller, allocator, memory, leaves| {
                // SAFETY: No real consumer can observe these interrupted writes.
                unsafe {
                    caller.protect_caller_readonly(base, memory).unwrap();
                    memory.words[leaves[2]] |= dirty;
                    if restoring {
                        caller
                            .protect_interpreter_readonly(interpreter, memory)
                            .unwrap();
                        memory.words[leaves[3]] |= accessed;
                    }
                    let writes = memory.writes;
                    memory.fail_read = Some(memory.reads + path_reads + read);
                    let result = if restoring {
                        caller.withdraw_interpreter_readonly(interpreter, memory)
                    } else {
                        caller.protect_interpreter_readonly(interpreter, memory)
                    };
                    assert_eq!(result, Err(mapping_error::read_failed));
                    memory.reset_faults();
                    assert_eq!(memory.writes, writes + read.min(2));
                    assert!(!caller.is_ready());
                    assert!(caller.verify_inactive(allocator, memory).is_err());
                    assert!(caller.observe_caller_readonly(base, memory).is_err());
                    assert!(
                        caller
                            .observe_interpreter_readonly(interpreter, memory)
                            .is_err()
                    );
                    assert!(caller.withdraw_caller_readonly(base, memory).is_err());
                    assert!(caller.cleanup(allocator, memory).is_err());
                    let second = usize::from((read == 2) != restoring);
                    let pending = leaves[2 + second];
                    let other = leaves[3 - second];
                    // No new hardware effects are possible under the fence.
                    for (word, bits) in [
                        (pending, dirty),
                        (pending, accessed),
                        (pending, page_size),
                        (other, writable),
                    ] {
                        memory.words[word] ^= bits;
                        assert!(
                            caller
                                .withdraw_interpreter_readonly(interpreter, memory)
                                .is_err()
                        );
                        assert!(!caller.is_ready());
                        memory.words[word] ^= bits;
                    }
                    if read > 2 {
                        // A failed final walk leaves no unconfirmed store.
                        memory.words[pending] ^= writable;
                        assert!(
                            caller
                                .withdraw_interpreter_readonly(interpreter, memory)
                                .is_err()
                        );
                        memory.words[pending] ^= writable;
                    }
                    assert_eq!(memory.writes, writes + read.min(2));
                    caller
                        .withdraw_interpreter_readonly(interpreter, memory)
                        .unwrap();
                    assert_eq!(memory.words[leaves[0]] & writable, 0);
                    assert_ne!(memory.words[leaves[2]] & dirty, 0);
                    assert_eq!(memory.words[leaves[3]] & accessed != 0, restoring);
                    caller.withdraw_caller_readonly(base, memory).unwrap();
                }
            });
        }
    }
}
