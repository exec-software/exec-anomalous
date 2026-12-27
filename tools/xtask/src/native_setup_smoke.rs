//! Independent transport and execution oracle for the scoped setup response.
use super::*;
use anomalous_program_flow::{setup_response, validation_workspace};

pub(super) const feature: &str = "native_setup_test";
const fixture_variable: &str = "ANOMALOUS_NATIVE_SETUP_FIXTURES";
const ready_event: &str = "kernel.native_setup_test.ready";
const scenario_event: &str = "kernel.native_setup_test.scenario";
const passed_event: &str = "kernel.native_setup_test.passed";
const arena_bases: [u64; 2] = [0xa04000, 0xc04000];
const arena_bytes: u64 = 1_310_720;
const stack_bytes: u64 = 1_048_576;
const code_pages: u64 = 36;
const data_frames: u64 = code_pages + 2 + arena_bytes / 4096 + stack_bytes / 4096 + 4;
const user_table_frames: u64 = 9;
const response_bytes: usize = 113;
const response_sha256: &str = "48409276d64c9c2bd45c2dc5808d7eee59373f9e6bc9a3aa44ca2052126a7714";
const fuel: u32 = 2048;

struct package_fixture {
    file: &'static str,
    edition_bytes: usize,
    edition_sha256: &'static str,
    package_bytes: u32,
    package_sha256: &'static str,
    package_fnv64: u64,
}

const packages: [package_fixture; 3] = [
    package_fixture {
        file: "setup-first-run-text.nil",
        edition_bytes: 40352,
        edition_sha256: "07600e75e3418bd01b87d55864c6c6906a00291aff07607c24dabda9ccdf288f",
        package_bytes: 40554,
        package_sha256: "bb1be6eacdb27a3f498cc2179c231b02c8f1e8805d56c99cd3195098dafc2b8d",
        package_fnv64: 0xc6b165f4e6137e82,
    },
    package_fixture {
        file: "setup-malformed-text.nil",
        edition_bytes: 39814,
        edition_sha256: "25b996e639e1672a1e40889aea2fc87566f1144012fc51c90314cf421c29e211",
        package_bytes: 40016,
        package_sha256: "d1dce25ba6fdb2790c6429ab55e96dbb0586b436d25cdae00c986662d574df51",
        package_fnv64: 0xb7b4478aa69318d9,
    },
    package_fixture {
        file: "setup-wrong-boolean-text.nil",
        edition_bytes: 39902,
        edition_sha256: "b815c6ba0b0fb8d8924ada843caca9167a7cf45254fe0e80dd867e3018a3515e",
        package_bytes: 40104,
        package_sha256: "e6a15450f209aa9846b0beaaecfb72e9e62de08426a71721000333024f2f7d35",
        package_fnv64: 0xb2636295a5f14184,
    },
];

struct scenario_fixture {
    package: usize,
    result: Option<u64>,
    instructions: u32,
    line: u32,
    writes: u32,
}

impl scenario_fixture {
    fn source(&self) -> &package_fixture {
        &packages[self.package]
    }

    fn ceiling(&self) -> u64 {
        u64::from(self.result.is_some())
    }

    fn reads(&self) -> u32 {
        self.source().package_bytes.div_ceil(4096)
    }

    fn output_bytes(&self) -> u32 {
        self.writes * response_bytes as u32
    }
}

const cases: [scenario_fixture; 4] = [
    scenario_fixture {
        package: 0,
        result: Some(0),
        instructions: 1678,
        line: 12,
        writes: 1,
    },
    scenario_fixture {
        package: 1,
        result: Some(42),
        instructions: 193,
        line: 12,
        writes: 0,
    },
    scenario_fixture {
        package: 2,
        result: Some(42),
        instructions: 1663,
        line: 12,
        writes: 0,
    },
    scenario_fixture {
        package: 0,
        result: None,
        instructions: 0,
        line: 0,
        writes: 0,
    },
];

