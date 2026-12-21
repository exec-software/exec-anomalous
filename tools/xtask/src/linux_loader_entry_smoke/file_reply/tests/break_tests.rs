use super::*;
use echo_tests::{extend_echo, resume_held};
use owned_rw_tests::position;

fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, plan, source, file) = clock_tests::break_fixture();
    let mut lane = extend_echo(&rows, 25, 30, 4, 49);
    let at = position(&lane, 25, events[9], Some(29));
    let mut end = resume_held(&lane, at, plan[15]);
    // The same wrapper enters again with a requested address in RDI and RBX.
    let mut held = lane[at].clone();
    number(&mut held, "sequence", 30);
    number(&mut held, "arg0", 0x4002_b000);
    number(&mut held, "arg2", 0x1_0020_bd70);
    number(&mut held, "r11", 0x206);
    let mut terminal = lane[at + 1].clone();
    number(&mut terminal, "sequence", 30);
    let mut frame = reply_frame(&terminal, "frame_before_hex").unwrap();
    for (index, value) in [
        (1, 0x4002_b000),
        (3, 0x1_0020_bd70),
        (6, 0x4002_b000),
        (10, 0x206),
        (11, plan[15]),
        (19, 0x206),
    ] {
        frame[index] = value;
    }
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut terminal, key, &frame_hex(&frame));
    }
    end.extend([held, terminal]);
    lane.splice(at..at + 2, end);
    rows.extend(lane);
    (rows, plan, source, file)
}

#[test]
fn echo_break_query_must_repeat_the_interpreter_result_before_growth() {
    let (rows, plan, source, file) = fixture();
    let verify =
        |rows: &[structured_record]| verify_echo(&transcript(rows), &plan, &source, &file, faults);
    assert_eq!(rows.len(), 413);
    verify(&rows).unwrap();
    assert!(verify(&rows[..327]).is_err());
    let query = position(&rows, 25, events[9], Some(29));
    for value in [0, 0x4000_9000, 0x4002_b000, 0x1_4000_a000, (-38i64) as u64] {
        let mut bad = rows.clone();
        number(&mut bad[query], "result_bits", value);
        number(&mut bad[query + 1], "result_bits", value);
        let mut after = reply_frame(&bad[query + 1], "frame_after_hex").unwrap();
        after[0] = value;
        string(&mut bad[query + 1], "frame_after_hex", &frame_hex(&after));
        assert!(verify(&bad).err().unwrap().contains("initial break"));
    }
    let mut bad = rows.clone();
    bad[query + 1].insert(
        "correlation_hex".into(),
        rows[query - 1]["correlation_hex"].clone(),
    );
    assert!(verify(&bad).is_err());
    for (field, value) in [
        ("native_calls", 1054),
        ("context_queries", 48),
        ("caller_returns", 30),
    ] {
        let mut bad = rows.clone();
        number(bad.last_mut().unwrap(), field, value);
        assert!(verify(&bad).is_err(), "{field}");
    }
}

#[test]
fn echo_growth_request_keeps_the_returned_break_and_remains_suspended() {
    let (rows, plan, source, file) = fixture();
    let verify =
        |rows: &[structured_record]| verify_echo(&transcript(rows), &plan, &source, &file, faults);
    let held = position(&rows, 25, events[9], Some(30));
    for (slot, value) in [(1, 0x4002_a000), (6, plan[15]), (11, 0x4002_b000)] {
        let mut bad = rows.clone();
        if slot == 6 {
            number(&mut bad[held], "arg0", value);
        }
        let mut before = reply_frame(&bad[held + 1], "frame_before_hex").unwrap();
        before[slot] = value;
        for key in ["frame_before_hex", "frame_after_hex"] {
            string(&mut bad[held + 1], key, &frame_hex(&before));
        }
        assert!(verify(&bad).err().unwrap().contains("echo"));
    }
    let mut bad = rows.clone();
    number(&mut bad[held], "result_bits", 0x4002_b000);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    flag(&mut bad[held], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
}
