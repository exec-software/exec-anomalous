use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 15;
const arguments: [u64; 6] = [tid::address, tls::fs_base, 1610846408, 136, 136, 0];
const report_magic: u64 = u64::from_le_bytes(*b"ANFSPR01");

fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = tls_tests::fixture();
    let start = position(&records, 14, events[8], None);
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", scenario);
    }
    for name in ["incarnation", "caller_generation", "veil_generation"] {
        let previous = required_number(&lane[0], events[8], name).unwrap();
        number(&mut lane[0], name, previous + 1);
    }
    for name in [close::event, owned_rw::event, tls::event] {
        let before = position(&lane, scenario, name, None);
        let mut report = words::<10>(&lane[before], name, "service_before_hex").unwrap();
        report[1] = scenario;
        string(&mut lane[before], "service_before_hex", &word_hex(&report));
    }
    let tls_index = position(&lane, scenario, tls::event, None);
    let fs = &lane[tls_index];
    let previous = words::<4>(fs, tls::event, "correlation_hex").unwrap();
    let current = words::<4>(fs, tls::event, "next_correlation_hex").unwrap();
    let path = words::<4>(fs, tls::event, "path_hex").unwrap();
    let tcb = decode_hex(fs, tls::event, "tcb_hex", 24).unwrap();
    let owner_index = position(&lane, scenario, owned_rw::event, None);
    let owner = &mut lane[owner_index];
    let mut evidence = record(tid::event, scenario);
    let offset = tid::address - owned_rw::base;
    let mut terminal_data = [0; owned_rw::byte_length as usize];
    terminal_data[0x1180..0x1198].copy_from_slice(&tcb);
    terminal_data[offset as usize..offset as usize + 4].copy_from_slice(&1u32.to_le_bytes());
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
        ("sequence", 19),
        ("next_sequence", 20),
        ("tid", 1),
        ("address", tid::address),
        ("fs_base", tls::fs_base),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
        ("word_before", 0),
        ("word_at_commit", 0),
        ("word_at_retirement", 1),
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
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 19, 218]);
    request[3..9].copy_from_slice(&arguments);
    for (field, value) in [
        ("fs_correlation_hex", word_hex(&previous)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 47, 48])),
        ("request_hex", word_hex(&request)),
        ("path_hex", word_hex(&path)),
        ("retirement_path_hex", word_hex(&path)),
        (
            "service_before_hex",
            word_hex(&[report_magic, scenario, 19, 18, 16, 0, 0, 0, u64::MAX, 0]),
        ),
    ] {
        string(&mut evidence, field, &value);
    }
    lane.insert(tls_index + 1, evidence);
    let mut operations = Vec::new();
    operation(&mut operations, scenario, 19, 218, arguments, 1, true, None);
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        20,
        u64::MAX,
        [11, 12, 13, 14, 15, 16],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    let pending = position(&lane, scenario, events[9], Some(19));
    lane.splice(pending..pending + 2, operations);

    let service = position(&lane, scenario, service_event, None);
    number(&mut lane[service], "active_request_sequence", 20);
    number(&mut lane[service], "acknowledged_sequence", 19);
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[report_magic, scenario, 20, 19, 16, 0, 0, 0, u64::MAX, 0]),
    );
    let containment = position(&lane, scenario, containment_event, None);
    number(&mut lane[containment], "pending_sequence", 20);
    number(&mut lane[containment], "last_committed_sequence", 19);
    let passed = position(&lane, scenario, events[18], None);
    let native = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", 20),
        ("caller_returns", 19),
        ("native_calls", native + 9),
        ("context_queries", 29),
    ] {
        number(&mut lane[passed], field, value);
    }
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn tid_reply_preserves_prior_lifetimes_and_leaves_sequence_twenty_opaque() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 622);
    let verify = |rows: &[structured_record]| {
        super::verify(&transcript(rows), &plan, &source, &file, faults)
    };
    verify(&records).unwrap();
    assert!(verify(&records[..position(&records, scenario, events[8], None)]).is_err());
    let pending = position(&records, scenario, events[9], Some(20));
    let terminal = position(&records, scenario, events[16], Some(20));
    let mut frame = reply_frame(&records[terminal], "frame_before_hex").unwrap();
    frame[0] = 218;
    number(&mut records[pending], "number", 218);
    for (index, register) in [6, 5, 3, 9, 7, 8].into_iter().enumerate() {
        let word = u64::MAX - index as u64;
        number(&mut records[pending], &format!("arg{index}"), word);
        frame[register] = word;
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
fn registration_preserves_request_word_and_binds_the_retired_mapping() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let extract = |name| {
        let mut row = records[position(&records, scenario, name, None)].clone();
        row.remove("scenario");
        row
    };
    let evidence = extract(tid::event);
    let anonymous = extract(owned_rw::event);
    let fs = extract(tls::event);
    let verify = |row: &structured_record| tid::verify(row, &fs, &anonymous, &flow);
    verify(&evidence).unwrap();
    for (field, value) in [
        ("address", tid::address + 4),
        ("tid", 2),
        ("physical_address", tid::address),
        ("word_at_commit", 1),
        ("word_at_retirement", u64::from(u32::MAX) + 1),
    ] {
        let mut changed = evidence.clone();
        number(&mut changed, field, value);
        assert!(verify(&changed).is_err(), "{field}");
    }
    for field in [
        "request_memory_preserved",
        "registration_retired",
        "private_mapping_released",
        "supervised_retirement",
    ] {
        let mut changed = evidence.clone();
        flag(&mut changed, field, false);
        assert!(verify(&changed).is_err(), "{field}");
    }
    let mut retirement = words::<4>(&evidence, tid::event, "retirement_path_hex").unwrap();
    retirement[3] ^= 1 << 63;
    for (field, value) in [
        ("retirement_path_hex", word_hex(&retirement)),
        ("next_correlation_hex", word_hex(&[19, 0, 45, 46])),
        ("request_hex", "00".repeat(80)),
    ] {
        let mut changed = evidence.clone();
        string(&mut changed, field, &value);
        assert!(verify(&changed).is_err(), "{field}");
    }
    let mut changed = evidence;
    number(&mut changed, "word_at_retirement", 0);
    verify(&changed).unwrap();
}
