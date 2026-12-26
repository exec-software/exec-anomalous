use super::*;
use break_tests::change_scalar;
use echo_tests::{extend_echo, resume_held};
use execute_tests::word_hex;
use owned_rw_tests::position;
use stdout_stat::event as name;

const scenario: u64 = 28;
const address: u64 = 0x7fff_0000_faf0;

fn metadata() -> [u8; 144] {
    let mut bytes = [0; 144];
    bytes[8..16].copy_from_slice(&1u64.to_le_bytes());
    bytes[16..24].copy_from_slice(&1u64.to_le_bytes());
    bytes[24..28].copy_from_slice(&0o010600u32.to_le_bytes());
    bytes[28..32].copy_from_slice(&1000u32.to_le_bytes());
    bytes[32..36].copy_from_slice(&1000u32.to_le_bytes());
    bytes[56..64].copy_from_slice(&4096u64.to_le_bytes());
    bytes
}

fn append_successor(end: &mut Vec<structured_record>, lifetime: u64) {
    let (number_value, args, rip, rsp, flags, preserved) = match lifetime {
        28 => (
            1,
            [1, 0x1_8000_02f0, 10, 1, 0, 0],
            0x1_0011_c844,
            0x7fff_0000_fbc8,
            0x202,
            [
                10,
                0x7fff_0000_fbf0,
                10,
                0x1_8000_02f0,
                0x1_0020_55c0,
                0x1_0020_2ee0,
            ],
        ),
        29 => (
            3,
            [1, 0x1_8000_02f0, 0x1_0020_2ee0, 1, 0, 0],
            0x1_0011_c8db,
            0x7fff_0000_fc58,
            0x297,
            [
                0x1_0020_55c0,
                0x7fff_0000_fc80,
                0,
                0x1_0020_3030,
                0,
                0x1_0020_5fc0,
            ],
        ),
        30 => (
            3,
            [2, 1, 0x1_0020_2ee0, 1, 0, 0],
            0x1_0011_c8db,
            0x7fff_0000_fc58,
            0x297,
            [
                0x1_0020_54e0,
                0x7fff_0000_fc80,
                0,
                0x1_0020_3030,
                0,
                0x1_0020_5fc0,
            ],
        ),
        31 => (
            231,
            [
                0,
                0xffff_ffff_ffff_ff88,
                231,
                0x7fff_0000_fc3f,
                0x7fff_0000_fca8,
                0,
            ],
            0x1_000e_e31d,
            0x7fff_0000_fd08,
            0x206,
            [0x1_0020_5fa8, 0x7fff_0000_fd60, 2, 0, 0, 0x1_0020_5fc0],
        ),
        _ => unreachable!(),
    };
    operation(
        end,
        lifetime,
        lifetime + 5,
        number_value,
        args,
        if lifetime == 31 { 0 } else { (-38i64) as u64 },
        false,
        None,
    );
    flag(&mut end[2], "linux_exit_observed", lifetime == 31);
    for (key, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", rip - 2),
        ("instruction_pointer", rip),
        ("rcx", rip),
        ("stack_pointer", rsp),
        ("r11", flags),
    ] {
        number(&mut end[2], key, value);
    }
    let mut frame = reply_frame(&end[3], "frame_before_hex").unwrap();
    for (slot, value) in [
        (1, preserved[0]),
        (2, rip),
        (4, preserved[1]),
        (10, flags),
        (11, preserved[2]),
        (12, preserved[3]),
        (13, preserved[4]),
        (14, preserved[5]),
        (17, rip),
        (19, flags),
        (20, rsp),
    ] {
        frame[slot] = value;
    }
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut end[3], key, &frame_hex(&frame));
    }
}

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, plan, source, file) = heap_tests::fixture();
    let mut lane = extend_echo(&rows, scenario, 33, 18, 55);
    let at = position(&lane, scenario, events[9], Some(32));
    let mut end = resume_held(&lane, at, 0);
    append_successor(&mut end, scenario);
    lane.splice(at..at + 2, end);
    let mut proof = lane[position(&lane, scenario, stack_limit::event, None)].clone();
    string(&mut proof, "event", name);
    for (field, value) in [
        ("sequence", 32),
        ("next_sequence", 33),
        ("stage_token", 32),
        ("address", address),
        ("length", 144),
    ] {
        number(&mut proof, field, value);
    }
    let request = boundary_invocation(&lane[at]).unwrap();
    let magic = u64::from_le_bytes(*b"ANFSPR01");
    for (field, value) in [
        ("request_hex", hex(&request.encode())),
        (
            "service_before_hex",
            word_hex(&[magic, scenario, 32, 31, 16, 0, 0, 0, u64::MAX, 0]),
        ),
        ("previous_correlation_hex", word_hex(&[8, 0, 61, 62])),
        ("correlation_hex", word_hex(&[8, 0, 63, 64])),
        ("next_correlation_hex", word_hex(&[8, 0, 65, 66])),
        ("before_hex", hex(&[0xa5; 144])),
        ("stage_bytes_hex", hex(&metadata())),
        ("after_hex", hex(&metadata())),
    ] {
        string(&mut proof, field, &value);
    }
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    rows.extend(lane);
    (rows, plan, source, file)
}

