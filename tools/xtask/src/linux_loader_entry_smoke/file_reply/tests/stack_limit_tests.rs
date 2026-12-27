use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use stack_limit::event as name;
use zero::words;

const scenario: u64 = 21;
const address: u64 = 0x7fff_0000_faa0;

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = interpreter_relro_tests::fixture();
    let mut lane = rseq_tests::extend_lane(&records, scenario, 26, 18, 41);
    for (event, size) in [(relro::event, 16384), (executable_relro::event, 4096)] {
        let at = position(&lane, scenario, event, None);
        number(&mut lane[at], "terminal_verified_bytes", size);
    }
    let prior = &lane[position(&lane, scenario, interpreter_relro::event, None)];
    let previous = words::<4>(prior, interpreter_relro::event, "correlation_hex").unwrap();
    let current = words::<4>(prior, interpreter_relro::event, "next_correlation_hex").unwrap();
    let at = position(&lane, scenario, events[9], Some(25));
    // Use the exact previously captured libc frame as the next caller.
    let mut before = reply_frame(&lane[at + 1], "frame_before_hex").unwrap();
    let mut operations = Vec::new();
    let arguments = [0, 3, 0, address, 0, 13];
    operation(&mut operations, scenario, 25, 302, arguments, 0, true, None);
    operations[0] = lane[at].clone();
    number(&mut operations[0], "result_bits", 0);
    flag(&mut operations[0], "returned_to_caller", true);
    string(&mut operations[1], "frame_before_hex", &frame_hex(&before));
    before[0] = 0;
    string(&mut operations[1], "frame_after_hex", &frame_hex(&before));
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        26,
        231,
        [
            0,
            18446744073709551496,
            231,
            140733193452623,
            140733193452728,
            0,
        ],
        0,
        false,
        None,
    );
    flag(&mut operations[2], "linux_exit_observed", true);
    for (field, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", 0x1_000e_e31b),
        ("instruction_pointer", 0x1_000e_e31d),
        ("rcx", 0x1_000e_e31d),
        ("stack_pointer", 0x7fff_0000_fd18),
        ("r11", 0x206),
    ] {
        number(&mut operations[2], field, value);
    }
    let mut frame = reply_frame(&operations[3], "frame_before_hex").unwrap();
    frame[2] = 0x1_000e_e31d;
    frame[10] = 0x206;
    frame[17] = 0x1_000e_e31d;
    frame[19] = 0x206;
    frame[20] = 0x7fff_0000_fd18;
    for field in ["frame_before_hex", "frame_after_hex"] {
        string(&mut operations[3], field, &frame_hex(&frame));
    }
    lane.splice(at..at + 2, operations);

    let mut proof = record(name, scenario);
    for (key, value) in [
        ("sequence", 25),
        ("next_sequence", 26),
        ("address", address),
        ("length", 16),
        ("stack_base", 0x7fff_0000_0000),
        ("stack_bytes", 65536),
        ("stage_token", 25),
        ("result_bits", 0),
        ("early_rejections", 1),
        ("stage_rejections", 8),
        ("completion_rejections", 4),
    ] {
        number(&mut proof, key, value);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 25, 302]);
    request[3..9].copy_from_slice(&arguments);
    let report = [
        u64::from_le_bytes(*b"ANFSPR01"),
        21,
        25,
        24,
        16,
        0,
        0,
        0,
        u64::MAX,
        0,
    ];
    for (key, value) in [
        ("previous_correlation_hex", word_hex(&previous)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 59, 60])),
        ("request_hex", word_hex(&request)),
        ("service_before_hex", word_hex(&report)),
        ("before_hex", word_hex(&[12, 34])),
        ("stage_bytes_hex", word_hex(&[65536, 65536])),
        ("after_hex", word_hex(&[65536, 65536])),
    ] {
        string(&mut proof, key, &value);
    }
    for field in [
        "committed",
        "rejections_preserved",
        "scratch_cleared",
        "stage_cleared",
    ] {
        flag(&mut proof, field, true);
    }
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    let mut exit = record(process_exit::event, scenario);
    for (field, value) in [
        ("sequence", 26),
        ("acknowledged_sequence", 25),
        ("status", 0),
        ("stage_token", 0),
    ] {
        number(&mut exit, field, value);
    }
    for field in ["accepted", "caller_retired", "veil_retired"] {
        flag(&mut exit, field, true);
    }
    flag(&mut exit, "returned_to_caller", false);
    request[1..9].copy_from_slice(&[
        26,
        231,
        0,
        0xffff_ffff_ffff_ff88,
        231,
        0x7fff_0000_fc4f,
        0x7fff_0000_fcb8,
        0,
    ]);
    string(&mut exit, "request_hex", &word_hex(&request));
    string(&mut exit, "correlation_hex", &word_hex(&[19, 0, 59, 60]));
    lane.insert(position(&lane, scenario, containment_event, None), exit);
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn stack_limit_extends_the_held_libc_query_without_another_file_delivery() {
    let (mut rows, plan, source, file) = fixture();
    assert_eq!(rows.len(), 1035);
    let verify = |rows: &[structured_record]| {
        super::verify(&transcript(rows), &plan, &source, &file, faults)
    };
    verify(&rows).unwrap();
    assert!(verify(&rows[..958]).is_err());
    let at = position(&rows, scenario, name, None);
    let proof = rows.remove(at);
    assert!(verify(&rows).is_err());
    rows.insert(at, proof);
    let passed = position(&rows, scenario, events[18], None);
    for field in ["native_calls", "context_queries"] {
        let expected = required_number(&rows[passed], events[18], field).unwrap();
        number(&mut rows[passed], field, expected - 1);
        assert!(verify(&rows).err().unwrap().contains(field));
        number(&mut rows[passed], field, expected);
    }
    let delivery = position(&rows, scenario, delivery_event, Some(10));
    let mut extra = rows[delivery].clone();
    number(&mut extra, "sequence", 25);
    rows.insert(delivery + 1, extra);
    assert!(verify(&rows).is_err());
}

