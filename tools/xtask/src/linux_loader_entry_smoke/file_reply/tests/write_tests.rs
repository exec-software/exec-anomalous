use super::*;
use execute_tests::word_hex;

fn find(records: &[structured_record], name: &str, sequence: Option<u64>) -> usize {
    records
        .iter()
        .position(|record| {
            event(record).unwrap() == name
                && required_number(record, name, "scenario").unwrap() == 10
                && sequence.is_none_or(|sequence| {
                    required_number(record, name, "sequence").unwrap() == sequence
                })
        })
        .unwrap()
}

fn without_scenario(record: &structured_record) -> structured_record {
    let mut result = record.clone();
    result.remove("scenario");
    result
}

pub(super) fn fixture_with_site(
    rx: bool,
) -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = retained_reply_tests::fixture_with_site(rx);
    let start = records
        .iter()
        .position(|record| {
            event(record).unwrap() == events[8]
                && required_number(record, events[8], "scenario").unwrap() == 9
        })
        .unwrap();
    let mut eleventh = records[start..].to_vec();
    for record in &mut eleventh {
        number(record, "scenario", 10);
    }
    for (field, value) in [
        ("incarnation", 411),
        ("caller_generation", 11),
        ("veil_generation", 11),
    ] {
        number(&mut eleventh[0], field, value);
    }
    let terminal = find(&eleventh, events[9], Some(14));
    let mut operations = Vec::new();
    operation(
        &mut operations,
        10,
        14,
        9,
        [0x1_0020_0000, 0x6000, 3, 0x812, 3, 0x1ff000],
        0x1_0020_0000,
        true,
        None,
    );
    string(
        &mut operations[1],
        "correlation_hex",
        &word_hex(&[19, 0, 35, 36]),
    );
    // Synthetic arbitrary data exercises capture, not a prediction about Linux.
    operation(
        &mut operations,
        10,
        15,
        u64::MAX,
        [111, 112, 113, 114, 115, 116],
        (-38i64) as u64,
        false,
        None,
    );
    if rx {
        for (field, value) in [
            ("syscall_instruction", 0x1_0002_8040),
            ("instruction_pointer", 0x1_0002_8042),
            ("rcx", 0x1_0002_8042),
        ] {
            number(&mut operations[2], field, value);
        }
        for field in ["frame_before_hex", "frame_after_hex"] {
            let mut frame = reply_frame(&operations[3], field).unwrap();
            frame[2] = 0x1_0002_8042;
            frame[17] = 0x1_0002_8042;
            string(&mut operations[3], field, &frame_hex(&frame));
        }
    }
    eleventh.splice(terminal..terminal + 2, operations);
    let hash = linux_loader_entry_artifact::fnv64(&file);
    let mut rebased = file.clone();
    rebased[0x200000..0x206000].copy_from_slice(&file[0x1ff000..0x205000]);
    let ready_hash = linux_loader_entry_artifact::fnv64(&rebased);
    let initialized_hash = linux_loader_entry_artifact::fnv64(&file[0x1ff000..0x205000]);
    assert_ne!(rebased, file, "fixture must expose a missing rebase");
    let length = file.len() as u64;
    for record in &mut eleventh {
        let name = event(record).unwrap().to_string();
        if name == service_event {
            number(record, "active_request_sequence", 15);
            number(record, "acknowledged_sequence", 14);
            string(
                record,
                "report_hex",
                &word_hex(&[
                    u64::from_le_bytes(*b"ANFSPR01"),
                    10,
                    15,
                    14,
                    10,
                    1,
                    3,
                    1,
                    832,
                    0,
                ]),
            );
        } else if name == containment_event {
            number(record, "pending_sequence", 15);
            number(record, "last_committed_sequence", 14);
        } else if name == events[18] {
            number(record, "raw_calls", 15);
            number(record, "caller_returns", 14);
            number(record, "context_queries", 20);
            let calls = required_number(record, &name, "native_calls").unwrap();
            number(record, "native_calls", calls + 14);
        } else if name == execute::event || name == retained_reply::event {
            number(record, "terminal_destination_fnv64", ready_hash);
        }
    }
    let mut write = record(write::event, 10);
    for (field, value) in [
        ("creation_sequence", 11),
        ("execute_sequence", 12),
        ("readonly_sequence", 13),
        ("sequence", 14),
        ("next_sequence", 15),
        ("execute_epoch", 1),
        ("epoch", 2),
        ("caller_root", caller_root),
        ("candidate_root", 0x2000),
        ("base", 0x1_0020_0000),
        ("byte_length", 0x6000),
        ("source_offset", 0x1ff000),
        ("destination_offset", 0x200000),
        ("initialized_bytes", 0x6000),
        ("initialized_source_fnv64", initialized_hash),
        ("initialized_destination_fnv64", initialized_hash),
        ("confirmed_pages", 6),
        ("invalidations", 2),
        ("attempts", 7),
        ("rejections", 6),
        ("completion_rejections", 3),
        ("verified_bytes", length),
        ("ready_immutable_bytes", length),
        ("ready_mutable_bytes", 0),
        ("immutable_bytes", length - 0x6000),
        ("mutable_bytes", 0x6000),
        ("source_fnv64", hash),
        ("destination_fnv64", ready_hash),
        ("terminal_destination_fnv64", ready_hash),
    ] {
        number(&mut write, field, value);
    }
    for (field, sequence) in [
        ("creation_correlation_hex", 11),
        ("execute_correlation_hex", 12),
        ("readonly_correlation_hex", 13),
        ("correlation_hex", 14),
    ] {
        let reply = &eleventh[find(&eleventh, events[10], Some(sequence))];
        write.insert(field.into(), reply["correlation_hex"].clone());
    }
    let reply = &eleventh[find(&eleventh, events[10], Some(14))];
    for field in ["frame_before_hex", "frame_after_hex"] {
        write.insert(field.into(), reply[field].clone());
    }
    string(
        &mut write,
        "addresses_hex",
        &word_hex(&[
            0x1_0000_0000,
            0x1_0002_8000,
            0x1_0020_0000,
            0x1_0020_5000,
            0x1_0020_6000,
        ]),
    );
    let nx = 1 << 63;
    let paths = [
        caller_pdpt,
        0x4207,
        0x5207,
        nx | 0x100205,
        caller_pdpt,
        0x4207,
        0x5207,
        0x128205,
        caller_pdpt,
        0x4207,
        0x6207,
        nx | 0x300207,
        caller_pdpt,
        0x4207,
        0x6207,
        nx | 0x305207,
        caller_pdpt,
        0x4207,
        0x6207,
        nx | 0x306205,
    ];
    for field in ["paths_ready_hex", "paths_terminal_hex"] {
        string(&mut write, field, &word_hex(&paths));
    }
    for field in [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "immutable_bytes_preserved",
        "zero_slack_preserved",
        "source_independent",
        "scratch_cleared",
        "terminal_release",
    ] {
        flag(&mut write, field, true);
    }
    let containment = find(&eleventh, containment_event, None);
    eleventh.insert(containment, write);
    records.extend(eleventh);
    (records, plan, source, file)
}

