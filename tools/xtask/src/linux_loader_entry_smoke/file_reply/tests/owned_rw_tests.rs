use super::*;
use execute_tests::word_hex;
use zero::words;

const scenario: u64 = 13;
const arguments: [u64; 6] = [0, 8192, 3, 0x22, 0xffff_ffff, 0];
const report_magic: u64 = u64::from_le_bytes(*b"ANFSPR01");
const table: u64 = 0x700_000;
const data: u64 = 0x710_000;
const flags: u64 = 0x207;
const nx: u64 = 1 << 63;

pub(super) fn position(
    records: &[structured_record],
    lane: u64,
    name: &str,
    seq: Option<u64>,
) -> usize {
    records
        .iter()
        .position(|record| {
            event(record).unwrap() == name
                && required_number(record, name, "scenario").unwrap() == lane
                && seq.is_none_or(|seq| required_number(record, name, "sequence").unwrap() == seq)
        })
        .unwrap()
}

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = close_tests::fixture();
    let start = position(&records, 12, events[8], None);
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", scenario);
    }
    for (key, value) in [
        ("incarnation", 414),
        ("caller_generation", 14),
        ("veil_generation", 14),
    ] {
        number(&mut lane[0], key, value);
    }
    let close_index = position(&lane, scenario, close::event, None);
    let close = &mut lane[close_index];
    let mut close_report = words::<10>(close, close::event, "service_before_hex").unwrap();
    close_report[1] = scenario;
    string(close, "service_before_hex", &word_hex(&close_report));
    let current = words::<4>(close, close::event, "next_correlation_hex").unwrap();
    let previous = words::<4>(close, close::event, "correlation_hex").unwrap();
    let mut operations = Vec::new();
    operation(
        &mut operations,
        scenario,
        17,
        9,
        arguments,
        owned_rw::base,
        true,
        None,
    );
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        18,
        u64::MAX,
        [301, 302, 303, 304, 305, 306],
        (-38i64) as u64,
        false,
        None,
    );
    let pending = position(&lane, scenario, events[9], Some(17));
    lane.splice(pending..pending + 2, operations);
    let service = position(&lane, scenario, service_event, None);
    number(&mut lane[service], "active_request_sequence", 18);
    number(&mut lane[service], "acknowledged_sequence", 17);
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[report_magic, scenario, 18, 17, 16, 0, 0, 0, u64::MAX, 0]),
    );
    let containment = position(&lane, scenario, containment_event, None);
    number(&mut lane[containment], "pending_sequence", 18);
    number(&mut lane[containment], "last_committed_sequence", 17);
    let passed = position(&lane, scenario, events[18], None);
    let native = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", 18),
        ("caller_returns", 17),
        ("native_calls", native + 8),
        ("context_queries", 25),
    ] {
        number(&mut lane[passed], field, value);
    }
    let old_zero = &lane[position(&lane, scenario, zero::event, None)];
    let old_paths = words::<24>(old_zero, zero::event, "paths_terminal_hex").unwrap();
    let installed = (table + 8192) | flags;
    let lower_table = (table + 12288) | flags;
    let new_paths = [
        old_paths[0],
        installed,
        lower_table,
        data | nx | flags,
        old_paths[0],
        installed,
        lower_table,
        (data + 4096) | nx | flags,
    ];
    let initial_hash = linux_loader_entry_artifact::fnv64(&[0; 8192]);
    let mut evidence = record(owned_rw::event, scenario);
    for (field, value) in [
        ("sequence", 17),
        ("next_sequence", 18),
        ("result_bits", owned_rw::base),
        ("base", owned_rw::base),
        ("byte_length", 8192),
        ("stage_attempts", 2),
        ("stage_rejections", 1),
        ("completion_rejections", 2),
        ("verified_zero_bytes", 8192),
        ("initial_fnv64", initial_hash),
        ("terminal_fnv64", initial_hash),
        ("terminal_nonzero_bytes", 0),
        ("caller_root", caller_root),
        ("primary_root", 0x2000),
        ("candidate_root", table),
        ("table_base", table),
        ("data_base", data),
        (
            "prior_source_fnv64",
            required_number(old_zero, zero::event, "source_fnv64").unwrap(),
        ),
        ("added_data_frames", 2),
        ("added_table_frames", 4),
        ("added_active_leases", 2),
        ("added_bound_leases", 2),
        ("parent_slot", 5),
        ("entry_before", 0),
        ("installed_entry", installed),
        ("parent_terminal", installed),
        ("entry_after_detach", 0),
    ] {
        number(&mut evidence, field, value);
    }
    for name in [
        "committed",
        "rejection_preserved",
        "whole_tree_verified",
        "source_bytes_preserved",
        "translations_invalidated",
        "terminal_release",
        "guard_copy_rejected",
    ] {
        flag(&mut evidence, name, true);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 17, 9]);
    request[3..9].copy_from_slice(&arguments);
    for (field, value) in [
        ("close_correlation_hex", word_hex(&previous)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 43, 44])),
        ("request_hex", word_hex(&request)),
        (
            "service_before_hex",
            word_hex(&[report_magic, scenario, 17, 16, 16, 0, 0, 0, u64::MAX, 0]),
        ),
        ("prior_paths_hex", word_hex(&old_paths)),
        ("ready_paths_hex", word_hex(&new_paths)),
        ("terminal_paths_hex", word_hex(&new_paths)),
        ("seam_hex", "00".repeat(8)),
    ] {
        string(&mut evidence, field, &value);
    }
    let close_index = position(&lane, scenario, close::event, None);
    lane.insert(close_index + 1, evidence);
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn returns_the_owned_mapping_and_leaves_sequence_eighteen_opaque() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 507);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 14)
    };
    verify(&records).unwrap();
    assert!(verify(&records[..position(&records, scenario, events[8], None)]).is_err());
    let pending = position(&records, scenario, events[9], Some(18));
    let terminal = position(&records, scenario, events[16], Some(18));
    let mut frame = reply_frame(&records[terminal], "frame_before_hex").unwrap();
    frame[0] = 9;
    number(&mut records[pending], "number", 9);
    for (index, register) in [6, 5, 3, 9, 7, 8].into_iter().enumerate() {
        let value = u64::MAX - index as u64;
        number(&mut records[pending], &format!("arg{index}"), value);
        frame[register] = value;
    }
    for field in ["frame_before_hex", "frame_after_hex"] {
        string(&mut records[terminal], field, &frame_hex(&frame));
    }
    verify(&records).unwrap();
    flag(&mut records[pending], "returned_to_caller", true);
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );
}

