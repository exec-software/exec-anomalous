//! Independent serial oracle for admitted NIL execution in a native task.
use super::*;

pub(super) const feature: &str = "native_execution_test";
const ready_event: &str = "kernel.native_execution_test.ready";
const scenario_event: &str = "kernel.native_execution_test.scenario";
const passed_event: &str = "kernel.native_execution_test.passed";
const greeting: &str = "Anomalous manifest: hello";
const greeting_bytes: u64 = 26;
const arena_bases: [u64; 2] = [0x804000, 0x828000];
const arena_bytes: u64 = 131072;
const stack_bytes: u64 = 32768;
const code_pages: u64 = 8;
const data_frames: u64 = code_pages + 2 + 32 + 8 + 4;
const user_table_frames: u64 = 8;
const network_device_line: usize = 5;
const network_interrupt_start: usize = 8;
const network_interrupt_end: usize = network_interrupt_start + 5;
pub(super) const offline_boot_records: usize = network_interrupt_end + 1;
const greeting_start: usize = offline_boot_records;
const greeting_end: usize = greeting_start + 2;

struct package_fixture {
    manifest_fixture: usize,
    bytes: u32,
    sha256: &'static str,
    fnv64: u64,
    edition_bytes: u32,
    edition_sha256: &'static str,
    authority: u64,
}

const console: package_fixture = package_fixture {
    manifest_fixture: 2,
    bytes: 596,
    sha256: "585cc723c757edf3219eb4564c5a7cb3a38eedbbd48a9545a270c3bfd18f2fed",
    fnv64: 0x771a45936b84d907,
    edition_bytes: 379,
    edition_sha256: "7dd9640422d35d31386b72393162ce4d08451956384d624b53b34714fe4a051f",
    authority: 1,
};
const arithmetic: package_fixture = package_fixture {
    manifest_fixture: 0,
    bytes: 856,
    sha256: "e5c9bdf3a50f6006d0287f7dc13d1437eab22352a953b42a6ea5679649d63cea",
    fnv64: 0x991225a06ba96b59,
    edition_bytes: 636,
    edition_sha256: "b015b6d807ab0b01821364d3d71bbe1d38dacdb073910dcba42f41c91ee86b63",
    authority: 0,
};

enum outcome {
    returned(i64),
    instruction_limit,
    manifest_ceiling,
}

impl outcome {
    const fn status(&self) -> (&'static str, u32) {
        match self {
            Self::returned(_) => ("returned", 1),
            Self::instruction_limit => ("execution_refused", 2),
            Self::manifest_ceiling => ("admission_refused", 3),
        }
    }

    const fn reason(&self) -> (&'static str, u32) {
        match self {
            Self::returned(_) => ("none", 0),
            Self::instruction_limit => ("instruction_limit", 0x101),
            Self::manifest_ceiling => ("manifest_ceiling", 13),
        }
    }
}

struct execution_fixture {
    package: &'static package_fixture,
    outcome: outcome,
    ceiling: u64,
    fuel: u32,
    instructions: u32,
    line: u32,
    writes: u32,
}

const cases: [execution_fixture; 4] = [
    execution_fixture {
        package: &console,
        outcome: outcome::returned(0),
        ceiling: 1,
        fuel: 64,
        instructions: 5,
        line: 14,
        writes: 1,
    },
    execution_fixture {
        package: &console,
        outcome: outcome::instruction_limit,
        ceiling: 1,
        fuel: 2,
        instructions: 2,
        line: 12,
        writes: 1,
    },
    execution_fixture {
        package: &console,
        outcome: outcome::manifest_ceiling,
        ceiling: 0,
        fuel: 64,
        instructions: 0,
        line: 0,
        writes: 0,
    },
    execution_fixture {
        package: &arithmetic,
        outcome: outcome::returned(42),
        ceiling: 0,
        fuel: 64,
        instructions: 15,
        line: 21,
        writes: 0,
    },
];

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn verify_package(fixture: &package_fixture, bytes: &[u8]) -> Result<(), String> {
    let checksum = bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    if bytes.len() != fixture.bytes as usize
        || checksum != fixture.fnv64
        || hex(&anomalous_program_manifest::sha256(bytes)) != fixture.sha256
    {
        return Err("native execution package differs from its independent pins".into());
    }
    Ok(())
}