fn verify(
    text: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
    fault_sites: [u64; 2],
) -> Result<run_evidence, String> {
    verify_lifetimes(text, plan, source, file, fault_sites, 11)
}

fn isolated(
    records: &[structured_record],
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
) -> (
    flow,
    structured_record,
    structured_record,
    structured_record,
) {
    let mut cursor = find(records, events[9], Some(1));
    (
        verify_flow(records, &mut cursor, 10, plan, source, file).unwrap(),
        without_scenario(&records[find(records, write::event, None)]),
        without_scenario(&records[find(records, execute::event, None)]),
        without_scenario(&records[find(records, retained_reply::event, None)]),
    )
}

#[test]
fn requires_eleven_lifetimes_and_accepts_only_an_opaque_fifteenth_boundary() {
    let (old, plan, source, file) = retained_reply_tests::fixture_with_site(false);
    assert!(verify(&transcript(&old), &plan, &source, &file, faults).is_err());
    for rx in [false, true] {
        let (records, plan, source, file) = fixture_with_site(rx);
        assert_eq!(records.len(), 357);
        verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
        for syscall in [0, 9, 60, 257, u64::MAX] {
            let mut changed = records.clone();
            let boundary = find(&changed, events[9], Some(15));
            number(&mut changed[boundary], "number", syscall);
            let terminal = find(&changed, events[16], Some(15));
            for field in ["frame_before_hex", "frame_after_hex"] {
                let mut frame = reply_frame(&changed[terminal], field).unwrap();
                frame[0] = syscall;
                string(&mut changed[terminal], field, &frame_hex(&frame));
            }
            verify(&transcript(&changed), &plan, &source, &file, faults).unwrap();
        }
    }
}

