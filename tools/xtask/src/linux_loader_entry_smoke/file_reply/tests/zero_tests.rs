use super::*;
use execute_tests::word_hex;

type fixture = (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
);
const base: u64 = 0x1_0020_6000;
const requested: u64 = 0xcd90;
const fresh: u64 = 0x500_000;
const snapshot: u64 = 0x600_000;
const nx: u64 = 1 << 63;
const latest: [u64; 4] = [19, 0, 37, 38];

fn step(records: &[structured_record], name: &str, sequence: Option<u64>) -> usize {
    records
        .iter()
        .position(|record| {
            event(record).unwrap() == name
                && required_number(record, name, "scenario").unwrap() == 11
                && sequence
                    .is_none_or(|seq| required_number(record, name, "sequence").unwrap() == seq)
        })
        .unwrap()
}

fn words<const N: usize>(r: &structured_record, field: &str) -> [u64; N] {
    let bytes = decode_hex(r, event(r).unwrap(), field, 8 * N).unwrap();
    core::array::from_fn(|i| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap()))
}

pub(super) fn new_fixture(rx: bool) -> fixture {
    let (mut records, plan, source, file) = write_tests::fixture_with_site(rx);
    let start = records
        .iter()
        .position(|r| {
            event(r).unwrap() == events[8]
                && required_number(r, events[8], "scenario").unwrap() == 10
        })
        .unwrap();
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", 11);
    }
    for (field, value) in [
        ("incarnation", 412),
        ("caller_generation", 12),
        ("veil_generation", 12),
    ] {
        number(&mut lane[0], field, value);
    }
    let mut phases = Vec::new();
    operation(
        &mut phases,
        11,
        15,
        9,
        [base, requested, 3, 0x32, 0xffff_ffff, 0],
        base,
        true,
        None,
    );
    string(&mut phases[1], "correlation_hex", &word_hex(&latest));
    operation(
        &mut phases,
        11,
        16,
        u64::MAX,
        [201, 202, 203, 204, 205, 206],
        (-38i64) as u64,
        false,
        None,
    );
    if rx {
        for (field, value) in [
            ("syscall_instruction", 0x1_0002_8040),
            ("instruction_pointer", 0x1_0002_8042),
            ("rcx", 0x1_0002_8042),
        ] {
            number(&mut phases[2], field, value);
        }
        let mut frame = reply_frame(&phases[3], "frame_before_hex").unwrap();
        frame[2] = 0x1_0002_8042;
        frame[17] = 0x1_0002_8042;
        for field in ["frame_before_hex", "frame_after_hex"] {
            string(&mut phases[3], field, &frame_hex(&frame));
        }
    }
    let reply = phases[1].clone();
    let old = step(&lane, events[9], Some(15));
    lane.splice(old..old + 2, phases);
    for row in &mut lane {
        let name = event(row).unwrap();
        if name == service_event {
            number(row, "active_request_sequence", 16);
            number(row, "acknowledged_sequence", 15);
            string(
                row,
                "report_hex",
                &word_hex(&[
                    u64::from_le_bytes(*b"ANFSPR01"),
                    11,
                    16,
                    15,
                    10,
                    1,
                    3,
                    1,
                    832,
                    0,
                ]),
            );
        } else if name == containment_event {
            number(row, "pending_sequence", 16);
            number(row, "last_committed_sequence", 15);
        } else if name == events[18] {
            let calls = required_number(row, name, "native_calls").unwrap();
            number(row, "raw_calls", 16);
            number(row, "caller_returns", 15);
            number(row, "context_queries", 22);
            number(row, "native_calls", calls + 14);
        }
    }
    let writable_index = step(&lane, write::event, None);
    let writable = &mut lane[writable_index];
    let old_paths = words::<20>(writable, "paths_ready_hex");
    let mut terminal_paths = words::<20>(writable, "paths_terminal_hex");
    terminal_paths[19] = nx | fresh | 0x207;
    string(writable, "paths_terminal_hex", &word_hex(&terminal_paths));
    let original = required_number(writable, write::event, "terminal_destination_fnv64").unwrap();
    let hash = required_number(writable, write::event, "source_fnv64").unwrap();
    let mut evidence = record(zero::event, 11);
    for (key, value) in [
        ("sequence", 15),
        ("next_sequence", 16),
        ("write_epoch", 2),
        ("epoch", 3),
        ("caller_root", caller_root),
        ("candidate_root", 0x2000),
        ("base", base),
        ("byte_length", requested),
        ("rounded_byte_length", 0xd000),
        ("confirmed_pages", 13),
        ("replaced_pages", 2),
        ("newly_populated_pages", 11),
        ("fresh_physical_base", fresh),
        ("snapshot_physical_base", snapshot),
        ("verified_zero_bytes", 0xd000),
        ("verified_snapshot_bytes", 0x6000),
        ("verified_source_bytes", file.len() as u64),
        ("source_fnv64", hash),
        ("original_before_fnv64", original),
        ("original_destination_fnv64", original),
        ("terminal_original_destination_fnv64", original),
        ("invalidations", 2),
        ("attempts", 7),
        ("rejections", 6),
        ("completion_rejections", 3),
    ] {
        number(&mut evidence, key, value);
    }
    for key in [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "immutable_bytes_preserved",
        "snapshot_preserved",
        "scratch_cleared",
        "terminal_release",
    ] {
        flag(&mut evidence, key, true);
    }
    let mut displaced = [0; 8];
    displaced[..4].copy_from_slice(&old_paths[16..20]);
    displaced[4..].copy_from_slice(&old_paths[16..20]);
    displaced[7] += 4096;
    let mut paths = [0; 24];
    paths[..8].copy_from_slice(&old_paths[4..12]);
    for (path, offset) in paths[8..]
        .chunks_exact_mut(4)
        .zip([0, 0x1000, 0x2000, 0xc000])
    {
        path[..3].copy_from_slice(&old_paths[8..11]);
        path[3] = (fresh + offset) | nx | 0x207;
    }
    for (field, data) in [
        ("write_correlation_hex", word_hex(&[19, 0, 35, 36])),
        ("correlation_hex", word_hex(&latest)),
        (
            "addresses_hex",
            word_hex(&[
                0x1_0002_8000,
                0x1_0020_0000,
                base,
                base + 0x1000,
                base + 0x2000,
                base + 0xc000,
            ]),
        ),
        ("displaced_paths_hex", word_hex(&displaced)),
        ("paths_ready_hex", word_hex(&paths)),
        ("paths_terminal_hex", word_hex(&paths)),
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
        string(&mut evidence, field, &data);
    }
    lane.insert(writable_index + 1, evidence);
    records.extend(lane);
    (records, plan, source, file)
}

