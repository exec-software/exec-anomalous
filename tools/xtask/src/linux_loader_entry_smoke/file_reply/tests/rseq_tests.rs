use super::*;
use execute_tests::word_hex;
use owned_rw_tests::position;
use zero::words;

const scenario: u64 = 17;

/// Preserve all prior lifetimes, including each suspended predecessor.
pub(super) fn extend_lane(
    records: &[structured_record],
    next_lane: u64,
    pending: u64,
    added_calls: u64,
    queries: u64,
) -> Vec<structured_record> {
    let previous = pending - 1;
    let start = position(records, next_lane - 1, events[8], None);
    let mut lane = records[start..].to_vec();
    for row in &mut lane {
        number(row, "scenario", next_lane);
    }
    for field in ["incarnation", "caller_generation", "veil_generation"] {
        let previous = required_number(&lane[0], events[8], field).unwrap();
        number(&mut lane[0], field, previous + 1);
    }
    for name in [
        close::event,
        owned_rw::event,
        tls::event,
        tid::event,
        robust_list::event,
    ]
    .into_iter()
    .chain((next_lane >= 19).then_some(relro::event))
    .chain((next_lane >= 20).then_some(executable_relro::event))
    .chain((next_lane >= 21).then_some(interpreter_relro::event))
    {
        let at = position(&lane, next_lane, name, None);
        let mut report = words::<10>(&lane[at], name, "service_before_hex").unwrap();
        report[1] = next_lane;
        string(&mut lane[at], "service_before_hex", &word_hex(&report));
    }
    let service = position(&lane, next_lane, service_event, None);
    number(&mut lane[service], "active_request_sequence", pending);
    number(&mut lane[service], "acknowledged_sequence", previous);
    let magic = u64::from_le_bytes(*b"ANFSPR01");
    string(
        &mut lane[service],
        "report_hex",
        &word_hex(&[
            magic,
            next_lane,
            pending,
            previous,
            16,
            0,
            0,
            0,
            u64::MAX,
            0,
        ]),
    );
    let containment = position(&lane, next_lane, containment_event, None);
    number(&mut lane[containment], "pending_sequence", pending);
    number(&mut lane[containment], "last_committed_sequence", previous);
    let passed = position(&lane, next_lane, events[18], None);
    let native = required_number(&lane[passed], events[18], "native_calls").unwrap();
    for (field, value) in [
        ("raw_calls", pending),
        ("caller_returns", previous),
        ("native_calls", native + added_calls),
        ("context_queries", queries),
    ] {
        number(&mut lane[passed], field, value);
    }
    lane
}

pub(super) fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut records, plan, source, file) = robust_list_tests::fixture();
    let mut lane = extend_lane(&records, scenario, 22, 4, 33);
    let prior = &lane[position(&lane, scenario, robust_list::event, None)];
    let correlation = words::<4>(prior, robust_list::event, "next_correlation_hex").unwrap();
    let at = position(&lane, scenario, events[9], Some(21));
    let request = boundary_invocation(&lane[at]).unwrap();
    let mut operations = Vec::new();
    operation(
        &mut operations,
        scenario,
        21,
        334,
        request.arguments(),
        (-38i64) as u64,
        true,
        None,
    );
    number(&mut operations[0], "fs_base", tls::fs_base);
    string(
        &mut operations[1],
        "correlation_hex",
        &word_hex(&correlation),
    );
    operation(
        &mut operations,
        scenario,
        22,
        10,
        [4297064448, 16384, 1, 1610848928, 1610848928, 0],
        (-38i64) as u64,
        false,
        None,
    );
    number(&mut operations[2], "fs_base", tls::fs_base);
    lane.splice(at..at + 2, operations);

    records.extend(lane);
    (records, plan, source, file)
}

