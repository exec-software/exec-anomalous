use super::*;
use break_tests::change_scalar;
use execute_tests::word_hex;
use owned_rw_tests::position;

const first: u64 = 29;
const pointer: u64 = 0x1_8000_1000;
const status: u64 = 0x7fff_0000_fb30;

// Edit the synthetic caller, including both suspended frames and the
// corresponding journal request when the operation publishes data.
fn set_registers(
    lane: &mut [structured_record],
    scenario: u64,
    seq: u64,
    registers: &[(usize, u64)],
) {
    let at = position(lane, scenario, events[9], Some(seq));
    let mut before = reply_frame(&lane[at + 1], "frame_before_hex").unwrap();
    for &(slot, value) in registers {
        before[slot] = value;
    }
    for (slot, key) in [
        (0, "number"),
        (2, "rcx"),
        (3, "arg2"),
        (5, "arg1"),
        (6, "arg0"),
        (7, "arg4"),
        (8, "arg5"),
        (9, "arg3"),
        (10, "r11"),
        (17, "instruction_pointer"),
        (20, "stack_pointer"),
    ] {
        number(&mut lane[at], key, before[slot]);
    }
    number(&mut lane[at], "syscall_instruction", before[17] - 2);
    string(&mut lane[at + 1], "frame_before_hex", &frame_hex(&before));
    if boolean(&lane[at], events[9], "returned_to_caller").unwrap() {
        before[0] = required_number(&lane[at], events[9], "result_bits").unwrap();
        let request = boundary_invocation(&lane[at]).unwrap();
        for row in &mut lane[..] {
            if row.contains_key("request_hex")
                && required_number(row, event(row).unwrap(), "sequence").ok() == Some(seq)
            {
                string(row, "request_hex", &hex(&request.encode()));
            }
        }
    }
    string(&mut lane[at + 1], "frame_after_hex", &frame_hex(&before));
}

fn generation(lane: &mut [structured_record], value: u64) {
    for row in lane {
        for (key, field) in row.iter_mut() {
            if key.ends_with("correlation_hex")
                && let json_scalar::string(text) = field
            {
                text.replace_range(..16, &word_hex(&[value]));
            }
        }
    }
}

