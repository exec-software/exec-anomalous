use super::*;
use execute_tests::word_hex;

pub(super) fn fixture_with_site(
    rx: bool,
) -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = execute_tests::execute_fixture_with_site(rx);
    let start = records
        .iter()
        .position(|record| {
            event(record).unwrap() == events[8]
                && required_number(record, events[8], "scenario").unwrap() == 8
        })
        .unwrap();
    let mut tenth = records[start..].to_vec();
    for record in &mut tenth {
        number(record, "scenario", 9);
    }
    for (field, value) in [
        ("incarnation", 410),
        ("caller_generation", 10),
        ("veil_generation", 10),
    ] {
        number(&mut tenth[0], field, value);
    }
    let terminal = find(&tenth, events[9], Some(13));
    let mut operations = Vec::new();
    operation(
        &mut operations,
        9,
        13,
        9,
        [0x1_001b_1000, 0x4f000, 1, 0x812, 3, 0x1b1000],
        0x1_001b_1000,
        true,
        None,
    );
    string(
        &mut operations[1],
        "correlation_hex",
        &word_hex(&[19, 0, 31, 32]),
    );
    operation(
        &mut operations,
        9,
        14,
        u64::MAX,
        [101, 102, 103, 104, 105, 106],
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
    tenth.splice(terminal..terminal + 2, operations);
    for record in &mut tenth {
        let name = event(record).unwrap().to_string();
        if name == service_event {
            number(record, "active_request_sequence", 14);
            number(record, "acknowledged_sequence", 13);
            string(
                record,
                "report_hex",
                &word_hex(&[
                    u64::from_le_bytes(*b"ANFSPR01"),
                    9,
                    14,
                    13,
                    10,
                    1,
                    3,
                    1,
                    832,
                    0,
                ]),
            );
        } else if name == containment_event {
            number(record, "pending_sequence", 14);
            number(record, "last_committed_sequence", 13);
        } else if name == events[18] {
            number(record, "raw_calls", 14);
            number(record, "caller_returns", 13);
            number(record, "context_queries", 18);
            let calls = required_number(record, &name, "native_calls").unwrap();
            number(record, "native_calls", calls + 9);
        }
    }
    let execute = &tenth[find(&tenth, execute::event, None)];
    let reply = &tenth[find(&tenth, events[10], Some(13))];
    let mut retained = record(retained_reply::event, 9);
    for (field, value) in [
        ("creation_sequence", 11),
        ("execute_sequence", 12),
        ("sequence", 13),
        ("result_bits", 0x1_001b_1000),
        ("completion_rejections", 5),
        ("table_writes", 0),
        ("invalidations", 0),
    ] {
        number(&mut retained, field, value);
    }
    for field in [
        "epoch",
        "caller_root",
        "candidate_root",
        "verified_bytes",
        "source_fnv64",
        "destination_fnv64",
        "addresses_hex",
    ] {
        retained.insert(field.into(), execute[field].clone());
    }
    for field in ["paths_before_hex", "paths_after_hex", "paths_terminal_hex"] {
        retained.insert(field.into(), execute["paths_ready_hex"].clone());
    }
    for field in ["correlation_hex", "frame_before_hex", "frame_after_hex"] {
        retained.insert(field.into(), reply[field].clone());
    }
    for field in [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "permissions_unchanged",
        "scratch_cleared",
        "terminal_release",
    ] {
        flag(&mut retained, field, true);
    }
    let containment = find(&tenth, containment_event, None);
    tenth.insert(containment, retained);
    records.extend(tenth);
    (records, plan, source, file)
}

