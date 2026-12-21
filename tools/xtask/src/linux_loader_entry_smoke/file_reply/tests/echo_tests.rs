use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 21;
const output: u64 = 0x7fff_0000_fa90;

fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, mut plan, source, file) = stack_limit_tests::fixture();
    let start = position(&rows, scenario, events[8], None);
    rows.drain(8..start);
    rows.remove(position(&rows, scenario, process_exit::event, None));
    plan[5] = 0x7fff_0000_fe90;
    plan[12] = 0x4000_3010;
    plan[15] = 0x4000_a000;
    plan[25] = 0x4000_8000;
    for (key, value) in [
        ("incarnation", 22),
        ("user_pages", 84),
        ("initial_rsp", plan[5]),
        ("main_entry", plan[12]),
        ("break_start", plan[15]),
    ] {
        number(&mut rows[8], key, value);
    }
    let at = position(&rows, scenario, events[9], Some(1));
    number(&mut rows[at], "result_bits", plan[15]);
    number(&mut rows[at + 1], "result_bits", plan[15]);
    let mut after = reply_frame(&rows[at + 1], "frame_after_hex").unwrap();
    after[0] = plan[15];
    string(&mut rows[at + 1], "frame_after_hex", &frame_hex(&after));
    for (seq, name, arg, slot, value, field) in [
        (23, executable_relro::event, "arg0", 6, plan[25], "base"),
        (25, stack_limit::event, "arg3", 9, output, "address"),
    ] {
        let at = position(&rows, scenario, events[9], Some(seq));
        number(&mut rows[at], arg, value);
        if seq == 25 {
            number(&mut rows[at], "stack_pointer", output - 8);
        }
        for key in ["frame_before_hex", "frame_after_hex"] {
            let mut frame = reply_frame(&rows[at + 1], key).unwrap();
            frame[slot] = value;
            if seq == 25 {
                frame[20] = output - 8;
            }
            string(&mut rows[at + 1], key, &frame_hex(&frame));
        }
        let proof = position(&rows, scenario, name, None);
        number(&mut rows[proof], field, value);
        let request = boundary_invocation(&rows[at]).unwrap();
        string(&mut rows[proof], "request_hex", &hex(&request.encode()));
    }
    // Reissue every synthetic correlation under one fresh scheduler.
    let mut correlations = std::collections::BTreeMap::new();
    for seq in 11..=26 {
        let (name, key) = if seq == 26 {
            (stack_limit::event, "next_correlation_hex")
        } else {
            (events[10], "correlation_hex")
        };
        let at = position(&rows, scenario, name, Some(seq.min(25)));
        let previous = words::<4>(&rows[at], name, key).unwrap();
        correlations.insert(word_hex(&previous), word_hex(&[1, 0, 2 * seq - 1, 2 * seq]));
    }
    for row in &mut rows {
        for (key, value) in row.iter_mut() {
            if key.ends_with("correlation_hex")
                && let json_scalar::string(text) = value
            {
                *text = correlations[&*text].clone();
            }
        }
    }
    let at = position(&rows, scenario, events[9], Some(26));
    let mut end = Vec::new();
    operation(
        &mut end,
        scenario,
        26,
        318,
        [0x1_0020_b178, 8, 1, 0x1_001a_7e80, 0, 0],
        (-38i64) as u64,
        false,
        None,
    );
    for (key, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", 0x1_000a_9e87),
        ("instruction_pointer", 0x1_000a_9e89),
        ("rcx", 0x1_000a_9e89),
        ("stack_pointer", 0x7fff_0000_fba0),
    ] {
        number(&mut end[0], key, value);
    }
    let mut frame = reply_frame(&end[1], "frame_before_hex").unwrap();
    for (slot, value) in [
        (1, 0x22),
        (2, 0x1_000a_9e89),
        (4, 0x7fff_0000_fbd0),
        (11, 0x7fff_0000_fc88),
        (12, 0),
        (13, 0x1_0020_5960),
        (14, 0),
        (17, 0x1_000a_9e89),
        (20, 0x7fff_0000_fba0),
    ] {
        frame[slot] = value;
    }
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut end[1], key, &frame_hex(&frame));
    }
    rows.splice(at..at + 2, end);
    (rows, plan, source, file)
}

#[test]
fn echo_requires_the_standalone_profile_and_a_held_getrandom() {
    let (rows, plan, source, file) = fixture();
    let verify =
        |rows: &[structured_record]| verify_echo(&transcript(rows), &plan, &source, &file, faults);
    assert_eq!(rows.len(), 84);
    verify(&rows).unwrap();
    assert!(super::verify(&transcript(&rows), &plan, &source, &file, faults).is_err());
    for (field, value) in [
        ("incarnation", 1),
        ("main_entry", 0x4000_19f0),
        ("initial_rsp", 0x7fff_0000_fea0),
        ("user_pages", 81),
    ] {
        let mut bad = rows.clone();
        number(&mut bad[8], field, value);
        assert!(verify(&bad).is_err(), "{field}");
    }
    let at = position(&rows, scenario, events[9], Some(26));
    for field in ["returned_to_caller", "linux_exit_observed"] {
        let mut bad = rows.clone();
        flag(&mut bad[at], field, true);
        assert!(verify(&bad).is_err(), "{field}");
    }
    let mut bad = rows.clone();
    let limits = position(&rows, scenario, stack_limit::event, None);
    string(
        &mut bad[limits],
        "next_correlation_hex",
        &word_hex(&[1, 0, 53, 54]),
    );
    assert!(verify(&bad).err().unwrap().contains("held successor"));
}

#[test]
fn echo_rejects_coordinated_register_and_suspended_frame_edits() {
    let (rows, plan, source, file) = fixture();
    let at = position(&rows, scenario, events[9], Some(26));
    for (index, key) in [
        (0, "number"),
        (1, ""),
        (3, "arg2"),
        (5, "arg1"),
        (6, "arg0"),
        (7, "arg4"),
        (8, "arg5"),
        (9, "arg3"),
        (20, "stack_pointer"),
    ] {
        let mut bad = rows.clone();
        let mut frame = reply_frame(&bad[at + 1], "frame_before_hex").unwrap();
        frame[index] ^= 1;
        for field in ["frame_before_hex", "frame_after_hex"] {
            string(&mut bad[at + 1], field, &frame_hex(&frame));
        }
        if !key.is_empty() {
            number(&mut bad[at], key, frame[index]);
        }
        let error = verify_echo(&transcript(&bad), &plan, &source, &file, faults)
            .err()
            .unwrap();
        assert!(
            error.contains("echo") || error.contains("stack_pointer"),
            "{key}: {error}"
        );
    }
}
