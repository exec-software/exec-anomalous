//! Exact serial-only proof of two unchanged interpreter replies and its next SYSCALL.
use super::*;
use linux_loader_entry_artifact::{plan_word_count, stack_end, stack_start};

pub(super) const feature: &str = "linux_loader_entry_test";
const events: [&str; 15] = [
    "boot.kernel.enter",
    "kernel.fault_path.ready",
    "boot.omen.accepted",
    "boot.memory.map",
    "kernel.memory.ready",
    "boot.display.ready",
    "boot.ready",
    "kernel.interrupts.ready",
    "kernel.linux_loader_entry_test.ready",
    "kernel.linux_loader_entry_test.boundary",
    "kernel.linux_loader_entry_test.reply",
    "kernel.linux_loader_entry_test.boundary",
    "kernel.linux_loader_entry_test.reply",
    "kernel.linux_loader_entry_test.boundary",
    "kernel.linux_loader_entry_test.passed",
];
const timeout: Duration = Duration::from_secs(60);
pub(super) const transcript_byte_limit: usize = 64 * 1024;

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature)
        && !features.iter().any(|value| {
            matches!(
                *value,
                "fault_test"
                    | "circle_test"
                    | "control_test"
                    | "rite_test"
                    | "memory_test"
                    | "interrupt_test"
                    | "supervision_test"
                    | "shell_vessel_test"
                    | "input_wait_test"
                    | "display_vessel_test"
                    | "supervised_renderer_test"
                    | "semantic_surface_transport_test"
                    | "semantic_surface_presentation_test"
                    | "desktop_dev"
            )
        })
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "Linux loader-entry image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let root = repository_root()?;
    let build = root.join("build");
    let logs = [
        build.join("qemu_linux_loader_entry_96M.log"),
        build.join("qemu_linux_loader_entry_320M.log"),
    ];
    for log in &logs {
        remove_optional_file(log)?;
    }
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let (plan, source) = linux_loader_entry_artifact::retained_plan(&root)?;
    let mut evidence = Vec::new();
    for (memory, log) in ["96M", "320M"].into_iter().zip(logs) {
        let mut command = qemu_command_with_memory(&image.path, memory)?;
        command.args([
            "-cpu",
            "Nehalem",
            "-display",
            "none",
            "-monitor",
            "none",
            "-device",
            "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-fw_cfg",
        ]);
        command.arg(format!(
            "name=opt/anomalous-linux-source,file={}",
            build
                .join("linux-loader-entry/source.bin")
                .display()
                .to_string()
                .replace(',', ",,")
        ));
        println!("Linux loader-entry QEMU RAM: {memory}");
        let mut observed = None;
        run_qemu_with_transcript(command, timeout, |status, transcript| {
            // Retain attempted output even when its oracle fails. It must never
            // be substituted for a successful transcript in later qualification.
            fs::write(&log, transcript).map_err(|e| e.to_string())?;
            if status.code() != Some(qemu_success_status) {
                return Err(format!("loader entry QEMU status was {:?}", status.code()));
            }
            observed = Some(verify_records(transcript, &plan, &source)?);
            Ok(())
        })?;
        evidence.push(observed.ok_or("loader entry emitted no verified evidence")?);
    }
    let delta = (320u64 - 96) * 1024 * 1024 / memory_frame_size;
    if evidence[0].total_frames != memory_total_frames
        || evidence[1].total_frames != memory_total_frames
        || evidence[1].free_frames.checked_sub(evidence[0].free_frames) != Some(delta)
        || evidence[0]
            .unavailable_frames
            .checked_sub(evidence[1].unavailable_frames)
            != Some(delta)
    {
        return Err("loader entry96/320MiB frame delta changed".into());
    }
    println!(
        "Unchanged interpreter resumed after userspace brk and declared-absence access replies and reached a third genuine SYSCALL; all owners retired at 96/320 MiB, with no Linux exit or true completion claimed"
    );
    Ok(())
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let (plan, source) = linux_loader_entry_artifact::retained_plan(&repository_root()?)?;
    verify_records(transcript, &plan, &source).map(|_| ())
}

#[derive(Clone, Copy)]
struct run_evidence {
    total_frames: u64,
    free_frames: u64,
    unavailable_frames: u64,
}

