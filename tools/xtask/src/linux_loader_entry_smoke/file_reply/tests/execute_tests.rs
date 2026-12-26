use super::*;

pub(super) fn word_hex(words: &[u64]) -> String {
    hex(&words
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect::<Vec<_>>())
}

pub(super) fn execute_fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    execute_fixture_with_site(false)
}

pub(super) fn execute_fixture_with_site(
    rx: bool,
) -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source) = fixture(832, false, true);
    let mut file = (0..2_129_424)
        .map(|index| test_file_source[index % test_file_source.len()])
        .collect::<Vec<_>>();
    // The later stack, entropy, clock and exit calls originate in libc.
    file[0xa9e87..0xa9e89].copy_from_slice(&[0x0f, 0x05]);
    file[0xeca7d..0xeca7f].copy_from_slice(&[0x0f, 0x05]);
    file[0xee31b..0xee31d].copy_from_slice(&[0x0f, 0x05]);
    file[0x1169c2..0x1169c4].copy_from_slice(&[0x0f, 0x05]);
    file[0x11b7fc..0x11b7fe].copy_from_slice(&[0x0f, 0x05]);
    file[0x11bd2f..0x11bd31].copy_from_slice(&[0x0f, 0x05]);
    file[0x117659..0x11765b].copy_from_slice(&[0x0f, 0x05]);
    file[0x11c842..0x11c844].copy_from_slice(&[0x0f, 0x05]);
    file[0x11c8d9..0x11c8db].copy_from_slice(&[0x0f, 0x05]);
    file[0x11d492..0x11d494].copy_from_slice(&[0x0f, 0x05]);
    file[0x11da49..0x11da4b].copy_from_slice(&[0x0f, 0x05]);
    file[0x1255ea..0x1255ec].copy_from_slice(&[0x0f, 0x05]);
    if rx {
        file[0x28040..0x28042].copy_from_slice(&[0x0f, 0x05]);
    }
    let hash = linux_loader_entry_artifact::fnv64(&file);
    let length = file.len() as u64;
    let pages = length.div_ceil(4096);
    let chunks = 1 + (length - 17).div_ceil(4096);
    for value in &mut records[8..] {
        let name = event(value).unwrap().to_string();
        let scenario = required_number(value, &name, "scenario").unwrap();
        match name.as_str() {
            name if name == events[8] => {
                for (key, number_value) in [
                    ("file_source_bytes", length),
                    ("file_source_pages", pages),
                    ("file_source_fnv64", hash),
                ] {
                    number(value, key, number_value);
                }
            }
            name if name == events[17] => {
                for key in ["source_fnv64", "delivered_fnv64", "guest_fnv64"] {
                    number(value, key, hash);
                }
                for key in ["source_bytes", "delivered_bytes", "guest_bytes"] {
                    number(value, key, length);
                }
                for (key, number_value) in [
                    ("source_pages", pages),
                    ("attempts", chunks + 10),
                    ("successes", chunks),
                    ("guest_chunks", chunks),
                ] {
                    number(value, key, number_value);
                }
            }
            delivery_event => {
                if required_number(value, &name, "sequence").unwrap() == 9 {
                    let bytes = hex(&metadata_fixture(file.len()));
                    string(value, "stage_bytes_hex", &bytes);
                    if boolean(value, &name, "committed").unwrap() {
                        string(value, "after_hex", &bytes);
                    }
                }
            }
            mapping_event | mapping_lifetime_event if matches!(scenario, 0 | 7) => {
                for (key, number_value) in [
                    ("source_bytes", length),
                    ("source_fnv64", hash),
                    ("destination_fnv64", hash),
                    ("zero_bytes", pages * 4096 - length),
                    ("populated_pages", pages),
                    ("absent_pages", library_mmap_pages - pages),
                    ("table_frames", 3 + pages.div_ceil(512)),
                ] {
                    number(value, key, number_value);
                }
            }
            name if name == events[18] => {
                let calls = required_number(value, name, "native_calls").unwrap();
                number(value, "native_calls", calls + chunks - 3);
            }
            _ => {}
        }
    }
    let first = records
        .iter()
        .position(|value| event(value).unwrap() == events[8])
        .unwrap();
    let end = records
        .iter()
        .position(|value| {
            event(value).unwrap() == events[8]
                && required_number(value, events[8], "scenario").unwrap() == 1
        })
        .unwrap();
    let mut ninth = records[first..end].to_vec();
    for value in &mut ninth {
        number(value, "scenario", 8);
    }
    for (key, number_value) in [
        ("incarnation", 409),
        ("caller_generation", 9),
        ("veil_generation", 9),
    ] {
        number(&mut ninth[0], key, number_value);
    }
    let terminal = ninth
        .iter()
        .position(|value| {
            event(value).unwrap() == events[9]
                && required_number(value, events[9], "sequence").unwrap() == 12
        })
        .unwrap();
    let mut operations = Vec::new();
    operation(
        &mut operations,
        8,
        12,
        9,
        [0x1_0002_8000, 0x189000, 5, 0x812, 3, 0x28000],
        0x1_0002_8000,
        true,
        None,
    );
    operation(
        &mut operations,
        8,
        13,
        u64::MAX,
        [91, 92, 93, 94, 95, 96],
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
    ninth.splice(terminal..terminal + 2, operations);
    for value in &mut ninth {
        let name = event(value).unwrap().to_string();
        if name == events[10] {
            match required_number(value, &name, "sequence").unwrap() {
                11 => string(value, "correlation_hex", &word_hex(&[19, 0, 23, 24])),
                12 => string(value, "correlation_hex", &word_hex(&[19, 0, 27, 28])),
                _ => {}
            }
        } else if name == service_event {
            number(value, "active_request_sequence", 13);
            number(value, "acknowledged_sequence", 12);
            string(
                value,
                "report_hex",
                &word_hex(&[
                    u64::from_le_bytes(*b"ANFSPR01"),
                    8,
                    13,
                    12,
                    10,
                    1,
                    3,
                    1,
                    832,
                    0,
                ]),
            );
        } else if name == containment_event {
            number(value, "pending_sequence", 13);
            number(value, "last_committed_sequence", 12);
        } else if name == events[18] {
            number(value, "raw_calls", 13);
            number(value, "caller_returns", 12);
            number(value, "context_queries", 16);
            let calls = required_number(value, &name, "native_calls").unwrap();
            number(value, "native_calls", calls + 11);
        }
    }
    let mut execute = record(execute::event, 8);
    for (key, number_value) in [
        ("creation_sequence", 11),
        ("sequence", 12),
        ("epoch", 1),
        ("caller_root", caller_root),
        ("candidate_root", 0x2000),
        ("base", 0x1_0002_8000),
        ("byte_length", 0x189000),
        ("source_offset", 0x28000),
        ("confirmed_pages", 393),
        ("invalidations", 2),
        ("verified_bytes", length),
        ("source_fnv64", hash),
        ("destination_fnv64", hash),
        ("attempts", 7),
        ("rejections", 6),
        ("resume_rejections", 1),
    ] {
        number(&mut execute, key, number_value);
    }
    for key in [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "scratch_cleared",
        "terminal_release",
    ] {
        flag(&mut execute, key, true);
    }
    for (sequence, event_field, reply_field) in [
        (11, "creation_frame_hex", "frame_before_hex"),
        (12, "frame_before_hex", "frame_before_hex"),
        (12, "frame_after_hex", "frame_after_hex"),
    ] {
        let reply = ninth
            .iter()
            .find(|value| {
                event(value).unwrap() == events[10]
                    && required_number(value, events[10], "sequence").unwrap() == sequence
            })
            .unwrap();
        string(
            &mut execute,
            event_field,
            required_string(reply, events[10], reply_field).unwrap(),
        );
    }
    string(
        &mut execute,
        "creation_correlation_hex",
        &word_hex(&[19, 0, 23, 24]),
    );
    string(&mut execute, "correlation_hex", &word_hex(&[19, 0, 27, 28]));
    string(
        &mut execute,
        "addresses_hex",
        &word_hex(&[0x1_0002_7000, 0x1_0002_8000, 0x1_001b_1000]),
    );
    let paths = [
        caller_pdpt,
        0x4207,
        0x5207,
        (1 << 63) | 0x127205,
        caller_pdpt,
        0x4207,
        0x5207,
        0x128205,
        caller_pdpt,
        0x4207,
        0x5207,
        (1 << 63) | 0x2b1205,
    ];
    string(&mut execute, "paths_ready_hex", &word_hex(&paths));
    string(&mut execute, "paths_terminal_hex", &word_hex(&paths));
    let containment = ninth
        .iter()
        .position(|value| event(value).unwrap() == containment_event)
        .unwrap();
    ninth.insert(containment, execute);
    records.extend(ninth);
    (records, plan, source, file)
}