fn fixtures_directory() -> Result<PathBuf, String> {
    let path = env::var_os(fixture_variable).map(PathBuf::from).ok_or_else(|| {
        format!("set {fixture_variable} to the absolute directory of the pinned local setup fixtures")
    })?;
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!(
            "{fixture_variable} must name an existing absolute directory"
        ));
    }
    Ok(path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn pinned_bytes(path: &Path, length: usize, expected: &str) -> Result<Vec<u8>, String> {
    let bytes = native_manifest_smoke::read_bounded(path, length)?;
    if bytes.len() != length || hex(&anomalous_program_manifest::sha256(&bytes)) != expected {
        return Err(format!(
            "native setup fixture differs from its independent pin: {}",
            path.display()
        ));
    }
    Ok(bytes)
}

fn response_fixture(directory: &Path) -> Result<Vec<u8>, String> {
    pinned_bytes(
        &directory.join("renderer-response.body"),
        response_bytes,
        response_sha256,
    )
}

fn verify_package(spec: &package_fixture, image: &[u8]) -> Result<(), String> {
    let checksum = image.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    if image.len() != spec.package_bytes as usize
        || checksum != spec.package_fnv64
        || hex(&anomalous_program_manifest::sha256(image)) != spec.package_sha256
    {
        return Err(format!(
            "native setup package differs from independent image pins: {}",
            spec.file
        ));
    }
    Ok(())
}

fn prepare_fixtures(directory: &Path, output: &Path) -> Result<(), String> {
    let editions = packages
        .iter()
        .map(|spec| {
            pinned_bytes(
                &directory.join(spec.file),
                spec.edition_bytes,
                spec.edition_sha256,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut workspace = validation_workspace::new();
    let mut images = Vec::new();
    for (spec, edition) in packages.iter().zip(&editions) {
        let mut image = vec![0; setup_response::maximum_image_bytes];
        let length =
            setup_response::encode(edition, &mut image, &mut workspace).map_err(|error| {
                format!("pack local setup fixture {}: {}", spec.file, error.as_str())
            })?;
        image.truncate(length);
        verify_package(spec, &image)?;
        images.push(image);
    }
    fs::create_dir_all(output)
        .map_err(|error| format!("create native setup fixture directory: {error}"))?;
    for (index, case) in cases.iter().enumerate() {
        fs::write(
            output.join(format!("edition-{index}.re")),
            &images[case.package],
        )
        .map_err(|error| format!("retain native setup fixture {index}: {error}"))?;
    }
    Ok(())
}

pub(super) fn build() -> Result<built_image, String> {
    let directory = fixtures_directory()?;
    response_fixture(&directory)?;
    prepare_fixtures(&directory, &repository_root()?.join("build/native-setup"))?;
    let image = build_image_with_context(
        &[
            native_manifest_smoke::feature,
            native_execution_smoke::feature,
            feature,
        ],
        None,
    )?;
    println!("native setup image inspected: {}", image.path.display());
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let response = response_fixture(&fixtures_directory()?)?;
    let output = repository_root()?.join("build");
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let small = run_size(&image, &output, "96M", &response)?;
    let large = run_size(&image, &output, "320M", &response)?;
    let delta = (320u64 - 96) * 1024 * 1024 / memory_frame_size;
    if small.total_frames != memory_total_frames
        || large.total_frames != memory_total_frames
        || large.free_frames.checked_sub(small.free_frames) != Some(delta)
        || small
            .unavailable_frames
            .checked_sub(large.unavailable_frames)
            != Some(delta)
    {
        return Err("native setup RAM evidence differs from the 224-MiB frame delta".into());
    }
    println!(
        "native setup at 96M and 320M matched the Linux response bytes, rejected malformed and mistyped state without output, denied execution without console authority, and retired all four tasks (stack touched: {} / {} bytes)",
        small.stack_high_water, large.stack_high_water
    );
    Ok(())
}

fn run_size(
    image: &built_image,
    output: &Path,
    memory: &str,
    response: &[u8],
) -> Result<evidence, String> {
    let log = output.join(format!("qemu_native_setup_{memory}.log"));
    remove_optional_file(&log)?;
    let table_frames = user_table_frames + native_resident_table_frames(image)?;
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
    ]);
    for (index, case) in cases.iter().enumerate() {
        let source = output.join(format!("native-setup/edition-{index}.re"));
        let bytes =
            native_manifest_smoke::read_bounded(&source, case.source().package_bytes as usize)?;
        verify_package(case.source(), &bytes)?;
        command.arg("-fw_cfg").arg(format!(
            "name=opt/anomalous-setup-{index},file={}",
            source.display()
        ));
    }
    let mut result = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        fs::write(&log, transcript)
            .map_err(|error| format!("retain native setup transcript: {error}"))?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!("native setup QEMU failed: {:?}", status.code()));
        }
        result = Some(verify_records_for_image(
            transcript,
            response,
            table_frames,
        )?);
        Ok(())
    })?;
    result.ok_or_else(|| "native setup run supplied no evidence".into())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for candidate in [
        feature,
        "native_setup_profile",
        "x86_64_native_setup",
        "opt/anomalous-setup-",
    ] {
        if symbols.contains(candidate)
            || bytes
                .windows(candidate.len())
                .any(|window| window == candidate.as_bytes())
        {
            return Err(format!(
                "normal image retains native setup profile marker {candidate:?}"
            ));
        }
    }
    Ok(())
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let response = response_fixture(&fixtures_directory()?)?;
    verify_records(transcript, &response).map(|_| ())
}