fn verify_records(
    transcript: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<run_evidence, String> {
    if transcript.len() > transcript_byte_limit {
        return Err("loader transcript exceeds64KiB budget".into());
    }
    let mut records = Vec::new();
    for line in transcript.lines() {
        if line.len() > 4096 {
            return Err("loader transcript line exceeds4096-byte budget".into());
        }
        if line.trim().is_empty() {
            continue;
        }
        let event = events
            .get(records.len())
            .ok_or("loader transcript has extra records")?;
        let record = json_parser::new(line.trim()).parse_record()?;
        require_string(&record, event, "event", event)?;
        require_string(&record, event, "level", "info")?;
        require_number(&record, event, "schema", 1)?;
        records.push(record);
    }
    if records.len() != events.len() {
        return Err("loader transcript is incomplete".into());
    }
    validate_scheduler_boot_records(&records[..8])?;
    let ready = &records[8];
    let ready_numbers = [
        ("tasks", 3),
        ("regions", 9),
        ("user_pages", 88),
        ("source_bytes", plan[2]),
        ("source_fnv64", plan[3]),
        ("initial_rip", plan[4]),
        ("initial_rsp", plan[5]),
        ("main_entry", plan[12]),
        ("main_phdr", plan[13]),
        ("interpreter_bias", plan[14]),
        ("break_start", plan[15]),
    ];
    let fields = ready_numbers
        .iter()
        .map(|(name, _)| *name)
        .chain(["source_kind", "policy", "cpu"])
        .collect::<Vec<_>>();
    require_control_header(ready, events[8], &fields)?;
    for (name, value) in ready_numbers {
        require_number(ready, events[8], name, value)?;
    }
    require_string(ready, events[8], "source_kind", "privileged_fw_cfg")?;
    require_string(ready, events[8], "policy", "userspace")?;
    if !["GenuineIntel", "AuthenticAMD", "HygonGenuine"]
        .iter()
        .any(|vendor| require_string(ready, events[8], "cpu", vendor).is_ok())
    {
        return Err("unqualified loader CPU vendor".into());
    }
    if source.len() as u64 != plan[2] || linux_loader_entry_artifact::fnv64(source) != plan[3] {
        return Err("oracle source differs from retained plan".into());
    }
    verify_boundary(&records[9], plan, source, 1)?;
    verify_reply(&records[10], &records[9], plan, source, 1)?;
    verify_boundary(&records[11], plan, source, 2)?;
    verify_reply(&records[12], &records[11], plan, source, 2)?;
    verify_boundary(&records[13], plan, source, 3)?;
    let passed = &records[14];
    require_control_header(
        passed,
        events[14],
        &[
            "raw_calls",
            "caller_returns",
            "native_calls",
            "retired_tasks",
            "copy_attempts",
            "copy_successes",
            "copy_rejections",
            "copy_scratch_cleared",
            "source_cleared",
            "tls_cleared",
            "cpu_restored",
            "resources_restored",
            "request_cleared",
        ],
    )?;
    for (name, value) in [
        ("raw_calls", 3),
        ("caller_returns", 2),
        ("native_calls", 34),
        ("retired_tasks", 3),
        ("copy_attempts", 25),
        ("copy_successes", 19),
        ("copy_rejections", 6),
    ] {
        require_number(passed, events[14], name, value)?;
    }
    for name in [
        "copy_scratch_cleared",
        "source_cleared",
        "tls_cleared",
        "cpu_restored",
        "resources_restored",
        "request_cleared",
    ] {
        require_bool(passed, events[14], name, true)?;
    }
    Ok(run_evidence {
        total_frames: required_number(&records[4], events[4], "total_frames")?,
        free_frames: required_number(&records[4], events[4], "free_frames")?,
        unavailable_frames: required_number(&records[4], events[4], "unavailable_frames")?,
    })
}

fn verify_boundary(
    record: &structured_record,
    plan: &[u64; plan_word_count],
    source: &[u8],
    sequence: u64,
) -> Result<(), String> {
    let event = events[9];
    let raw_fields = [
        "sequence",
        "number",
        "arg0",
        "arg1",
        "arg2",
        "arg3",
        "arg4",
        "arg5",
        "instruction_pointer",
        "syscall_instruction",
        "stack_pointer",
        "rcx",
        "r11",
        "fs_base",
        "result_bits",
    ];
    let fields = raw_fields
        .iter()
        .copied()
        .chain([
            "returned_to_caller",
            "linux_exit_observed",
            "syscall_bytes_verified",
        ])
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for name in raw_fields {
        required_number(record, event, name)?;
    }
    require_number(record, event, "sequence", sequence)?;
    require_number(
        record,
        event,
        "result_bits",
        match sequence {
            1 => plan[15],
            2 => (-2i64) as u64,
            3 => (-38i64) as u64,
            _ => return Err("unexpected loader boundary sequence".into()),
        },
    )?;
    if sequence == 1 {
        require_number(record, event, "number", 12)?;
        require_number(record, event, "arg0", 0)?;
    } else if sequence == 2 {
        require_number(record, event, "number", 21)?;
        require_number(record, event, "arg1", 4)?;
    }
    require_number(record, event, "fs_base", 0)?;
    require_bool(record, event, "returned_to_caller", sequence < 3)?;
    require_bool(record, event, "linux_exit_observed", false)?;
    require_bool(record, event, "syscall_bytes_verified", true)?;
    let instruction = required_number(record, event, "syscall_instruction")?;
    let returned = required_number(record, event, "instruction_pointer")?;
    let stack = required_number(record, event, "stack_pointer")?;
    let flags = required_number(record, event, "r11")?;
    if instruction.checked_add(2) != Some(returned)
        || returned != required_number(record, event, "rcx")?
        || instruction < plan[72]
        || returned >= plan[73]
        || !(stack_start..stack_end).contains(&stack)
        || flags & 0x202 != 0x202
        || flags & !0x0025_0fd7 != 0
    {
        return Err("loader raw SYSCALL hardware relationships/owned extents invalid".into());
    }
    let spans = plan[43..70]
        .chunks_exact(3)
        .filter(|span| {
            span[0] <= instruction
                && span[0]
                    .checked_add(span[2])
                    .is_some_and(|end| returned <= end)
        })
        .collect::<Vec<_>>();
    if spans.len() != 1 {
        return Err("syscall does not have one initialized source span".into());
    }
    let offset = spans[0][1]
        .checked_add(instruction - spans[0][0])
        .ok_or("syscall source offset overflow")?;
    let offset = usize::try_from(offset).map_err(|_| "syscall source offset does not fit host")?;
    if source.get(
        offset
            ..offset
                .checked_add(2)
                .ok_or("syscall source extent overflow")?,
    ) != Some(&[0x0f, 0x05])
    {
        return Err("reported loader instruction is not0f05 in unchanged held source".into());
    }
    Ok(())
}

// This proof-only serial encoding is explicitly 22 little-endian words. It is
// neither Rust-layout deserialization nor a new stable native wire format.
fn reply_frame(record: &structured_record, field: &str) -> Result<[u64; 22], String> {
    let value = required_string(record, events[10], field)?;
    if value.len() != 352
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!(
            "loader reply {field} is not canonical 176-byte lowercase hex"
        ));
    }
    let mut frame = [0; 22];
    for (word, digits) in frame.iter_mut().zip(value.as_bytes().chunks_exact(16)) {
        let mut bytes = [0; 8];
        for (byte, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
            let nibble = |digit| {
                if digit <= b'9' {
                    digit - b'0'
                } else {
                    digit - b'a' + 10
                }
            };
            *byte = nibble(pair[0]) * 16 + nibble(pair[1]);
        }
        *word = u64::from_le_bytes(bytes);
    }
    Ok(frame)
}