fn verify(
    text: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
    fault_sites: [u64; 2],
) -> Result<run_evidence, String> {
    verify_lifetimes(text, plan, source, file, fault_sites, 12)
}

#[test]
fn requires_twelve_lifetimes_and_keeps_sequence_sixteen_opaque() {
    let (old, plan, source, file) = write_tests::fixture_with_site(false);
    assert!(verify(&transcript(&old), &plan, &source, &file, faults).is_err());
    for rx in [false, true] {
        let (records, plan, source, file) = new_fixture(rx);
        assert_eq!(records.len(), 404);
        verify(&transcript(&records), &plan, &source, &file, faults).unwrap();
        for syscall in [0, 3, 9, 60, u64::MAX] {
            let mut changed = records.clone();
            let boundary = step(&changed, events[9], Some(16));
            number(&mut changed[boundary], "number", syscall);
            let terminal = step(&changed, events[16], Some(16));
            for field in ["frame_before_hex", "frame_after_hex"] {
                let mut frame = reply_frame(&changed[terminal], field).unwrap();
                frame[0] = syscall;
                string(&mut changed[terminal], field, &frame_hex(&frame));
            }
            verify(&transcript(&changed), &plan, &source, &file, faults).unwrap();
        }
        let mut replied = records.clone();
        let boundary = step(&replied, events[9], Some(16));
        flag(&mut replied[boundary], "returned_to_caller", true);
        let reason = verify(&transcript(&replied), &plan, &source, &file, faults)
            .err()
            .unwrap();
        assert!(reason.contains("post-mapping observation"));
    }
}