// Keep the shared startup journals and mapping ownership. Replay them
// under the independent cat entry, RELRO page, break and saved registers.
fn fixture() -> (
    Vec<structured_record>,
    [u64; plan_word_count],
    Vec<u8>,
    Vec<u8>,
) {
    let (mut rows, mut plan, source, file) = stdout_tests::write_fixture();
    let write = rows[position(&rows, 29, stdout_write::event, None)].clone();
    rows.truncate(position(&rows, 29, events[8], None));
    rows.drain(8..position(&rows, 28, events[8], None));
    plan[5] = 0x7fff_0000_fea0;
    plan[12] = 0x4000_3ac0;
    plan[15] = 0x4000_b000;
    plan[25] = 0x4000_9000;
    {
        let scenario = 28;
        let start = position(&rows, scenario, events[8], None);
        let stop = position(&rows, scenario, events[18], None);
        let lane = &mut rows[start..=stop];
        for (key, value) in [
            ("user_pages", 85),
            ("initial_rsp", plan[5]),
            ("main_entry", plan[12]),
            ("break_start", plan[15]),
        ] {
            number(&mut lane[0], key, value);
        }
        for seq in [1, 29, 30] {
            let at = position(lane, scenario, events[9], Some(seq));
            change_scalar(lane, at, plan[15]);
        }
        for (seq, name, key, value) in [
            (23, executable_relro::event, "base", plan[25]),
            (25, stack_limit::event, "address", 0x7fff_0000_faa0),
            (27, libc_startup::clock_event, "address", 0x7fff_0000_f990),
            (28, libc_startup::clock_event, "address", 0x7fff_0000_f990),
        ] {
            let i = position(lane, scenario, name, Some(seq));
            number(&mut lane[i], key, value);
        }
        set_registers(lane, scenario, 23, &[(6, plan[25])]);
        set_registers(
            lane,
            scenario,
            25,
            &[(9, 0x7fff_0000_faa0), (20, 0x7fff_0000_fa98)],
        );
        for seq in 26..=28 {
            let mut updates = vec![(4, 0x7fff_0000_f9c0), (9, 0x1_001a_7f50)];
            if seq != 28 {
                updates.push((11, 0x7fff_0000_fa78));
            }
            if seq == 26 {
                updates.push((20, 0x7fff_0000_f990));
            } else {
                updates.extend([
                    (1, 0x7fff_0000_f990),
                    (5, 0x7fff_0000_f990),
                    (20, 0x7fff_0000_f988),
                ]);
            }
            set_registers(lane, scenario, seq, &updates);
        }
        for seq in [29, 30] {
            set_registers(
                lane,
                scenario,
                seq,
                &[(4, 0x7fff_0000_f8f0), (20, 0x7fff_0000_f8c8)],
            );
        }
        set_registers(
            lane,
            scenario,
            30,
            &[(1, 0x4002_c000), (6, 0x4002_c000), (11, plan[15])],
        );
        set_registers(
            lane,
            scenario,
            31,
            &[
                (4, 0x7fff_0000_f8c0),
                (12, 0x7fff_0000_f950),
                (20, 0x7fff_0000_f8b0),
            ],
        );
        set_registers(
            lane,
            scenario,
            32,
            &[
                (1, 0x7fff_0000_ffd6),
                (3, 0x1_0020_4240),
                (4, 0x7fff_0000_fd80),
                (5, status),
                (7, 0),
                (8, 0),
                (9, 0x4000_71a5),
                (10, 0x246),
                (11, 0x4000_7cb4),
                (12, 0x4000_71a5),
                (13, 0x4000_9aa0),
                (14, 0),
                (19, 0x246),
                (20, 0x7fff_0000_fa88),
            ],
        );
        {
            let i = position(lane, scenario, stdout_stat::event, None);
            number(&mut lane[i], "address", status);
            set_registers(
                lane,
                scenario,
                33,
                &[
                    (0, 5),
                    (1, 0),
                    (2, 0x1_0011_765b),
                    (3, 0xfff),
                    (4, 0x7fff_0000_fd80),
                    (5, status),
                    (6, 0),
                    (7, 0),
                    (8, 0),
                    (9, 0x4000_71a5),
                    (10, 0x246),
                    (11, 1),
                    (12, 0x4000_71a5),
                    (13, 0x2_0000),
                    (14, 0),
                    (17, 0x1_0011_765b),
                    (19, 0x246),
                    (20, 0x7fff_0000_fa88),
                ],
            );
        }
    }
    let mut base = rows.split_off(8);
    for scenario in first..=37 {
        for row in &mut base {
            number(row, "scenario", scenario - 1);
        }
        number(&mut base[0], "incarnation", scenario);
        let mut lane = cat_lane(&base, &write, scenario);
        generation(&mut lane, scenario - 28);
        rows.extend(lane);
    }
    (rows, plan, source, file)
}