fn verify_reply(
    record: &structured_record,
    boundary: &structured_record,
    plan: &[u64; plan_word_count],
    source: &[u8],
    sequence: u64,
) -> Result<(), String> {
    let event = events[10];
    require_control_header(
        record,
        event,
        &[
            "sequence",
            "result_bits",
            "frame_before_hex",
            "frame_after_hex",
            "committed",
            "copy_sequence",
            "copy_address",
            "copy_bytes",
            "copy_hex",
        ],
    )?;
    let result = match sequence {
        1 => plan[15],
        2 => (-2i64) as u64,
        _ => return Err("unexpected loader reply sequence".into()),
    };
    require_number(record, event, "sequence", sequence)?;
    require_number(record, event, "result_bits", result)?;
    verify_copy(record, boundary, plan, source, sequence)?;
    require_bool(record, event, "committed", true)?;
    let before = reply_frame(record, "frame_before_hex")?;
    let after = reply_frame(record, "frame_after_hex")?;
    // RAX, RCX, RDX, RSI, RDI, R8..R11, RIP and RSP must name this
    // observed invocation, not a self-consistent unrelated saved frame.
    for (index, field) in [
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
        if before[index] != required_number(boundary, events[9], field)? {
            return Err(format!(
                "loader reply frame differs from its boundary {field}"
            ));
        }
    }
    if before[15] != 0x100
        || before[16] != 0
        || before[18] != 0x33
        || before[21] != 0x2b
        || before[19] != before[10]
        || after[0] != result
        || before[1..] != after[1..]
    {
        return Err("loader reply must preserve the admitted caller frame except RAX".into());
    }
    Ok(())
}