fn prepare_fixtures(root: &Path, build: &Path) -> Result<Vec<PathBuf>, String> {
    let packages = native_manifest_smoke::fixture_images(root)?;
    let output = build.join("native-execution");
    fs::create_dir_all(&output)
        .map_err(|error| format!("create execution fixture directory: {error}"))?;
    cases
        .iter()
        .enumerate()
        .map(|(index, case)| {
            let bytes = &packages[case.package.manifest_fixture];
            verify_package(case.package, bytes)?;
            let path = output.join(format!("edition-{index}.re"));
            fs::write(&path, bytes)
                .map_err(|error| format!("retain execution fixture: {error}"))?;
            Ok(path)
        })
        .collect()
}

pub(super) fn build() -> Result<built_image, String> {
    let root = repository_root()?;
    prepare_fixtures(&root, &root.join("build"))?;
    let image = build_image_with_context(&[feature], None)?;
    println!("native execution image inspected: {}", image.path.display());
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let output = repository_root()?.join("build");
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let sources = (0..cases.len())
        .map(|index| output.join(format!("native-execution/edition-{index}.re")))
        .collect::<Vec<_>>();
    let small = run_size(
        &image,
        &sources,
        "96M",
        &output.join("qemu_native_execution_96M.log"),
    )?;
    let large = run_size(
        &image,
        &sources,
        "320M",
        &output.join("qemu_native_execution_320M.log"),
    )?;
    let delta = (320u64 - 96) * 1024 * 1024 / memory_frame_size;
    if small.total_frames != memory_total_frames
        || large.total_frames != memory_total_frames
        || large.free_frames.checked_sub(small.free_frames) != Some(delta)
        || small
            .unavailable_frames
            .checked_sub(large.unavailable_frames)
            != Some(delta)
    {
        return Err("native execution RAM evidence differs from the 224-MiB frame delta".into());
    }
    println!(
        "native execution at 96M and 320M verified console return 0, fuel exhaustion after output, ceiling refusal, arithmetic return 42, and complete task retirement (stack touched: {} / {} bytes)",
        small.stack_high_water, large.stack_high_water
    );
    Ok(())
}

fn run_size(
    image: &built_image,
    sources: &[PathBuf],
    memory: &str,
    log: &Path,
) -> Result<run_evidence, String> {
    if sources.len() != cases.len() {
        return Err("native execution source catalog size changed".into());
    }
    remove_optional_file(log)?;
    let table_frames = user_table_frames + native_resident_table_frames(image)?;
    let mut command = qemu_command_with_memory(&image.path, memory)?;
    command.args([
        "-nic",
        "none",
        "-cpu",
        "Nehalem",
        "-display",
        "none",
        "-monitor",
        "none",
        "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04",
    ]);
    for (index, (source, case)) in sources.iter().zip(&cases).enumerate() {
        let bytes = native_manifest_smoke::read_bounded(source, case.package.bytes as usize)?;
        verify_package(case.package, &bytes)?;
        command.arg("-fw_cfg").arg(format!(
            "name=opt/anomalous-execution-{index},file={}",
            source.display()
        ));
    }
    let mut evidence = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        fs::write(log, transcript)
            .map_err(|error| format!("retain native execution transcript: {error}"))?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!("native execution QEMU failed: {:?}", status.code()));
        }
        evidence = Some(verify_records(transcript, table_frames)?);
        Ok(())
    })?;
    evidence.ok_or_else(|| "native execution run supplied no evidence".into())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for candidate in [
        feature,
        "native_execution_profile",
        "opt/anomalous-execution-",
    ] {
        if symbols.contains(candidate)
            || bytes
                .windows(candidate.len())
                .any(|chunk| chunk == candidate.as_bytes())
        {
            return Err(format!(
                "normal image retains native execution profile marker {candidate:?}"
            ));
        }
    }
    Ok(())
}

#[derive(Debug)]
struct run_evidence {
    free_frames: u64,
    unavailable_frames: u64,
    total_frames: u64,
    stack_high_water: u64,
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    verify_records(transcript, user_table_frames + 1).map(|_| ())
}