#[test]
fn writable_requires_exact_shape_fresh_epoch_and_complete_evidence() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    write::verify(&original, &execute, &readonly, &flow, &file).unwrap();
    for field in original.keys() {
        let mut changed = original.clone();
        changed.remove(field);
        assert!(
            write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
            "missing {field}"
        );
    }
    for (field, value) in &original {
        let mut changed = original.clone();
        match value {
            json_scalar::number(value) if field != "epoch" => {
                number(&mut changed, field, value.parse::<u64>().unwrap() ^ 1)
            }
            json_scalar::boolean(value) => flag(&mut changed, field, !value),
            _ => continue,
        }
        assert!(
            write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
            "changed {field}"
        );
    }
    for epoch in [0, 1] {
        let mut changed = original.clone();
        number(&mut changed, "epoch", epoch);
        assert!(write::verify(&changed, &execute, &readonly, &flow, &file).is_err());
    }
    let boundary = &flow.boundaries[13];
    for field in [
        "sequence",
        "number",
        "arg0",
        "arg1",
        "arg2",
        "arg3",
        "arg4",
        "arg5",
        "result_bits",
    ] {
        let mut changed = boundary.clone();
        number(
            &mut changed,
            field,
            required_number(boundary, events[9], field).unwrap() ^ 1,
        );
        assert!(write::verify_return(&changed, &file).is_err(), "{field}");
    }
    assert!(write::verify_return(boundary, &file[..0x205fff]).is_err());
}

#[test]
fn writable_rejects_stale_foreign_and_detached_history_even_when_reply_matches() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (mut flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    for correlation in [
        [19, 0, 27, 28],
        [19, 0, 31, 32],
        [19, 0, 32, 33],
        [20, 0, 35, 36],
        [0, 0, 35, 36],
        [19, 1, 35, 36],
        [19, 0, 35, 37],
        [19, 0, u64::MAX, 0],
    ] {
        let mut changed = original.clone();
        for record in [&mut changed, &mut flow.replies[13]] {
            string(record, "correlation_hex", &word_hex(&correlation));
        }
        assert!(write::verify(&changed, &execute, &readonly, &flow, &file).is_err());
    }
    flow.replies[13].insert(
        "correlation_hex".into(),
        original["correlation_hex"].clone(),
    );
    for field in [
        "creation_correlation_hex",
        "execute_correlation_hex",
        "readonly_correlation_hex",
    ] {
        let mut changed = original.clone();
        changed.insert(field.into(), original["correlation_hex"].clone());
        assert!(
            write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
            "{field}"
        );
    }
}

#[test]
fn writable_rejects_every_one_sided_frame_change_and_paired_non_rax_change() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (mut flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    for field in ["frame_before_hex", "frame_after_hex"] {
        let frame = reply_frame(&original, field).unwrap();
        for word in 0..22 {
            let mut changed = original.clone();
            let mut altered = frame;
            altered[word] ^= 1;
            string(&mut changed, field, &frame_hex(&altered));
            assert!(
                write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
                "{field}:{word}"
            );
        }
    }
    for word in 0..22 {
        let mut changed = original.clone();
        let mut after = reply_frame(&original, "frame_after_hex").unwrap();
        after[word] ^= 1;
        for record in [&mut changed, &mut flow.replies[13]] {
            string(record, "frame_after_hex", &frame_hex(&after));
        }
        assert!(
            write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
            "paired {word}"
        );
    }
}