#[test]
fn anonymous_requires_snapshot_full_zero_ownership_and_exact_frames() {
    let (records, plan, source, file) = new_fixture(false);
    let mut cursor = step(&records, events[9], Some(1));
    let flow = verify_flow(&records, &mut cursor, 11, &plan, &source, &file).unwrap();
    let mut zero = records[step(&records, zero::event, None)].clone();
    zero.remove("scenario");
    let mut writable = records[step(&records, write::event, None)].clone();
    writable.remove("scenario");
    zero::verify(&zero, &writable, &flow, &file).unwrap();
    let mapped = mapping_boundary(&flow).unwrap();
    for (field, value) in [("arg1", 0xd000), ("arg3", 0x812), ("arg4", u64::MAX)] {
        let mut changed = flow.boundaries[14].clone();
        number(&mut changed, field, value);
        assert!(
            zero::verify_return(&changed, mapped, &file).is_err(),
            "{field}"
        );
    }
    for field in zero.keys() {
        let mut changed = zero.clone();
        changed.remove(field);
        assert!(
            zero::verify(&changed, &writable, &flow, &file).is_err(),
            "missing {field}"
        );
    }
    for (field, value) in [
        ("verified_zero_bytes", requested),
        ("verified_snapshot_bytes", 0x5000),
        ("replaced_pages", 3),
        ("epoch", 2),
        ("terminal_original_destination_fnv64", 0),
        ("original_destination_fnv64", 0),
        ("snapshot_physical_base", fresh + 0xc000),
        ("fresh_physical_base", 0x100000 + 0x207000),
    ] {
        let mut changed = zero.clone();
        number(&mut changed, field, value);
        assert!(
            zero::verify(&changed, &writable, &flow, &file).is_err(),
            "{field}"
        );
    }
    for flag_name in [
        "snapshot_preserved",
        "terminal_release",
        "immutable_bytes_preserved",
    ] {
        let mut changed = zero.clone();
        flag(&mut changed, flag_name, false);
        assert!(
            zero::verify(&changed, &writable, &flow, &file).is_err(),
            "{flag_name}"
        );
    }
    let mut changed = zero.clone();
    string(&mut changed, "correlation_hex", &word_hex(&[19, 0, 35, 36]));
    assert!(zero::verify(&changed, &writable, &flow, &file).is_err());
    let mut changed = zero.clone();
    let mut frame = words::<22>(&changed, "frame_after_hex");
    frame[13] ^= 1;
    string(&mut changed, "frame_after_hex", &word_hex(&frame));
    assert!(zero::verify(&changed, &writable, &flow, &file).is_err());
    for (field, slot, bit) in [
        ("paths_ready_hex", 23, nx),
        ("paths_ready_hex", 15, 1 << 6),
        ("paths_terminal_hex", 10, 0x1000),
        ("displaced_paths_hex", 7, 2),
        ("displaced_paths_hex", 7, 0x1000),
    ] {
        let mut changed = zero.clone();
        let mut path = if field == "displaced_paths_hex" {
            words::<8>(&changed, field).to_vec()
        } else {
            words::<24>(&changed, field).to_vec()
        };
        path[slot] ^= bit;
        string(&mut changed, field, &word_hex(&path));
        assert!(
            zero::verify(&changed, &writable, &flow, &file).is_err(),
            "{field}/{slot}"
        );
    }
}
