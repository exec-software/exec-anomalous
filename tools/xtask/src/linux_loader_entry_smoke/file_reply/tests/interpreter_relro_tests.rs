use super::*;
use executable_relro_tests::history;
use execute_tests::word_hex;
use interpreter_relro::event as name;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 20;
const arguments: [u64; 6] = [0x6003_6000, 8192, 1, 0x6003_8ab0, 0x6003_8ab0, 0];
const path_fields: [&str; 4] = [
    "paths_before_hex",
    "paths_after_hex",
    "paths_terminal_hex",
    "paths_restored_hex",
];

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, mut plan, source, file) = executable_relro_tests::fixture();
    plan[37..40].copy_from_slice(&[0x6003_6000, 4, 3]);
    let mut lane = rseq_tests::extend_lane(&records, scenario, 25, 9, 39);
    let mut proof = lane[position(&lane, scenario, executable_relro::event, None)].clone();
    let prior = words::<4>(&proof, executable_relro::event, "correlation_hex").unwrap();
    let current = words::<4>(&proof, executable_relro::event, "next_correlation_hex").unwrap();
    let mut operations = Vec::new();
    operation(&mut operations, scenario, 24, 10, arguments, 0, true, None);
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        25,
        302,
        [0, 3, 0, 140733193452192, 0, 13],
        (-38i64) as u64,
        false,
        None,
    );
    for (field, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", 0x1_0011_d492),
        ("instruction_pointer", 0x1_0011_d494),
        ("rcx", 0x1_0011_d494),
        ("stack_pointer", 0x7fff_0000_fa98),
    ] {
        number(&mut operations[2], field, value);
    }
    let mut frame = reply_frame(&operations[3], "frame_before_hex").unwrap();
    frame[2] = 0x1_0011_d494;
    frame[17] = 0x1_0011_d494;
    frame[20] = 0x7fff_0000_fa98;
    for field in ["frame_before_hex", "frame_after_hex"] {
        string(&mut operations[3], field, &frame_hex(&frame));
    }
    let at = position(&lane, scenario, events[9], Some(24));
    lane.splice(at..at + 2, operations);

    string(&mut proof, "event", name);
    let digest = linux_loader_entry_artifact::fnv64(&[0x20; 8192]);
    for (key, value) in [
        ("sequence", 24),
        ("next_sequence", 25),
        ("base", arguments[0]),
        ("byte_length", 8192),
        ("protected_pages", 2),
        ("writable_pages", 2),
        ("verified_bytes", 16384),
        ("terminal_verified_bytes", 8192),
        ("before_fnv64", digest),
        ("after_fnv64", digest),
        ("terminal_fnv64", digest),
    ] {
        number(&mut proof, key, value);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 24, 10]);
    request[3..9].copy_from_slice(&arguments);
    let report = [
        u64::from_le_bytes(*b"ANFSPR01"),
        20,
        24,
        23,
        16,
        0,
        0,
        0,
        u64::MAX,
        0,
    ];
    for (key, value) in [
        ("previous_correlation_hex", word_hex(&prior)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 57, 58])),
        ("request_hex", word_hex(&request)),
        ("service_before_hex", word_hex(&report)),
    ] {
        string(&mut proof, key, &value);
    }
    let mut before = [0; 16];
    for (i, path) in before.chunks_exact_mut(4).enumerate() {
        path.copy_from_slice(&[
            caller_pdpt,
            0x80_2227,
            0x80_4207,
            (1 << 63) | (0x83_0207 + i as u64 * 4096),
        ]);
    }
    before[3] |= 0x60;
    let mut after = before;
    after[3] &= !2;
    after[7] &= !2;
    let mut terminal = after;
    terminal[7] |= 0x20;
    terminal[11] |= 0x60;
    let mut restored = terminal;
    restored[3] |= 2;
    restored[7] |= 2;
    for (field, paths) in path_fields
        .into_iter()
        .zip([before, after, terminal, restored])
    {
        string(&mut proof, field, &word_hex(&paths));
    }
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn interpreter_relro_preserves_both_prior_stops_and_the_main_reduction() {
    let (mut rows, plan, source, file) = fixture();
    assert_eq!(rows.len(), 958);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 21)
    };
    verify(&rows).unwrap();
    assert!(verify(&rows[..885]).is_err());
    let proof = position(&rows, scenario, name, None);
    let removed = rows.remove(proof);
    assert!(verify(&rows).is_err());
    rows.insert(proof, removed);
    // The policy ignores R9. Even a coordinated change to the boundary,
    // request and both caller snapshots must disagree with the prior stop.
    let boundary = position(&rows, scenario, events[9], Some(24));
    let reply = position(&rows, scenario, events[10], Some(24));
    let mut changed = rows.clone();
    number(&mut changed[boundary], "arg5", 1 << 35);
    let mut request = words::<10>(&rows[proof], name, "request_hex").unwrap();
    request[8] = 1 << 35;
    string(&mut changed[proof], "request_hex", &word_hex(&request));
    for field in ["frame_before_hex", "frame_after_hex"] {
        let mut frame = reply_frame(&rows[reply], field).unwrap();
        frame[8] = 1 << 35;
        string(&mut changed[reply], field, &frame_hex(&frame));
    }
    assert!(
        verify(&changed)
            .err()
            .unwrap()
            .contains("observed loader registers")
    );
    let main = position(&rows, scenario, executable_relro::event, None);
    let restored = words::<8>(&rows[main], executable_relro::event, "paths_restored_hex").unwrap();
    string(&mut rows[main], "paths_terminal_hex", &word_hex(&restored));
    assert!(verify(&rows).err().unwrap().contains("beyond hardware use"));
}