pub(super) fn verify_offline_boot(lines: &[&str]) -> Result<Vec<structured_record>, String> {
    if lines.len() != offline_boot_records {
        return Err("offline native execution boot record count changed".into());
    }
    network_device_smoke::verify_absent_device(lines[network_device_line])?;
    network_device_smoke::verify_absent_interrupt_records(
        &lines[network_interrupt_start..network_interrupt_end],
    )?;
    // Pass only the original boot records to the native manifest verifier.
    let records = lines[..network_device_line]
        .iter()
        .chain(&lines[network_device_line + 1..network_interrupt_start])
        .chain(&lines[network_interrupt_end..])
        .map(|line| json_parser::new(line).parse_record())
        .collect::<Result<Vec<_>, _>>()?;
    native_manifest_smoke::verify_boot(&records)?;
    Ok(records)
}

fn verify_records(transcript: &str, table_frames: u64) -> Result<run_evidence, String> {
    let lines = transcript.lines().collect::<Vec<_>>();
    if lines.len() != greeting_end + 1 + cases.len() + 1
        || lines[greeting_start..greeting_end] != [greeting; 2]
    {
        return Err(
            "native execution requires exactly two authored greetings before its complete report"
                .into(),
        );
    }
    if lines.iter().any(|line| line.trim() != *line) {
        return Err("native execution record includes unexpected surrounding text".into());
    }
    let boot = verify_offline_boot(&lines[..greeting_start])?;
    let records = lines[greeting_end..]
        .iter()
        .map(|line| json_parser::new(line).parse_record())
        .collect::<Result<Vec<_>, _>>()?;
    let memory = &boot[4];
    let free_frames = required_number(memory, "kernel.memory.ready", "free_frames")?;
    if free_frames < data_frames + table_frames + 1 {
        return Err("native execution boot budget is too small".into());
    }
    verify_ready(&records[0], free_frames, table_frames)?;
    let mut stack_high_water = 0;
    for (index, case) in cases.iter().enumerate() {
        let touched = verify_scenario(&records[1 + index], index, case)?;
        stack_high_water = stack_high_water.max(touched);
    }
    verify_passed(&records[1 + cases.len()])?;
    Ok(run_evidence {
        free_frames,
        unavailable_frames: required_number(memory, "kernel.memory.ready", "unavailable_frames")?,
        total_frames: required_number(memory, "kernel.memory.ready", "total_frames")?,
        stack_high_water,
    })
}

pub(super) fn verify_numbers(
    record: &structured_record,
    event: &str,
    numbers: &[(&str, u64)],
    extra: &[&str],
) -> Result<(), String> {
    let fields = numbers
        .iter()
        .map(|(field, _)| *field)
        .chain(extra.iter().copied())
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, value) in numbers {
        require_number(record, event, field, *value)?;
    }
    Ok(())
}

fn verify_ready(
    record: &structured_record,
    free_frames: u64,
    table_frames: u64,
) -> Result<(), String> {
    verify_numbers(
        record,
        ready_event,
        &[
            ("tasks", 1),
            ("scenarios", 4),
            ("code_pages", code_pages),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("stack_bytes", stack_bytes),
            ("mappings", 4),
            ("data_frames", data_frames),
            ("table_frames", table_frames),
            ("leases", 6),
            ("free_frames", free_frames),
        ],
        &["vendor", "edition_mapped"],
    )?;
    if !matches!(record.get("vendor"), Some(json_scalar::string(value))
        if matches!(value.as_str(), "GenuineIntel" | "AuthenticAMD" | "HygonGenuine"))
    {
        return Err("native execution CPU vendor is not admitted".into());
    }
    require_bool(record, ready_event, "edition_mapped", false)
}

