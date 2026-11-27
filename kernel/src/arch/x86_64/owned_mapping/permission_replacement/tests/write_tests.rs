use super::*;

const write_first: u64 = 526;
const write_pages: u64 = 6;

fn write_request(
    model: &replacement_model<'_>,
    first: u64,
    pages: u64,
) -> source_mapping_write_request {
    let retained = model.binding.retained;
    source_mapping_write_request::decode(
        14,
        retained.binding(),
        retained,
        model.binding.request,
        [
            14,
            1,
            3,
            source_grant,
            source_length,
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

fn complete_execute(model: &mut replacement_model<'_>, trees: &mut snapshots) {
    replace(model, trees);
    publish(model, trees);
    model
        .confirm_publish_invalidation(model.binding, independent_root, trees.observation(), true)
        .unwrap();
    model
        .complete_model(
            model.binding,
            independent_root,
            trees.observation(),
            model.binding.request.base(),
        )
        .unwrap();
}

fn begin_write(model: &mut replacement_model<'_>, trees: &snapshots) {
    let request = write_request(model, write_first, write_pages);
    model
        .begin_write(
            request,
            [2, 3, 6, 7],
            2,
            independent_root,
            trees.observation(),
        )
        .unwrap();
}

fn write_page(model: &mut replacement_model<'_>, trees: &mut snapshots) {
    let store = model
        .begin_leaf_store(model.binding, independent_root, trees.observation())
        .unwrap();
    assert_eq!(store.before ^ store.after, writable);
    assert_ne!(store.after & no_execute, 0);
    trees.apply(store);
    model
        .finish_leaf_store(model.binding, independent_root, trees.observation(), true)
        .unwrap();
}

fn write_ready(model: &mut replacement_model<'_>, trees: &mut snapshots) {
    detach(model, trees);
    for _ in 0..write_pages {
        write_page(model, trees);
    }
    model
        .verify_replacement(model.binding, independent_root, trees.observation())
        .unwrap();
    publish(model, trees);
    model
        .confirm_publish_invalidation(model.binding, independent_root, trees.observation(), true)
        .unwrap();
}

struct byte_fixture {
    baseline: Vec<u8>,
    source: Vec<u8>,
    destination: Vec<u8>,
}

impl byte_fixture {
    fn new() -> Self {
        let baseline: Vec<u8> = (0..source_length)
            .map(|index| (index % 251) as u8)
            .collect();
        let source = baseline.clone();
        let mut destination = baseline.clone();
        destination.resize(535 * page_size as usize, 0);
        Self {
            baseline,
            source,
            destination,
        }
    }

    fn observation(&self) -> byte_observation<'_> {
        byte_observation {
            source: &self.source,
            destination: &self.destination,
        }
    }

    fn complete(&self, model: &mut replacement_model<'_>, trees: &snapshots) {
        let policy = retained_byte_model::new(model.binding.retained, &self.baseline).unwrap();
        model
            .complete_write_model(
                model.binding,
                independent_root,
                trees.observation(),
                model.replacement_base(),
                &policy,
                self.observation(),
            )
            .unwrap();
    }
}

#[test]
fn writable_composition_preserves_completed_408_page_rx_and_exact_six_page_geometry() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        let before = trees.clone();
        let previous = model.binding;
        begin_write(model, trees);
        let write = model.binding.write.unwrap();
        assert_eq!(write.request.first_page(), 526);
        assert_eq!(write.request.page_count(), 6);
        assert_eq!(model.first_leaf_word % entries_per_table, 14);
        assert_eq!(write.execute_correlation, previous.correlation);
        assert_eq!(write.execute_epoch, previous.mutation_epoch);
        assert_eq!(model.binding.request, previous.request);
        write_ready(model, trees);
        assert!(!model.write_admitted);
        assert_eq!(model.confirmed_pages, 6);
        for (word, (old, actual)) in before.candidate.iter().zip(&trees.candidate).enumerate() {
            let changed = (model.first_leaf_word..model.first_leaf_word + 6).contains(&word);
            assert_eq!(*old ^ *actual, if changed { writable } else { 0 });
            if changed {
                assert_ne!(*actual & no_execute, 0);
            }
        }
        assert_eq!(
            model.complete_model(
                model.binding,
                independent_root,
                trees.observation(),
                model.replacement_base(),
            ),
            Err(model_error::phase),
            "ordinary RX completion cannot bypass initial byte verification",
        );
        let bytes = byte_fixture::new();
        bytes.complete(model, trees);
        assert!(model.write_admitted);
        assert_eq!(model.phase, model_phase::completed);
        let request = write.request;
        assert_eq!(
            model.begin_write(
                request,
                [2, 3, 8, 9],
                3,
                independent_root,
                trees.observation()
            ),
            Err(model_error::binding),
        );
        let policy = retained_byte_model::new(model.binding.retained, &bytes.baseline).unwrap();
        assert_eq!(
            model.complete_write_model(
                model.binding,
                independent_root,
                trees.observation(),
                model.replacement_base(),
                &policy,
                bytes.observation(),
            ),
            Err(model_error::phase),
        );
        terminal(model, trees);
        assert!(
            model.write_admitted,
            "terminal withdrawal preserves possible prior writes"
        );
    });
}

