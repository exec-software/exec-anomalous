use super::*;
use echo_tests::{extend_echo, resume_held, verify_prefix};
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

pub(super) fn change_scalar(rows: &mut [structured_record], query: usize, value: u64) {
    number(&mut rows[query], "result_bits", value);
    number(&mut rows[query + 1], "result_bits", value);
    let mut after = reply_frame(&rows[query + 1], "frame_after_hex").unwrap();
    after[0] = value;
    string(&mut rows[query + 1], "frame_after_hex", &frame_hex(&after));
}

#[test]
fn echo_break_query_must_repeat_the_interpreter_result_before_growth() {
    let (rows, plan, source, file) = fixture();
    let verify =
        |rows: &[structured_record]| verify_prefix(25, &transcript(rows), &plan, &source, &file);
    assert_eq!(rows.len(), 413);
    verify(&rows).unwrap();
    assert!(verify(&rows[..327]).is_err());
    let query = position(&rows, 25, events[9], Some(29));
    for value in [0, 0x4000_9000, 0x4002_b000, 0x1_4000_a000, (-38i64) as u64] {
        let mut bad = rows.clone();
        change_scalar(&mut bad, query, value);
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
        |rows: &[structured_record]| verify_prefix(25, &transcript(rows), &plan, &source, &file);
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

pub(super) fn refusal_fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, plan, source, file) = fixture();
    let mut lane = extend_echo(&rows, 26, 31, 4, 51);
    let at = position(&lane, 26, events[9], Some(30));
    let mut end = resume_held(&lane, at, plan[15]);
    operation(
        &mut end,
        26,
        31,
        9,
        [0, 0x10_0000, 3, 0x22, 0xffff_ffff, 0],
        (-38i64) as u64,
        false,
        None,
    );
    let rip = 0x1_0012_55ec;
    let rsp = 0x7fff_0000_fac0;
    for (key, value) in [
        ("fs_base", tls::fs_base),
        ("syscall_instruction", rip - 2),
        ("instruction_pointer", rip),
        ("rcx", rip),
        ("stack_pointer", rsp),
    ] {
        number(&mut end[2], key, value);
    }
    let mut frame = reply_frame(&end[3], "frame_before_hex").unwrap();
    for (slot, value) in [
        (1, 0),
        (2, rip),
        (4, 0x7fff_0000_fad0),
        (11, 0x22),
        (12, 0x7fff_0000_fb60),
        (13, 0x10_0000),
        (14, 0),
        (17, rip),
        (20, rsp),
    ] {
        frame[slot] = value;
    }
    for key in ["frame_before_hex", "frame_after_hex"] {
        string(&mut end[3], key, &frame_hex(&frame));
    }
    lane.splice(at..at + 2, end);
    rows.extend(lane);
    (rows, plan, source, file)
}

#[test]
fn echo_refused_growth_returns_the_unchanged_break_before_mmap() {
    let (rows, plan, source, file) = refusal_fixture();
    let verify =
        |rows: &[structured_record]| verify_prefix(26, &transcript(rows), &plan, &source, &file);
    assert_eq!(rows.len(), 501);
    verify(&rows).unwrap();
    assert!(verify(&rows[..413]).is_err());
    let growth = position(&rows, 26, events[9], Some(30));
    for value in [0, 0x4002_b000, u64::MAX, (-12i64) as u64, 0x1_4000_a000] {
        let mut bad = rows.clone();
        change_scalar(&mut bad, growth, value);
        assert!(verify(&bad).err().unwrap().contains("initial break"));
    }
    // An invented reply for both calls must still disagree with startup.
    let mut bad = rows.clone();
    change_scalar(&mut bad, growth - 2, 0x4002_b000);
    change_scalar(&mut bad, growth, 0x4002_b000);
    assert!(verify(&bad).err().unwrap().contains("initial break"));
    let mut bad = rows.clone();
    bad[growth + 1].insert(
        "correlation_hex".into(),
        rows[growth - 1]["correlation_hex"].clone(),
    );
    assert!(verify(&bad).is_err());
}

#[test]
fn echo_mmap_after_refusal_is_an_exact_suspended_request() {
    let (rows, plan, source, file) = refusal_fixture();
    let verify =
        |rows: &[structured_record]| verify_prefix(26, &transcript(rows), &plan, &source, &file);
    let held = position(&rows, 26, events[9], Some(31));
    for (field, slot, value) in [
        ("arg0", 6, 0x4000_a000),
        ("arg1", 5, 0x2_1000),
        ("arg2", 3, 7),
        ("arg3", 9, 0x32),
        ("arg4", 7, u64::MAX),
        ("arg5", 8, 4096),
    ] {
        let mut bad = rows.clone();
        number(&mut bad[held], field, value);
        let mut frame = reply_frame(&bad[held + 1], "frame_before_hex").unwrap();
        frame[slot] = value;
        for key in ["frame_before_hex", "frame_after_hex"] {
            string(&mut bad[held + 1], key, &frame_hex(&frame));
        }
        assert!(verify(&bad).err().unwrap().contains("observed libc"));
    }
    let mut bad = rows.clone();
    flag(&mut bad[held], "returned_to_caller", true);
    assert!(verify(&bad).is_err());
    let mut bad = rows.clone();
    number(&mut bad[held], "result_bits", 0x1_4000_2000);
    assert!(verify(&bad).is_err());
}
