use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 18;
const arguments: [u64; 6] = [0x1_0020_0000, 0x4000, 1, 0x6003_9aa0, 0x6003_9aa0, 0];

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = rseq_tests::fixture();
    let mut lane = rseq_tests::extend_lane(&records, scenario, 23, 9, 35);
    let previous = &lane[position(&lane, scenario, events[10], Some(21))];
    let prior = words::<4>(previous, events[10], "correlation_hex").unwrap();
    let current = [19, 0, 51, 52];
    let mut operations = Vec::new();
    operation(&mut operations, scenario, 22, 10, arguments, 0, true, None);
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(&mut operations[1], "correlation_hex", &word_hex(&current));
    operation(
        &mut operations,
        scenario,
        23,
        10,
        [1073762304, 4096, 1, 1610846944, 1610846944, 4295211456],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    let at = position(&lane, scenario, events[9], Some(22));
    lane.splice(at..at + 2, operations);

    let written = position(&lane, scenario, write::event, None);
    let mut endpoints = words::<20>(&lane[written], write::event, "paths_terminal_hex").unwrap();
    let mut before = [0; 24];
    for (page, path) in before.chunks_exact_mut(4).enumerate() {
        path.copy_from_slice(&endpoints[8..12]);
        path[3] += page as u64 * 4096;
    }
    // A historical Dirty bit must survive the protection change.
    before[3] |= 0x60;
    let mut after = before;
    for path in after[..16].chunks_exact_mut(4) {
        path[3] &= !2;
    }
    let mut terminal = after;
    terminal[7] |= 0x20;
    terminal[23] |= 0x60;
    endpoints[8..12].copy_from_slice(&terminal[..4]);
    endpoints[12..16].copy_from_slice(&terminal[20..]);
    string(
        &mut lane[written],
        "paths_terminal_hex",
        &word_hex(&endpoints),
    );
    let zero_index = position(&lane, scenario, zero::event, None);
    let mut zero_paths = words::<24>(&lane[zero_index], zero::event, "paths_terminal_hex").unwrap();
    zero_paths[4..8].copy_from_slice(&terminal[..4]);
    string(
        &mut lane[zero_index],
        "paths_terminal_hex",
        &word_hex(&zero_paths),
    );

    let mut proof = record(relro::event, scenario);
    let digest = linux_loader_entry_artifact::fnv64(&file[0x1ff000..0x205000]);
    for (key, value) in [
        ("sequence", 22),
        ("next_sequence", 23),
        ("base", arguments[0]),
        ("byte_length", 0x4000),
        ("caller_root", caller_root),
        ("candidate_root", 0x2000),
        ("fs_base", tls::fs_base),
        ("result_bits", 0),
        ("protected_pages", 4),
        ("writable_pages", 2),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
        ("verified_bytes", 0x6000),
        ("before_fnv64", digest),
        ("after_fnv64", digest),
        ("terminal_fnv64", digest),
        ("invalidations", 1),
    ] {
        number(&mut proof, key, value);
    }
    let mut request = [0; 10];
    request[..3].copy_from_slice(&[u64::from_le_bytes(*b"ANVR\x01\0\x50\0"), 22, 10]);
    request[3..9].copy_from_slice(&arguments);
    for (key, value) in [
        ("previous_correlation_hex", word_hex(&prior)),
        ("correlation_hex", word_hex(&current)),
        ("next_correlation_hex", word_hex(&[19, 0, 53, 54])),
        ("request_hex", word_hex(&request)),
        (
            "service_before_hex",
            word_hex(&[
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                22,
                21,
                16,
                0,
                0,
                0,
                u64::MAX,
                0,
            ]),
        ),
        ("paths_before_hex", word_hex(&before)),
        ("paths_after_hex", word_hex(&after)),
        ("paths_terminal_hex", word_hex(&terminal)),
    ] {
        string(&mut proof, key, &value);
    }
    for key in ["committed", "bytes_preserved", "mapping_released"] {
        flag(&mut proof, key, true);
    }
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn relro_extends_the_real_reply_chain_once() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 815);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 19)
    };
    verify(&records).unwrap();
    let proof = position(&records, scenario, relro::event, None);
    let removed = records.remove(proof);
    assert!(verify(&records).is_err());
    records.insert(proof, removed);
    let previous = position(&records, 17, write::event, None);
    let last = position(&records, scenario, write::event, None);
    // The former terminal sample has to remain writable until scenario 18.
    let mut early = words::<20>(&records[previous], write::event, "paths_terminal_hex").unwrap();
    early[11] &= !2;
    string(
        &mut records[previous],
        "paths_terminal_hex",
        &word_hex(&early),
    );
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("writable terminal")
    );
    early[11] |= 2;
    string(
        &mut records[previous],
        "paths_terminal_hex",
        &word_hex(&early),
    );
    string(&mut records[last], "paths_terminal_hex", &word_hex(&early));
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("writable terminal")
    );
}

