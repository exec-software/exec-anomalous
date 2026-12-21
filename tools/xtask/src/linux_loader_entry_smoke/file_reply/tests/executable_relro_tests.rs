use super::*;
use executable_relro::event as name;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 19;
const arguments: [u64; 6] = [
    0x4000_5000,
    4096,
    1,
    0x6003_92e0,
    0x6003_92e0,
    0x1_0003_b9c0,
];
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
    let (mut records, mut plan, source, file) = relro_tests::fixture();
    plan[25..28].copy_from_slice(&[0x4000_5000, 2, 3]);
    let mut lane = rseq_tests::extend_lane(&records, scenario, 24, 9, 37);
    let mut proof = lane[position(&lane, scenario, relro::event, None)].clone();
    let prior = words::<4>(&proof, relro::event, "correlation_hex").unwrap();
    let current = words::<4>(&proof, relro::event, "next_correlation_hex").unwrap();
    let mut operations = Vec::new();
    operation(&mut operations, scenario, 23, 10, arguments, 0, true, None);
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        24,
        10,
        [1610833920, 8192, 1, 1610844848, 1610844848, 0],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    let at = position(&lane, scenario, events[9], Some(23));
    lane.splice(at..at + 2, operations);

    string(&mut proof, "event", name);
    proof.remove("candidate_root");
    flag(&mut proof, "restored", true);
    let digest = linux_loader_entry_artifact::fnv64(&[0x19; 8192]);
    for (key, value) in [
        ("sequence", 23),
        ("next_sequence", 24),
        ("base", arguments[0]),
        ("byte_length", 4096),
        ("protected_pages", 1),
        ("writable_pages", 1),
        ("verified_bytes", 8192),
        ("before_fnv64", digest),
        ("after_fnv64", digest),
        ("terminal_fnv64", digest),
    ] {
        number(&mut proof, key, value);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 23, 10]);
    request[3..9].copy_from_slice(&arguments);
    let report = [
        u64::from_le_bytes(*b"ANFSPR01"),
        19,
        23,
        22,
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
        ("next_correlation_hex", word_hex(&[19, 0, 55, 56])),
        ("request_hex", word_hex(&request)),
        ("service_before_hex", word_hex(&report)),
    ] {
        string(&mut proof, key, &value);
    }
    let nx = 1 << 63;
    let before = [
        caller_pdpt,
        0x80_2227,
        0x80_3207,
        nx | 0x82_0267,
        caller_pdpt,
        0x80_2227,
        0x80_3207,
        nx | 0x82_1207,
    ];
    let mut after = before;
    after[3] &= !2;
    let mut terminal = after;
    terminal[2] |= 0x20;
    terminal[6] |= 0x20;
    terminal[7] |= 0x60;
    let mut restored = terminal;
    restored[3] |= 2;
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

pub(super) fn history(
    rows: &[structured_record],
    scenario_id: u64,
) -> executable_relro::history<'_> {
    let find = |event| &rows[position(rows, scenario_id, event, None)];
    executable_relro::history {
        write: find(write::event),
        zero: find(zero::event),
        anonymous: find(owned_rw::event),
        libc: find(relro::event),
    }
}

#[test]
fn executable_relro_requires_the_twentieth_lifetime_and_one_more_reply() {
    let (mut rows, plan, source, file) = fixture();
    assert_eq!(rows.len(), 885);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 20)
    };
    verify(&rows).unwrap();
    assert!(verify(&rows[..815]).is_err());
    let proof = position(&rows, scenario, name, None);
    let removed = rows.remove(proof);
    assert!(verify(&rows).is_err());
    rows.insert(proof, removed);
    let reply = position(&rows, scenario, events[10], Some(23));
    number(&mut rows[reply], "copy_bytes", 1);
    assert!(verify(&rows).err().unwrap().contains("copy_bytes"));
    number(&mut rows[reply], "copy_bytes", 0);
    let pending = position(&rows, scenario, events[9], Some(24));
    flag(&mut rows[pending], "returned_to_caller", true);
    assert!(
        verify(&rows)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );
}