#[test]
fn writable_begin_requires_completed_rx_fresh_binding_and_one_leaf_table() {
    exercise(|model, trees| {
        let request = write_request(model, write_first, write_pages);
        assert_eq!(
            model.begin_write(
                request,
                [2, 3, 6, 7],
                2,
                independent_root,
                trees.observation()
            ),
            Err(model_error::phase),
        );
        complete_execute(model, trees);
        for root in [0, model.binding.caller_root, model.binding.candidate_root] {
            assert_eq!(
                model.begin_write(request, [2, 3, 6, 7], 2, root, trees.observation()),
                Err(model_error::active_root),
            );
        }
        for correlation in [
            [0; 4],
            [2, 3, 4, 5],
            [2, 3, 3, 9],
            [7, 3, 6, 7],
            [2, 7, 6, 7],
        ] {
            assert_eq!(
                model.begin_write(
                    request,
                    correlation,
                    2,
                    independent_root,
                    trees.observation()
                ),
                Err(model_error::binding),
            );
        }
        for epoch in [0, 1] {
            assert_eq!(
                model.begin_write(
                    request,
                    [2, 3, 6, 7],
                    epoch,
                    independent_root,
                    trees.observation()
                ),
                Err(model_error::binding),
            );
        }
        let crossing = write_request(model, 500, 30);
        assert_eq!(
            model.begin_write(
                crossing,
                [2, 3, 6, 7],
                2,
                independent_root,
                trees.observation()
            ),
            Err(model_error::geometry),
        );
        let previous = model.binding;
        begin_write(model, trees);
        assert_eq!(
            model.revoke_selection(previous, independent_root, trees.observation(), true),
            Err(model_error::binding),
        );
        let mut stale = model.binding;
        stale.write.as_mut().unwrap().execute_epoch += 1;
        assert_eq!(
            model.revoke_selection(stale, independent_root, trees.observation(), true),
            Err(model_error::binding),
        );
        stale = model.binding;
        stale.write.as_mut().unwrap().execute_correlation[2] += 1;
        assert_eq!(
            model.revoke_selection(stale, independent_root, trees.observation(), true),
            Err(model_error::binding),
        );
        terminal(model, trees);
    });
}

#[test]
fn every_writable_leaf_failure_retains_prefix_and_only_one_exact_pending_alternative() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        detach(model, trees);
        for page in 0..write_pages {
            for mode in 0..3 {
                let mut branch = fork(model);
                let mut observed = trees.clone();
                let store = branch
                    .begin_leaf_store(branch.binding, independent_root, observed.observation())
                    .unwrap();
                if mode != 0 {
                    observed.apply(store);
                }
                if mode == 2 {
                    observed.candidate.pop();
                }
                assert_eq!(
                    branch.finish_leaf_store(
                        branch.binding,
                        independent_root,
                        observed.observation(),
                        mode == 2,
                    ),
                    Err(model_error::uncertainty),
                );
                assert_eq!(branch.confirmed_pages, page);
                assert_eq!(branch.pending, Some(store));
                assert!(!branch.write_admitted);
                assert!(!branch.model_cleanup_permitted());
                assert_eq!(
                    branch.begin_leaf_store(
                        branch.binding,
                        independent_root,
                        observed.observation()
                    ),
                    Err(model_error::phase),
                );
                assert_eq!(
                    branch.check_copy(
                        branch.binding,
                        independent_root,
                        observed.observation(),
                        copy_direction::from_user,
                        window_base,
                        1,
                    ),
                    Err(model_error::phase),
                );
                if mode == 2 {
                    observed.candidate.push(*trees.candidate.last().unwrap());
                }
                let mut corrupt = observed.clone();
                corrupt.candidate[store.word] |= dirty;
                assert_eq!(
                    branch.verify(corrupt.observation(), false, page, true),
                    Err(model_error::observation),
                );
                corrupt = observed.clone();
                corrupt.candidate[store.word + 1] |= writable;
                assert_eq!(
                    branch.verify(corrupt.observation(), false, page, true),
                    Err(model_error::observation),
                    "an unrecorded next leaf is never a permitted mixture",
                );
                terminal(&mut branch, &mut observed);
            }
            write_page(model, trees);
        }
        terminal(model, trees);
    });
}