fn cat_lane(
    base: &[structured_record],
    write: &structured_record,
    scenario: u64,
) -> Vec<structured_record> {
    let last = scenario.min(36) + 5;
    // Measured native calls beyond the shared startup, including rejected
    // probes. The repeated exit copies nine fewer stdout bytes.
    let calls = [18, 22, 40, 59, 63, 67, 71, 75, 66][scenario as usize - 29];
    let mut lane = echo_tests::extend_echo(base, scenario, last, calls, 2 * last - 11);
    let bytes = if scenario == 37 {
        b"Cat\n".as_slice()
    } else {
        b"alpha\0\xffomega\n"
    };
    let count = bytes.len() as u64;
    let at = position(&lane, scenario, events[9], Some(33));
    let mut steps = echo_tests::resume_held(&lane, at, 0);
    for seq in 34..=last {
        let (syscall, args, rip, sp, flags, saved) = match seq {
            34 => (
                221,
                [0, 0, 0, 2, 0, 0],
                0x1_0011_b7fe,
                0x7fff_0000_fa88,
                0x246,
                [0, 0x7fff_0000_fd80, 1, 0x4000_71a5, 131072, 0],
            ),
            35 | 37 => (
                0,
                [0, pointer, 131072, 1, 0x1_0020_4b20, 0],
                0x1_0011_bd31,
                0x7fff_0000_fa58,
                0x246,
                [131072, 0x7fff_0000_fa80, 131072, pointer, 0, 0],
            ),
            36 => (
                1,
                [1, pointer, count, 1, 0x1_0020_4b20, 0],
                0x1_0011_c844,
                0x7fff_0000_fa48,
                0x202,
                [131072, 0x7fff_0000_fa80, count, pointer, count, 0],
            ),
            38 => (
                3,
                [0, 0xffd20, u64::MAX - 4095, 1, pointer - 4080, 0],
                0x1_0011_69c4,
                0x7fff_0000_fa88,
                0x202,
                [131072, 0x7fff_0000_fd80, 0, pointer, 131072, 0],
            ),
            39 | 40 => (
                3,
                [seq - 38, 1, 0x1_0020_2ee0, 1, 0, 0],
                0x1_0011_c8db,
                0x7fff_0000_fc68,
                0x297,
                [
                    if seq == 39 {
                        0x1_0020_55c0
                    } else {
                        0x1_0020_54e0
                    },
                    0x7fff_0000_fc90,
                    0,
                    0x1_0020_3030,
                    0,
                    0x1_0020_5fc0,
                ],
            ),
            41 => (
                231,
                [
                    0,
                    (-120i64) as u64,
                    231,
                    0x7fff_0000_fc4f,
                    0x7fff_0000_fcb8,
                    0,
                ],
                0x1_000e_e31d,
                0x7fff_0000_fd18,
                0x206,
                [0x1_0020_5fa8, 0x7fff_0000_fd70, 2, 0, 0, 0x1_0020_5fc0],
            ),
            _ => unreachable!(),
        };
        let returned = seq < last;
        let result = if !returned && seq != 41 {
            (-38i64) as u64
        } else if matches!(seq, 35 | 36) {
            count
        } else {
            0
        };
        let end = steps.len();
        operation(
            &mut steps, scenario, seq, syscall, args, result, returned, None,
        );
        number(&mut steps[end], "fs_base", tls::fs_base);
        flag(&mut steps[end], "linux_exit_observed", seq == 41);
        set_registers(
            &mut steps[end..],
            scenario,
            seq,
            &[
                (1, saved[0]),
                (2, rip),
                (4, saved[1]),
                (10, flags),
                (11, saved[2]),
                (12, saved[3]),
                (13, saved[4]),
                (14, saved[5]),
                (17, rip),
                (19, flags),
                (20, sp),
            ],
        );
        if returned {
            let reply = &mut steps[end + 1];
            string(
                reply,
                "correlation_hex",
                &word_hex(&[scenario - 28, 0, seq * 2 - 1, seq * 2]),
            );
            if seq == 36 {
                number(reply, "copy_sequence", seq);
                number(reply, "copy_address", pointer);
                number(reply, "copy_bytes", count);
                string(reply, "copy_hex", &hex(bytes));
                let passed = lane.last_mut().unwrap();
                for key in ["copy_attempts", "copy_successes"] {
                    let n = required_number(passed, events[18], key).unwrap();
                    number(passed, key, n + count);
                }
            }
        }
    }
    lane.splice(at..at + 2, steps);
    append_journals(&mut lane, write, scenario, last, bytes);
    lane
}

