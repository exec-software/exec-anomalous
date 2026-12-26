//! First call from the measured Android 16 x86-64 linker. Neither a reply nor
//! a return to the suspended caller is admissible in this observation.
use super::*;
use anomalous_veil_protocol::invocation;

const ready: &str = "kernel.android_linker_test.ready";
const boundary: &str = "kernel.android_linker_test.boundary";
const held: &str = "kernel.android_linker_test.held";
const passed: &str = "kernel.android_linker_test.passed";

// Properties of the pinned image and stack. Offset 0xd8 locates Bionic's
// temporary stack-backed thread control block.
const entry_rsp: u64 = stack_end - 0x100;
const syscall: u64 = 0x600b_d455;
const arguments: [u64; 6] = [0x1002, entry_rsp - 0xd8, 0, 0, 0, 0];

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
    let mut lines = transcript.lines().map(str::trim).filter(|s| !s.is_empty());
    let mut records = Vec::with_capacity(12);
    for event in events[..8]
        .iter()
        .copied()
        .chain([ready, boundary, held, passed])
    {
        let line = lines.next().ok_or_else(|| format!("missing {event}"))?;
        if line.len() > 4096 {
            return Err(format!("{event} exceeds 4096 bytes"));
        }
        let record = json_parser::new(line).parse_record()?;
        require_string(&record, event, "event", event)?;
        records.push(record);
    }
    if lines.next().is_some() {
        return Err("unexpected output after Android linker retirement".into());
    }
    validate_scheduler_boot_records(&records[..8])?;
    if source.len() as u64 != plan[2]
        || linux_loader_entry_artifact::fnv64(source) != plan[3]
        || plan[4..6] != [0x6004_4000, entry_rsp]
        || plan[12..16] != [0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]
    {
        return Err("Android source or launch geometry differs from the retained plan".into());
    }
    let launch = &records[8];
    fields(
        launch,
        ready,
        &[
            ("scenario", 0),
            ("incarnation", 1),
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
    if !["GenuineIntel", "AuthenticAMD", "HygonGenuine"]
        .contains(&required_string(launch, ready, "cpu")?)
    {
        return Err("unqualified Android linker CPU vendor".into());
    }
    let call = &records[9];
    fields(
        call,
        boundary,
        &[
            ("scenario", 0),
            ("sequence", 1),
            ("number", 158),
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
            ("r11", 0x246),
            ("fs_base", 0),
            ("result_bits", 0),
        ],
        &[
            ("returned_to_caller", false),
            ("linux_exit_observed", false),
            ("syscall_bytes_verified", true),
        ],
        &[],
    )?;
    verify_boundary_hardware(call, plan, source)?;
    let pending = &records[10];
    fields(
        pending,
        held,
        &[("scenario", 0), ("sequence", 1)],
        &[("pending_preserved", true)],
        &["request_hex", "frame_before_hex", "frame_after_hex"],
    )?;
    let request = invocation::new(1, 158, arguments).map_err(|_| "invalid Android request")?;
    let expected: String = request
        .encode()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    require_string(pending, held, "request_hex", &expected)?;
    let frame = reply_frame(pending, "frame_before_hex")?;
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
    ] || frame != reply_frame(pending, "frame_after_hex")?
    {
        return Err("Android caller frame changed while held".into());
    }
    fields(
        &records[11],
        passed,
        &[
            ("scenario", 0),
            ("raw_calls", 1),
            ("caller_returns", 0),
            ("native_calls", 5),
            ("last_committed_sequence", 0),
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
    )?;
    Ok(run_evidence {
        stdout: None,
        total_frames: required_number(&records[4], events[4], "total_frames")?,
        free_frames: required_number(&records[4], events[4], "free_frames")?,
        unavailable_frames: required_number(&records[4], events[4], "unavailable_frames")?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixture as linux_fixture, frame_hex};
    use super::*;

    fn fixture() -> (String, [u64; plan_word_count], Vec<u8>) {
        // A synthetic, uniquely initialized SYSCALL site keeps the oracle
        // test independent of both the Android SDK and retained artifacts.
        let source = vec![0x0f, 0x05, 0x90];
        let hash = linux_loader_entry_artifact::fnv64(&source);
        let mut plan = [0; plan_word_count];
        plan[2..6].copy_from_slice(&[3, hash, 0x6004_4000, entry_rsp]);
        plan[12..16].copy_from_slice(&[0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]);
        plan[43..46].copy_from_slice(&[syscall, 0, 3]);
        plan[72..74].copy_from_slice(&[syscall, syscall + 3]);
        let boot = linux_fixture()
            .0
            .lines()
            .take(8)
            .collect::<Vec<_>>()
            .join("\n");
        let frame = frame_hex(&[
            158,
            entry_rsp - 0x60,
            syscall + 2,
            0,
            entry_rsp - 0x410,
            arguments[1],
            0x1002,
            0,
            0,
            0,
            0x246,
            0,
            0,
            arguments[1],
            entry_rsp + 0x20,
            0x100,
            0,
            syscall + 2,
            0x33,
            0x246,
            entry_rsp - 0x438,
            0x2b,
        ]);
        let request: String = invocation::new(1, 158, arguments)
            .unwrap()
            .encode()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let log = format!(
            r#"{boot}
{{"schema":1,"event":"{ready}","level":"info","scenario":0,"incarnation":1,"caller_task":1,"caller_generation":1,"veil_task":3,"veil_generation":1,"tasks":3,"regions":9,"user_pages":438,"source_bytes":3,"source_fnv64":{hash},"file_source_bytes":0,"file_source_fnv64":0,"file_source_pages":0,"initial_rip":{},"initial_rsp":{entry_rsp},"main_entry":{},"main_phdr":{},"interpreter_bias":{},"break_start":{},"source_kind":"privileged_fw_cfg","policy":"userspace","cpu":"GenuineIntel"}}
{{"schema":1,"event":"{boundary}","level":"info","scenario":0,"sequence":1,"number":158,"arg0":4098,"arg1":{},"arg2":0,"arg3":0,"arg4":0,"arg5":0,"instruction_pointer":{},"syscall_instruction":{syscall},"stack_pointer":{},"rcx":{},"r11":582,"fs_base":0,"result_bits":0,"returned_to_caller":false,"linux_exit_observed":false,"syscall_bytes_verified":true}}
{{"schema":1,"event":"{held}","level":"info","scenario":0,"sequence":1,"request_hex":"{request}","frame_before_hex":"{frame}","frame_after_hex":"{frame}","pending_preserved":true}}
{{"schema":1,"event":"{passed}","level":"info","scenario":0,"raw_calls":1,"caller_returns":0,"native_calls":5,"last_committed_sequence":0,"retired_tasks":3,"data_pages":980,"table_frames":28,"leases":22,"peer_survived":true,"request_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true}}"#,
            plan[4],
            plan[12],
            plan[13],
            plan[14],
            plan[15],
            arguments[1],
            syscall + 2,
            entry_rsp - 0x438,
            syscall + 2
        );
        (log, plan, source)
    }

    #[test]
    fn only_one_unchanged_call_and_complete_retirement_are_admissible() {
        let (log, plan, source) = fixture();
        verify(&log, &plan, &source).unwrap();
        for (old, new) in [
            ("android_linker_test.ready", "linux_loader_entry_test.ready"),
            (r#""veil_task":3"#, r#""veil_task":1"#),
            (r#""file_source_pages":0"#, r#""file_source_pages":1"#),
            (r#""arg0":4098"#, r#""arg0":4099"#),
            (r#""arg4":0"#, r#""arg4":1"#),
            (r#""number":158"#, r#""number":39"#),
            (r#""fs_base":0"#, r#""fs_base":1"#),
            (
                r#""returned_to_caller":false"#,
                r#""returned_to_caller":true"#,
            ),
            (
                r#""last_committed_sequence":0"#,
                r#""last_committed_sequence":1"#,
            ),
            (r#""leases":22"#, r#""leases":23"#),
            (
                r#""resources_restored":true"#,
                r#""resources_restored":false"#,
            ),
            (r#""cpu_restored":true"#, r#""cpu_restored":true,"extra":0"#),
            ("a0fe0000ff7f0000", "b0fe0000ff7f0000"),
        ] {
            assert!(log.contains(old));
            assert!(
                verify(&log.replace(old, new), &plan, &source).is_err(),
                "{old}"
            );
        }
        let lines = log.lines().collect::<Vec<_>>();
        for index in 0..lines.len() {
            let mut changed = lines.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            changed.insert(index, lines[index]);
            changed.insert(index, lines[index]);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
        }
        assert!(verify(&" ".repeat(android_transcript_limit + 1), &plan, &source).is_err());
    }

    #[test]
    fn request_registers_and_executable_site_are_independently_bound() {
        let (log, mut plan, mut source) = fixture();
        for (field, bytes) in [
            ("request_hex", 80),
            ("frame_before_hex", 176),
            ("frame_after_hex", 176),
        ] {
            let prefix = format!(r#""{field}":""#);
            let start = log.find(&prefix).unwrap() + prefix.len();
            for index in (start..start + 2 * bytes).step_by(2) {
                let mut changed = log.clone().into_bytes();
                changed[index] = if changed[index] == b'0' { b'1' } else { b'0' };
                assert!(
                    verify(std::str::from_utf8(&changed).unwrap(), &plan, &source).is_err(),
                    "{field} at {index}"
                );
            }
        }
        let prior = plan[3].to_string();
        source[1] = 0x90;
        plan[3] = linux_loader_entry_artifact::fnv64(&source);
        let changed = log.replace(&prior, &plan[3].to_string());
        assert!(verify(&changed, &plan, &source).is_err());
    }
}