fn find(records: &[structured_record], name: &str, sequence: Option<u64>) -> usize {
    records
        .iter()
        .position(|value| {
            event(value).unwrap() == name
                && required_number(value, name, "scenario").unwrap() == 8
                && sequence.is_none_or(|sequence| {
                    required_number(value, name, "sequence").unwrap() == sequence
                })
        })
        .unwrap()
}

// Keep the accepted nine-lifetime checkpoint independently exercised while the
// production oracle now requires the tenth retained-reply lifetime as well.
fn verify(
    transcript: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
    expected_faults: [u64; 2],
) -> Result<run_evidence, String> {
    verify_lifetimes(transcript, plan, source, file, expected_faults, 9)
}

#[test]
fn requires_ninth_lifetime_and_accepts_an_opaque_interpreter_boundary() {
    let (old, plan, source) = fixture(832, false, true);
    assert!(verify(&transcript(&old), &plan, &source, test_file_source, faults).is_err());
    let (records, plan, source, file) = execute_fixture();
    verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
    let (records, plan, source, file) = execute_fixture_with_site(true);
    verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
}

#[test]
fn rejects_missing_duplicate_reordered_execute_evidence_and_a_thirteenth_reply() {
    let (records, plan, source, file) = execute_fixture();
    verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
    let execute = find(&records, execute::event, None);
    let terminal = find(&records, events[9], Some(13));
    let mut missing = records.clone();
    missing.remove(execute);
    assert!(verify(&transcript(&missing), &plan, &source, &file, faults).is_err());
    let mut duplicate = records.clone();
    duplicate.insert(execute, records[execute].clone());
    assert!(verify(&transcript(&duplicate), &plan, &source, &file, faults).is_err());
    let mut reordered = records.clone();
    reordered.swap(execute, execute - 1);
    assert!(verify(&transcript(&reordered), &plan, &source, &file, faults).is_err());
    let mut operation_records = Vec::new();
    operation(
        &mut operation_records,
        8,
        13,
        u64::MAX,
        [91, 92, 93, 94, 95, 96],
        (-38i64) as u64,
        true,
        None,
    );
    let mut replied = records;
    replied.insert(terminal + 1, operation_records[1].clone());
    assert!(verify(&transcript(&replied), &plan, &source, &file, faults).is_err());
    replied[terminal] = operation_records[0].clone();
    let reason = verify(&transcript(&replied), &plan, &source, &file, faults)
        .err()
        .expect("thirteenth Linux reply accepted");
    assert!(
        reason.contains("post-mapping observation executed another Linux syscall policy"),
        "{reason}"
    );
}