fn append_journals(
    lane: &mut Vec<structured_record>,
    write: &structured_record,
    scenario: u64,
    last: u64,
    bytes: &[u8],
) {
    let count = bytes.len() as u64;
    let status_record = lane[position(lane, scenario, stdout_stat::event, None)].clone();
    let mut metadata = metadata_fixture(count as usize);
    metadata[..8].fill(0);
    metadata[8..16].copy_from_slice(&2u64.to_le_bytes());
    metadata[24..28].copy_from_slice(&0o100400u32.to_le_bytes());
    metadata[28..32].copy_from_slice(&1000u32.to_le_bytes());
    metadata[32..36].copy_from_slice(&1000u32.to_le_bytes());
    for seq in [33, 35, 36, 41] {
        if seq > last || (seq == last && seq != 41) {
            continue;
        }
        let mut proof = match seq {
            33 => {
                let mut r = status_record.clone();
                string(&mut r, "event", cat::input_event);
                number(&mut r, "stage_token", seq);
                string(
                    &mut r,
                    "before_hex",
                    required_string(&status_record, stdout_stat::event, "after_hex").unwrap(),
                );
                for key in ["stage_bytes_hex", "after_hex"] {
                    string(&mut r, key, &hex(&metadata));
                }
                r
            }
            35 => {
                let h = position(lane, scenario, heap::event, None);
                let mut image = vec![0; 1 << 20];
                image[0] = 1;
                image[4096..4096 + bytes.len()].copy_from_slice(bytes);
                number(
                    &mut lane[h],
                    "terminal_nonzero_bytes",
                    1 + bytes.iter().filter(|b| **b != 0).count() as u64,
                );
                number(
                    &mut lane[h],
                    "terminal_fnv64",
                    linux_loader_entry_artifact::fnv64(&image),
                );
                string(&mut lane[h], "seam_hex", &hex(&image[4092..4100]));
                let mut r = status_record.clone();
                string(&mut r, "event", cat::read_event);
                r.remove("stack_base");
                r.remove("stack_bytes");
                number(&mut r, "heap_base", 0x1_8000_0000);
                number(&mut r, "heap_bytes", 1 << 20);
                number(&mut r, "stage_token", seq);
                string(&mut r, "before_hex", &"00".repeat(bytes.len()));
                for key in ["stage_bytes_hex", "after_hex"] {
                    string(&mut r, key, &hex(bytes));
                }
                r
            }
            36 => {
                let mut r = write.clone();
                number(&mut r, "read_attempts", count);
                string(&mut r, "bytes_hex", &hex(bytes));
                r
            }
            41 => {
                let mut r = record(process_exit::event, scenario);
                number(&mut r, "acknowledged_sequence", 40);
                number(&mut r, "status", 0);
                number(&mut r, "stage_token", 0);
                for key in ["accepted", "caller_retired", "veil_retired"] {
                    flag(&mut r, key, true);
                }
                flag(&mut r, "returned_to_caller", false);
                r
            }
            _ => unreachable!(),
        };
        let request =
            boundary_invocation(&lane[position(lane, scenario, events[9], Some(seq))]).unwrap();
        number(&mut proof, "scenario", scenario);
        number(&mut proof, "sequence", seq);
        string(&mut proof, "request_hex", &hex(&request.encode()));
        let pair = |n| word_hex(&[scenario - 28, 0, 2 * n - 1, 2 * n]);
        string(&mut proof, "correlation_hex", &pair(seq));
        if seq != 41 {
            number(&mut proof, "next_sequence", seq + 1);
            string(&mut proof, "previous_correlation_hex", &pair(seq - 1));
            string(&mut proof, "next_correlation_hex", &pair(seq + 1));
            let magic = u64::from_le_bytes(*b"ANFSPR01");
            string(
                &mut proof,
                "service_before_hex",
                &word_hex(&[magic, scenario, seq, seq - 1, 16, 0, 0, 0, u64::MAX, 0]),
            );
        }
        if matches!(seq, 35 | 36) {
            number(&mut proof, "address", pointer);
            number(&mut proof, "length", count);
            number(&mut proof, "result_bits", count);
        }
        lane.insert(position(lane, scenario, containment_event, None), proof);
    }
}

#[test]
fn cat_requires_both_complete_lifetimes_and_releases_only_the_last_capture() {
    let (rows, plan, source, file) = fixture();
    let verify =
        |rows: &[structured_record]| verify_cat(&transcript(rows), &plan, &source, &file, faults);
    assert_eq!(rows.len(), 966);
    assert_eq!(verify(&rows).unwrap().stdout, Some(b"Cat\n".to_vec()));
    let last = position(&rows, 37, events[8], None);
    assert!(verify(&rows[..last]).is_err());
    assert!(verify_echo(&transcript(&rows), &plan, &source, &file, faults).is_err());
    let mut bad = rows.clone();
    generation(&mut bad[last..], 8);
    assert!(verify(&bad).is_err());
}

