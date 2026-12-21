use super::*;
use echo_tests::{clock_fixture, extend_echo};
use execute_tests::word_hex;
use owned_rw_tests::position;

fn sample(proof: &mut structured_record, tick: u64, ns: u64) {
    number(proof, "tick", tick);
    number(proof, "elapsed_ns", ns);
    let bytes = word_hex(&[ns / 1_000_000_000, ns % 1_000_000_000]);
    for key in ["stage_bytes_hex", "after_hex"] {
        string(proof, key, &bytes);
    }
}

fn append_clock(rows: &mut Vec<structured_record>, scenario: u64) {
    let seq = scenario + 4;
    let mut lane = extend_echo(rows, scenario, seq + 1, 22, 45 + 2 * (scenario - 23));
    let at = position(&lane, scenario, events[9], Some(seq));
    let correlation = |n| word_hex(&[scenario - 20, 0, n * 2 - 1, n * 2]);
    let mut end = Vec::new();
    operation(&mut end, scenario, seq, 228, [0; 6], 0, true, None);
    end[0] = lane[at].clone();
    number(&mut end[0], "result_bits", 0);
    flag(&mut end[0], "returned_to_caller", true);
    let mut frame = reply_frame(&lane[at + 1], "frame_before_hex").unwrap();
    string(&mut end[1], "frame_before_hex", &frame_hex(&frame));
    frame[0] = 0;
    string(&mut end[1], "frame_after_hex", &frame_hex(&frame));
    string(&mut end[1], "correlation_hex", &correlation(seq));
    if scenario == 23 {
        for row in &lane[at..at + 2] {
            let mut held = row.clone();
            number(&mut held, "sequence", seq + 1);
            end.push(held);
        }
        frame[0] = 228;
        frame[11] = 0x1234_0000_0000;
        for key in ["frame_before_hex", "frame_after_hex"] {
            string(&mut end[3], key, &frame_hex(&frame));
        }
    } else {
        assert_eq!(scenario, 24);
        let arena = 0x1_0020_4b20;
        operation(
            &mut end,
            scenario,
            seq + 1,
            12,
            [0, arena, arena, 1, 0x2_1000, 0],
            (-38i64) as u64,
            false,
            None,
        );
        let rip = 0x1_0011_da4b;
        let rsp = 0x7fff_0000_fad8;
        for (key, value) in [
            ("fs_base", tls::fs_base),
            ("syscall_instruction", rip - 2),
            ("instruction_pointer", rip),
            ("rcx", rip),
            ("stack_pointer", rsp),
        ] {
            number(&mut end[2], key, value);
        }
        let mut saved = reply_frame(&end[3], "frame_before_hex").unwrap();
        for (index, value) in [
            (1, 0x2_1000),
            (2, rip),
            (4, 0x7fff_0000_fb00),
            (11, 0),
            (12, 0x1_0020_bd70),
            (13, arena),
            (14, 0x1_0020_4ac0),
            (17, rip),
            (20, rsp),
        ] {
            saved[index] = value;
        }
        for key in ["frame_before_hex", "frame_after_hex"] {
            string(&mut end[3], key, &frame_hex(&saved));
        }
    }
    lane.splice(at..at + 2, end);
    let mut proof = lane[position(&lane, scenario, stack_limit::event, None)].clone();
    string(&mut proof, "event", echo::clock_event);
    for (key, value) in [
        ("sequence", seq),
        ("next_sequence", seq + 1),
        ("address", 0x7fff_0000_fba0),
        ("stage_token", seq),
        ("clock_rejections", 3),
    ] {
        number(&mut proof, key, value);
    }
    let request = boundary_invocation(&lane[at]).unwrap();
    string(&mut proof, "request_hex", &hex(&request.encode()));
    let magic = u64::from_le_bytes(*b"ANFSPR01");
    string(
        &mut proof,
        "service_before_hex",
        &word_hex(&[magic, scenario, seq, seq - 1, 16, 0, 0, 0, u64::MAX, 0]),
    );
    for (key, n) in [
        ("previous_correlation_hex", seq - 1),
        ("correlation_hex", seq),
        ("next_correlation_hex", seq + 1),
    ] {
        string(&mut proof, key, &correlation(n));
    }
    sample(&mut proof, 12_345, 123_451_862_331);
    if scenario == 24 {
        string(&mut proof, "before_hex", &word_hex(&[123, 451_862_331]));
    }
    lane.insert(position(&lane, scenario, containment_event, None), proof);
    rows.extend(lane);
}

