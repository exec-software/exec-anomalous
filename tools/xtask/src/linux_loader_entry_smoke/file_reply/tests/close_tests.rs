use super::*;
use execute_tests::word_hex;

const previous: [u64; 4] = [19, 0, 37, 38];
const current: [u64; 4] = [19, 0, 39, 40];
const successor: [u64; 4] = [19, 0, 41, 42];
const close_args: [u64; 6] = [3, 0x6003_89a0, 1, 3221225474, 4294968184, 4];

fn step(records: &[structured_record], name: &str, sequence: Option<u64>) -> usize {
    records
        .iter()
        .position(|record| {
            event(record).unwrap() == name
                && required_number(record, name, "scenario").unwrap() == 12
                && sequence
                    .is_none_or(|seq| required_number(record, name, "sequence").unwrap() == seq)
        })
        .unwrap()
}

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = zero_tests::new_fixture(false);
    let start = records
        .iter()
        .position(|row| {
            event(row).unwrap() == events[8]
                && required_number(row, events[8], "scenario").unwrap() == 11
        })
        .unwrap();
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", 12);
    }
    for (field, value) in [
        ("incarnation", 413),
        ("caller_generation", 13),
        ("veil_generation", 13),
    ] {
        number(&mut lane[0], field, value);
    }
    let mut operations = Vec::new();
    operation(&mut operations, 12, 16, 3, close_args, 0, true, None);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        12,
        17,
        9,
        [0, 8192, 3, 0x22, 0xffff_ffff, 0],
        (-38i64) as u64,
        false,
        None,
    );
    let reply = operations[1].clone();
    let pending = step(&lane, events[9], Some(16));
    lane.splice(pending..pending + 2, operations);
    let service = step(&lane, service_event, None);
    for (field, value) in [
        ("active_request_sequence", 17),
        ("acknowledged_sequence", 16),
        ("service_last_sequence", 16),
        ("open_count", 0),
        ("fd", 0),
        ("handle_generation", 0),
        ("offset", u64::MAX),
    ] {
        number(&mut lane[service], field, value);
    }
    let report_magic = u64::from_le_bytes(*b"ANFSPR01");
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[report_magic, 12, 17, 16, 16, 0, 0, 0, u64::MAX, 0]),
    );
    let contained = step(&lane, containment_event, None);
    number(&mut lane[contained], "pending_sequence", 17);
    number(&mut lane[contained], "last_committed_sequence", 16);
    let passed = step(&lane, events[18], None);
    let native_calls = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", 17),
        ("caller_returns", 16),
        ("context_queries", 23),
        ("native_calls", native_calls + 4),
    ] {
        number(&mut lane[passed], field, value);
    }

    let zero_index = step(&lane, zero::event, None);
    let anonymous = &lane[zero_index];
    let mut evidence = record(close::event, 12);
    for (field, value) in [
        ("sequence", 16),
        ("next_sequence", 17),
        ("result_bits", 0),
        ("completion_rejections", 1),
    ] {
        number(&mut evidence, field, value);
    }
    for (field, prior) in [
        ("zero_epoch", "epoch"),
        ("caller_root", "caller_root"),
        ("candidate_root", "candidate_root"),
        ("source_fnv64", "source_fnv64"),
        (
            "destination_before_reply_fnv64",
            "original_destination_fnv64",
        ),
        (
            "terminal_destination_fnv64",
            "terminal_original_destination_fnv64",
        ),
    ] {
        number(
            &mut evidence,
            field,
            required_number(anonymous, zero::event, prior).unwrap(),
        );
    }
    for field in [
        "committed",
        "rejection_preserved",
        "whole_tree_verified",
        "source_bytes_preserved",
        "scratch_cleared",
        "terminal_release",
    ] {
        flag(&mut evidence, field, true);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 16, 3]);
    request[3..9].copy_from_slice(&close_args);
    for (field, value) in [
        ("zero_correlation_hex", word_hex(&previous)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&successor)),
        ("request_hex", word_hex(&request)),
        (
            "service_before_hex",
            word_hex(&[report_magic, 12, 16, 15, 10, 1, 3, 1, 832, 0]),
        ),
        (
            "paths_before_hex",
            required_string(anonymous, zero::event, "paths_terminal_hex")
                .unwrap()
                .to_string(),
        ),
        (
            "frame_before_hex",
            required_string(&reply, events[10], "frame_before_hex")
                .unwrap()
                .to_string(),
        ),
        (
            "frame_after_hex",
            required_string(&reply, events[10], "frame_after_hex")
                .unwrap()
                .to_string(),
        ),
    ] {
        string(&mut evidence, field, &value);
    }
    lane.insert(zero_index + 1, evidence);
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn close_is_required_and_pinned_anonymous_request_stays_unanswered() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 454);
    let verify = |records: &[structured_record]| {
        verify_lifetimes(&transcript(records), &plan, &source, &file, faults, 13)
    };
    verify(&records).unwrap();
    let start = step(&records, events[8], None);
    assert!(verify(&records[..start]).is_err());
    let pending = step(&records, events[9], Some(17));
    let pending_copy = step(&records, events[16], Some(17));
    // Sign extension would denote the same Linux fd, but the actual loader
    // capture used the exact zero-extended value in the suspended frame.
    let mut changed = records.clone();
    number(&mut changed[pending], "arg4", u64::MAX);
    let mut frame = reply_frame(&changed[pending_copy], "frame_before_hex").unwrap();
    frame[7] = u64::MAX;
    for field in ["frame_before_hex", "frame_after_hex"] {
        string(&mut changed[pending_copy], field, &frame_hex(&frame));
    }
    assert!(
        verify(&changed)
            .err()
            .unwrap()
            .contains("pending request differs from the pinned anonymous mmap")
    );
    flag(&mut records[pending], "returned_to_caller", true);
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );
}