#[test]
fn relro_requires_all_six_paths_and_exactly_four_write_bit_removals() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let original = &records[position(&records, scenario, write::event, None)];
    let anonymous = &records[position(&records, scenario, owned_rw::event, None)];
    let mut proof = records[position(&records, scenario, relro::event, None)].clone();
    proof.remove("scenario");
    let verify = |row: &structured_record| relro::verify(row, original, anonymous, &flow, scenario);
    verify(&proof).unwrap();
    for field in ["paths_before_hex", "paths_after_hex", "paths_terminal_hex"] {
        let mut paths = words::<24>(&proof, relro::event, field).unwrap();
        for index in 0..24 {
            for bit in [2, 0x1000, 1 << 63] {
                paths[index] ^= bit;
                string(&mut proof, field, &word_hex(&paths));
                assert!(verify(&proof).is_err(), "{field} {index} {bit:#x}");
                paths[index] ^= bit;
            }
        }
        string(&mut proof, field, &word_hex(&paths));
    }
    let mut terminal = words::<24>(&proof, relro::event, "paths_terminal_hex").unwrap();
    // A protected page cannot gain Dirty, and an existing Dirty cannot clear.
    for index in [3, 7, 11, 15] {
        terminal[index] ^= 0x40;
        string(&mut proof, "paths_terminal_hex", &word_hex(&terminal));
        assert!(verify(&proof).is_err());
        terminal[index] ^= 0x40;
    }
    terminal[19] |= 0x60;
    string(&mut proof, "paths_terminal_hex", &word_hex(&terminal));
    verify(&proof).unwrap();
    // Reject a coherent replacement of an interior frame across all phases.
    for field in ["paths_before_hex", "paths_after_hex", "paths_terminal_hex"] {
        let mut paths = words::<24>(&proof, relro::event, field).unwrap();
        paths[11] += 4096;
        string(&mut proof, field, &word_hex(&paths));
    }
    assert!(verify(&proof).unwrap_err().contains("six original private"));
}

#[test]
fn relro_requires_an_unchanged_extent_and_a_fresh_sealed_reply() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let original = &records[position(&records, scenario, write::event, None)];
    let anonymous = &records[position(&records, scenario, owned_rw::event, None)];
    let mut proof = records[position(&records, scenario, relro::event, None)].clone();
    proof.remove("scenario");
    let verify = |row: &structured_record| relro::verify(row, original, anonymous, &flow, scenario);
    verify(&proof).unwrap();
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
        assert!(verify(&edited).is_err(), "{key}");
    }
    let stale = words::<4>(&proof, relro::event, "correlation_hex").unwrap();
    string(&mut proof, "next_correlation_hex", &word_hex(&stale));
    assert!(verify(&proof).is_err());
}

#[test]
fn relro_requires_a_zero_scalar_reply_and_unchanged_pending_registers() {
    let (mut records, plan, source, file) = fixture();
    let start = position(&records, scenario, events[9], Some(1));
    let boundary = position(&records, scenario, events[9], Some(22));
    let reply = position(&records, scenario, events[10], Some(22));
    let verify = |rows: &[structured_record]| {
        let mut cursor = start;
        verify_flow(rows, &mut cursor, scenario, &plan, &source, &file)
    };
    let mut flow = verify(&records).unwrap();
    number(&mut records[reply], "copy_bytes", 1);
    assert!(verify(&records).err().unwrap().contains("copy_bytes"));
    number(&mut records[reply], "copy_bytes", 0);
    // Replace RAX and both claimed results coherently.
    let result = (-38i64) as u64;
    number(&mut records[boundary], "result_bits", result);
    number(&mut records[reply], "result_bits", result);
    let mut frame = reply_frame(&records[reply], "frame_after_hex").unwrap();
    frame[0] = result;
    string(&mut records[reply], "frame_after_hex", &frame_hex(&frame));
    assert!(verify(&records).err().unwrap().contains("result_bits"));

    let original = &records[position(&records, scenario, write::event, None)];
    let anonymous = &records[position(&records, scenario, owned_rw::event, None)];
    let mut proof = records[position(&records, scenario, relro::event, None)].clone();
    proof.remove("scenario");
    let pending = |flow: &flow| relro::verify(&proof, original, anonymous, flow, scenario);
    pending(&flow).unwrap();
    for field in [
        "number", "arg0", "arg1", "arg2", "arg3", "arg4", "arg5", "fs_base",
    ] {
        let saved = required_number(&flow.boundaries[22], events[9], field).unwrap();
        number(&mut flow.boundaries[22], field, saved ^ 1);
        assert!(pending(&flow).is_err(), "{field}");
        number(&mut flow.boundaries[22], field, saved);
    }
}