#[test]
fn rejects_missing_execute_and_reply_correlation_fields() {
    let (records, plan, source, file) = execute_fixture();
    verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
    let execute = find(&records, execute::event, None);
    for field in records[execute].keys() {
        let mut changed = records.clone();
        changed[execute].remove(field);
        assert!(
            verify(&transcript(&changed), &plan, &source, &file, faults).is_err(),
            "execute:{field}"
        );
    }
    for sequence in [11, 12] {
        let reply = find(&records, events[10], Some(sequence));
        let mut changed = records.clone();
        changed[reply].remove("correlation_hex");
        assert!(
            verify(&transcript(&changed), &plan, &source, &file, faults).is_err(),
            "reply:{sequence}:correlation_hex"
        );
    }
}

#[test]
fn rejects_execute_identity_geometry_frame_and_cleanup_mutations() {
    let (records, plan, source, file) = execute_fixture();
    let index = find(&records, execute::event, None);
    let flow_start = find(&records, events[9], Some(1));
    let mut cursor = flow_start;
    let flow = verify_flow(&records, &mut cursor, 8, &plan, &source, &file).unwrap();
    let mut original = records[index].clone();
    original.remove("scenario");
    execute::verify(&original, &flow, &file).unwrap();
    for field in [
        "sequence",
        "creation_sequence",
        "base",
        "byte_length",
        "source_offset",
        "confirmed_pages",
        "invalidations",
        "verified_bytes",
        "source_fnv64",
        "destination_fnv64",
        "attempts",
        "rejections",
        "resume_rejections",
    ] {
        let mut changed = original.clone();
        let value = required_number(&changed, execute::event, field).unwrap();
        number(&mut changed, field, value ^ 1);
        assert!(execute::verify(&changed, &flow, &file).is_err(), "{field}");
    }
    for field in [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "scratch_cleared",
        "terminal_release",
    ] {
        let mut changed = original.clone();
        flag(&mut changed, field, false);
        assert!(execute::verify(&changed, &flow, &file).is_err(), "{field}");
    }
    for field in ["creation_frame_hex", "frame_before_hex", "frame_after_hex"] {
        let frame = reply_frame(&original, field).unwrap();
        for index in 0..22 {
            let mut changed = original.clone();
            let mut changed_frame = frame;
            changed_frame[index] ^= 1;
            string(&mut changed, field, &frame_hex(&changed_frame));
            assert!(
                execute::verify(&changed, &flow, &file).is_err(),
                "{field}:{index}"
            );
        }
    }
    for field in ["creation_correlation_hex", "correlation_hex"] {
        for correlation in [
            [19, 0, 23, 24],
            [0, 0, 27, 28],
            [20, 0, 27, 28],
            [19, 1, 27, 28],
            [19, 0, 27, 29],
        ] {
            if required_string(&original, execute::event, field).unwrap() == word_hex(&correlation)
            {
                continue;
            }
            let mut changed = original.clone();
            string(&mut changed, field, &word_hex(&correlation));
            assert!(
                execute::verify(&changed, &flow, &file).is_err(),
                "{field}:{correlation:?}"
            );
        }
    }
    for field in ["paths_ready_hex", "paths_terminal_hex"] {
        let bytes = decode_hex(&original, execute::event, field, 96).unwrap();
        let path = bytes
            .chunks_exact(8)
            .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap()))
            .collect::<Vec<_>>();
        for (word, mask) in [
            (3, 1 << 63),
            (7, 1 << 63),
            (11, 1 << 63),
            (7, 2),
            (7, 1 << 9),
            (7, 4096),
        ] {
            let mut changed = original.clone();
            let mut corrupt = path.clone();
            corrupt[word] ^= mask;
            string(&mut changed, field, &word_hex(&corrupt));
            assert!(
                execute::verify(&changed, &flow, &file).is_err(),
                "{field}:{word}:{mask}"
            );
        }
    }
}