#[test]
fn echo_clock_requires_exact_pit_conversion_and_staged_timespec() {
    let (mut rows, plan, source, file) = clock_fixture();
    append_clock(&mut rows, 23);
    let verify = |rows: &[structured_record]| {
        verify_for(
            &transcript(rows),
            &plan,
            &source,
            &file,
            faults,
            program_profile::echo,
            21..24,
        )
    };
    assert_eq!(rows.len(), 243);
    verify(&rows).unwrap();
    let i = position(&rows, 23, echo::clock_event, None);
    for (tick, ns) in [
        (0, 0),
        (1, 10_000_150),
        (100, 1_000_015_085),
        (1_844_646_579_563, 18_446_744_073_700_169_798),
    ] {
        sample(&mut rows[i], tick, ns);
        verify(&rows).unwrap();
        sample(&mut rows[i], tick, ns + 1);
        assert!(verify(&rows).err().unwrap().contains("elapsed_ns"));
    }
    sample(&mut rows[i], 1_844_646_579_564, 0);
    assert!(verify(&rows).err().unwrap().contains("native clock range"));
    sample(&mut rows[i], 1, 10_000_150);
    for key in ["stage_bytes_hex", "after_hex"] {
        string(&mut rows[i], key, &word_hex(&[0, 10_000_151]));
    }
    assert!(verify(&rows).err().unwrap().contains("timespec"));
}

#[test]
fn echo_requires_two_fresh_clock_replies_and_a_held_break_query() {
    let (mut rows, plan, source, file) = clock_fixture();
    append_clock(&mut rows, 23);
    append_clock(&mut rows, 24);
    let verify =
        |rows: &[structured_record]| verify_echo(&transcript(rows), &plan, &source, &file, faults);
    assert_eq!(rows.len(), 327);
    verify(&rows).unwrap(); // Equal samples are valid on a coarse clock.
    assert!(verify(&rows[..243]).is_err());
    let previous = position(&rows, 23, echo::clock_event, Some(27));
    let first = position(&rows, 24, echo::clock_event, Some(27));
    let second = position(&rows, 24, echo::clock_event, Some(28));
    sample(&mut rows[second], 12_346, 123_461_862_482);
    verify(&rows).unwrap();
    let mut bad = rows.clone();
    sample(&mut bad[previous], 12_346, 123_461_862_482);
    assert!(verify(&bad).err().unwrap().contains("across lifetimes"));
    let mut bad = rows.clone();
    sample(&mut bad[second], 1, 10_000_150);
    assert!(verify(&bad).err().unwrap().contains("backwards"));
    let mut bad = rows.clone();
    bad.swap(first, second);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    bad.remove(first);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    bad[second] = bad[first].clone();
    assert!(verify(&bad).is_err());
    for key in [
        "before_hex",
        "correlation_hex",
        "next_correlation_hex",
        "previous_correlation_hex",
        "request_hex",
        "service_before_hex",
        "stage_token",
        "stage_bytes_hex",
    ] {
        let mut bad = rows.clone();
        bad[second].insert(key.into(), rows[first][key].clone());
        assert!(verify(&bad).is_err(), "{key}");
    }
    for key in [
        "stage_cleared",
        "scratch_cleared",
        "committed",
        "rejections_preserved",
    ] {
        let mut bad = rows.clone();
        flag(&mut bad[second], key, false);
        assert!(verify(&bad).is_err(), "{key}");
    }
    let at = position(&rows, 24, events[9], Some(29));
    let mut bad = rows.clone();
    flag(&mut bad[at], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    number(&mut bad[at], "arg0", plan[15]);
    let mut saved = reply_frame(&bad[at + 1], "frame_before_hex").unwrap();
    saved[6] = plan[15];
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut bad[at + 1], key, &frame_hex(&saved));
    }
    assert!(verify(&bad).err().unwrap().contains("observed libc"));
}
