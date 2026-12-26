//! Verify both Android linker lifetimes. Keep this in the existing Rust xtask
//! oracle so both profiles use identical boot, SYSCALL and saved-frame checks.
use super::*;
use anomalous_veil_protocol::invocation;

const ready: &str = "kernel.android_linker_test.ready";
const boundary: &str = "kernel.android_linker_test.boundary";
const held: &str = "kernel.android_linker_test.held";
const fs_reply: &str = "kernel.android_linker_test.fs_reply";
const passed: &str = "kernel.android_linker_test.passed";

// Properties of the pinned image and stack. Offset 0xd8 locates Bionic's
// temporary stack-backed thread control block.
const entry_rsp: u64 = stack_end - 0x100;
const tcb: u64 = entry_rsp - 0xd8;
const arguments: [u64; 6] = [0x1002, tcb, 0, 0, 0, 0];

fn fields(
    record: &structured_record,
    event: &str,
    numbers: &[(&str, u64)],
    flags: &[(&str, bool)],
    strings: &[&str],
) -> Result<(), String> {
    let names = numbers
        .iter()
        .map(|(key, _)| *key)
        .chain(flags.iter().map(|(key, _)| *key))
        .chain(strings.iter().copied())
        .collect::<Vec<_>>();
    require_control_header(record, event, &names)?;
    for &(name, value) in numbers {
        require_number(record, event, name, value)?;
    }
    for &(name, value) in flags {
        require_bool(record, event, name, value)?;
    }
    Ok(())
}

pub(super) fn verify(
    transcript: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<run_evidence, String> {
    if transcript.len() > android_transcript_limit {
        return Err("Android linker transcript exceeds 16 KiB".into());
    }
    let mut lines = transcript.lines().filter(|s| !s.trim().is_empty());
    let mut next = |event: &str| -> Result<structured_record, String> {
        let line = lines.next().ok_or_else(|| format!("missing {event}"))?;
        if line.len() > 4096 {
            return Err(format!("{event} exceeds 4096 bytes"));
        }
        let record = json_parser::new(line.trim()).parse_record()?;
        require_string(&record, event, "event", event)?;
        Ok(record)
    };
    let boot = events[..8]
        .iter()
        .map(|e| next(e))
        .collect::<Result<Vec<_>, _>>()?;
    validate_scheduler_boot_records(&boot)?;
    if source.len() as u64 != plan[2]
        || linux_loader_entry_artifact::fnv64(source) != plan[3]
        || plan[4..6] != [0x6004_4000, entry_rsp]
        || plan[12..16] != [0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]
    {
        return Err("Android source or launch geometry differs from the retained plan".into());
    }
    let mut vendor = None;
    for scenario in 0..=1 {
        let launch = next(ready)?;
        let cpu = verify_launch(&launch, scenario, plan)?;
        if vendor
            .replace(cpu.to_owned())
            .is_some_and(|prior| prior != cpu)
        {
            return Err("Android CPU vendor changed across lifetimes".into());
        }
        // The kernel emits raw boundaries before the independent reply and
        // retirement witnesses. Only lifetime 1 may return from ARCH_SET_FS.
        let set_fs = next(boundary)?;
        let terminal = if scenario == 0 {
            set_fs
        } else {
            let getpid = next(boundary)?;
            verify_call(&set_fs, &next(fs_reply)?, scenario, 1, plan, source)?;
            getpid
        };
        verify_call(
            &terminal,
            &next(held)?,
            scenario,
            scenario + 1,
            plan,
            source,
        )?;
        verify_retirement(&next(passed)?, scenario)?;
    }
    if lines.next().is_some() {
        return Err("unexpected output after Android linker retirement".into());
    }
    Ok(run_evidence {
        stdout: None,
        total_frames: required_number(&boot[4], events[4], "total_frames")?,
        free_frames: required_number(&boot[4], events[4], "free_frames")?,
        unavailable_frames: required_number(&boot[4], events[4], "unavailable_frames")?,
    })
}

fn verify_launch<'a>(
    launch: &'a structured_record,
    scenario: u64,
    plan: &[u64; plan_word_count],
) -> Result<&'a str, String> {
    fields(
        launch,
        ready,
        &[
            ("scenario", scenario),
            ("incarnation", scenario + 1),
            ("caller_task", 1),
            ("caller_generation", 1),
            ("veil_task", 3),
            ("veil_generation", 1),
            ("tasks", 3),
            ("regions", 9),
            ("user_pages", 438),
            ("source_bytes", plan[2]),
            ("source_fnv64", plan[3]),
            ("file_source_bytes", 0),
            ("file_source_fnv64", 0),
            ("file_source_pages", 0),
            ("initial_rip", plan[4]),
            ("initial_rsp", plan[5]),
            ("main_entry", plan[12]),
            ("main_phdr", plan[13]),
            ("interpreter_bias", plan[14]),
            ("break_start", plan[15]),
        ],
        &[],
        &["source_kind", "policy", "cpu"],
    )?;
    require_string(launch, ready, "source_kind", "privileged_fw_cfg")?;
    require_string(launch, ready, "policy", "userspace")?;
    let cpu = required_string(launch, ready, "cpu")?;
    if !["GenuineIntel", "AuthenticAMD", "HygonGenuine"].contains(&cpu) {
        return Err("unqualified Android linker CPU vendor".into());
    }
    Ok(cpu)
}

