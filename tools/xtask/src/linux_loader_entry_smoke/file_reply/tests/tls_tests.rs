use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 14;
const arguments: [u64; 6] = [0x1002, tls::fs_base, 18446744068340835616, 136, 136, 0];
const report_magic: u64 = u64::from_le_bytes(*b"ANFSPR01");

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = owned_rw_tests::fixture();
    let start = position(&records, 13, events[8], None);
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", scenario);
    }
    for name in ["incarnation", "caller_generation", "veil_generation"] {
        let old = required_number(&lane[0], events[8], name).unwrap();
        number(&mut lane[0], name, old + 1);
    }
    for name in [close::event, owned_rw::event] {
        let before = position(&lane, scenario, name, None);
        let mut report = words::<10>(&lane[before], name, "service_before_hex").unwrap();
        report[1] = scenario;
        string(&mut lane[before], "service_before_hex", &word_hex(&report));
    }
    let owner_index = position(&lane, scenario, owned_rw::event, None);
    let anonymous = &mut lane[owner_index];
    let prior = words::<4>(anonymous, owned_rw::event, "correlation_hex").unwrap();
    let current = words::<4>(anonymous, owned_rw::event, "next_correlation_hex").unwrap();
    let mut paths = words::<8>(anonymous, owned_rw::event, "terminal_paths_hex").unwrap();
    paths[3] |= 0x60;
    paths[7] |= 0x60;
    string(anonymous, "terminal_paths_hex", &word_hex(&paths));
    let tcb = [tls::fs_base, tls::fs_base + 256, tls::fs_base];
    let mut terminal_data = [0; owned_rw::byte_length as usize];
    for (field, value) in terminal_data[0x1180..0x1198].chunks_exact_mut(8).zip(tcb) {
        field.copy_from_slice(&value.to_le_bytes());
    }
    number(
        anonymous,
        "terminal_nonzero_bytes",
        terminal_data.iter().filter(|&&byte| byte != 0).count() as u64,
    );
    number(
        anonymous,
        "terminal_fnv64",
        linux_loader_entry_artifact::fnv64(&terminal_data),
    );

    let mut evidence = record(tls::event, scenario);
    for (field, value) in [
        ("sequence", 18),
        ("next_sequence", 19),
        ("result_bits", 0),
        ("fs_before", 0),
        ("fs_after", tls::fs_base),
        ("fs_observed", tls::fs_base),
        ("retired_fs", tls::fs_base),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
        (
            "tcb_physical_address",
            required_number(anonymous, owned_rw::event, "data_base").unwrap() + 0x1180,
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
            required_number(anonymous, owned_rw::event, inherited).unwrap(),
        );
    }
    for field in [
        "committed",
        "rejection_preserved",
        "peer_zero",
        "kernel_zero",
        "tls_cleared",
        "resources_restored",
    ] {
        flag(&mut evidence, field, true);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 18, 158]);
    request[3..9].copy_from_slice(&arguments);
    for (field, value) in [
        ("anonymous_correlation_hex", word_hex(&prior)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 45, 46])),
        ("request_hex", word_hex(&request)),
        (
            "service_before_hex",
            word_hex(&[report_magic, scenario, 18, 17, 16, 0, 0, 0, u64::MAX, 0]),
        ),
        ("path_hex", word_hex(&paths[4..])),
        ("tcb_hex", word_hex(&tcb)),
    ] {
        string(&mut evidence, field, &value);
    }
    lane.insert(owner_index + 1, evidence);

    let mut operations = Vec::new();
    operation(&mut operations, scenario, 18, 158, arguments, 0, true, None);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        19,
        u64::MAX,
        [11, 12, 13, 14, 15, 16],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    let pending = position(&lane, scenario, events[9], Some(18));
    lane.splice(pending..pending + 2, operations);
    let service = position(&lane, scenario, service_event, None);
    number(&mut lane[service], "active_request_sequence", 19);
    number(&mut lane[service], "acknowledged_sequence", 18);
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[report_magic, scenario, 19, 18, 16, 0, 0, 0, u64::MAX, 0]),
    );
    let containment = position(&lane, scenario, containment_event, None);
    number(&mut lane[containment], "pending_sequence", 19);
    number(&mut lane[containment], "last_committed_sequence", 18);
    let passed = position(&lane, scenario, events[18], None);
    let native = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", 19),
        ("caller_returns", 18),
        ("native_calls", native + 9),
        ("context_queries", 27),
    ] {
        number(&mut lane[passed], field, value);
    }
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn sealed_fs_reply_preserves_prior_lifetimes_and_leaves_sequence_nineteen_opaque() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 563);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 15)
    };
    verify(&records).unwrap();
    assert!(verify(&records[..position(&records, scenario, events[8], None)]).is_err());
    let pending = position(&records, scenario, events[9], Some(19));
    let terminal = position(&records, scenario, events[16], Some(19));
    let mut frame = reply_frame(&records[terminal], "frame_before_hex").unwrap();
    frame[0] = 158;
    number(&mut records[pending], "number", 158);
    for (index, register) in [6, 5, 3, 9, 7, 8].into_iter().enumerate() {
        let value = u64::MAX - index as u64;
        number(&mut records[pending], &format!("arg{index}"), value);
        frame[register] = value;
    }
    for field in ["frame_before_hex", "frame_after_hex"] {
        string(&mut records[terminal], field, &frame_hex(&frame));
    }
    verify(&records).unwrap();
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
fn fs_evidence_binds_the_actual_tcb_mapping_seals_and_cleared_owner() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let extract = |name| {
        let mut record = records[position(&records, scenario, name, None)].clone();
        record.remove("scenario");
        record
    };
    let evidence = extract(tls::event);
    let anonymous = extract(owned_rw::event);
    let verify = |row: &structured_record| tls::verify(row, &anonymous, &flow, scenario);
    verify(&evidence).unwrap();
    for (field, value) in [
        ("fs_before", tls::fs_base),
        ("retired_fs", 0),
        ("tcb_physical_address", tls::fs_base),
        ("anonymous_candidate_root", 0x1000),
        ("completion_rejections", 1),
    ] {
        let mut changed = evidence.clone();
        number(&mut changed, field, value);
        assert!(verify(&changed).is_err(), "{field}");
    }
    for field in [
        "peer_zero",
        "kernel_zero",
        "tls_cleared",
        "resources_restored",
    ] {
        let mut changed = evidence.clone();
        flag(&mut changed, field, false);
        assert!(verify(&changed).is_err(), "{field}");
    }
    let mut path = words::<4>(&evidence, tls::event, "path_hex").unwrap();
    path[3] ^= 1 << 63;
    let next = required_string(&evidence, tls::event, "correlation_hex").unwrap();
    for (field, value) in [
        ("path_hex", word_hex(&path)),
        ("tcb_hex", word_hex(&[tls::fs_base, 0, 0])),
        ("request_hex", "00".repeat(80)),
        ("next_correlation_hex", next.to_string()),
    ] {
        let mut changed = evidence.clone();
        string(&mut changed, field, &value);
        assert!(verify(&changed).is_err(), "{field}");
    }
}