fn verify_scenario(
    record: &structured_record,
    index: usize,
    case: &execution_fixture,
) -> Result<u64, String> {
    let writes = u64::from(case.writes);
    verify_numbers(
        record,
        scenario_event,
        &[
            ("scenario", index as u64),
            ("arena_base", arena_bases[index % 2]),
            ("zeroed_bytes", arena_bytes),
            ("calls", 3 + writes),
            ("invalid", 0),
            ("exits", 1),
            ("bootstrap_services", 2 | case.ceiling),
            ("console_attempts", writes),
            ("console_writes", writes),
            ("console_rejected", 0),
            ("console_bytes", writes * greeting_bytes),
            ("edition_attempts", 1),
            ("edition_reads", 1),
            ("edition_rejected", 0),
            ("edition_read_bytes", u64::from(case.package.bytes)),
            ("edition_source_reads", 1),
            ("allocator_service_borrows", 2),
            ("allocator_nested_denials", 1),
            ("instructions", u64::from(case.instructions)),
            ("line", u64::from(case.line)),
        ],
        &[
            "timer_ticks",
            "stack_touched_bytes",
            "status",
            "reason",
            "result",
            "report_hex",
            "resources_restored",
            "authority_revoked",
            "source_released",
        ],
    )?;
    required_number(record, scenario_event, "timer_ticks")?;
    let touched = required_number(record, scenario_event, "stack_touched_bytes")?;
    if touched == 0 || touched > stack_bytes || !touched.is_multiple_of(8) {
        return Err(
            "native execution stack evidence lies outside the retained guarded stack".into(),
        );
    }
    require_string(record, scenario_event, "status", case.outcome.status().0)?;
    require_string(record, scenario_event, "reason", case.outcome.reason().0)?;
    match case.outcome {
        outcome::returned(result) => match record.get("result") {
            Some(json_scalar::number(value)) if value == &result.to_string() => {}
            _ => return Err("native execution return differs from the signed NIL result".into()),
        },
        _ if !matches!(record.get("result"), Some(json_scalar::null)) => {
            return Err("native execution refusal unexpectedly reports a result".into());
        }
        _ => {}
    }
    for field in ["resources_restored", "authority_revoked", "source_released"] {
        require_bool(record, scenario_event, field, true)?;
    }
    require_string(record, scenario_event, "report_hex", &expected_report(case))?;
    Ok(touched)
}

fn verify_passed(record: &structured_record) -> Result<(), String> {
    let cleanup = [
        "source_released",
        "allocator_available",
        "resources_restored",
        "authority_revoked",
        "edition_frame_preserved",
    ];
    let mut strings_and_flags = cleanup.to_vec();
    strings_and_flags.push("source_language");
    verify_numbers(
        record,
        passed_event,
        &[
            ("program_tasks", 4),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("zeroed_bytes", 4 * arena_bytes),
            ("editions_executed", 3),
            ("returned", 2),
            ("execution_refused", 1),
            ("admission_refused", 1),
            ("console_writes", 2),
            ("console_bytes", 52),
        ],
        &strings_and_flags,
    )?;
    for field in cleanup {
        require_bool(record, passed_event, field, true)?;
    }
    require_string(record, passed_event, "source_language", "rust")
}