fn find(records: &[structured_record], name: &str, sequence: Option<u64>) -> usize {
    records
        .iter()
        .position(|record| {
            event(record).unwrap() == name
                && required_number(record, name, "scenario").unwrap() == 9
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

// Preserve the accepted ten-lifetime checkpoint while production also requires
// the eleventh lifetime's actual writable reply.
fn verify(
    transcript: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
    expected_faults: [u64; 2],
) -> Result<run_evidence, String> {
    verify_lifetimes(transcript, plan, source, file, expected_faults, 10)
}

#[test]
fn requires_tenth_lifetime_and_keeps_next_boundary_opaque() {
    let (old, plan, source, file) = execute_tests::execute_fixture();
    assert!(verify(&transcript(&old), &plan, &source, &file, faults).is_err());
    for rx in [false, true] {
        let (records, plan, source, file) = fixture_with_site(rx);
        verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
    }
}

#[test]
fn rejects_missing_duplicate_reordered_or_extended_retained_evidence() {
    let (records, plan, source, file) = fixture_with_site(false);
    verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
    let index = find(&records, retained_reply::event, None);
    let mut changed = records.clone();
    changed.remove(index);
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    changed.insert(index, records[index].clone());
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    changed.swap(index, index - 1);
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    changed.remove(find(&records, execute::event, None));
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    number(&mut changed[index], "confirmed_pages", 78);
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    let mut operation_records = Vec::new();
    operation(
        &mut operation_records,
        9,
        14,
        u64::MAX,
        [101, 102, 103, 104, 105, 106],
        (-38i64) as u64,
        true,
        None,
    );
    let terminal = find(&records, events[9], Some(14));
    changed = records.clone();
    changed.insert(terminal + 1, operation_records[1].clone());
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed[terminal] = operation_records[0].clone();
    let reason = verify(&transcript(&changed), &plan, &source, &file, faults)
        .err()
        .expect("fourteenth Linux reply accepted");
    assert!(reason.contains("post-mapping observation executed another Linux syscall policy"));
}

#[test]
fn retained_record_requires_every_field_and_exact_owner_evidence() {
    let (records, plan, source, file) = fixture_with_site(false);
    let mut cursor = find(&records, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, 9, &plan, &source, &file).unwrap();
    let original = without_scenario(&records[find(&records, retained_reply::event, None)]);
    let execute = without_scenario(&records[find(&records, execute::event, None)]);
    retained_reply::verify(&original, &execute, &flow, &file).unwrap();
    for field in original.keys() {
        let mut changed = original.clone();
        changed.remove(field);
        assert!(
            retained_reply::verify(&changed, &execute, &flow, &file).is_err(),
            "missing {field}"
        );
    }
    for (field, value) in &original {
        let mut changed = original.clone();
        match value {
            json_scalar::number(value) => {
                number(&mut changed, field, value.parse::<u64>().unwrap() ^ 1)
            }
            json_scalar::boolean(value) => flag(&mut changed, field, !value),
            _ => continue,
        }
        assert!(
            retained_reply::verify(&changed, &execute, &flow, &file).is_err(),
            "altered {field}"
        );
    }
    for field in ["frame_before_hex", "frame_after_hex"] {
        let frame = reply_frame(&original, field).unwrap();
        for word in 0..22 {
            let mut changed = original.clone();
            let mut altered = frame;
            altered[word] ^= 1;
            string(&mut changed, field, &frame_hex(&altered));
            assert!(
                retained_reply::verify(&changed, &execute, &flow, &file).is_err(),
                "{field}:{word}"
            );
        }
    }
}

#[test]
fn retained_reply_rejects_matching_stale_foreign_or_forged_correlations_and_frames() {
    let (records, plan, source, file) = fixture_with_site(false);
    let mut cursor = find(&records, events[9], Some(1));
    let mut flow = verify_flow(&records, &mut cursor, 9, &plan, &source, &file).unwrap();
    let original = without_scenario(&records[find(&records, retained_reply::event, None)]);
    let execute = without_scenario(&records[find(&records, execute::event, None)]);
    for correlation in [
        [19, 0, 23, 24],
        [19, 0, 27, 28],
        [19, 0, 28, 29],
        [20, 0, 31, 32],
        [0, 0, 31, 32],
        [19, 1, 31, 32],
        [19, 0, 31, 33],
        [19, 0, u64::MAX, 0],
    ] {
        let mut changed = original.clone();
        string(&mut changed, "correlation_hex", &word_hex(&correlation));
        string(
            &mut flow.replies[12],
            "correlation_hex",
            &word_hex(&correlation),
        );
        assert!(retained_reply::verify(&changed, &execute, &flow, &file).is_err());
    }
    flow.replies[12].insert(
        "correlation_hex".into(),
        original["correlation_hex"].clone(),
    );
    for word in 0..22 {
        let mut changed = original.clone();
        let mut frame = reply_frame(&original, "frame_after_hex").unwrap();
        frame[word] ^= 1;
        for record in [&mut changed, &mut flow.replies[12]] {
            string(record, "frame_after_hex", &frame_hex(&frame));
        }
        assert!(
            retained_reply::verify(&changed, &execute, &flow, &file).is_err(),
            "paired changed after-frame word {word}"
        );
    }
}

#[test]
fn retained_linux_policy_requires_exact_request_and_scalar_without_new_range_receipt() {
    let (records, _, _, file) = fixture_with_site(false);
    let original = &records[find(&records, events[9], Some(13))];
    retained_reply::verify_return(original, &file).unwrap();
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
        let mut changed = original.clone();
        number(
            &mut changed,
            field,
            required_number(original, events[9], field).unwrap() ^ 1,
        );
        assert!(
            retained_reply::verify_return(&changed, &file).is_err(),
            "{field}"
        );
    }
    assert!(retained_reply::verify_return(original, &file[..0x1fffff]).is_err());
}

#[test]
fn retained_permission_witnesses_allow_only_monotonic_accessed_changes() {
    let (records, plan, source, file) = fixture_with_site(false);
    let mut cursor = find(&records, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, 9, &plan, &source, &file).unwrap();
    let original = without_scenario(&records[find(&records, retained_reply::event, None)]);
    let execute = without_scenario(&records[find(&records, execute::event, None)]);
    let mut wrong_addresses = original.clone();
    string(
        &mut wrong_addresses,
        "addresses_hex",
        &word_hex(&[0x1_0002_7000, 0x1_0002_8000, 0x1_001b_2000]),
    );
    assert!(retained_reply::verify(&wrong_addresses, &execute, &flow, &file).is_err());
    let bytes = decode_hex(&original, retained_reply::event, "paths_before_hex", 96).unwrap();
    let paths = bytes
        .chunks_exact(8)
        .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap()))
        .collect::<Vec<_>>();
    for field in ["paths_before_hex", "paths_after_hex", "paths_terminal_hex"] {
        for (word, mask) in [
            (3, 1 << 63),
            (7, 1 << 63),
            (11, 1 << 63),
            (7, 2),
            (7, 1 << 9),
            (7, 4096),
            (4, 4096),
        ] {
            let mut changed = original.clone();
            let mut altered = paths.clone();
            altered[word] ^= mask;
            string(&mut changed, field, &word_hex(&altered));
            assert!(
                retained_reply::verify(&changed, &execute, &flow, &file).is_err(),
                "{field}:{word}:{mask}"
            );
        }
    }
    let accessed = paths.iter().map(|word| word | (1 << 5)).collect::<Vec<_>>();
    let mut changed = original.clone();
    for field in ["paths_after_hex", "paths_terminal_hex"] {
        string(&mut changed, field, &word_hex(&accessed));
    }
    retained_reply::verify(&changed, &execute, &flow, &file).unwrap();
    string(&mut changed, "paths_terminal_hex", &word_hex(&paths));
    assert!(retained_reply::verify(&changed, &execute, &flow, &file).is_err());
}

#[test]
fn retained_success_requires_fresh_reply_correlation_and_unchanged_file_and_cleanup() {
    let (records, plan, source, file) = fixture_with_site(false);
    let reply = find(&records, events[10], Some(13));
    let mut changed = records.clone();
    changed[reply].remove("correlation_hex");
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    for (field, value) in [
        ("copy_sequence", 13),
        ("copy_address", 0x4f000),
        ("copy_bytes", 1),
    ] {
        number(&mut changed[reply], field, value);
    }
    string(&mut changed[reply], "copy_hex", "00");
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    changed = records.clone();
    number(&mut changed[reply], "stage_token", 13);
    assert!(verify(&transcript(&changed), &plan, &source, &file, faults).is_err());
    for (name, field, boolean_value) in [
        (service_event, "offset", false),
        (service_event, "service_last_sequence", false),
        (containment_event, "fault_vector", false),
        (events[18], "resources_restored", true),
        (events[18], "source_cleared", true),
    ] {
        let mut changed = records.clone();
        let index = find(&changed, name, None);
        if boolean_value {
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
}