// The copied journal is evidence from successful suspended reads, not an
// authority source. Independently derive all bytes from the retained source and
// its unique read-only mapping; the fixture declares exactly this absent name.
fn verify_copy(
    record: &structured_record,
    boundary: &structured_record,
    plan: &[u64; plan_word_count],
    source: &[u8],
    sequence: u64,
) -> Result<(), String> {
    let event = events[10];
    if sequence == 1 {
        for name in ["copy_sequence", "copy_address", "copy_bytes"] {
            require_number(record, event, name, 0)?;
        }
        return require_string(record, event, "copy_hex", "");
    }
    let expected = b"/etc/ld.so.preload\0";
    let address = required_number(boundary, events[9], "arg0")?;
    let end = address
        .checked_add(expected.len() as u64)
        .ok_or("copied pathname guest extent overflow")?;
    require_number(record, event, "copy_sequence", sequence)?;
    require_number(record, event, "copy_address", address)?;
    require_number(record, event, "copy_bytes", expected.len() as u64)?;
    let mut covering_region = None;
    for region in plan[16..43].chunks_exact(3) {
        let region_end = region[1]
            .checked_mul(4096)
            .and_then(|bytes| region[0].checked_add(bytes))
            .ok_or("copied pathname mapping extent overflow")?;
        if region[1] != 0
            && address < region_end
            && region[0] < end
            && (region[2] != 1
                || region[0] > address
                || end > region_end
                || covering_region.replace(region).is_some())
        {
            return Err(
                "copied pathname lacks one complete read-only non-executable mapping".into(),
            );
        }
    }
    if covering_region.is_none() {
        return Err("copied pathname is outside retained mappings".into());
    }
    let mut covering_span = None;
    for span in plan[43..70].chunks_exact(3) {
        let span_end = span[0]
            .checked_add(span[2])
            .ok_or("copied pathname initialized extent overflow")?;
        if span[2] != 0
            && address < span_end
            && span[0] < end
            && (span[0] > address || end > span_end || covering_span.replace(span).is_some())
        {
            return Err("copied pathname lacks one complete initialized source span".into());
        }
    }
    let span = covering_span.ok_or("copied pathname is outside retained initialized source")?;
    let offset = span[1]
        .checked_add(address - span[0])
        .ok_or("copied pathname source offset overflow")?;
    let offset = usize::try_from(offset).map_err(|_| "copied pathname offset does not fit host")?;
    let source_end = offset
        .checked_add(expected.len())
        .ok_or("copied pathname source extent overflow")?;
    let bytes = source
        .get(offset..source_end)
        .ok_or("copied pathname source extent escaped held bytes")?;
    if bytes != expected {
        return Err("copied pathname differs from the exact declared absent namespace name".into());
    }
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    require_string(record, event, "copy_hex", &hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (String, [u64; plan_word_count], Vec<u8>) {
        let mut plan = [0; plan_word_count];
        let mut source = vec![
            0x90, 0x0f, 0x05, 0x90, 0x90, 0x0f, 0x05, 0x90, 0x90, 0x0f, 0x05, 0x90,
        ];
        source.extend_from_slice(b"/etc/ld.so.preload\0");
        plan[2] = source.len() as u64;
        plan[3] = linux_loader_entry_artifact::fnv64(&source);
        plan[4] = 0x60023340;
        plan[5] = stack_end - 352;
        plan[12] = 0x40002db0;
        plan[13] = 0x40000040;
        plan[14] = 0x60000000;
        plan[15] = 0x40009000;
        plan[16..19].copy_from_slice(&[0x60001000, 1, 5]);
        plan[19..22].copy_from_slice(&[0x60003000, 1, 1]);
        plan[43..46].copy_from_slice(&[0x60001000, 0, 12]);
        plan[46..49].copy_from_slice(&[0x60003000, 12, 19]);
        plan[72..74].copy_from_slice(&[0x60001000, 0x6000100c]);
        let boot = [
            r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
            r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
            r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
            r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":81920000}"#,
            r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":20000,"unavailable_frames":1028576,"data_owned_frames":0,"table_owned_frames":0}"#,
            r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
            r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
            r#"{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":32,"vector_count":16,"pit_input_hz":1193182,"pit_divisor":11932,"timebase_generation":1,"initial_master_mask":255,"initial_slave_mask":255,"master_mask":252,"slave_mask":255,"input_available":true,"input_source_generation":1,"input_queue_capacity":64,"nmi_masked":true,"if_enabled":true}"#,
        ].join("\n");
        let ready = format!(
            r#"{{"schema":1,"event":"{}","level":"info","tasks":3,"regions":9,"user_pages":88,"source_bytes":{},"source_fnv64":{},"initial_rip":{},"initial_rsp":{},"main_entry":{},"main_phdr":{},"interpreter_bias":{},"break_start":{},"source_kind":"privileged_fw_cfg","policy":"userspace","cpu":"GenuineIntel"}}"#,
            events[8], plan[2], plan[3], plan[4], plan[5], plan[12], plan[13], plan[14], plan[15]
        );
        let mut records = vec![boot, ready];
        for (sequence, number, arg0, arg1, rip, stack, flags, result) in [
            (1, 12, 0, 17, 0x60001003, stack_end - 1024, 514, plan[15]),
            (
                2,
                21,
                0x60003000,
                4,
                0x60001007,
                stack_end - 1064,
                582,
                (-2i64) as u64,
            ),
            (
                3,
                9,
                2048,
                17,
                0x6000100b,
                stack_end - 1128,
                582,
                (-38i64) as u64,
            ),
        ] {
            records.push(format!(
                r#"{{"schema":1,"event":"{}","level":"info","sequence":{sequence},"number":{number},"arg0":{arg0},"arg1":{arg1},"arg2":29,"arg3":31,"arg4":43,"arg5":59,"instruction_pointer":{rip},"syscall_instruction":{},"stack_pointer":{stack},"rcx":{rip},"r11":{flags},"fs_base":0,"result_bits":{result},"returned_to_caller":{},"linux_exit_observed":false,"syscall_bytes_verified":true}}"#,
                events[9], rip - 2, sequence < 3
            ));
            if sequence == 3 {
                continue;
            }
            let mut before =
                core::array::from_fn::<_, 22, _>(|index| 0xfeed0000 + sequence * 32 + index as u64);
            for (index, value) in [
                (0, number),
                (2, rip),
                (3, 29),
                (5, arg1),
                (6, arg0),
                (7, 43),
                (8, 59),
                (9, 31),
                (10, flags),
                (15, 0x100),
                (16, 0),
                (17, rip),
                (18, 0x33),
                (19, flags),
                (20, stack),
                (21, 0x2b),
            ] {
                before[index] = value;
            }
            let mut after = before;
            after[0] = result;
            let (copy_sequence, copy_address, copy_bytes, copy_hex) = if sequence == 1 {
                (0, 0, 0, "")
            } else {
                (2, 0x60003000, 19, "2f6574632f6c642e736f2e7072656c6f616400")
            };
            records.push(format!(
                r#"{{"schema":1,"event":"{}","level":"info","sequence":{sequence},"result_bits":{result},"frame_before_hex":"{}","frame_after_hex":"{}","committed":true,"copy_sequence":{copy_sequence},"copy_address":{copy_address},"copy_bytes":{copy_bytes},"copy_hex":"{copy_hex}"}}"#,
                events[10], frame_hex(&before), frame_hex(&after)
            ));
        }
        records.push(format!(
            r#"{{"schema":1,"event":"{}","level":"info","raw_calls":3,"caller_returns":2,"native_calls":34,"retired_tasks":3,"copy_attempts":25,"copy_successes":19,"copy_rejections":6,"copy_scratch_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true,"request_cleared":true}}"#,
            events[14]
        ));
        (records.join("\n"), plan, source)
    }

    fn frame_hex(frame: &[u64; 22]) -> String {
        frame
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn requires_exact_order_complete_schema_and_real_initialized_syscall_bytes() {
        let (valid, plan, source) = fixture();
        verify_records(&valid, &plan, &source).unwrap();
        let lines = valid.lines().collect::<Vec<_>>();
        for index in 0..lines.len() {
            let mut changed = lines.clone();
            changed.remove(index);
            assert!(verify_records(&changed.join("\n"), &plan, &source).is_err());
            let mut changed = lines.clone();
            changed.insert(index, lines[index]);
            assert!(verify_records(&changed.join("\n"), &plan, &source).is_err());
            if index + 1 < lines.len() {
                let mut changed = lines.clone();
                changed.swap(index, index + 1);
                assert!(verify_records(&changed.join("\n"), &plan, &source).is_err());
            }
        }
        for extra in ["private output", "{}", lines[9]] {
            assert!(verify_records(&format!("{valid}\n{extra}"), &plan, &source).is_err());
        }
        for (record_index, source_index, sequence) in [(9, 1, 1), (11, 5, 2), (13, 9, 3)] {
            let mut changed = source.clone();
            changed[source_index] = 0x90;
            let mut new_plan = plan;
            new_plan[3] = linux_loader_entry_artifact::fnv64(&changed);
            let record = json_parser::new(lines[record_index])
                .parse_record()
                .unwrap();
            assert!(verify_boundary(&record, &new_plan, &changed, sequence).is_err());
        }
    }

    #[test]
    fn rejects_unknown_duplicate_missing_and_wrong_typed_fields() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in 8..events.len() {
            let record = json_parser::new(&lines[index]).parse_record().unwrap();
            for field in record.keys() {
                for remove in [true, false] {
                    let mut changed = record.clone();
                    if remove {
                        changed.remove(field);
                    } else {
                        changed.insert(field.clone(), json_scalar::null);
                    }
                    let mut edited = lines.clone();
                    edited[index] = render(&changed);
                    assert!(verify_records(&edited.join("\n"), &plan, &source).is_err());
                }
            }
            let mut changed = record.clone();
            changed.insert("unexpected".into(), json_scalar::boolean(true));
            let mut edited = lines.clone();
            edited[index] = render(&changed);
            assert!(verify_records(&edited.join("\n"), &plan, &source).is_err());
            let mut edited = lines.clone();
            edited[index] = edited[index].replacen('{', "{\"schema\":1,", 1);
            assert!(verify_records(&edited.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn rejects_frame_confusion_and_false_completion_claims() {
        let (valid, plan, source) = fixture();
        for (from, to) in [
            ("\"native_calls\":34", "\"native_calls\":9"),
            ("\"raw_calls\":3", "\"raw_calls\":2"),
            ("\"caller_returns\":2", "\"caller_returns\":1"),
            ("\"committed\":true", "\"committed\":false"),
            (
                "\"linux_exit_observed\":false",
                "\"linux_exit_observed\":true",
            ),
            (
                "\"returned_to_caller\":false",
                "\"returned_to_caller\":true",
            ),
            ("\"rcx\":1610616835", "\"rcx\":1610616834"),
            ("\"r11\":514", "\"r11\":12802"),
            ("\"fs_base\":0", "\"fs_base\":1"),
            (
                "\"source_kind\":\"privileged_fw_cfg\"",
                "\"source_kind\":\"ELF\"",
            ),
            ("\"cpu_restored\":true", "\"cpu_restored\":false"),
        ] {
            assert!(
                verify_records(&valid.replace(from, to), &plan, &source).is_err(),
                "accepted{from}"
            );
        }
        assert!(verify_records(&"x".repeat(65537), &plan, &source).is_err());
        assert!(verify_records(&format!("{}\n{valid}", " ".repeat(4097)), &plan, &source).is_err());
    }

    #[test]
    fn reply_hex_is_exact_lowercase_little_endian_without_layout_assumptions() {
        let text = format!("0807060504030201{}0000000000000080", "00".repeat(20 * 8));
        let record = json_parser::new(&format!(r#"{{"frame_before_hex":"{text}"}}"#))
            .parse_record()
            .unwrap();
        let words = reply_frame(&record, "frame_before_hex").unwrap();
        assert_eq!(words[0], 0x0102_0304_0506_0708);
        assert_eq!(words[21], 1 << 63);
        assert!(words[1..21].iter().all(|word| *word == 0));
        for invalid in [
            text[..350].to_string(),
            format!("{text}00"),
            format!("AB{}", &text[2..]),
            format!("gg{}", &text[2..]),
            format!("é{}", &text[2..]),
            format!("0x{}", &text[2..]),
        ] {
            let mut changed = record.clone();
            changed.insert("frame_before_hex".into(), json_scalar::string(invalid));
            assert!(reply_frame(&changed, "frame_before_hex").is_err());
        }
    }

    #[test]
    fn rejects_every_changed_reply_byte_and_correlates_each_before_frame() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().map(str::to_owned).collect::<Vec<_>>();
        for reply_index in [10, 12] {
            let reply = json_parser::new(&lines[reply_index])
                .parse_record()
                .unwrap();
            let before = reply_frame(&reply, "frame_before_hex").unwrap();
            let after = reply_frame(&reply, "frame_after_hex").unwrap();
            for field in ["frame_before_hex", "frame_after_hex"] {
                for byte in 0..176 {
                    let mut words = if field == "frame_before_hex" {
                        before
                    } else {
                        after
                    };
                    words[byte / 8] ^= 1 << (byte % 8 * 8);
                    let mut changed = reply.clone();
                    changed.insert(field.into(), json_scalar::string(frame_hex(&words)));
                    let mut edited = lines.clone();
                    edited[reply_index] = render(&changed);
                    assert!(
                        verify_records(&edited.join("\n"), &plan, &source).is_err(),
                        "{field} byte {byte}"
                    );
                }
            }
            // Mutating both snapshots equally must not conceal a different
            // invocation or an invalid hardware frame behind a preservation claim.
            for index in [0, 2, 3, 5, 6, 7, 8, 9, 10, 15, 16, 17, 18, 19, 20, 21] {
                let (mut changed_before, mut changed_after) = (before, after);
                changed_before[index] ^= 1;
                changed_after[index] ^= 1;
                let mut changed = reply.clone();
                changed.insert(
                    "frame_before_hex".into(),
                    json_scalar::string(frame_hex(&changed_before)),
                );
                changed.insert(
                    "frame_after_hex".into(),
                    json_scalar::string(frame_hex(&changed_after)),
                );
                let mut edited = lines.clone();
                edited[reply_index] = render(&changed);
                assert!(
                    verify_records(&edited.join("\n"), &plan, &source).is_err(),
                    "word {index}"
                );
            }
        }
    }

    #[test]
    fn requires_two_exact_replies_fresh_third_sequence_and_complete_cleanup() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().map(str::to_owned).collect::<Vec<_>>();
        for (index, field, value) in [
            (9, "sequence", 2),
            (9, "number", 13),
            (9, "arg0", 1),
            (9, "result_bits", 0),
            (10, "sequence", 2),
            (10, "result_bits", 0),
            (11, "sequence", 1),
            (11, "number", 12),
            (11, "arg1", 0),
            (11, "result_bits", plan[15]),
            (12, "sequence", 1),
            (12, "result_bits", 0),
            (13, "sequence", 2),
            (13, "result_bits", (-2i64) as u64),
            (14, "raw_calls", 2),
            (14, "caller_returns", 1),
            (14, "native_calls", 9),
            (14, "retired_tasks", 2),
            (14, "copy_attempts", 24),
            (14, "copy_successes", 18),
            (14, "copy_rejections", 5),
        ] {
            let mut changed = json_parser::new(&lines[index]).parse_record().unwrap();
            changed.insert(field.into(), json_scalar::number(value.to_string()));
            let mut edited = lines.clone();
            edited[index] = render(&changed);
            assert!(
                verify_records(&edited.join("\n"), &plan, &source).is_err(),
                "record {index} field {field}"
            );
        }
        for field in [
            "copy_scratch_cleared",
            "source_cleared",
            "tls_cleared",
            "cpu_restored",
            "resources_restored",
            "request_cleared",
        ] {
            let mut changed = json_parser::new(&lines[14]).parse_record().unwrap();
            changed.insert(field.into(), json_scalar::boolean(false));
            let mut edited = lines.clone();
            edited[14] = render(&changed);
            assert!(
                verify_records(&edited.join("\n"), &plan, &source).is_err(),
                "{field}"
            );
        }
        // The third operation is observed evidence, not a guessed Linux service.
        for number in [0, 12, 21, 60, 158, u64::MAX] {
            let mut changed = json_parser::new(&lines[13]).parse_record().unwrap();
            changed.insert("number".into(), json_scalar::number(number.to_string()));
            let mut edited = lines.clone();
            edited[13] = render(&changed);
            verify_records(&edited.join("\n"), &plan, &source).unwrap();
        }
    }

    #[test]
    fn copied_path_requires_every_byte_and_terminator_from_successful_reads() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().map(str::to_owned).collect::<Vec<_>>();
        let reply = json_parser::new(&lines[12]).parse_record().unwrap();
        let boundary = json_parser::new(&lines[11]).parse_record().unwrap();
        let original = required_string(&reply, events[12], "copy_hex").unwrap();
        assert_eq!(original, "2f6574632f6c642e736f2e7072656c6f616400");
        for byte in 0..19 {
            let mut changed = reply.clone();
            let mut hex = original.as_bytes().to_vec();
            hex[byte * 2 + 1] = if hex[byte * 2 + 1] == b'0' {
                b'1'
            } else {
                b'0'
            };
            changed.insert(
                "copy_hex".into(),
                json_scalar::string(String::from_utf8(hex).unwrap()),
            );
            assert!(
                verify_copy(&changed, &boundary, &plan, &source, 2).is_err(),
                "copied byte {byte}"
            );
            let mut changed_source = source.clone();
            changed_source[12 + byte] ^= 1;
            let mut changed_plan = plan;
            changed_plan[3] = linux_loader_entry_artifact::fnv64(&changed_source);
            // Also reject a mutually consistent journal/source mutation: the
            // declared namespace fact is one exact name, including its NUL.
            let changed_hex = changed_source[12..]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            changed.insert("copy_hex".into(), json_scalar::string(changed_hex));
            assert!(
                verify_copy(&changed, &boundary, &changed_plan, &changed_source, 2).is_err(),
                "source byte {byte}"
            );
        }
        for value in [
            original[..36].to_owned(),
            format!("{original}00"),
            original.to_uppercase(),
            format!("0x{original}"),
            format!("gg{}", &original[2..]),
        ] {
            let mut changed = reply.clone();
            changed.insert("copy_hex".into(), json_scalar::string(value));
            assert!(verify_copy(&changed, &boundary, &plan, &source, 2).is_err());
        }
        for (index, field, value) in [
            (10, "copy_sequence", 1),
            (10, "copy_address", 0x60003000),
            (10, "copy_bytes", 1),
            (12, "copy_sequence", 1),
            (12, "copy_sequence", 3),
            (12, "copy_address", 0x60003001),
            (12, "copy_bytes", 18),
            (12, "copy_bytes", 20),
        ] {
            let mut changed = json_parser::new(&lines[index]).parse_record().unwrap();
            changed.insert(field.into(), json_scalar::number(value.to_string()));
            let mut edited = lines.clone();
            edited[index] = render(&changed);
            assert!(
                verify_records(&edited.join("\n"), &plan, &source).is_err(),
                "{index} {field}"
            );
        }
        let mut changed = json_parser::new(&lines[10]).parse_record().unwrap();
        changed.insert("copy_hex".into(), json_scalar::string("00".into()));
        let mut edited = lines;
        edited[10] = render(&changed);
        assert!(verify_records(&edited.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn copied_path_requires_unique_readonly_initialized_extents_with_checked_arithmetic() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().collect::<Vec<_>>();
        let reply = json_parser::new(lines[12]).parse_record().unwrap();
        let boundary = json_parser::new(lines[11]).parse_record().unwrap();
        for (word, value) in [
            (19, 0x60003001),
            (20, 0),
            (20, u64::MAX),
            (21, 0),
            (21, 3),
            (21, 5),
            (21, 7),
            (46, 0x60003001),
            (46, u64::MAX - 4),
            (47, source.len() as u64),
            (47, u64::MAX),
            (48, 18),
            (48, u64::MAX),
        ] {
            let mut changed = plan;
            changed[word] = value;
            assert!(
                verify_copy(&reply, &boundary, &changed, &source, 2).is_err(),
                "plan {word}"
            );
        }
        for partial in [false, true] {
            let mut changed = plan;
            changed[22..25].copy_from_slice(&[0x60003000 + u64::from(partial), 1, 1]);
            assert!(verify_copy(&reply, &boundary, &changed, &source, 2).is_err());
            let mut changed = plan;
            changed[49..52].copy_from_slice(&[0x60003000 + u64::from(partial), 12, 19]);
            assert!(verify_copy(&reply, &boundary, &changed, &source, 2).is_err());
        }
        for address in [0, 0x60002fff, 0x60003001, u64::MAX - 8] {
            let mut changed_boundary = boundary.clone();
            changed_boundary.insert("arg0".into(), json_scalar::number(address.to_string()));
            let mut changed_reply = reply.clone();
            changed_reply.insert(
                "copy_address".into(),
                json_scalar::number(address.to_string()),
            );
            assert!(verify_copy(&changed_reply, &changed_boundary, &plan, &source, 2).is_err());
        }
        // The source-backed name may move within its admitted read-only page,
        // including ending exactly at the page boundary; no fixed pointer is policy.
        for address in [0x60003080, 0x60004000 - 19] {
            let mut changed = plan;
            changed[46] = address;
            let mut changed_boundary = boundary.clone();
            changed_boundary.insert("arg0".into(), json_scalar::number(address.to_string()));
            let mut changed_reply = reply.clone();
            changed_reply.insert(
                "copy_address".into(),
                json_scalar::number(address.to_string()),
            );
            verify_copy(&changed_reply, &changed_boundary, &changed, &source, 2).unwrap();
        }
    }

    #[test]
    fn all_boundaries_require_unique_checked_source_spans_and_hardware_relationships() {
        let (valid, plan, source) = fixture();
        let lines = valid.lines().collect::<Vec<_>>();
        for (index, sequence) in [(9, 1), (11, 2), (13, 3)] {
            let record = json_parser::new(lines[index]).parse_record().unwrap();
            let mut duplicate = plan;
            duplicate[46..49].copy_from_slice(&plan[43..46]);
            assert!(verify_boundary(&record, &duplicate, &source, sequence).is_err());
            for source_offset in [source.len() as u64, u64::MAX] {
                let mut changed = plan;
                changed[44] = source_offset;
                assert!(verify_boundary(&record, &changed, &source, sequence).is_err());
            }
            for (field, value) in [
                ("instruction_pointer", u64::MAX),
                ("syscall_instruction", u64::MAX),
                ("stack_pointer", stack_start - 1),
                ("stack_pointer", stack_end),
                ("rcx", 0),
                ("r11", 2),
                ("r11", 0x3202),
                ("fs_base", 1),
            ] {
                let mut changed = record.clone();
                changed.insert(field.into(), json_scalar::number(value.to_string()));
                assert!(
                    verify_boundary(&changed, &plan, &source, sequence).is_err(),
                    "sequence {sequence} field {field}"
                );
            }
        }
    }

    #[test]
    fn selection_preserves_higher_profiles() {
        assert!(selected(&[feature]));
        assert!(selected(&[
            feature,
            "linux_tls_test",
            "shared_veil_test",
            "workspace_dev"
        ]));
        let lower_profiles = [
            (
                linux_tls_smoke::feature,
                linux_tls_smoke::selected as fn(&[&str]) -> bool,
            ),
            (shared_veil_smoke::feature, shared_veil_smoke::selected),
            (
                veil_application_smoke::feature,
                veil_application_smoke::selected,
            ),
            (
                linux_application_smoke::feature,
                linux_application_smoke::selected,
            ),
            (
                elf_application_smoke::feature,
                elf_application_smoke::selected,
            ),
            (elf_relaunch_smoke::feature, elf_relaunch_smoke::selected),
            (elf_document_smoke::feature, elf_document_smoke::selected),
            (
                native_relaunch_smoke::feature,
                native_relaunch_smoke::selected,
            ),
            (
                native_document_smoke::feature,
                native_document_smoke::selected,
            ),
            (
                native_interactive_smoke::feature,
                native_interactive_smoke::selected,
            ),
            (
                native_repeated_smoke::feature,
                native_repeated_smoke::selected,
            ),
            (
                native_durable_failure_smoke::feature,
                native_durable_failure_smoke::selected,
            ),
            (
                native_durable_smoke::feature,
                native_durable_smoke::selected,
            ),
            (
                native_runtime_smoke::feature,
                native_runtime_smoke::selected,
            ),
            (
                native_application_smoke::feature,
                native_application_smoke::selected,
            ),
            (ny_object_smoke::feature, ny_object_smoke::selected),
            (
                native_editor_workspace::feature,
                native_editor_workspace::selected,
            ),
            (mixed_workspace::feature, mixed_workspace::selected),
            (
                application_profile_smoke::feature,
                application_profile_smoke::selected,
            ),
            (owned_source_smoke::feature, owned_source_smoke::selected),
            (owned_tls_smoke::feature, owned_tls_smoke::selected),
            (
                owned_multi_region_smoke::feature,
                owned_multi_region_smoke::selected,
            ),
            (
                owned_dispatcher_smoke::feature,
                owned_dispatcher_smoke::selected,
            ),
            (dispatcher_smoke::feature, dispatcher_smoke::selected),
            (owned_workspace_cpu::feature, owned_workspace_cpu::selected),
            (owned_workspace::feature, owned_workspace::selected),
            (workspace_dev::feature, workspace_dev::selected),
        ];
        let mut expanded = vec![feature];
        for (lower, selector) in lower_profiles {
            let features = [feature, lower];
            assert!(selected(&features), "rejected loader with {lower}");
            assert!(!selector(&features), "also selected {lower}");
            expanded.push(lower);
        }
        assert!(selected(&expanded));
        for (lower, selector) in lower_profiles {
            assert!(!selector(&expanded), "expanded also selected {lower}");
        }
        assert!(!selected(all_kernel_features));
        for higher in [
            "fault_test",
            "circle_test",
            "control_test",
            "rite_test",
            "memory_test",
            "interrupt_test",
            "supervision_test",
            "shell_vessel_test",
            "input_wait_test",
            "display_vessel_test",
            "supervised_renderer_test",
            "semantic_surface_transport_test",
            "semantic_surface_presentation_test",
            "desktop_dev",
        ] {
            assert!(!selected(&[feature, higher]), "accepted{higher}");
        }
    }

    fn render(record: &structured_record) -> String {
        format!(
            "{{{}}}",
            record
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        json_scalar::string(s) => format!("{s:?}"),
                        json_scalar::number(s) => s.clone(),
                        json_scalar::boolean(b) => b.to_string(),
                        json_scalar::null => "null".into(),
                    };
                    format!("{name:?}:{value}")
                })
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}