#[test]
fn stdout_stat_checks_every_published_byte_independently_of_the_stage() {
    let (rows, plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_program_flow(
        &rows,
        &mut cursor,
        scenario,
        &plan,
        &source,
        &file,
        program_profile::echo,
    )
    .unwrap();
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let heap = &rows[position(&rows, scenario, heap::event, None)];
    let verify =
        |record: &structured_record| stdout_stat::verify(record, heap, &flow, &plan, scenario);
    verify(&proof).unwrap();
    for i in 0..144 {
        let mut bad = proof.clone();
        let mut bytes = metadata();
        bytes[i] ^= 1;
        let value = hex(&bytes);
        string(&mut bad, "after_hex", &value);
        assert!(verify(&bad).is_err(), "published byte {i}");
        string(&mut bad, "stage_bytes_hex", &value);
        assert!(verify(&bad).is_err(), "coordinated byte {i}");
    }
    let mut bad = proof.clone();
    for field in ["stage_bytes_hex", "after_hex"] {
        string(&mut bad, field, &hex(&metadata_fixture(file.len())));
    }
    assert!(verify(&bad).unwrap_err().contains("pipe metadata"));
    for field in ["before_hex", "stage_bytes_hex", "after_hex"] {
        for length in [16, 143, 145] {
            let mut bad = proof.clone();
            string(&mut bad, field, &"00".repeat(length));
            assert!(verify(&bad).is_err(), "{field} {length}");
        }
    }
    for (field, value) in [
        ("address", address - 8),
        ("length", 16),
        ("result_bits", 144),
        ("stage_token", 31),
        ("early_rejections", 0),
        ("stage_rejections", 7),
        ("completion_rejections", 3),
    ] {
        let mut bad = proof.clone();
        number(&mut bad, field, value);
        assert!(verify(&bad).is_err(), "{field}");
    }
    for field in [
        "committed",
        "scratch_cleared",
        "stage_cleared",
        "rejections_preserved",
    ] {
        let mut bad = proof.clone();
        flag(&mut bad, field, false);
        assert!(verify(&bad).is_err(), "{field}");
    }
    for (field, pair) in [
        ("previous_correlation_hex", [7, 0, 61, 62]),
        ("correlation_hex", [8, 0, 65, 66]),
        ("next_correlation_hex", [8, 0, 67, 68]),
    ] {
        let mut bad = proof.clone();
        string(&mut bad, field, &word_hex(&pair));
        assert!(verify(&bad).is_err(), "{field}");
    }
}

#[test]
fn stdout_stat_requires_the_heap_then_one_staged_reply_and_a_held_successor() {
    let (rows, plan, source, file) = fixture();
    let verify = |rows: &[structured_record]| {
        echo_tests::verify_prefix(scenario, &transcript(rows), &plan, &source, &file)
    };
    assert_eq!(rows.len(), 686);
    verify(&rows).unwrap();
    assert!(verify(&rows[..592]).is_err());
    let at = position(&rows, scenario, events[9], Some(32));
    let journal = position(&rows, scenario, name, None);
    let mut bad = rows.clone();
    bad.remove(journal);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    bad.swap(journal - 1, journal);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    change_scalar(&mut bad, at, 144);
    number(&mut bad[journal], "result_bits", 144);
    assert!(verify(&bad).is_err());
    // An invented request must fail even if both frames and the sealed
    // packet agree with that request.
    for (key, slot, value) in [("arg0", 6, 3), ("arg1", 5, address + 8), ("arg2", 3, 0)] {
        let mut bad = rows.clone();
        number(&mut bad[at], key, value);
        for field in ["frame_before_hex", "frame_after_hex"] {
            let mut words = reply_frame(&bad[at + 1], field).unwrap();
            words[slot] = value;
            string(&mut bad[at + 1], field, &frame_hex(&words));
        }
        let request = boundary_invocation(&bad[at]).unwrap();
        string(&mut bad[journal], "request_hex", &hex(&request.encode()));
        assert!(verify(&bad).is_err(), "{key}");
    }
    for (key, value) in [
        ("native_calls", 1044),
        ("context_queries", 53),
        ("caller_returns", 31),
    ] {
        let mut bad = rows.clone();
        number(bad.last_mut().unwrap(), key, value);
        assert!(verify(&bad).is_err(), "{key}");
    }
    let mut bad = rows.clone();
    flag(&mut bad[at + 2], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
}

pub(super) fn write_fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, plan, source, file) = fixture();
    let mut lane = extend_echo(&rows, 29, 34, 16, 57);
    let at = position(&lane, 29, events[9], Some(33));
    let mut end = resume_held(&lane, at, 10);
    number(&mut end[1], "copy_sequence", 33);
    number(&mut end[1], "copy_address", 0x1_8000_02f0);
    number(&mut end[1], "copy_bytes", 10);
    let text = hex(b"Anomalous\n");
    string(&mut end[1], "copy_hex", &text);
    append_successor(&mut end, 29);
    lane.splice(at..at + 2, end);
    let mut proof = record(stdout_write::event, 29);
    for (field, value) in [
        ("sequence", 33),
        ("next_sequence", 34),
        ("address", 0x1_8000_02f0),
        ("length", 10),
        ("result_bits", 10),
        ("read_attempts", 10),
        ("early_rejections", 1),
        ("length_rejections", 1),
    ] {
        number(&mut proof, field, value);
    }
    flag(&mut proof, "committed", true);
    flag(&mut proof, "readback_verified", true);
    let request = boundary_invocation(&lane[at]).unwrap();
    let magic = u64::from_le_bytes(*b"ANFSPR01");
    for (key, value) in [
        ("request_hex", hex(&request.encode())),
        (
            "service_before_hex",
            word_hex(&[magic, 29, 33, 32, 16, 0, 0, 0, u64::MAX, 0]),
        ),
        ("previous_correlation_hex", word_hex(&[9, 0, 63, 64])),
        ("correlation_hex", word_hex(&[9, 0, 65, 66])),
        ("next_correlation_hex", word_hex(&[9, 0, 67, 68])),
        ("bytes_hex", text),
    ] {
        string(&mut proof, key, &value);
    }
    lane.insert(position(&lane, 29, containment_event, None), proof);
    let passed = lane.last_mut().unwrap();
    for field in ["copy_attempts", "copy_successes"] {
        let previous = required_number(passed, events[18], field).unwrap();
        number(passed, field, previous + 10);
    }
    rows.extend(lane);
    (rows, plan, source, file)
}