#[test]
fn writable_edge_and_invalidation_failures_remain_terminal_only() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        for after in [false, true] {
            let mut branch = fork(model);
            let mut observed = trees.clone();
            branch
                .revoke_selection(
                    branch.binding,
                    independent_root,
                    observed.observation(),
                    true,
                )
                .unwrap();
            let store = branch
                .begin_detach(branch.binding, independent_root, observed.observation())
                .unwrap();
            if after {
                observed.apply(store);
            }
            assert_eq!(
                branch.finish_detach(
                    branch.binding,
                    independent_root,
                    observed.observation(),
                    false
                ),
                Err(model_error::uncertainty),
            );
            terminal(&mut branch, &mut observed);
        }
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
        let mut branch = fork(model);
        let mut observed = trees.clone();
        assert_eq!(
            branch.confirm_detach_invalidation(
                branch.binding,
                independent_root,
                observed.observation(),
                false
            ),
            Err(model_error::uncertainty),
        );
        terminal(&mut branch, &mut observed);
        model
            .confirm_detach_invalidation(model.binding, independent_root, trees.observation(), true)
            .unwrap();
        for _ in 0..write_pages {
            write_page(model, trees);
        }
        model
            .verify_replacement(model.binding, independent_root, trees.observation())
            .unwrap();
        for after in [false, true] {
            let mut branch = fork(model);
            let mut observed = trees.clone();
            let store = branch
                .begin_publish(branch.binding, independent_root, observed.observation())
                .unwrap();
            if after {
                observed.apply(store);
            }
            assert_eq!(
                branch.finish_publish(
                    branch.binding,
                    independent_root,
                    observed.observation(),
                    false
                ),
                Err(model_error::uncertainty),
            );
            terminal(&mut branch, &mut observed);
        }
        publish(model, trees);
        assert_eq!(
            model.confirm_publish_invalidation(
                model.binding,
                independent_root,
                trees.observation(),
                false
            ),
            Err(model_error::uncertainty),
        );
        terminal(model, trees);
    });
}

#[test]
fn writable_dirty_is_admitted_only_after_completion_and_survives_terminal_detachment() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        detach(model, trees);
        write_page(model, trees);
        let mut corrupt = trees.clone();
        corrupt.candidate[model.first_leaf_word] |= dirty;
        assert_eq!(
            model.verify(corrupt.observation(), false, 1, false),
            Err(model_error::observation)
        );
        for _ in 1..write_pages {
            write_page(model, trees);
        }
        model
            .verify_replacement(model.binding, independent_root, trees.observation())
            .unwrap();
        publish(model, trees);
        corrupt = trees.clone();
        corrupt.candidate[model.first_leaf_word] |= dirty;
        assert_eq!(
            model.verify(corrupt.observation(), true, 6, false),
            Err(model_error::observation)
        );
        model
            .confirm_publish_invalidation(
                model.binding,
                independent_root,
                trees.observation(),
                true,
            )
            .unwrap();
        assert_eq!(
            model.verify(corrupt.observation(), true, 6, false),
            Err(model_error::observation)
        );
        byte_fixture::new().complete(model, trees);
        for slot in 0..6 {
            trees.candidate[model.first_leaf_word + slot] |= dirty;
        }
        assert_eq!(model.verify(trees.observation(), true, 6, false), Ok(()));
        for word in 0..trees.candidate.len() {
            let mut observed = trees.clone();
            observed.candidate[word] |= dirty;
            let permitted = (model.first_leaf_word..model.first_leaf_word + 6).contains(&word);
            assert_eq!(
                model.verify(observed.observation(), true, 6, false).is_ok(),
                permitted,
                "word {word}"
            );
        }
        let mut observed = trees.clone();
        observed.caller[model.parent_word] |= dirty;
        assert_eq!(
            model.verify(observed.observation(), true, 6, false),
            Err(model_error::observation)
        );
        terminal(model, trees);
        assert!(model.write_admitted);
        assert_eq!(model.verify(trees.observation(), false, 6, false), Ok(()));
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::from_user,
                model.replacement_base(),
                1
            ),
            Err(model_error::phase),
        );
    });
}