#[test]
fn executable_relro_requires_the_exact_reduction_and_restoration_on_both_pages() {
    let (rows, plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let prior = history(&rows, scenario);
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let verify = |row: &structured_record| prior.verify(row, &flow, &plan, scenario);
    verify(&proof).unwrap();
    for field in path_fields {
        let mut paths = words::<8>(&proof, name, field).unwrap();
        for i in 0..8 {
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
    // An internally consistent replacement cannot claim retained storage.
    for data in [
        0,
        0x2000,
        0x100000,
        0x501000,
        0x605000,
        0x703000,
        0x710000,
        caller_root,
        0xffff_f000,
    ] {
        let mut altered = proof.clone();
        for field in path_fields {
            let mut paths = words::<8>(&proof, name, field).unwrap();
            for (index, physical) in [(3, data), (7, data + 4096)] {
                paths[index] = (paths[index] & !zero::physical_frame(paths[index])) | physical;
            }
            string(&mut altered, field, &word_hex(&paths));
        }
        assert!(verify(&altered).unwrap_err().contains("lease"), "{data:x}");
    }
}

#[test]
fn executable_relro_links_the_closed_report_to_the_held_libc_successor() {
    let (rows, mut plan, source, file) = fixture();
    let mut cursor = position(&rows, scenario, events[9], Some(1));
    let flow = verify_flow(&rows, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let mut prior = history(&rows, scenario);
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    prior.verify(&proof, &flow, &plan, scenario).unwrap();
    for (key, field) in &proof {
        let mut edited = proof.clone();
        match field {
            json_scalar::number(value) => {
                number(&mut edited, key, value.parse::<u64>().unwrap() ^ 1)
            }
            json_scalar::boolean(_) => flag(&mut edited, key, false),
            json_scalar::string(value) => {
                let mut altered = value.clone();
                altered.replace_range(..1, if value.starts_with('0') { "1" } else { "0" });
                string(&mut edited, key, &altered);
            }
            json_scalar::null => unreachable!(),
        }
        assert!(
            prior.verify(&edited, &flow, &plan, scenario).is_err(),
            "{key}"
        );
    }
    for index in 25..28 {
        plan[index] ^= 1;
        assert!(prior.verify(&proof, &flow, &plan, scenario).is_err());
        plan[index] ^= 1;
    }
    let mut libc = prior.libc.clone();
    string(
        &mut libc,
        "next_correlation_hex",
        &word_hex(&[19, 0, 57, 58]),
    );
    prior.libc = &libc;
    assert!(
        prior
            .verify(&proof, &flow, &plan, scenario)
            .unwrap_err()
            .contains("observed libc successor")
    );
}

#[test]
fn executable_relro_rejects_a_forged_scalar_result_or_pending_invocation() {
    let (mut rows, plan, source, file) = fixture();
    let start = position(&rows, scenario, events[9], Some(1));
    let boundary = position(&rows, scenario, events[9], Some(23));
    let reply = position(&rows, scenario, events[10], Some(23));
    let verify = |rows: &[structured_record]| {
        let mut cursor = start;
        verify_flow(rows, &mut cursor, scenario, &plan, &source, &file)
    };
    let mut flow = verify(&rows).unwrap();
    // Change RAX and the claimed scalar results together.
    let result = (-38i64) as u64;
    number(&mut rows[boundary], "result_bits", result);
    number(&mut rows[reply], "result_bits", result);
    let mut frame = reply_frame(&rows[reply], "frame_after_hex").unwrap();
    frame[0] = result;
    string(&mut rows[reply], "frame_after_hex", &frame_hex(&frame));
    assert!(verify(&rows).err().unwrap().contains("result_bits"));

    let prior = history(&rows, scenario);
    let mut proof = rows[position(&rows, scenario, name, None)].clone();
    proof.remove("scenario");
    let pending = |flow: &flow| prior.verify(&proof, flow, &plan, scenario);
    pending(&flow).unwrap();
    for field in [
        "number", "arg0", "arg1", "arg2", "arg3", "arg4", "arg5", "fs_base",
    ] {
        let saved = required_number(&flow.boundaries[23], events[9], field).unwrap();
        number(&mut flow.boundaries[23], field, saved ^ (1 << 35));
        assert!(pending(&flow).is_err(), "{field}");
        number(&mut flow.boundaries[23], field, saved);
    }
}
