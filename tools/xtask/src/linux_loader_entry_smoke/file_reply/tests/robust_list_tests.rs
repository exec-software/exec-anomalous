use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 16;
const arguments: [u64; 6] = [0x1_4000_1460, 24, 1610846408, 136, 136, 0];
const report_magic: u64 = u64::from_le_bytes(*b"ANFSPR01");

fn extract(records: &[structured_record], name: &str) -> structured_record {
    let mut row = records[position(records, scenario, name, None)].clone();
    row.remove("scenario");
    row
}

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = tid_tests::fixture();
    let start = position(&records, 15, events[8], None);
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", scenario);
    }
    for name in ["incarnation", "caller_generation", "veil_generation"] {
        let previous = required_number(&lane[0], events[8], name).unwrap();
        number(&mut lane[0], name, previous + 1);
    }
    for name in [close::event, owned_rw::event, tls::event, tid::event] {
        let at = position(&lane, scenario, name, None);
        let mut report = words::<10>(&lane[at], name, "service_before_hex").unwrap();
        report[1] = scenario;
        string(&mut lane[at], "service_before_hex", &word_hex(&report));
    }
    let tid_index = position(&lane, scenario, tid::event, None);
    let tid = &lane[tid_index];
    let previous = words::<4>(tid, tid::event, "correlation_hex").unwrap();
    let current = words::<4>(tid, tid::event, "next_correlation_hex").unwrap();
    let path = words::<4>(tid, tid::event, "path_hex").unwrap();
    let fs = &lane[position(&lane, scenario, tls::event, None)];
    let tcb = decode_hex(fs, tls::event, "tcb_hex", 24).unwrap();
    let owner_index = position(&lane, scenario, owned_rw::event, None);
    let owner = &mut lane[owner_index];
    let mut evidence = record(robust_list::event, scenario);
    let head = [arguments[0], (-32i64) as u64, 0];
    let offset = arguments[0] - owned_rw::base;
    let mut terminal_data = [0; owned_rw::byte_length as usize];
    terminal_data[0x1180..0x1198].copy_from_slice(&tcb);
    terminal_data[0x1450..0x1454].copy_from_slice(&1u32.to_le_bytes());
    for (chunk, word) in terminal_data[0x1460..0x1478].chunks_exact_mut(8).zip(head) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    number(
        owner,
        "terminal_nonzero_bytes",
        terminal_data.iter().filter(|&&byte| byte != 0).count() as u64,
    );
    number(
        owner,
        "terminal_fnv64",
        linux_loader_entry_artifact::fnv64(&terminal_data),
    );
    for (field, value) in [
        ("sequence", 20),
        ("next_sequence", 21),
        ("result_bits", 0),
        ("address", arguments[0]),
        ("length", 24),
        ("fs_base", tls::fs_base),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
        (
            "physical_address",
            required_number(owner, owned_rw::event, "data_base").unwrap() + offset,
        ),
    ] {
        number(&mut evidence, field, value);
    }
    for (field, inherited) in [
        ("anonymous_base", "base"),
        ("anonymous_candidate_root", "candidate_root"),
        ("caller_root", "caller_root"),
    ] {
        number(
            &mut evidence,
            field,
            required_number(owner, owned_rw::event, inherited).unwrap(),
        );
    }
    for field in [
        "committed",
        "request_memory_preserved",
        "rejection_preserved",
        "registration_retired",
        "private_mapping_released",
        "supervised_retirement",
    ] {
        flag(&mut evidence, field, true);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 20, 273]);
    request[3..9].copy_from_slice(&arguments);
    for (field, value) in [
        ("tid_correlation_hex", word_hex(&previous)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 49, 50])),
        ("request_hex", word_hex(&request)),
        ("head_before_hex", word_hex(&head)),
        ("head_at_commit_hex", word_hex(&head)),
        ("head_at_retirement_hex", word_hex(&head)),
        ("path_hex", word_hex(&path)),
        ("retirement_path_hex", word_hex(&path)),
        (
            "service_before_hex",
            word_hex(&[report_magic, scenario, 20, 19, 16, 0, 0, 0, u64::MAX, 0]),
        ),
    ] {
        string(&mut evidence, field, &value);
    }
    lane.insert(tid_index + 1, evidence);

    let mut operations = Vec::new();
    operation(&mut operations, scenario, 20, 273, arguments, 0, true, None);
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        21,
        334,
        [5368715936, 32, 0, 1392848979, 0, 1610835008],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    let pending = position(&lane, scenario, events[9], Some(20));
    lane.splice(pending..pending + 2, operations);
    let service = position(&lane, scenario, service_event, None);
    number(&mut lane[service], "active_request_sequence", 21);
    number(&mut lane[service], "acknowledged_sequence", 20);
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[report_magic, scenario, 21, 20, 16, 0, 0, 0, u64::MAX, 0]),
    );
    let containment = position(&lane, scenario, containment_event, None);
    number(&mut lane[containment], "pending_sequence", 21);
    number(&mut lane[containment], "last_committed_sequence", 20);
    let passed = position(&lane, scenario, events[18], None);
    let native = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", 21),
        ("caller_returns", 20),
        ("native_calls", native + 9),
        ("context_queries", 31),
    ] {
        number(&mut lane[passed], field, value);
    }
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn robust_list_reply_requires_the_full_lifetime_and_pending_successor() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 684);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 17)
    };
    verify(&records).unwrap();
    assert!(verify(&records[..position(&records, scenario, events[8], None)]).is_err());
    let pending = position(&records, scenario, events[9], Some(21));
    number(&mut records[pending], "fs_base", 0);
    assert!(verify(&records).err().unwrap().contains("field `fs_base`"));
    number(&mut records[pending], "fs_base", tls::fs_base);
    flag(&mut records[pending], "returned_to_caller", true);
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );
}