#[test]
fn rseq_refusal_resumes_the_loader_exactly_once() {
    let (mut records, plan, source, file) = fixture();
    assert_eq!(records.len(), 748);
    let verify = |rows: &[structured_record]| {
        verify_lifetimes(&transcript(rows), &plan, &source, &file, faults, 18)
    };
    verify(&records).unwrap();
    assert!(verify(&records[..position(&records, scenario, events[8], None)]).is_err());

    let passed = position(&records, scenario, events[18], None);
    let native = required_number(&records[passed], events[18], "native_calls").unwrap();
    number(&mut records[passed], "native_calls", native + 1);
    assert!(verify(&records).err().unwrap().contains("native_calls"));
    number(&mut records[passed], "native_calls", native);
    let pending = position(&records, scenario, events[9], Some(22));
    flag(&mut records[pending], "returned_to_caller", true);
    assert!(
        verify(&records)
            .err()
            .unwrap()
            .contains("post-mapping observation")
    );
    flag(&mut records[pending], "returned_to_caller", false);

    // Substitute the complete earlier suspended rseq frame: the boundary has
    // identical -ENOSYS bits but no committed reply and no resumed loader.
    let previous = position(&records, 16, events[9], Some(21));
    let mut suspended = records[previous..previous + 2].to_vec();
    for row in &mut suspended {
        number(row, "scenario", scenario);
    }
    records.splice(pending - 2..pending + 2, suspended);
    assert!(verify(&records).err().unwrap().contains("sequence"));
}

#[test]
fn rseq_rejects_copy_uncommitted_reply_and_coherent_wrong_results() {
    let (mut records, plan, source, file) = fixture();
    let start = position(&records, scenario, events[9], Some(1));
    let boundary = position(&records, scenario, events[9], Some(21));
    let reply = position(&records, scenario, events[10], Some(21));
    let verify = |rows: &[structured_record]| {
        let mut cursor = start;
        verify_flow(rows, &mut cursor, scenario, &plan, &source, &file)
    };
    verify(&records).unwrap();
    number(&mut records[reply], "copy_bytes", 1);
    assert!(verify(&records).err().unwrap().contains("copy_bytes"));
    number(&mut records[reply], "copy_bytes", 0);
    flag(&mut records[reply], "committed", false);
    assert!(verify(&records).err().unwrap().contains("committed"));
    flag(&mut records[reply], "committed", true);
    let mut frame = reply_frame(&records[reply], "frame_after_hex").unwrap();
    for result in [0, (-22i64) as u64, u64::from((-38i32) as u32)] {
        number(&mut records[boundary], "result_bits", result);
        number(&mut records[reply], "result_bits", result);
        frame[0] = result;
        string(&mut records[reply], "frame_after_hex", &frame_hex(&frame));
        assert!(verify(&records).err().unwrap().contains("result_bits"));
    }
}

#[test]
fn rseq_requires_the_robust_list_seal_and_exact_mprotect_successor() {
    let (records, plan, source, file) = fixture();
    let mut cursor = position(&records, scenario, events[9], Some(1));
    let mut flow = verify_flow(&records, &mut cursor, scenario, &plan, &source, &file).unwrap();
    let prior = &records[position(&records, scenario, robust_list::event, None)];
    rseq::verify(prior, &flow).unwrap();
    for field in [
        "number", "arg0", "arg1", "arg2", "arg3", "arg4", "arg5", "fs_base",
    ] {
        let original = required_number(&flow.boundaries[21], events[9], field).unwrap();
        number(&mut flow.boundaries[21], field, original ^ 1);
        assert!(rseq::verify(prior, &flow).is_err(), "{field}");
        number(&mut flow.boundaries[21], field, original);
    }
    let stale = words::<4>(prior, robust_list::event, "correlation_hex").unwrap();
    string(&mut flow.replies[20], "correlation_hex", &word_hex(&stale));
    assert!(
        rseq::verify(prior, &flow)
            .unwrap_err()
            .contains("acknowledged robust-list")
    );
}
