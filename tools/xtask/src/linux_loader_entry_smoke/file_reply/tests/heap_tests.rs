use super::*;
use break_tests::{change_scalar, refusal_fixture};
use echo_tests::{extend_echo, resume_held, verify_prefix};
use executable_relro_tests::history;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 27;
const base: u64 = 0x1_8000_0000;
const table: u64 = 0x90_0000;
const data: u64 = 0xa0_0000;
const nx: u64 = 1 << 63;

fn evidence(request: &structured_record) -> structured_record {
    let mut proof = record(heap::event, scenario);
    let mut image = vec![0; 1_048_576];
    let initial = linux_loader_entry_artifact::fnv64(&image);
    image[0] = 1;
    for (key, value) in [
        ("sequence", 31),
        ("next_sequence", 32),
        ("result_bits", base),
        ("base", base),
        ("byte_length", 1_048_576),
        ("verified_zero_bytes", 1_048_576),
        ("initial_fnv64", initial),
        ("terminal_fnv64", linux_loader_entry_artifact::fnv64(&image)),
        ("terminal_nonzero_bytes", 1),
        ("caller_root", caller_root),
        ("primary_root", 0x2000),
        ("candidate_root", table),
        ("table_base", table),
        ("data_base", data),
        ("added_data_frames", 256),
        ("added_table_frames", 4),
        ("added_active_leases", 2),
        ("added_bound_leases", 2),
        ("parent_slot", 6),
        ("entry_before", 0),
        ("installed_entry", table + 0x2207),
        ("parent_terminal", table + 0x2227),
        ("entry_after_detach", 0),
    ] {
        number(&mut proof, key, value);
    }
    for field in [
        "committed",
        "whole_tree_verified",
        "translations_invalidated",
        "terminal_release",
        "guard_copy_rejected",
    ] {
        flag(&mut proof, field, true);
    }
    let ready = [
        caller_pdpt,
        table + 0x2207,
        table + 0x3207,
        nx | (data + 0x207),
        caller_pdpt,
        table + 0x2207,
        table + 0x3207,
        nx | (data + 0xff207),
    ];
    let mut terminal = ready;
    for i in [1, 2, 3, 5, 6] {
        terminal[i] |= 0x20;
    }
    terminal[3] |= 0x40;
    let invocation = boundary_invocation(request).unwrap();
    for (field, value) in [
        ("prior_correlation_hex", word_hex(&[7, 0, 59, 60])),
        ("correlation_hex", word_hex(&[7, 0, 61, 62])),
        ("next_correlation_hex", word_hex(&[7, 0, 63, 64])),
        ("request_hex", hex(&invocation.encode())),
        (
            "service_before_hex",
            word_hex(&[
                u64::from_le_bytes(*b"ANFSPR01"),
                27,
                31,
                30,
                16,
                0,
                0,
                0,
                u64::MAX,
                0,
            ]),
        ),
        ("ready_paths_hex", word_hex(&ready)),
        ("terminal_paths_hex", word_hex(&terminal)),
        ("seam_hex", "00".repeat(8)),
    ] {
        string(&mut proof, field, &value);
    }
    proof
}