#[test]
fn stdout_write_requires_the_caller_bytes_readback_and_exact_return_count() {
    let (rows, plan, source, file) = write_fixture();
    let verify = |rs: &[structured_record]| {
        echo_tests::verify_prefix(29, &transcript(rs), &plan, &source, &file)
    };
    assert_eq!(rows.len(), 783);
    verify(&rows).unwrap();
    assert!(verify(&rows[..686]).is_err());
    let at = position(&rows, 29, events[9], Some(33));
    let receipt = position(&rows, 29, stdout_write::event, None);
    let mut bad = rows.clone();
    bad.remove(receipt);
    assert!(verify(&bad).is_err());
    for (key, value) in [
        ("copy_address", 0x1_8000_02f1),
        ("copy_bytes", 9),
        ("copy_sequence", 32),
    ] {
        let mut bad = rows.clone();
        number(&mut bad[at + 1], key, value);
        assert!(verify(&bad).is_err(), "{key}");
    }
    for bytes in [b"anomalous\n", b"Anomalous\0"] {
        let mut bad = rows.clone();
        string(&mut bad[receipt], "bytes_hex", &hex(bytes));
        assert!(verify(&bad).is_err());
        string(&mut bad[at + 1], "copy_hex", &hex(bytes));
        assert!(verify(&bad).is_err());
    }
    let mut bad = rows.clone();
    change_scalar(&mut bad, at, 9);
    number(&mut bad[receipt], "result_bits", 9);
    assert!(verify(&bad).is_err());
    for (field, value) in [
        ("read_attempts", 9),
        ("early_rejections", 0),
        ("length_rejections", 0),
    ] {
        let mut bad = rows.clone();
        number(&mut bad[receipt], field, value);
        assert!(verify(&bad).is_err(), "{field}");
    }
    let mut bad = rows.clone();
    string(
        &mut bad[receipt],
        "next_correlation_hex",
        &word_hex(&[9, 0, 69, 70]),
    );
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    flag(&mut bad[at + 2], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
}

fn shutdown(rows: &mut Vec<structured_record>, lifetime: u64) {
    let pending = lifetime + 5;
    let mut lane = extend_echo(rows, lifetime, pending, 4, 57 + 2 * (lifetime - 29));
    let at = position(&lane, lifetime, events[9], Some(pending - 1));
    let mut end = resume_held(&lane, at, 0);
    append_successor(&mut end, lifetime);
    lane.splice(at..at + 2, end);
    if lifetime == 31 {
        let mut proof = record(process_exit::event, lifetime);
        for (field, value) in [
            ("sequence", 36),
            ("acknowledged_sequence", 35),
            ("status", 0),
            ("stage_token", 0),
        ] {
            number(&mut proof, field, value);
        }
        for field in ["accepted", "caller_retired", "veil_retired"] {
            flag(&mut proof, field, true);
        }
        flag(&mut proof, "returned_to_caller", false);
        let exit = boundary_invocation(&lane[at + 2]).unwrap();
        string(&mut proof, "request_hex", &hex(&exit.encode()));
        string(&mut proof, "correlation_hex", &word_hex(&[11, 0, 71, 72]));
        lane.insert(position(&lane, lifetime, containment_event, None), proof);
    }
    rows.extend(lane);
}

#[test]
fn only_the_completed_echo_releases_its_verified_stdout_and_requires_both_closes() {
    let (mut rows, plan, source, file) = write_fixture();
    shutdown(&mut rows, 30);
    let prefix = echo_tests::verify_prefix(30, &transcript(&rows), &plan, &source, &file).unwrap();
    assert_eq!(prefix.stdout, None);
    let verify =
        |rs: &[structured_record]| verify_echo(&transcript(rs), &plan, &source, &file, faults);
    assert!(verify(&rows).is_err());
    shutdown(&mut rows, 31);
    assert_eq!(rows.len(), 984);
    assert_eq!(verify(&rows).unwrap().stdout, Some(b"Anomalous\n".to_vec()));
    for (seq, fd) in [(34, 2), (35, 1)] {
        let at = position(&rows, 31, events[9], Some(seq));
        let mut bad = rows.clone();
        number(&mut bad[at], "arg0", fd);
        for key in ["frame_before_hex", "frame_after_hex"] {
            let mut words = reply_frame(&bad[at + 1], key).unwrap();
            words[6] = fd;
            string(&mut bad[at + 1], key, &frame_hex(&words));
        }
        assert!(verify(&bad).is_err());
        let mut bad = rows.clone();
        change_scalar(&mut bad, at, (-9i64) as u64);
        assert!(verify(&bad).is_err());
    }
}

#[test]
fn echo_exit_rejects_replayed_receipts_or_a_resumed_caller() {
    let (mut rows, plan, source, file) = write_fixture();
    shutdown(&mut rows, 30);
    shutdown(&mut rows, 31);
    let at = position(&rows, 31, events[9], Some(36));
    let receipt = position(&rows, 31, process_exit::event, None);
    let verify =
        |rs: &[structured_record]| verify_echo(&transcript(rs), &plan, &source, &file, faults);
    let mut bad = rows.clone();
    bad.remove(receipt);
    assert!(verify(&bad).is_err());
    for (key, value) in [
        ("status", 1),
        ("acknowledged_sequence", 34),
        ("stage_token", 36),
    ] {
        let mut bad = rows.clone();
        number(&mut bad[receipt], key, value);
        assert!(verify(&bad).is_err(), "{key}");
    }
    for key in [
        "caller_retired",
        "veil_retired",
        "accepted",
        "returned_to_caller",
    ] {
        let mut bad = rows.clone();
        flag(&mut bad[receipt], key, key == "returned_to_caller");
        assert!(verify(&bad).is_err(), "{key}");
    }
    let mut bad = rows.clone();
    string(
        &mut bad[receipt],
        "correlation_hex",
        &word_hex(&[10, 0, 71, 72]),
    );
    string(
        &mut bad[at - 1],
        "correlation_hex",
        &word_hex(&[10, 0, 69, 70]),
    );
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    flag(&mut bad[at], "linux_exit_observed", false);
    assert!(verify(&bad).is_err());
    let mut bad = rows;
    let mut words = reply_frame(&bad[at + 1], "frame_before_hex").unwrap();
    words[11] = 0;
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut bad[at + 1], key, &frame_hex(&words));
    }
    assert!(verify(&bad).is_err());
}