#[test]
fn owned_mapping_binds_fresh_frames_previous_owners_and_exact_retirement() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let extract = |name| {
        let mut row = records[position(&records, scenario, name, None)].clone();
        row.remove("scenario");
        row
    };
    let owned = extract(owned_rw::event);
    let closed = extract(close::event);
    let anonymous = extract(zero::event);
    let writable = extract(write::event);
    let verify = |row: &structured_record| {
        owned_rw::verify(row, &closed, &anonymous, &writable, &flow, &plan, scenario)
    };
    verify(&owned).unwrap();
    let mut occupied_slot = plan;
    occupied_slot[16] = owned_rw::base + 8192;
    assert!(
        owned_rw::verify(
            &owned,
            &closed,
            &anonymous,
            &writable,
            &flow,
            &occupied_slot,
            scenario,
        )
        .err()
        .unwrap()
        .contains("anonymous directory slot overlaps")
    );
    for (field, value) in [
        ("entry_before", 1),
        ("entry_after_detach", 1),
        ("stage_rejections", 0),
        ("candidate_root", 0x2000),
        (
            "data_base",
            required_number(&anonymous, zero::event, "snapshot_physical_base").unwrap(),
        ),
        ("initial_fnv64", 0),
        ("terminal_nonzero_bytes", 8193),
    ] {
        let mut changed = owned.clone();
        number(&mut changed, field, value);
        assert!(verify(&changed).is_err(), "{field}");
    }
    for name in [
        "translations_invalidated",
        "guard_copy_rejected",
        "terminal_release",
    ] {
        let mut changed = owned.clone();
        flag(&mut changed, name, false);
        assert!(verify(&changed).is_err(), "{name}");
    }
    let mut paths = words::<8>(&owned, owned_rw::event, "terminal_paths_hex").unwrap();
    paths[3] ^= nx;
    let mut changed = owned.clone();
    string(&mut changed, "terminal_paths_hex", &word_hex(&paths));
    assert!(verify(&changed).is_err());
    let mut changed = owned.clone();
    string(
        &mut changed,
        "next_correlation_hex",
        &word_hex(&[19, 0, 41, 42]),
    );
    assert!(verify(&changed).is_err());
    let mut changed = owned.clone();
    let mut terminal_data = [0; 8192];
    terminal_data[4096] = 1;
    string(&mut changed, "seam_hex", "0000000001000000");
    number(
        &mut changed,
        "terminal_fnv64",
        linux_loader_entry_artifact::fnv64(&terminal_data),
    );
    assert!(verify(&changed).is_err());
    number(&mut changed, "terminal_nonzero_bytes", 1);
    verify(&changed).unwrap();
}