#[test]
fn stack_limit_requires_both_complete_little_endian_limits_and_a_writable_stack() {
    let (rows, mut plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let mut flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let prior = &rows[position(&rows, scenario, interpreter_relro::event, None)];
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    stack_limit::verify(&proof, prior, &flow, &plan, scenario).unwrap();
    for index in [10, 11, 40, 41, 42] {
        plan[index] ^= 1;
        assert!(stack_limit::verify(&proof, prior, &flow, &plan, scenario).is_err());
        plan[index] ^= 1;
    }
    let mut alias = plan;
    alias[22..25].copy_from_slice(&[address & !4095, 1, 3]);
    assert!(stack_limit::verify(&proof, prior, &flow, &alias, scenario).is_err());
    let mut altered = proof.clone();
    for wrong in [
        [65536, 65535],
        [u64::MAX, 65536],
        [65536u64.swap_bytes(); 2],
        [8192; 2],
    ] {
        for field in ["stage_bytes_hex", "after_hex"] {
            string(&mut altered, field, &word_hex(&wrong));
        }
        assert!(
            stack_limit::verify(&altered, prior, &flow, &plan, scenario)
                .unwrap_err()
                .contains("admitted stack size")
        );
    }
    // A mutable stack preimage is an exact-size observation, not a constant.
    string(&mut proof, "before_hex", &word_hex(&[u64::MAX, 0]));
    stack_limit::verify(&proof, prior, &flow, &plan, scenario).unwrap();
    number(&mut flow.boundaries[24], "stack_pointer", address - 16);
    assert!(
        stack_limit::verify(&proof, prior, &flow, &plan, scenario)
            .unwrap_err()
            .contains("above RSP")
    );
}

#[test]
fn stack_limit_rejects_an_incomplete_journal_and_replayed_service_or_reply() {
    let (rows, plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let mut prior = rows[position(&rows, scenario, interpreter_relro::event, None)].clone();
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let verify = |row: &structured_record| stack_limit::verify(row, &prior, &flow, &plan, scenario);
    verify(&proof).unwrap();
    for (key, field) in &proof {
        let mut edited = proof.clone();
        match field {
            json_scalar::number(value) => {
                number(&mut edited, key, value.parse::<u64>().unwrap() ^ 1)
            }
            json_scalar::boolean(_) => flag(&mut edited, key, false),
            json_scalar::string(value) if key == "before_hex" => {
                string(&mut edited, key, &value[..30])
            }
            json_scalar::string(value) => {
                let mut changed = value.clone();
                changed.replace_range(..1, if value.starts_with('0') { "1" } else { "0" });
                string(&mut edited, key, &changed);
            }
            json_scalar::null => unreachable!(),
        }
        assert!(verify(&edited).is_err(), "{key}");
    }
    string(
        &mut prior,
        "next_correlation_hex",
        &word_hex(&[19, 0, 61, 62]),
    );
    assert!(
        stack_limit::verify(&proof, &prior, &flow, &plan, scenario)
            .unwrap_err()
            .contains("observed interpreter successor")
    );
}

#[test]
fn exit_group_is_the_only_consumed_nonreturning_call() {
    let (mut rows, plan, source, file) = fixture();
    let start = position(&rows, scenario, events[9], Some(1));
    let reply = position(&rows, scenario, events[10], Some(25));
    let exit = position(&rows, scenario, events[9], Some(26));
    let verify = |rows: &[structured_record]| {
        let mut cursor = start;
        verify_flow(rows, &mut cursor, scenario, &plan, &source, &file)
    };
    let mut flow = verify(&rows).unwrap();
    number(&mut rows[reply], "copy_bytes", 16);
    assert!(verify(&rows).err().unwrap().contains("copy_bytes"));
    number(&mut rows[reply], "copy_bytes", 0);
    for i in [start, reply - 1, exit] {
        flag(&mut rows[i], "linux_exit_observed", i != exit);
        assert!(verify(&rows).err().unwrap().contains("linux_exit_observed"));
        flag(&mut rows[i], "linux_exit_observed", i == exit);
    }
    number(&mut rows[exit], "result_bits", (-38i64) as u64);
    assert!(verify(&rows).err().unwrap().contains("result_bits"));
    number(&mut rows[exit], "result_bits", 0);
    flag(&mut rows[exit], "returned_to_caller", true);
    assert!(
        verify(&rows)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );

    let limits = &rows[position(&rows, scenario, name, None)];
    let mut proof = rows[position(&rows, scenario, process_exit::event, None)].clone();
    proof.remove("scenario");
    let terminal = |flow: &flow| process_exit::verify(&proof, limits, flow);
    terminal(&flow).unwrap();
    for field in [
        "number",
        "arg0",
        "arg1",
        "arg2",
        "arg3",
        "arg4",
        "arg5",
        "fs_base",
        "syscall_instruction",
        "instruction_pointer",
        "rcx",
        "stack_pointer",
        "r11",
    ] {
        let saved = required_number(&flow.boundaries[25], events[9], field).unwrap();
        number(&mut flow.boundaries[25], field, saved ^ (1 << 35));
        assert!(terminal(&flow).is_err(), "{field}");
        number(&mut flow.boundaries[25], field, saved);
    }
}

#[test]
fn process_exit_requires_the_exact_held_request_receipt_and_both_retirements() {
    let (rows, plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let limits = &rows[position(&rows, scenario, name, None)];
    let mut exit = rows[position(&rows, scenario, process_exit::event, None)].clone();
    exit.remove("scenario");
    let verify = |row: &structured_record| process_exit::verify(row, limits, &flow);
    verify(&exit).unwrap();
    for (key, field) in &exit {
        let mut edited = exit.clone();
        match field {
            json_scalar::number(value) => {
                number(&mut edited, key, value.parse::<u64>().unwrap() ^ 1)
            }
            json_scalar::boolean(value) => flag(&mut edited, key, !value),
            json_scalar::string(value) => {
                let mut changed = value.clone();
                changed.replace_range(..1, if value.starts_with('0') { "1" } else { "0" });
                string(&mut edited, key, &changed);
            }
            json_scalar::null => unreachable!(),
        }
        assert!(verify(&edited).is_err(), "{key}");
    }
    let stale = words::<4>(limits, name, "correlation_hex").unwrap();
    string(&mut exit, "correlation_hex", &word_hex(&stale));
    assert!(
        verify(&exit)
            .unwrap_err()
            .contains("held stack-limit successor")
    );
}