#[derive(Debug)]
struct evidence {
    free_frames: u64,
    unavailable_frames: u64,
    total_frames: u64,
    stack_high_water: u64,
}

fn verify_records(transcript: &str, response: &[u8]) -> Result<evidence, String> {
    verify_records_for_image(transcript, response, user_table_frames + 1)
}

fn verify_records_for_image(
    transcript: &str,
    response: &[u8],
    table_frames: u64,
) -> Result<evidence, String> {
    // All lines use the same serial framing. The kernel inserts the line
    // separator after the workload's byte-exact response.
    let first_line = transcript
        .split_once('\n')
        .ok_or("native setup transcript has no complete line")?
        .0;
    let framing = if first_line.ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    };
    let lines = transcript
        .strip_suffix(framing)
        .ok_or("native setup transcript ends before its final separator")?
        .split(framing)
        .collect::<Vec<_>>();
    if lines.len() != 8 + 1 + 1 + cases.len() + 1
        || lines[8].as_bytes() != response
        || lines.iter().any(|line| line.contains(['\r', '\n']))
    {
        return Err(
            "native setup requires one exact authored response and every ordered lifecycle record"
                .into(),
        );
    }
    let records = lines[..8]
        .iter()
        .chain(&lines[9..])
        .map(|line| {
            if line.trim() != *line {
                return Err("native setup record includes unexpected surrounding text".into());
            }
            json_parser::new(line).parse_record()
        })
        .collect::<Result<Vec<_>, _>>()?;
    native_manifest_smoke::verify_boot(&records[..8])?;
    let memory = &records[4];
    let free_frames = required_number(memory, "kernel.memory.ready", "free_frames")?;
    if free_frames < data_frames + table_frames + 10 {
        return Err("native setup boot budget is too small".into());
    }
    verify_ready(&records[8], free_frames, table_frames)?;
    let mut stack_high_water = 0;
    for (index, case) in cases.iter().enumerate() {
        stack_high_water = stack_high_water.max(verify_scenario(&records[9 + index], index, case)?);
    }
    verify_passed(&records[9 + cases.len()])?;
    Ok(evidence {
        free_frames,
        unavailable_frames: required_number(memory, "kernel.memory.ready", "unavailable_frames")?,
        total_frames: required_number(memory, "kernel.memory.ready", "total_frames")?,
        stack_high_water,
    })
}

fn verify_numbers(
    record: &structured_record,
    event: &str,
    numbers: &[(&str, u64)],
    non_numeric: &[&str],
) -> Result<(), String> {
    let fields = numbers
        .iter()
        .map(|(name, _)| *name)
        .chain(non_numeric.iter().copied())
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
            ("scenarios", cases.len() as u64),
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
        return Err("native setup CPU vendor is not admitted".into());
    }
    require_bool(record, ready_event, "edition_mapped", false)
}