#[test]
fn rx_boundary_requires_exact_pinned_instruction_bytes_and_committed_extent() {
    let (records, plan, source, mut file) = execute_fixture();
    let mut boundary = records[find(&records, events[9], Some(13))].clone();
    let site = 0x1_0002_8040;
    for (field, value) in [
        ("syscall_instruction", site),
        ("instruction_pointer", site + 2),
        ("rcx", site + 2),
    ] {
        number(&mut boundary, field, value);
    }
    file[0x28040..0x28042].copy_from_slice(&[0x0f, 0x05]);
    execute::verify_boundary(&boundary, &plan, &source, &file).unwrap();
    file[0x28040] = 0x90;
    assert!(execute::verify_boundary(&boundary, &plan, &source, &file).is_err());
    for site in [0x1_0002_7ffe, 0x1_001b_fffe, 0x1_001c_0000, 0x1_0020_0000] {
        for (field, value) in [
            ("syscall_instruction", site),
            ("instruction_pointer", site + 2),
            ("rcx", site + 2),
        ] {
            number(&mut boundary, field, value);
        }
        assert!(execute::verify_boundary(&boundary, &plan, &source, &file).is_err());
    }
}

#[test]
fn rejects_matching_but_reused_or_foreign_reply_correlations() {
    let (records, plan, source, file) = execute_fixture();
    let mut cursor = find(&records, events[9], Some(1));
    let mut flow = verify_flow(&records, &mut cursor, 8, &plan, &source, &file).unwrap();
    let mut original = records[find(&records, execute::event, None)].clone();
    original.remove("scenario");
    for correlation in [
        [19, 0, 23, 24],
        [19, 0, 24, 25],
        [20, 0, 27, 28],
        [19, 1, 27, 28],
        [19, 0, 27, 29],
        [19, 0, u64::MAX, 0],
    ] {
        let mut changed = original.clone();
        string(&mut changed, "correlation_hex", &word_hex(&correlation));
        string(
            &mut flow.replies[11],
            "correlation_hex",
            &word_hex(&correlation),
        );
        assert!(
            execute::verify(&changed, &flow, &file).is_err(),
            "{correlation:?}"
        );
    }
}

#[test]
fn execute_cleanup_and_faults_cannot_be_substituted_for_success() {
    let (records, plan, source, file) = execute_fixture();
    for (name, field, is_flag) in [
        (events[18], "resources_restored", true),
        (events[18], "source_cleared", true),
        (containment_event, "fault_vector", false),
    ] {
        let mut changed = records.clone();
        let index = find(&changed, name, None);
        if is_flag {
            flag(&mut changed[index], field, false);
        } else {
            number(&mut changed[index], field, 14);
        }
        assert!(
            verify(&transcript(&changed), &plan, &source, &file, faults).is_err(),
            "{field}"
        );
    }
}