// The guest report codec cannot supply the oracle's expected encoding. Set all
// fields directly, including the private and reserved bytes of the refusal.
fn expected_report(case: &execution_fixture) -> String {
    let mut report = [0; 128];
    report[..8].copy_from_slice(b"ANXRPT01");
    report[8..10].copy_from_slice(&1u16.to_le_bytes());
    report[10..12].copy_from_slice(&128u16.to_le_bytes());
    let admitted = !matches!(case.outcome, outcome::manifest_ceiling);
    let authority = if admitted { case.package.authority } else { 0 };
    let edition_bytes = if admitted {
        case.package.edition_bytes
    } else {
        0
    };
    for (at, value) in [
        (12, case.outcome.status().1),
        (16, case.outcome.reason().1),
        (20, case.instructions),
        (48, case.package.bytes),
        (52, edition_bytes),
        (56, 1),
        (60, case.package.bytes),
        (72, case.writes),
        (76, case.writes * greeting_bytes as u32),
        (80, case.line),
        (84, case.fuel),
    ] {
        report[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (at, value) in [(24, case.ceiling), (32, authority), (40, authority)] {
        report[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    if let outcome::returned(value) = case.outcome {
        report[64..72].copy_from_slice(&value.to_le_bytes());
    }
    if admitted {
        for (byte, pair) in report[96..]
            .iter_mut()
            .zip(case.package.edition_sha256.as_bytes().chunks_exact(2))
        {
            *byte = u8::from_str_radix(str::from_utf8(pair).expect("ASCII fixture digest"), 16)
                .expect("hex fixture digest");
        }
    }
    hex(&report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_transcript() -> Vec<String> {
        let mut lines = [
            r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
            r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
            r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
            r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":81920000}"#,
            r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":20000,"unavailable_frames":1028576,"data_owned_frames":0,"table_owned_frames":0}"#,
            r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
            r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
            r#"{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":32,"vector_count":16,"pit_input_hz":1193182,"pit_divisor":11932,"timebase_generation":1,"initial_master_mask":255,"initial_slave_mask":255,"master_mask":252,"slave_mask":255,"input_available":true,"input_source_generation":1,"input_queue_capacity":64,"nmi_masked":true,"if_enabled":true}"#,
            "Anomalous manifest: hello",
            "Anomalous manifest: hello",
        ].into_iter().map(str::to_owned).collect::<Vec<_>>();
        lines.insert(
            network_device_line,
            network_device_smoke::absent_device.into(),
        );
        lines.splice(
            network_interrupt_start..network_interrupt_start,
            network_device_smoke::absent_interrupt_records.map(str::to_owned),
        );
        lines.push(format!(
            r#"{{"schema":1,"event":"kernel.native_execution_test.ready","level":"info","vendor":"GenuineIntel","tasks":1,"scenarios":4,"code_pages":{code_pages},"descriptor_bytes":256,"arena_bytes":131072,"stack_bytes":32768,"mappings":4,"data_frames":{data_frames},"table_frames":9,"leases":6,"free_frames":20000,"edition_mapped":false}}"#
        ));
        for (index, (status, reason, result, instructions, line)) in [
            ("returned", "none", "0", 5, 14),
            ("execution_refused", "instruction_limit", "null", 2, 12),
            ("admission_refused", "manifest_ceiling", "null", 0, 0),
            ("returned", "none", "42", 15, 21),
        ]
        .into_iter()
        .enumerate()
        {
            let writes = u64::from(index < 2);
            let base = if index % 2 == 0 { 8404992 } else { 8552448 };
            let size = if index == 3 { 856 } else { 596 };
            lines.push(format!(
                r#"{{"schema":1,"event":"kernel.native_execution_test.scenario","level":"info","scenario":{index},"arena_base":{base},"zeroed_bytes":131072,"stack_touched_bytes":8192,"calls":{},"timer_ticks":2,"invalid":0,"exits":1,"bootstrap_services":{},"console_attempts":{writes},"console_writes":{writes},"console_rejected":0,"console_bytes":{},"edition_attempts":1,"edition_reads":1,"edition_rejected":0,"edition_read_bytes":{size},"edition_source_reads":1,"allocator_service_borrows":2,"allocator_nested_denials":1,"status":"{status}","reason":"{reason}","result":{result},"instructions":{instructions},"line":{line},"report_hex":"{}","resources_restored":true,"authority_revoked":true,"source_released":true}}"#,
                3 + writes, 2 + writes, 26 * writes, expected_report(&cases[index])
            ));
        }
        lines.push(r#"{"schema":1,"event":"kernel.native_execution_test.passed","level":"info","program_tasks":4,"descriptor_bytes":256,"arena_bytes":131072,"zeroed_bytes":524288,"editions_executed":3,"returned":2,"execution_refused":1,"admission_refused":1,"console_writes":2,"console_bytes":52,"source_released":true,"allocator_available":true,"resources_restored":true,"authority_revoked":true,"edition_frame_preserved":true,"source_language":"rust"}"#.into());
        lines
    }

    #[test]
    fn expanded_residency_requires_exactly_one_extra_table() {
        let small = valid_transcript().join("\n");
        let large = small.replace(r#""table_frames":9"#, r#""table_frames":10"#);
        assert!(verify_records(&small, 10).is_err());
        verify_records(&large, 10).unwrap();
        assert!(verify_transcript(&large).is_err());
    }

    #[test]
    fn packed_report_matches_independent_wire_pins() {
        for (case, expected) in cases.iter().zip([
            "224533ce8a7d8bda816244ba96d81238051aae59cf96bef64d7eb6655a98014b",
            "6393291776b3ac5b2e2b42c0bf5157fd219fefa0a057c31101fd65db5f4cd21b",
            "6f3e19e2331e7cb57971e4e9a8ff5e87cb5e8d3af7f7485990d57202539b0bf8",
            "4c41dff9da31dbfc6ec741db6f72b61288d8c20e0799bcbf24ae7f43b4e120dd",
        ]) {
            let wire = expected_report(case);
            let bytes = wire
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(hex(&anomalous_program_manifest::sha256(&bytes)), expected);
        }
    }

    #[test]
    fn transcript_requires_all_outputs_and_ordered_lifecycle_records() {
        let lines = valid_transcript();
        verify_transcript(&lines.join("\n")).unwrap();
        for index in 0..lines.len() {
            let mut changed = lines.clone();
            changed.remove(index);
            assert!(verify_transcript(&changed.join("\n")).is_err());
        }
        let mut reordered = lines.clone();
        reordered.swap(greeting_end + 1, greeting_end + 2);
        assert!(verify_transcript(&reordered.join("\n")).is_err());
        let mut reordered_boot = lines.clone();
        reordered_boot.swap(0, 1);
        assert!(verify_transcript(&reordered_boot.join("\n")).is_err());
        let valid = lines.join("\n");
        assert!(verify_transcript(&valid.replace("hello\n", "hello \n")).is_err());
        assert!(
            verify_transcript(&valid.replace("hello\n", "hello\nAnomalous manifest: hello\n"))
                .is_err()
        );
    }

    #[test]
    fn transcript_requires_network_absence_at_boot_positions() {
        let lines = valid_transcript();
        for (index, original, changed) in [
            (network_device_line, r#""opened":false"#, r#""opened":true"#),
            (
                network_interrupt_start,
                r#""unmasked":false"#,
                r#""unmasked":true"#,
            ),
            (
                network_interrupt_start + 2,
                r#""grants":2"#,
                r#""grants":1"#,
            ),
        ] {
            let mut edited = lines.clone();
            edited[index] = edited[index].replace(original, changed);
            assert_ne!(edited[index], lines[index]);
            assert!(verify_transcript(&edited.join("\n")).is_err());
        }
        for (left, right) in [
            (network_device_line, network_device_line + 1),
            (network_interrupt_start, network_interrupt_start + 1),
            (network_interrupt_end - 1, network_interrupt_end),
        ] {
            let mut reordered = lines.clone();
            reordered.swap(left, right);
            assert!(verify_transcript(&reordered.join("\n")).is_err());
        }
    }

    #[test]
    fn transcript_checks_transport_result_report_and_cleanup() {
        let lines = valid_transcript();
        let ready = greeting_end;
        let scenario = ready + 1;
        let passed = scenario + cases.len();
        for (index, original, changed) in [
            (ready, r#""free_frames":20000"#, r#""free_frames":20001"#),
            (scenario, r#""edition_reads":1"#, r#""edition_reads":0"#),
            (
                scenario,
                r#""stack_touched_bytes":8192"#,
                r#""stack_touched_bytes":8191"#,
            ),
            (
                scenario,
                r#""status":"returned""#,
                r#""status":"returned","unexpected":0"#,
            ),
            (scenario + 1, r#""result":null"#, r#""result":0"#),
            (
                scenario + 1,
                r#""console_bytes":26"#,
                r#""console_bytes":0"#,
            ),
            (
                scenario + 2,
                r#""bootstrap_services":2"#,
                r#""bootstrap_services":3"#,
            ),
            (scenario + 3, r#""result":42"#, r#""result":41"#),
            (
                passed,
                r#""source_released":true"#,
                r#""source_released":false"#,
            ),
        ] {
            let mut edited = lines.clone();
            edited[index] = edited[index].replace(original, changed);
            assert_ne!(edited[index], lines[index]);
            assert!(verify_transcript(&edited.join("\n")).is_err());
        }
        for (index, case) in cases.iter().enumerate() {
            let wire = expected_report(case);
            for byte in 0..128 {
                let mut edited = lines.clone();
                let mut replaced = wire.clone();
                let start = byte * 2;
                let replacement = if &wire[start..start + 2] == "ff" {
                    "00"
                } else {
                    "ff"
                };
                replaced.replace_range(start..start + 2, replacement);
                edited[scenario + index] = edited[scenario + index].replace(&wire, &replaced);
                assert!(
                    verify_transcript(&edited.join("\n")).is_err(),
                    "case {index}, byte {byte}"
                );
            }
        }
    }
}