#[test]
fn robust_list_binds_the_actual_head_owner_seals_and_retirement() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let evidence = extract(&records, robust_list::event);
    let owner = extract(&records, owned_rw::event);
    let tid = extract(&records, tid::event);
    let verify = |row: &structured_record| robust_list::verify(row, &tid, &owner, &flow, scenario);
    verify(&evidence).unwrap();
    for (field, value) in [
        ("address", arguments[0] + 8),
        ("length", 16),
        ("physical_address", arguments[0]),
        ("anonymous_candidate_root", 0x1000),
        ("caller_root", 0x2000),
        ("result_bits", 1),
        ("stage_rejections", 1),
        ("completion_rejections", 0),
    ] {
        let mut changed = evidence.clone();
        number(&mut changed, field, value);
        assert!(verify(&changed).is_err(), "{field}");
    }
    for field in [
        "committed",
        "request_memory_preserved",
        "rejection_preserved",
        "registration_retired",
        "private_mapping_released",
        "supervised_retirement",
    ] {
        let mut changed = evidence.clone();
        flag(&mut changed, field, false);
        assert!(verify(&changed).is_err(), "{field}");
    }
    for index in 0..3 {
        let mut changed = evidence.clone();
        let mut head = words::<3>(&changed, robust_list::event, "head_before_hex").unwrap();
        head[index] ^= 8;
        for name in [
            "head_before_hex",
            "head_at_commit_hex",
            "head_at_retirement_hex",
        ] {
            string(&mut changed, name, &word_hex(&head));
        }
        assert!(verify(&changed).is_err(), "head word {index}");
    }
    let mut path = words::<4>(&evidence, robust_list::event, "retirement_path_hex").unwrap();
    path[3] ^= 1 << 63;
    for (field, value) in [
        ("path_hex", word_hex(&path)),
        ("retirement_path_hex", word_hex(&path)),
        ("next_correlation_hex", word_hex(&[19, 0, 47, 48])),
        ("tid_correlation_hex", word_hex(&[19, 0, 47, 48])),
        ("correlation_hex", word_hex(&[19, 0, 49, 50])),
        ("request_hex", "00".repeat(80)),
        ("service_before_hex", "00".repeat(80)),
        ("head_before_hex", "00".repeat(24)),
        ("head_at_commit_hex", "00".repeat(24)),
        ("head_at_retirement_hex", "00".repeat(23)),
    ] {
        let mut changed = evidence.clone();
        string(&mut changed, field, &value);
        assert!(verify(&changed).is_err(), "{field}");
    }
}

#[test]
fn robust_list_rejects_matching_but_wrong_requests() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let mut flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let mut evidence = extract(&records, robust_list::event);
    let owner = extract(&records, owned_rw::event);
    let tid = extract(&records, tid::event);
    for (field, value) in [
        ("number", (1 << 32) | 273),
        ("arg0", arguments[0] + 8),
        ("arg1", (1 << 32) | 24),
    ] {
        let original = flow.boundaries[19].clone();
        number(&mut flow.boundaries[19], field, value);
        let request = boundary_invocation(&flow.boundaries[19]).unwrap();
        string(&mut evidence, "request_hex", &hex(&request.encode()));
        let error = robust_list::verify(&evidence, &tid, &owner, &flow, scenario).unwrap_err();
        assert!(error.contains("set_robust_list"), "{field}: {error}");
        flow.boundaries[19] = original;
    }
    let evidence = extract(&records, robust_list::event);
    for field in ["number", "arg0", "arg1", "arg2", "arg3", "arg4", "arg5"] {
        let original = required_number(&flow.boundaries[20], events[9], field).unwrap();
        number(&mut flow.boundaries[20], field, original ^ 1);
        let error = robust_list::verify(&evidence, &tid, &owner, &flow, scenario).unwrap_err();
        assert!(error.contains("rseq invocation"), "{field}: {error}");
        number(&mut flow.boundaries[20], field, original);
    }
}