#[test]
fn writable_only_allows_dirty_on_admitted_sampled_rw_leaves() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    let bytes = decode_hex(&original, write::event, "paths_ready_hex", 160).unwrap();
    let paths = bytes
        .chunks_exact(8)
        .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap()))
        .collect::<Vec<_>>();
    for index in 0..20 {
        for field in ["paths_ready_hex", "paths_terminal_hex"] {
            let mut changed = original.clone();
            let mut altered = paths.clone();
            altered[index] |= 1 << 6;
            string(&mut changed, field, &word_hex(&altered));
            let result = write::verify(&changed, &execute, &readonly, &flow, &file);
            if field == "paths_terminal_hex" && matches!(index, 11 | 15) {
                result.unwrap();
            } else {
                assert!(result.is_err(), "Dirty {field}:{index}");
            }
        }
    }
    for (index, mask) in [
        (11, 2),
        (15, 2),
        (11, 1 << 63),
        (15, 4096),
        (19, 2),
        (7, 1 << 63),
        (10, 4096),
    ] {
        for field in ["paths_ready_hex", "paths_terminal_hex"] {
            let mut changed = original.clone();
            let mut altered = paths.clone();
            altered[index] ^= mask;
            string(&mut changed, field, &word_hex(&altered));
            assert!(
                write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
                "{field}:{index}:{mask}"
            );
        }
    }
}

#[test]
fn only_the_republished_pdpt_edge_may_reset_accessed_across_write() {
    let (records, plan, source, file) = fixture_with_site(false);
    for reset_depth in 0..4 {
        let mut changed = records.clone();
        for name in [execute::event, retained_reply::event, write::event] {
            let index = find(&changed, name, None);
            let fields = if name == retained_reply::event {
                vec!["paths_before_hex", "paths_after_hex", "paths_terminal_hex"]
            } else {
                vec!["paths_ready_hex", "paths_terminal_hex"]
            };
            for field in fields {
                let post_write = name == write::event || field == "paths_terminal_hex";
                let byte_length = if name == write::event { 160 } else { 96 };
                let bytes = decode_hex(&changed[index], name, field, byte_length).unwrap();
                let paths = bytes
                    .chunks_exact(8)
                    .enumerate()
                    .map(|(word, bytes)| {
                        let value = u64::from_le_bytes(bytes.try_into().unwrap()) | (1 << 5);
                        if post_write && word % 4 == reset_depth {
                            value & !(1 << 5)
                        } else {
                            value
                        }
                    })
                    .collect::<Vec<_>>();
                string(&mut changed[index], field, &word_hex(&paths));
            }
        }
        let result = verify(&transcript(&changed), &plan, &source, &file, faults);
        if reset_depth == 1 {
            result.unwrap();
        } else {
            assert!(
                result.is_err(),
                "accepted unrelated Accessed reset at depth {reset_depth}"
            );
        }
    }
}

#[test]
fn writable_accepts_unchanged_or_changed_private_hash_but_not_source_corruption() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    for hash in [0, 1, linux_loader_entry_artifact::fnv64(&file), u64::MAX] {
        let mut write = original.clone();
        let mut execute = execute.clone();
        let mut readonly = readonly.clone();
        for record in [&mut write, &mut execute, &mut readonly] {
            number(record, "terminal_destination_fnv64", hash);
        }
        write::verify(&write, &execute, &readonly, &flow, &file).unwrap();
    }
    let mut corrupted = file.clone();
    // Source integrity includes the very bytes whose private destination can
    // legitimately change; mutable destination history never masks the source.
    for index in [0, 0x1ff000, 0x205fff, file.len() - 1] {
        corrupted[index] ^= 1;
        assert!(write::verify(&original, &execute, &readonly, &flow, &corrupted).is_err());
        corrupted[index] ^= 1;
    }
    for field in [
        "source_fnv64",
        "destination_fnv64",
        "immutable_bytes",
        "mutable_bytes",
    ] {
        let mut changed = original.clone();
        number(
            &mut changed,
            field,
            required_number(&original, write::event, field).unwrap() ^ 1,
        );
        assert!(
            write::verify(&changed, &execute, &readonly, &flow, &file).is_err(),
            "{field}"
        );
    }
}