#[test]
fn writable_copies_require_complete_admission_and_full_range_permissions() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        write_ready(model, trees);
        let base = model.replacement_base();
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::to_user,
                base,
                1
            ),
            Err(model_error::phase),
        );
        byte_fixture::new().complete(model, trees);
        for (address, length, writable_range) in [
            (window_base, 1, false),
            (window_base + 40 * page_size, 4096, false),
            (window_base + 448 * page_size - 1, 2, false),
            (base - 1, 2, false),
            (base, 4096, true),
            (base + page_size - 1, 2, true),
            (base + 6 * page_size - 1, 1, true),
            (base + 6 * page_size - 1, 2, false),
            (window_base + 534 * page_size, 1, false),
        ] {
            assert_eq!(
                model.check_copy(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    copy_direction::from_user,
                    address,
                    length
                ),
                Ok(()),
            );
            assert_eq!(
                model.check_copy(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    copy_direction::to_user,
                    address,
                    length
                ),
                if writable_range {
                    Ok(())
                } else {
                    Err(model_error::permission)
                },
            );
        }
        for (address, length) in [
            (base, 0),
            (base, 4097),
            (window_base - 1, 1),
            (window_base + 535 * page_size - 1, 2),
            (u64::MAX, 2),
        ] {
            assert_eq!(
                model.check_copy(
                    model.binding,
                    independent_root,
                    trees.observation(),
                    copy_direction::from_user,
                    address,
                    length
                ),
                Err(model_error::bounds),
            );
        }
        let mut corrupt = trees.clone();
        corrupt.candidate[0] ^= present;
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                corrupt.observation(),
                copy_direction::to_user,
                base,
                1
            ),
            Err(model_error::observation),
            "even an untouched ancestor is covered by the full-tree preflight",
        );
        terminal(model, trees);
    });
}

#[test]
fn writable_initial_byte_equality_is_mandatory_and_cannot_be_repaired_after_admission() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        write_ready(model, trees);
        let bytes = byte_fixture::new();
        let policy = retained_byte_model::new(model.binding.retained, &bytes.baseline).unwrap();
        for index in [
            0,
            40 * page_size as usize,
            526 * page_size as usize,
            532 * page_size as usize,
            source_length as usize,
        ] {
            let mut branch = fork(model);
            let mut destination = bytes.destination.clone();
            destination[index] ^= 1;
            assert_eq!(
                branch.complete_write_model(
                    branch.binding,
                    independent_root,
                    trees.observation(),
                    branch.replacement_base(),
                    &policy,
                    byte_observation {
                        source: &bytes.source,
                        destination: &destination
                    },
                ),
                Err(model_error::bytes),
            );
            assert!(!branch.write_admitted);
            assert_eq!(branch.phase, model_phase::quarantined);
            assert_eq!(
                branch.complete_write_model(
                    branch.binding,
                    independent_root,
                    trees.observation(),
                    branch.replacement_base(),
                    &policy,
                    bytes.observation(),
                ),
                Err(model_error::phase),
            );
            let mut observed = trees.clone();
            terminal(&mut branch, &mut observed);
        }
        bytes.complete(model, trees);
        terminal(model, trees);
    });
}