#[test]
fn close_binds_descriptor_state_frame_seals_and_mapping_paths() {
    let (records, plan, source, file) = fixture();
    let mut cursor = step(&records, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, 12, &plan, &source, &file).unwrap();
    let mut evidence = records[step(&records, close::event, None)].clone();
    evidence.remove("scenario");
    let mut anonymous = records[step(&records, zero::event, None)].clone();
    anonymous.remove("scenario");
    close::verify(&evidence, &anonymous, &flow, 12).unwrap();

    for field in evidence.keys() {
        let mut changed = evidence.clone();
        changed.remove(field);
        assert!(
            close::verify(&changed, &anonymous, &flow, 12).is_err(),
            "{field}"
        );
    }
    let mut bad_frame = reply_frame(&flow.replies[15], "frame_after_hex").unwrap();
    bad_frame[1] ^= 1;
    let mut request = zero::words::<10>(&evidence, close::event, "request_hex").unwrap();
    request[4] ^= 1;
    let mut prior_report =
        zero::words::<10>(&evidence, close::event, "service_before_hex").unwrap();
    prior_report[7] += 1;
    for (field, value) in [
        ("next_correlation_hex", word_hex(&current)),
        ("zero_correlation_hex", word_hex(&successor)),
        ("request_hex", word_hex(&request)),
        ("service_before_hex", word_hex(&prior_report)),
        ("frame_after_hex", frame_hex(&bad_frame)),
    ] {
        let mut changed = evidence.clone();
        string(&mut changed, field, &value);
        assert!(
            close::verify(&changed, &anonymous, &flow, 12).is_err(),
            "{field}"
        );
    }
    let mut before = zero::words::<24>(&evidence, close::event, "paths_before_hex").unwrap();
    before[7] |= 1 << 6;
    string(&mut evidence, "paths_before_hex", &word_hex(&before));
    assert!(close::verify(&evidence, &anonymous, &flow, 12).is_err());
    string(&mut anonymous, "paths_terminal_hex", &word_hex(&before));
    close::verify(&evidence, &anonymous, &flow, 12).unwrap();
    before[3] |= 1 << 6;
    before[7] ^= 0x1000;
    string(&mut evidence, "paths_before_hex", &word_hex(&before));
    assert!(close::verify(&evidence, &anonymous, &flow, 12).is_err());

    let mut terminal_service = records[step(&records, service_event, None)].clone();
    terminal_service.remove("scenario");
    verify_service(&terminal_service, &flow, 12).unwrap();
    number(&mut terminal_service, "fd", 3);
    assert!(verify_service(&terminal_service, &flow, 12).is_err());
}