#[test]
fn writable_requires_ordered_evidence_exact_accounting_and_terminal_recovery() {
    let (records, plan, source, file) = fixture_with_site(false);
    let index = find(&records, write::event, None);
    for change in 0..3 {
        let mut changed = records.clone();
        match change {
            0 => {
                changed.remove(index);
            }
            1 => changed.insert(index, records[index].clone()),
            _ => changed.swap(index, index - 1),
        }
        assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    }
    for (name, field, is_bool) in [
        (events[18], "native_calls", false),
        (events[18], "context_queries", false),
        (events[18], "source_cleared", true),
        (events[18], "resources_restored", true),
        (service_event, "acknowledged_sequence", false),
        (service_event, "offset", false),
        (containment_event, "pending_sequence", false),
        (containment_event, "peer_survived", true),
        (write::event, "terminal_release", true),
    ] {
        let mut changed = records.clone();
        let index = find(&changed, name, None);
        if is_bool {
            flag(&mut changed[index], field, false);
        } else {
            let value = required_number(&changed[index], name, field).unwrap();
            number(&mut changed[index], field, value ^ 1);
        }
        assert!(
            verify(&transcript(&changed), &plan, &source, &file, faults).is_err(),
            "{field}"
        );
    }
    let mut changed = records.clone();
    let terminal = find(&changed, events[9], Some(15));
    flag(&mut changed[terminal], "returned_to_caller", true);
    let reason = verify(&transcript(&changed), &plan, &source, &file, faults)
        .err()
        .unwrap();
    assert!(reason.contains("post-mapping observation executed another Linux syscall policy"));
}

#[test]
fn writable_requires_the_shifted_source_bytes_before_publication() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    let pristine_hash = linux_loader_entry_artifact::fnv64(&file);
    let ready_hash = required_number(&original, write::event, "destination_fnv64").unwrap();
    assert_ne!(ready_hash, pristine_hash);
    let mut unrebased = original.clone();
    number(&mut unrebased, "destination_fnv64", pristine_hash);
    assert!(write::verify(&unrebased, &execute, &readonly, &flow, &file).is_err());

    // An overlapping forward copy mistakenly reads already overwritten bytes
    // after the first page. A ready witness must match the immutable source.
    let mut cascading = file.clone();
    for index in 0..0x6000 {
        cascading[0x200000 + index] = cascading[0x1ff000 + index];
    }
    let wrong_hash = linux_loader_entry_artifact::fnv64(&cascading);
    assert_ne!(wrong_hash, ready_hash);
    let mut changed = original.clone();
    number(&mut changed, "destination_fnv64", wrong_hash);
    number(
        &mut changed,
        "initialized_destination_fnv64",
        linux_loader_entry_artifact::fnv64(&cascading[0x200000..0x206000]),
    );
    assert!(write::verify(&changed, &execute, &readonly, &flow, &file).is_err());

    let wrong_span = linux_loader_entry_artifact::fnv64(&file[0x200000..0x206000]);
    assert_ne!(
        wrong_span,
        required_number(&original, write::event, "initialized_source_fnv64").unwrap()
    );
    for field in ["initialized_source_fnv64", "initialized_destination_fnv64"] {
        let mut changed = original.clone();
        number(&mut changed, field, wrong_span);
        assert!(write::verify(&changed, &execute, &readonly, &flow, &file).is_err());
    }
}

#[test]
fn writable_rejects_source_coordinate_leaf_aliases_and_original_offset_policy() {
    let (records, plan, source, file) = fixture_with_site(false);
    let (flow, original, execute, readonly) = isolated(&records, &plan, &source, &file);
    let mut changed = original.clone();
    for field in ["paths_ready_hex", "paths_terminal_hex"] {
        let mut paths = decode_hex(&original, write::event, field, 160)
            .unwrap()
            .chunks_exact(8)
            .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap()))
            .collect::<Vec<_>>();
        for index in [11, 15] {
            paths[index] -= 4096;
        }
        string(&mut changed, field, &word_hex(&paths));
    }
    assert!(write::verify(&changed, &execute, &readonly, &flow, &file).is_err());
    let mut identity_mapping = flow.boundaries[13].clone();
    number(&mut identity_mapping, "arg5", 0x200000);
    assert!(write::verify_return(&identity_mapping, &file).is_err());
}