#[test]
fn writable_mutable_byte_policy_keeps_entire_source_rx_ro_and_slack_exact() {
    exercise(|model, trees| {
        complete_execute(model, trees);
        begin_write(model, trees);
        write_ready(model, trees);
        let mut bytes = byte_fixture::new();
        bytes.complete(model, trees);
        let policy = retained_byte_model::new(model.binding.retained, &bytes.baseline).unwrap();
        let start = (write_first * page_size) as usize;
        let end = ((write_first + write_pages) * page_size) as usize;
        for byte in &mut bytes.destination[start..end] {
            *byte ^= 0xa5;
        }
        assert_eq!(policy.verify(model, bytes.observation()), Ok(()));
        model
            .inspect_write_bytes(
                model.binding,
                independent_root,
                trees.observation(),
                &policy,
                bytes.observation(),
            )
            .unwrap();
        for index in [
            0,
            40 * page_size as usize,
            448 * page_size as usize,
            start - 1,
            end,
            source_length as usize - 1,
            source_length as usize,
        ] {
            let mut destination = bytes.destination.clone();
            destination[index] ^= 1;
            assert_eq!(
                policy.verify(
                    model,
                    byte_observation {
                        source: &bytes.source,
                        destination: &destination
                    }
                ),
                Err(model_error::bytes),
            );
        }
        for index in [0, start, end - 1, source_length as usize - 1] {
            let mut source = bytes.source.clone();
            source[index] ^= 1;
            assert_eq!(
                policy.verify(
                    model,
                    byte_observation {
                        source: &source,
                        destination: &bytes.destination
                    }
                ),
                Err(model_error::bytes),
                "even source bytes corresponding to the writable destination remain immutable",
            );
        }
        assert_eq!(
            policy.verify(
                model,
                byte_observation {
                    source: &bytes.source[..bytes.source.len() - 1],
                    destination: &bytes.destination
                }
            ),
            Err(model_error::bytes),
        );
        assert_eq!(
            policy.verify(
                model,
                byte_observation {
                    source: &bytes.source,
                    destination: &bytes.destination[..bytes.destination.len() - 1]
                }
            ),
            Err(model_error::bytes),
        );
        bytes.destination[0] ^= 1;
        assert_eq!(
            model.inspect_write_bytes(
                model.binding,
                independent_root,
                trees.observation(),
                &policy,
                bytes.observation()
            ),
            Err(model_error::bytes),
        );
        assert_eq!(model.phase, model_phase::quarantined);
        assert_eq!(
            model.check_copy(
                model.binding,
                independent_root,
                trees.observation(),
                copy_direction::from_user,
                window_base,
                1
            ),
            Err(model_error::phase),
        );
        // Safe translation withdrawal is distinct from a successful integrity
        // claim: quarantined private resources may still be cleared/released.
        terminal(model, trees);
        assert_eq!(
            policy.verify(model, bytes.observation()),
            Err(model_error::bytes)
        );
    });
}

#[test]
fn writable_model_requires_shifted_initial_bytes_and_exempts_only_destination_after_admission() {
    for populated in [false, true] {
        exercise(|model, trees| {
            complete_execute(model, trees);
            let mut words = write_request(model, write_first, write_pages).words();
            words[8] -= page_size;
            let request = source_mapping_write_request::decode(
                14,
                model.binding.retained.binding(),
                model.binding.retained,
                model.binding.request,
                words,
            )
            .unwrap();
            model
                .begin_write(
                    request,
                    [2, 3, 6, 7],
                    2,
                    independent_root,
                    trees.observation(),
                )
                .unwrap();
            write_ready(model, trees);
            let mut bytes = byte_fixture::new();
            let destination = request.destination_offset() as usize;
            let source = request.source_offset() as usize;
            let length = request.byte_length() as usize;
            if populated {
                bytes.destination[destination..destination + length]
                    .copy_from_slice(&bytes.baseline[source..source + length]);
            }
            let policy = retained_byte_model::new(model.binding.retained, &bytes.baseline).unwrap();
            let result = model.complete_write_model(
                model.binding,
                independent_root,
                trees.observation(),
                model.replacement_base(),
                &policy,
                bytes.observation(),
            );
            if !populated {
                assert_eq!(result, Err(model_error::bytes));
                assert!(!model.write_admitted);
                return;
            }
            result.unwrap();
            bytes.destination[destination] ^= 1;
            policy.verify(model, bytes.observation()).unwrap();
            bytes.destination[source] ^= 1;
            assert_eq!(
                policy.verify(model, bytes.observation()),
                Err(model_error::bytes)
            );
        });
    }
}