fn verify_scenario(
    record: &structured_record,
    index: usize,
    case: &scenario_fixture,
) -> Result<u64, String> {
    let reads = u64::from(case.reads());
    let writes = u64::from(case.writes);
    verify_numbers(
        record,
        scenario_event,
        &[
            ("scenario", index as u64),
            ("arena_base", arena_bases[index % 2]),
            ("zeroed_bytes", arena_bytes),
            ("calls", reads + writes + 2),
            ("invalid", 0),
            ("exits", 1),
            ("bootstrap_services", 2 | case.ceiling()),
            ("console_attempts", writes),
            ("console_writes", writes),
            ("console_rejected", 0),
            ("console_bytes", u64::from(case.output_bytes())),
            ("edition_attempts", reads),
            ("edition_reads", reads),
            ("edition_rejected", 0),
            ("edition_read_bytes", u64::from(case.source().package_bytes)),
            ("edition_source_reads", reads),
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
        return Err("native setup stack evidence lies outside the guarded stack".into());
    }
    if let Some(result) = case.result {
        require_string(record, scenario_event, "status", "returned")?;
        require_string(record, scenario_event, "reason", "none")?;
        require_number(record, scenario_event, "result", result)?;
    } else {
        require_string(record, scenario_event, "status", "admission_refused")?;
        require_string(record, scenario_event, "reason", "manifest_ceiling")?;
        if !matches!(record.get("result"), Some(json_scalar::null)) {
            return Err("native setup admission refusal unexpectedly reports a result".into());
        }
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
    let mut fields = cleanup.to_vec();
    fields.push("source_language");
    verify_numbers(
        record,
        passed_event,
        &[
            ("program_tasks", 4),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("zeroed_bytes", 4 * arena_bytes),
            ("editions_executed", 3),
            ("returned", 3),
            ("execution_refused", 0),
            ("admission_refused", 1),
            ("console_writes", 1),
            ("console_bytes", response_bytes as u64),
        ],
        &fields,
    )?;
    for field in cleanup {
        require_bool(record, passed_event, field, true)?;
    }
    require_string(record, passed_event, "source_language", "rust")
}

// Construct all bytes independently of the guest codec. Denied authority and
// identity remain zero, and the reserved bytes participate in comparison.
fn expected_report(case: &scenario_fixture) -> String {
    let mut report = [0; 128];
    report[..8].copy_from_slice(b"ANXRPT01");
    report[8..10].copy_from_slice(&1u16.to_le_bytes());
    report[10..12].copy_from_slice(&128u16.to_le_bytes());
    let (status, reason, edition_bytes) = if case.result.is_some() {
        (1u32, 0u32, case.source().edition_bytes as u32)
    } else {
        (3, 13, 0)
    };
    for (offset, value) in [
        (12, status),
        (16, reason),
        (20, case.instructions),
        (48, case.source().package_bytes),
        (52, edition_bytes),
        (56, case.reads()),
        (60, case.source().package_bytes),
        (72, case.writes),
        (76, case.output_bytes()),
        (80, case.line),
        (84, fuel),
    ] {
        report[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    for offset in [24, 32, 40] {
        report[offset..offset + 8].copy_from_slice(&case.ceiling().to_le_bytes());
    }
    if let Some(result) = case.result {
        report[64..72].copy_from_slice(&result.to_le_bytes());
        for (byte, pair) in report[96..]
            .iter_mut()
            .zip(case.source().edition_sha256.as_bytes().chunks_exact(2))
        {
            *byte = u8::from_str_radix(str::from_utf8(pair).expect("ASCII identity"), 16)
                .expect("hex identity");
        }
    }
    hex(&report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transcript_lines() -> Vec<String> {
        let mut lines = [
            r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
            r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
            r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
            r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":81920000}"#,
            r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":20000,"unavailable_frames":1028576,"data_owned_frames":0,"table_owned_frames":0}"#,
            r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
            r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
            r#"{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":32,"vector_count":16,"pit_input_hz":1193182,"pit_divisor":11932,"timebase_generation":1,"initial_master_mask":255,"initial_slave_mask":255,"master_mask":252,"slave_mask":255,"input_available":true,"input_source_generation":1,"input_queue_capacity":64,"nmi_masked":true,"if_enabled":true}"#,
        ].into_iter().map(str::to_owned).collect::<Vec<_>>();
        lines.push("q".repeat(113));
        lines.push(format!(
            r#"{{"schema":1,"event":"kernel.native_setup_test.ready","level":"info","vendor":"GenuineIntel","tasks":1,"scenarios":4,"code_pages":{code_pages},"descriptor_bytes":256,"arena_bytes":{arena_bytes},"stack_bytes":{stack_bytes},"mappings":4,"data_frames":{data_frames},"table_frames":10,"leases":6,"free_frames":20000,"edition_mapped":false}}"#
        ));
        for (index, (result, status, reason, instructions, line)) in [
            ("0", "returned", "none", 1678, 12),
            ("42", "returned", "none", 193, 12),
            ("42", "returned", "none", 1663, 12),
            ("null", "admission_refused", "manifest_ceiling", 0, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let writes = u64::from(index == 0);
            let service = if index < 3 { 3 } else { 2 };
            let base = if index % 2 == 0 { 0xa04000 } else { 0xc04000 };
            let read_bytes = [40554, 40016, 40104, 40554][index];
            lines.push(format!(
                r#"{{"schema":1,"event":"kernel.native_setup_test.scenario","level":"info","scenario":{index},"arena_base":{base},"zeroed_bytes":{arena_bytes},"stack_touched_bytes":8192,"calls":{},"timer_ticks":2,"invalid":0,"exits":1,"bootstrap_services":{service},"console_attempts":{writes},"console_writes":{writes},"console_rejected":0,"console_bytes":{},"edition_attempts":10,"edition_reads":10,"edition_rejected":0,"edition_read_bytes":{read_bytes},"edition_source_reads":10,"allocator_service_borrows":2,"allocator_nested_denials":1,"status":"{status}","reason":"{reason}","result":{result},"instructions":{instructions},"line":{line},"report_hex":"{}","resources_restored":true,"authority_revoked":true,"source_released":true}}"#,
                12 + writes, 113 * writes, expected_report(&cases[index])
            ));
        }
        lines.push(format!(
            r#"{{"schema":1,"event":"kernel.native_setup_test.passed","level":"info","program_tasks":4,"descriptor_bytes":256,"arena_bytes":{arena_bytes},"zeroed_bytes":{},"editions_executed":3,"returned":3,"execution_refused":0,"admission_refused":1,"console_writes":1,"console_bytes":113,"source_released":true,"allocator_available":true,"resources_restored":true,"authority_revoked":true,"edition_frame_preserved":true,"source_language":"rust"}}"#,
            4 * arena_bytes
        ));
        lines
    }

    fn transcript(lines: &[String]) -> String {
        format!("{}\n", lines.join("\n"))
    }

    #[test]
    fn report_wire_matches_independent_pins() {
        for (case, pin) in cases.iter().zip([
            "20005128dc7f66542cf3b49d9c2e3f6487c1128bdde70745d740381047813e4b",
            "732a0f93cb738089efa4e110c489c15ab63c9bf949ee786627ffa9f4aa497fd5",
            "e019c2b6a785453aaa6bee343680c97baeb50af7784b43bd97251f4bc959e4e5",
            "8ed423bd7daf440137895eb69646b7288eeb9c7c84aea8c188cb2ce924e6d3be",
        ]) {
            let bytes = expected_report(case)
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(hex(&anomalous_program_manifest::sha256(&bytes)), pin);
        }
    }

    #[test]
    fn exact_response_and_transport_separator_are_both_required() {
        let original = transcript_lines();
        let payload = original[8].as_bytes();
        let complete = transcript(&original);
        verify_records(&complete, payload).unwrap();
        let large = complete.replace(r#""table_frames":10"#, r#""table_frames":11"#);
        verify_records_for_image(&large, payload, 11).unwrap();
        assert!(verify_records_for_image(&complete, payload, 11).is_err());
        assert!(verify_records(&large, payload).is_err());
        verify_records(&complete.replace('\n', "\r\n"), payload).unwrap();
        assert!(verify_records(complete.trim_end_matches('\n'), payload).is_err());
        for addition in [" ", "\n", "\r"] {
            let mut changed = original.clone();
            changed[8].push_str(addition);
            assert!(verify_records(&transcript(&changed), payload).is_err());
        }
        let mut moved = original.clone();
        moved.swap(8, 9);
        assert!(verify_records(&transcript(&moved), payload).is_err());
        let mut duplicate = original.clone();
        duplicate.insert(9, original[8].clone());
        assert!(verify_records(&transcript(&duplicate), payload).is_err());
    }

    #[test]
    fn all_four_scenarios_and_retirement_remain_bound_to_the_report() {
        let original = transcript_lines();
        let payload = original[8].as_bytes();
        for (index, from, to) in [
            (9, r#""free_frames":20000"#, r#""free_frames":20001"#),
            (10, r#""console_bytes":113"#, r#""console_bytes":114"#),
            (11, r#""result":42"#, r#""result":0"#),
            (
                12,
                r#""edition_source_reads":10"#,
                r#""edition_source_reads":9"#,
            ),
            (13, r#""bootstrap_services":2"#, r#""bootstrap_services":3"#),
            (
                14,
                r#""authority_revoked":true"#,
                r#""authority_revoked":false"#,
            ),
        ] {
            let mut changed = original.clone();
            changed[index] = changed[index].replace(from, to);
            assert_ne!(changed[index], original[index]);
            assert!(verify_records(&transcript(&changed), payload).is_err());
        }
        let mut swapped = original.clone();
        swapped.swap(11, 12);
        assert!(verify_records(&transcript(&swapped), payload).is_err());
        for (index, case) in cases.iter().enumerate() {
            let wire = expected_report(case);
            for byte in [16, 56, 72, 84, 88, 127] {
                let mut changed = original.clone();
                let mut mutated = wire.clone();
                mutated.replace_range(byte * 2..byte * 2 + 2, "fe");
                changed[10 + index] = changed[10 + index].replace(&wire, &mutated);
                assert!(verify_records(&transcript(&changed), payload).is_err());
            }
        }
    }
}