fn verify_call(
    call: &structured_record,
    evidence: &structured_record,
    scenario: u64,
    sequence: u64,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<(), String> {
    // On a zero return, arch_prctl's cmpq $-0xfff,%rax sets CF, PF and AF.
    // The next call loads only EAX. Even getpid's unused arguments survive.
    let (number, syscall, r11, fs_base) = match sequence {
        1 => (158, 0x600b_d455, 0x246, 0),
        2 => (39, 0x600b_c015, 0x217, tcb),
        _ => return Err("unexpected Android linker call".into()),
    };
    let committed = scenario == 1 && sequence == 1;
    fields(
        call,
        boundary,
        &[
            ("scenario", scenario),
            ("sequence", sequence),
            ("number", number),
            ("arg0", arguments[0]),
            ("arg1", arguments[1]),
            ("arg2", arguments[2]),
            ("arg3", arguments[3]),
            ("arg4", arguments[4]),
            ("arg5", arguments[5]),
            ("instruction_pointer", syscall + 2),
            ("syscall_instruction", syscall),
            ("stack_pointer", entry_rsp - 0x438),
            ("rcx", syscall + 2),
            ("r11", r11),
            ("fs_base", fs_base),
            ("result_bits", 0),
        ],
        &[
            ("returned_to_caller", committed),
            ("linux_exit_observed", false),
            ("syscall_bytes_verified", true),
        ],
        &[],
    )?;
    verify_boundary_hardware(call, plan, source)?;
    let event = if committed {
        verify_fs_reply(evidence)?;
        fs_reply
    } else {
        fields(
            evidence,
            held,
            &[("scenario", scenario), ("sequence", sequence)],
            &[("pending_preserved", true)],
            &["request_hex", "frame_before_hex", "frame_after_hex"],
        )?;
        held
    };
    let request =
        invocation::new(sequence, number, arguments).map_err(|_| "invalid Android request")?;
    require_string(evidence, event, "request_hex", &hex(request.encode()))?;
    let mut frame = reply_frame(evidence, "frame_before_hex")?;
    verify_frame_boundary(&frame, call)?;
    // RBX, RBP and R12..R15 are not in the public syscall tuple. Verify
    // these separately so editing both frame copies cannot hide a change.
    if [
        frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
    ] != [
        entry_rsp - 0x60,
        entry_rsp - 0x410,
        0,
        0,
        arguments[1],
        entry_rsp + 0x20,
    ] {
        return Err("Android saved registers differ from linker startup".into());
    }
    if committed {
        frame[0] = 0;
    }
    if frame != reply_frame(evidence, "frame_after_hex")? {
        return Err(format!(
            "{event} changed the caller frame outside the permitted result"
        ));
    }
    Ok(())
}

fn hex(bytes: impl IntoIterator<Item = u8>) -> String {
    bytes
        .into_iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn verify_fs_reply(reply: &structured_record) -> Result<(), String> {
    fields(
        reply,
        fs_reply,
        &[
            ("scenario", 1),
            ("sequence", 1),
            ("stage_token", 1),
            ("result_bits", 0),
            ("fs_before", 0),
            ("fs_after", tcb),
            ("retired_fs", tcb),
            ("rejected_base", 0x4000_0000),
            ("stage_attempts", 2),
            ("stage_rejections", 1),
            ("rejected_token", 2),
            ("completion_rejections", 1),
            ("zero_task_entries", 0b110), // Peer and Veil both entered with FS zero.
            ("read_sequence", 1),
            ("read_address", tcb),
            ("read_bytes", 72),
        ],
        &[
            ("readback_verified", true),
            ("copy_cleared", true),
            ("witness_revalidated", true),
            ("refusals_preserved", true),
            ("stage_cleared", true),
        ],
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "stack_hex",
        ],
    )?;
    let words = |field, values: &[u64]| {
        let expected = hex(values.iter().flat_map(|word| word.to_le_bytes()));
        require_string(reply, fs_reply, field, &expected)
    };
    // Scheduler generation 2 starts with a fresh pair of handoff tickets.
    words("correlation_hex", &[2, 0, 1, 2])?;
    words("next_correlation_hex", &[2, 0, 3, 4])?;
    // Bionic stores self, main_thread and zero_dtv at offsets 0, 8 and 64.
    words(
        "stack_hex",
        &[tcb, 0x6019_d088, 0, 0, 0, 0, 0, 0, 0x6001_5058],
    )
}

fn verify_retirement(record: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        record,
        passed,
        &[
            ("scenario", scenario),
            ("raw_calls", scenario + 1),
            ("caller_returns", scenario),
            ("native_calls", if scenario == 0 { 5 } else { 11 }),
            ("last_committed_sequence", scenario),
            ("retired_tasks", 3),
            ("data_pages", 980),
            ("table_frames", 28),
            ("leases", 22),
        ],
        &[
            ("peer_survived", true),
            ("request_cleared", true),
            ("source_cleared", true),
            ("tls_cleared", true),
            ("cpu_restored", true),
            ("resources_restored", true),
        ],
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixture as linux_fixture, frame_hex};
    use super::*;

    fn witness(seq: u64, number: u64, ip: u64, flags: u64, after: u64) -> String {
        // Encode a separate wire fixture, independent of invocation::encode.
        let request = hex([
            0x0050_0001_5256_4e41,
            seq,
            number,
            0x1002,
            0x7fff_0000_fe28,
            0,
            0,
            0,
            0,
            0,
        ]
        .into_iter()
        .flat_map(u64::to_le_bytes));
        let mut frame = [
            number,
            0x7fff_0000_fea0,
            ip,
            0,
            0x7fff_0000_faf0,
            0x7fff_0000_fe28,
            0x1002,
            0,
            0,
            0,
            flags,
            0,
            0,
            0x7fff_0000_fe28,
            0x7fff_0000_ff20,
            0x100,
            0,
            ip,
            0x33,
            flags,
            0x7fff_0000_fac8,
            0x2b,
        ];
        let before = frame_hex(&frame);
        frame[0] = after;
        format!(
            r#""request_hex":"{request}","frame_before_hex":"{before}","frame_after_hex":"{}""#,
            frame_hex(&frame)
        )
    }

    fn fixture() -> (String, [u64; plan_word_count], Vec<u8>) {
        // Two disjoint initialized SYSCALL sites, no SDK dependency.
        let source = vec![0x0f, 0x05, 0x90, 0x0f, 0x05, 0x90];
        let hash = linux_loader_entry_artifact::fnv64(&source);
        let mut plan = [0; plan_word_count];
        plan[2..6].copy_from_slice(&[6, hash, 0x6004_4000, 0x7fff_0000_ff00]);
        plan[12..16].copy_from_slice(&[0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]);
        plan[43..49].copy_from_slice(&[0x600b_c015, 0, 3, 0x600b_d455, 3, 3]);
        plan[72..74].copy_from_slice(&[0x600b_c015, 0x600b_d458]);
        let mut lines = linux_fixture()
            .0
            .lines()
            .take(8)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for (scenario, incarnation, calls) in [(0, 1, 5), (1, 2, 11)] {
            lines.push(format!(
                r#"{{"schema":1,"event":"{ready}","level":"info","scenario":{scenario},"incarnation":{incarnation},"caller_task":1,"caller_generation":1,"veil_task":3,"veil_generation":1,"tasks":3,"regions":9,"user_pages":438,"source_bytes":6,"source_fnv64":{hash},"file_source_bytes":0,"file_source_fnv64":0,"file_source_pages":0,"initial_rip":{},"initial_rsp":{},"main_entry":{},"main_phdr":{},"interpreter_bias":{},"break_start":{},"source_kind":"privileged_fw_cfg","policy":"userspace","cpu":"GenuineIntel"}}"#,
                plan[4], plan[5], plan[12], plan[13], plan[14], plan[15],
            ));
            lines.push(format!(
                r#"{{"schema":1,"event":"{boundary}","level":"info","scenario":{scenario},"sequence":1,"number":158,"arg0":4098,"arg1":140733193453096,"arg2":0,"arg3":0,"arg4":0,"arg5":0,"instruction_pointer":1611387991,"syscall_instruction":1611387989,"stack_pointer":140733193452232,"rcx":1611387991,"r11":582,"fs_base":0,"result_bits":0,"returned_to_caller":{},"linux_exit_observed":false,"syscall_bytes_verified":true}}"#,
                scenario == 1,
            ));
            let pending = if scenario == 0 {
                witness(1, 158, 0x600b_d457, 0x246, 158)
            } else {
                lines.push(format!(
                    r#"{{"schema":1,"event":"{boundary}","level":"info","scenario":1,"sequence":2,"number":39,"arg0":4098,"arg1":140733193453096,"arg2":0,"arg3":0,"arg4":0,"arg5":0,"instruction_pointer":{},"syscall_instruction":{},"stack_pointer":140733193452232,"rcx":{},"r11":535,"fs_base":140733193453096,"result_bits":0,"returned_to_caller":false,"linux_exit_observed":false,"syscall_bytes_verified":true}}"#,
                    0x600b_c017, 0x600b_c015, 0x600b_c017,
                ));
                lines.push(format!(
                    r#"{{"schema":1,"event":"{fs_reply}","level":"info","scenario":1,"sequence":1,"stage_token":1,"result_bits":0,"fs_before":0,"fs_after":140733193453096,"retired_fs":140733193453096,"rejected_base":1073741824,"stage_attempts":2,"stage_rejections":1,"rejected_token":2,"completion_rejections":1,"zero_task_entries":6,{},"correlation_hex":"0200000000000000000000000000000001000000000000000200000000000000","next_correlation_hex":"0200000000000000000000000000000003000000000000000400000000000000","read_sequence":1,"read_address":140733193453096,"read_bytes":72,"readback_verified":true,"copy_cleared":true,"stack_hex":"28fe0000ff7f000088d0196000000000{}5850016000000000","witness_revalidated":true,"refusals_preserved":true,"stage_cleared":true}}"#,
                    witness(1, 158, 0x600b_d457, 0x246, 0), "00".repeat(48),
                ));
                witness(2, 39, 0x600b_c017, 0x217, 39)
            };
            lines.push(format!(
                r#"{{"schema":1,"event":"{held}","level":"info","scenario":{scenario},"sequence":{incarnation},{pending},"pending_preserved":true}}"#,
            ));
            lines.push(format!(
                r#"{{"schema":1,"event":"{passed}","level":"info","scenario":{scenario},"raw_calls":{incarnation},"caller_returns":{scenario},"native_calls":{calls},"last_committed_sequence":{scenario},"retired_tasks":3,"data_pages":980,"table_frames":28,"leases":22,"peer_survived":true,"request_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true}}"#,
            ));
        }
        (lines.join("\n"), plan, source)
    }

    #[test]
    fn both_lifetimes_must_retire_in_order_with_no_extra_reply() {
        let (log, plan, source) = fixture();
        verify(&log, &plan, &source).unwrap();
        let lines = log.lines().collect::<Vec<_>>();
        assert!(verify(&lines[..12].join("\n"), &plan, &source).is_err());
        for index in 0..lines.len() {
            let mut changed = lines.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            changed.insert(index, lines[index]);
            changed.insert(index, lines[index]);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            if index > 0 {
                let mut changed = lines.clone();
                changed.swap(index - 1, index);
                assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            }
        }
        assert!(verify(&" ".repeat(android_transcript_limit + 1), &plan, &source).is_err());
        assert!(verify(&format!("{log}\n{}", lines[15]), &plan, &source).is_err());
    }

    #[test]
    fn calls_tickets_peer_isolation_and_cleanup_are_bound_to_their_lifetime() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        let rejects = |index: usize, old: &str, new: &str| {
            let mut variant = lines.clone();
            let changed = variant[index].replace(old, new);
            assert_ne!(changed, variant[index], "fixture needs {old}");
            variant[index] = &changed;
            assert!(
                verify(&variant.join("\n"), &plan, &source).is_err(),
                "{index} {old}"
            );
        };
        // Change one scalar on just one lifetime, including all rejection,
        // isolation and teardown evidence. Test packet bytes separately.
        for (index, line) in lines.iter().enumerate().skip(8) {
            for (key, value) in json_parser::new(line).parse_record().unwrap() {
                let (old, new) = match value {
                    json_scalar::number(n) => {
                        let changed = n.parse::<u64>().unwrap() ^ 1;
                        (n, changed.to_string())
                    }
                    json_scalar::boolean(b) => (b.to_string(), (!b).to_string()),
                    json_scalar::string(_) if key.ends_with("_hex") => continue,
                    json_scalar::string(s) => (format!(r#""{s}""#), r#""other""#.into()),
                    json_scalar::null => panic!("unexpected null in {key}"),
                };
                rejects(
                    index,
                    &format!(r#""{key}":{old}"#),
                    &format!(r#""{key}":{new}"#),
                );
            }
            rejects(index, r#""schema":1"#, r#""schema":1,"extra":0"#);
        }
        // A different qualified CPU, stale ticket, no-op commit and matching
        // changes to both nonvolatile frame copies must also be caught.
        rejects(12, "GenuineIntel", "AuthenticAMD");
        rejects(15, r#""rejected_token":2"#, r#""rejected_token":1"#);
        rejects(15, r#""frame_after_hex":"00"#, r#""frame_after_hex":"9e"#);
        for index in [10, 15, 16] {
            rejects(index, "a0fe0000ff7f0000", "b0fe0000ff7f0000");
        }
    }

    #[test]
    fn each_byte_of_requests_frames_correlations_and_tcb_is_checked() {
        let (log, plan, source) = fixture();
        for (field, bytes, count) in [
            ("request_hex", 80, 3),
            ("frame_before_hex", 176, 3),
            ("frame_after_hex", 176, 3),
            ("correlation_hex", 32, 1),
            ("next_correlation_hex", 32, 1),
            ("stack_hex", 72, 1),
        ] {
            let prefix = format!(r#""{field}":""#);
            assert_eq!(log.matches(&prefix).count(), count);
            for (offset, _) in log.match_indices(&prefix) {
                let start = offset + prefix.len();
                for index in (start..start + 2 * bytes).step_by(2) {
                    let mut changed = log.clone().into_bytes();
                    changed[index] = if changed[index] == b'0' { b'1' } else { b'0' };
                    assert!(
                        verify(std::str::from_utf8(&changed).unwrap(), &plan, &source).is_err(),
                        "{field} at {index}"
                    );
                }
            }
        }
    }

    #[test]
    fn both_syscall_sites_require_real_initialized_instructions() {
        for offset in [1, 4] {
            let (log, mut plan, mut source) = fixture();
            let prior = plan[3].to_string();
            source[offset] = 0x90;
            plan[3] = linux_loader_entry_artifact::fnv64(&source);
            let changed = log.replace(&prior, &plan[3].to_string());
            assert!(verify(&changed, &plan, &source).is_err());
        }
    }
}