fn append_successor(end: &mut Vec<structured_record>) {
    operation(
        end,
        scenario,
        32,
        5,
        [
            1,
            0x7fff_0000_faf0,
            0x1_0020_2ee0,
            0,
            0x8002,
            0x201_0000_0001,
        ],
        (-38i64) as u64,
        false,
        None,
    );
    let rip = 0x1_0011_765b;
    let rsp = 0x7fff_0000_fae8;
    for (key, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", rip - 2),
        ("instruction_pointer", rip),
        ("rcx", rip),
        ("stack_pointer", rsp),
        ("r11", 0x297),
    ] {
        number(&mut end[2], key, value);
    }
    let mut frame = reply_frame(&end[3], "frame_before_hex").unwrap();
    for (slot, value) in [
        (1, 0x1_0020_55c0),
        (2, rip),
        (4, 0x7fff_0000_fbb0),
        (10, 0x297),
        (11, 0x1_0020_3030),
        (12, 9),
        (13, 0x7fff_0000_ffd8),
        (14, 9),
        (17, rip),
        (19, 0x297),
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
    let (mut rows, plan, source, file) = refusal_fixture();
    let mut lane = extend_echo(&rows, scenario, 32, 4, 53);
    let at = position(&lane, scenario, events[9], Some(31));
    let mut end = resume_held(&lane, at, base);
    let proof = evidence(&end[0]);
    append_successor(&mut end);
    lane.splice(at..at + 2, end);
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    rows.extend(lane);
    (rows, plan, source, file)
}

#[test]
fn echo_heap_requires_its_own_mapping_publication_and_successor() {
    let (rows, plan, source, file) = fixture();
    let verify = |rows: &[structured_record]| {
        verify_prefix(scenario, &transcript(rows), &plan, &source, &file)
    };
    assert_eq!(rows.len(), 592);
    verify(&rows).unwrap();
    assert!(verify(&rows[..501]).is_err());
    let at = position(&rows, scenario, events[9], Some(31));
    let proof = position(&rows, scenario, heap::event, None);
    let mut bad = rows.clone();
    bad.remove(proof);
    assert!(verify(&bad).is_err());
    for result in [0, owned_rw::base, base + 4096, (-12i64) as u64] {
        let mut bad = rows.clone();
        change_scalar(&mut bad, at, result);
        number(&mut bad[proof], "result_bits", result);
        number(&mut bad[proof], "base", result);
        assert!(verify(&bad).is_err());
    }
    let mut bad = rows.clone();
    flag(&mut bad[at + 2], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
    for (key, slot, value) in [
        ("arg0", 6, 2),
        ("arg1", 5, 0x7fff_0000_faf8),
        ("arg5", 8, 1),
        ("", 13, 0x7fff_0000_ffe0),
    ] {
        let mut bad = rows.clone();
        if !key.is_empty() {
            number(&mut bad[at + 2], key, value);
        }
        let mut frame = reply_frame(&bad[at + 3], "frame_before_hex").unwrap();
        frame[slot] = value;
        for field in ["frame_before_hex", "frame_after_hex"] {
            string(&mut bad[at + 3], field, &frame_hex(&frame));
        }
        assert!(verify(&bad).err().unwrap().contains("echo"));
    }
    for key in [
        "raw_calls",
        "caller_returns",
        "context_queries",
        "native_calls",
    ] {
        let mut bad = rows.clone();
        let passed = bad.last_mut().unwrap();
        let value = required_number(passed, events[18], key).unwrap();
        number(passed, key, value - 1);
        assert!(verify(&bad).is_err(), "{key}");
    }
}

#[test]
fn echo_heap_binds_adjacent_correlations_paths_leases_and_release() {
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
    let find = |name| &rows[position(&rows, scenario, name, None)];
    let mut proof = find(heap::event).clone();
    proof.remove("scenario");
    let proof = &proof;
    let verify = |record: &structured_record| {
        heap::verify(
            record,
            &history(&rows, scenario),
            find(executable_relro::event),
            find(interpreter_relro::event),
            &flow,
            &plan,
            scenario,
        )
    };
    verify(proof).unwrap();
    let mut changed = proof.clone();
    let mut image = vec![0; 1_048_576];
    image[4096] = 1;
    string(&mut changed, "seam_hex", "0000000001000000");
    number(&mut changed, "terminal_nonzero_bytes", 1);
    assert!(verify(&changed).is_err());
    number(
        &mut changed,
        "terminal_fnv64",
        linux_loader_entry_artifact::fnv64(&image),
    );
    verify(&changed).unwrap();
    for (field, value) in [
        ("verified_zero_bytes", 1_048_575),
        ("initial_fnv64", 0),
        ("terminal_nonzero_bytes", 0),
        (
            "terminal_fnv64",
            required_number(proof, heap::event, "initial_fnv64").unwrap(),
        ),
        ("added_data_frames", 255),
        ("added_table_frames", 3),
        ("entry_after_detach", 0x2207),
        ("parent_slot", 5),
        ("parent_terminal", table + 0x2267),
        ("terminal_nonzero_bytes", 1_048_577),
    ] {
        let mut bad = proof.clone();
        number(&mut bad, field, value);
        assert!(verify(&bad).is_err(), "{field}");
    }
    for field in [
        "committed",
        "terminal_release",
        "whole_tree_verified",
        "translations_invalidated",
        "guard_copy_rejected",
    ] {
        let mut bad = proof.clone();
        flag(&mut bad, field, false);
        assert!(verify(&bad).is_err(), "{field}");
    }
    for field in [
        "prior_correlation_hex",
        "correlation_hex",
        "next_correlation_hex",
        "service_before_hex",
        "request_hex",
        "seam_hex",
    ] {
        let mut bad = proof.clone();
        let mut edited = required_string(proof, heap::event, field)
            .unwrap()
            .to_owned();
        edited.replace_range(..2, "ff");
        string(&mut bad, field, &edited);
        assert!(verify(&bad).is_err(), "{field}");
    }
    for field in ["ready_paths_hex", "terminal_paths_hex"] {
        for (slot, bit) in [
            (0, 4096),
            (1, 4096),
            (2, 0x40),
            (3, nx),
            (3, 0x20),
            (3, 0x40),
            (7, 4096),
        ] {
            let mut bad = proof.clone();
            let mut path = words::<8>(proof, heap::event, field).unwrap();
            path[slot] ^= bit;
            string(&mut bad, field, &word_hex(&path));
            assert!(verify(&bad).is_err(), "{field} {slot}");
        }
    }
    // Retarget both leaves consistently. Neither a prior lease nor the
    // candidate's own tables may serve as the heap's physical backing.
    for alias in [
        table,
        0x700_000,
        0x710_000,
        0x83_0000,
        0x82_0000,
        caller_root,
        u64::MAX - 4095,
    ] {
        let mut bad = proof.clone();
        number(&mut bad, "data_base", alias);
        for field in ["ready_paths_hex", "terminal_paths_hex"] {
            let mut path = words::<8>(proof, heap::event, field).unwrap();
            path[3] = (path[3] & (nx | 0xfff)) | alias;
            path[7] = (path[7] & (nx | 0xfff)) | alias.wrapping_add(0xff000);
            string(&mut bad, field, &word_hex(&path));
        }
        assert!(verify(&bad).unwrap_err().contains("lease"));
    }
}