#[test]
fn cat_rejects_coordinated_caller_edits_and_wrong_stream_order() {
    let (rows, plan, source, file) = fixture();
    let start = position(&rows, 37, events[8], None);
    let verify = |lane: &[structured_record]| {
        verify_program_flow(
            lane,
            &mut 1,
            37,
            &plan,
            &source,
            &file,
            program_profile::cat,
        )
    };
    verify(&rows[start..]).unwrap();
    for (seq, slot, wrong) in [
        (26, 9, 0x1_001a_7e80),
        (27, 5, 0x7fff_0000_fba0),
        (28, 20, 0x7fff_0000_fb98),
        (29, 4, 0x7fff_0000_fb00),
        (30, 6, 0x4002_b000),
        (31, 12, 0x7fff_0000_fb60),
        (32, 5, 0x7fff_0000_faf0),
        (32, 20, status - 8),
        (33, 6, 1),
        (33, 13, 0),
        (34, 9, 1),
        (35, 3, 4),
        (36, 3, 13),
        (37, 5, pointer + 4),
        (38, 6, 1),
        (39, 6, 2),
        (40, 6, 0),
        (41, 4, 0x7fff_0000_fd60),
    ] {
        let mut bad = rows[start..].to_vec();
        set_registers(&mut bad, 37, seq, &[(slot, wrong)]);
        assert!(verify(&bad).is_err(), "call {seq} slot {slot}");
    }
}

#[test]
fn cat_requires_every_byte_of_stdin_status_read_and_capture() {
    let (rows, plan, source, file) = fixture();
    for scenario in [36, 37] {
        let mut cursor = position(&rows, scenario, events[9], Some(1));
        let flow = verify_program_flow(
            &rows,
            &mut cursor,
            scenario,
            &plan,
            &source,
            &file,
            program_profile::cat,
        )
        .unwrap();
        let journal = |name| {
            let mut record = rows[position(&rows, scenario, name, None)].clone();
            record.remove("scenario");
            record
        };
        let stdout = journal(stdout_stat::event);
        let heap = journal(heap::event);
        let expected = if scenario == 36 {
            b"alpha\0\xffomega\n".as_slice()
        } else {
            b"Cat\n"
        };
        assert_eq!(flow.stdout.as_deref(), Some(expected));
        for (name, length) in [(cat::input_event, 144), (cat::read_event, expected.len())] {
            let record = journal(name);
            let check = |r: &structured_record| {
                if name == cat::input_event {
                    cat::verify_stdin(r, &stdout, &flow, &plan, scenario)
                } else {
                    cat::verify_read(r, &heap, &flow, &plan, scenario)
                }
            };
            check(&record).unwrap();
            for i in 0..length {
                let mut bad = record.clone();
                let mut bytes = decode_hex(&record, name, "after_hex", length).unwrap();
                bytes[i] ^= 1;
                for field in ["after_hex", "stage_bytes_hex"] {
                    string(&mut bad, field, &hex(&bytes));
                    assert!(check(&bad).is_err(), "{name} {field} byte {i}");
                }
                let mut bad = record.clone();
                let mut before = decode_hex(&record, name, "before_hex", length).unwrap();
                before[i] ^= 1;
                string(&mut bad, "before_hex", &hex(&before));
                assert!(check(&bad).is_err(), "{name} previous byte {i}");
            }
        }
        let mut bad_heap = heap.clone();
        string(&mut bad_heap, "seam_hex", "0000000000000000");
        assert!(
            cat::verify_read(&journal(cat::read_event), &bad_heap, &flow, &plan, scenario).is_err()
        );
        for i in 0..expected.len() {
            let mut bad = flow.replies[35].clone();
            let mut bytes = expected.to_vec();
            bytes[i] ^= 1;
            string(&mut bad, "copy_hex", &hex(&bytes));
            assert!(stdout_write::verify_copy(&bad, program_profile::cat, scenario).is_err());
        }
        let at = position(&rows, scenario, events[9], Some(37));
        let mut incorrect = rows[at..=at + 1].to_vec();
        change_scalar(&mut incorrect, 0, expected.len() as u64);
        let frame = reply_frame(&incorrect[1], "frame_before_hex").unwrap();
        assert!(cat::verify_invocation(&incorrect[0], &frame, 37, true, scenario).is_err());
    }
}
