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
    }
}

fn with_overlay(
    expect_usable: bool,
    run: impl FnOnce(
        &staged_mapping,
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
            if expect_usable {
                primary
                    .verify_hardware_use(caller, candidate, allocator, memory)
                    .unwrap();
            } else {
                assert!(primary.verify_selection(caller, candidate, memory).is_err());
            }
        }
    });
}

#[test]
fn readonly_preserves_physical_frames_history_neighbors_and_both_edges() {
    with_overlay(
        true,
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
            false,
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