#[test]
fn interpreter_relro_retains_four_distinct_pages_through_reverse_restoration() {
    let (rows, plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let prior = history(&rows, scenario);
    let main = &rows[position(&rows, scenario, executable_relro::event, None)];
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let verify =
        |row: &structured_record| prior.verify_interpreter(row, main, &flow, &plan, scenario);
    verify(&proof).unwrap();
    for field in path_fields {
        let mut paths = words::<16>(&proof, name, field).unwrap();
        for i in 0..16 {
            for bit in [2, 4, 0x40, 0x1000, 1 << 63] {
                paths[i] ^= bit;
                string(&mut proof, field, &word_hex(&paths));
                assert!(verify(&proof).is_err(), "{field} {i} {bit:#x}");
                paths[i] ^= bit;
            }
        }
        string(&mut proof, field, &word_hex(&paths));
    }
    verify(&proof).unwrap();
    // Coherently replacing every phase must not claim any existing lease.
    for data in [
        0x2000,
        0x100000,
        0x501000,
        0x605000,
        0x703000,
        0x710000,
        caller_root,
        0x81_f000,
        0x82_0000,
    ] {
        let mut altered = proof.clone();
        for field in path_fields {
            let mut paths = words::<16>(&proof, name, field).unwrap();
            for (i, path) in paths.chunks_exact_mut(4).enumerate() {
                path[3] = (path[3] & !zero::physical_frame(path[3])) | (data + i as u64 * 4096);
            }
            string(&mut altered, field, &word_hex(&paths));
        }
        assert!(verify(&altered).unwrap_err().contains("lease"), "{data:x}");
    }
    // A second protected leaf cannot become dirty, even if the later
    // restoration is changed to tell the same story.
    for field in ["paths_terminal_hex", "paths_restored_hex"] {
        let mut paths = words::<16>(&proof, name, field).unwrap();
        paths[7] |= 0x40;
        string(&mut proof, field, &word_hex(&paths));
    }
    assert!(verify(&proof).unwrap_err().contains("beyond hardware use"));
}

#[test]
fn interpreter_relro_requires_the_held_executable_seal_and_the_exact_region() {
    let (rows, mut plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let prior = history(&rows, scenario);
    let mut main = rows[position(&rows, scenario, executable_relro::event, None)].clone();
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    prior
        .verify_interpreter(&proof, &main, &flow, &plan, scenario)
        .unwrap();
    for key in proof.keys() {
        let mut edited = proof.clone();
        edited.remove(key);
        assert!(
            prior
                .verify_interpreter(&edited, &main, &flow, &plan, scenario)
                .is_err(),
            "{key}"
        );
    }
    for (field, length) in [
        ("verified_bytes", 8192),
        ("terminal_verified_bytes", 4096),
        ("terminal_verified_bytes", 16384),
    ] {
        let mut edited = proof.clone();
        number(&mut edited, field, length);
        assert!(
            prior
                .verify_interpreter(&edited, &main, &flow, &plan, scenario)
                .unwrap_err()
                .contains(field)
        );
    }
    for index in [14, 37, 38, 39] {
        plan[index] ^= 1;
        assert!(
            prior
                .verify_interpreter(&proof, &main, &flow, &plan, scenario)
                .is_err()
        );
        plan[index] ^= 1;
    }
    string(
        &mut main,
        "next_correlation_hex",
        &word_hex(&[19, 0, 59, 60]),
    );
    assert!(
        prior
            .verify_interpreter(&proof, &main, &flow, &plan, scenario)
            .unwrap_err()
            .contains("observed executable successor")
    );
}

#[test]
fn interpreter_relro_rejects_a_forged_scalar_result_or_pending_invocation() {
    let (mut rows, plan, source, file) = fixture();
    let start = position(&rows, scenario, events[9], Some(1));
    let boundary = position(&rows, scenario, events[9], Some(24));
    let reply = position(&rows, scenario, events[10], Some(24));
    let verify = |rows: &[structured_record]| {
        let mut cursor = start;
        verify_flow(rows, &mut cursor, scenario, &plan, &source, &file)
    };
    let mut flow = verify(&rows).unwrap();
    number(&mut rows[reply], "copy_bytes", 1);
    assert!(verify(&rows).err().unwrap().contains("copy_bytes"));
    number(&mut rows[reply], "copy_bytes", 0);
    // Change RAX and the claimed scalar results together.
    let result = (-38i64) as u64;
    number(&mut rows[boundary], "result_bits", result);
    number(&mut rows[reply], "result_bits", result);
    let mut frame = reply_frame(&rows[reply], "frame_after_hex").unwrap();
    frame[0] = result;
    string(&mut rows[reply], "frame_after_hex", &frame_hex(&frame));
    assert!(verify(&rows).err().unwrap().contains("result_bits"));

    let prior = history(&rows, scenario);
    let main = &rows[position(&rows, scenario, executable_relro::event, None)];
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let pending = |flow: &flow| prior.verify_interpreter(&proof, main, flow, &plan, scenario);
    pending(&flow).unwrap();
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
        let saved = required_number(&flow.boundaries[24], events[9], field).unwrap();
        number(&mut flow.boundaries[24], field, saved ^ (1 << 35));
        assert!(pending(&flow).is_err(), "{field}");
        number(&mut flow.boundaries[24], field, saved);
    }
}
