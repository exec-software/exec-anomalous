//! Native setup state transport and execution oracle using pinned local inputs.
use super::*;
use anomalous_program_flow::{setup_response::state, validation_workspace};

pub(super) const feature: &str = "native_setup_state_test";
const fixture_variable: &str = "ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES";
const output_directory: &str = "build/native-setup-state";
const ready_event: &str = "kernel.native_setup_state_test.ready";
const scenario_event: &str = "kernel.native_setup_state_test.scenario";
const passed_event: &str = "kernel.native_setup_state_test.passed";
const arena_bases: [u64; 2] = [0xa04000, 0xc04000];
const arena_bytes: u64 = 1_310_720;
const stack_bytes: u64 = 1_048_576;
const code_pages: u64 = 36;
const data_frames: u64 = code_pages + 2 + arena_bytes / 4096 + stack_bytes / 4096 + 4;
const user_table_frames: u64 = 9;
const fuel: u32 = 2048;
const edition_reads: u32 = package.bytes.div_ceil(4096) as u32;
const console_authority: u64 = 1;
const state_authority: u64 = 1 << 7;
const scoped_authority: u64 = console_authority | state_authority;

pub(super) struct pinned_input {
    pub(super) file: &'static str,
    pub(super) bytes: usize,
    pub(super) sha256: &'static str,
}

impl pinned_input {
    pub(super) fn verify(&self, contents: &[u8]) -> Result<(), String> {
        if contents.len() != self.bytes
            || hex(&anomalous_program_manifest::sha256(contents)) != self.sha256
        {
            return Err(format!(
                "native fixture input differs from its independent pin: {}",
                self.file
            ));
        }
        Ok(())
    }

    pub(super) fn read(&self, directory: &Path) -> Result<Vec<u8>, String> {
        let contents = native_manifest_smoke::read_bounded(&directory.join(self.file), self.bytes)?;
        self.verify(&contents)?;
        Ok(contents)
    }
}

const edition: pinned_input = pinned_input {
    file: "setup-state-text.nil",
    bytes: 42272,
    sha256: "d616de941b2a8e519c0f9fd54830230c7590d5c3f6cd5da0be13b89206d35621",
};
const package: pinned_input = pinned_input {
    file: "edition.re",
    bytes: 42471,
    sha256: "7c478b14ee509721fc9a93fa027fb56229b89cc2e8c3a14d783800ff95b1e1c4",
};
const snapshots: [(pinned_input, &str); 2] = [
    (
        pinned_input {
            file: "present-setup.json",
            bytes: 150,
            sha256: "3be10b3d923b08a3e9de3149db36695b49ab1a3b9e309bfa0faa72fcee269a54",
        },
        "snapshot-1.json",
    ),
    (
        pinned_input {
            file: "malformed-setup.json",
            bytes: 1,
            sha256: "021fb596db81e6d02bf3d2586ee3981fe519f275c0ac9ca76bbcf2ebb4097d96",
        },
        "snapshot-2.json",
    ),
];
const responses: [pinned_input; 2] = [
    pinned_input {
        file: "absent.response.body",
        bytes: 113,
        sha256: "48409276d64c9c2bd45c2dc5808d7eee59373f9e6bc9a3aa44ca2052126a7714",
    },
    pinned_input {
        file: "present.response.body",
        bytes: 171,
        sha256: "17c0d0502dc93a61772e2063aded71f8e8c69900b2b0fd10ce72b17cedbc1941",
    },
];

#[derive(Clone, Copy)]
struct scenario_fixture {
    ceiling: u64,
    result: Option<u64>,
    instructions: u32,
    line: u32,
    output_bytes: u32,
    state_reads: u32,
    state_bytes: u32,
    state_absent: u32,
}

impl scenario_fixture {
    fn writes(self) -> u32 {
        u32::from(self.output_bytes != 0)
    }

    fn state_attempts(self) -> u32 {
        self.state_reads + self.state_absent
    }

    fn bootstrap_services(self) -> u64 {
        2 | (self.ceiling & console_authority) | ((self.ceiling & state_authority) >> 4)
    }
}

const cases: [scenario_fixture; 6] = [
    scenario_fixture {
        ceiling: scoped_authority,
        result: Some(0),
        instructions: 1686,
        line: 12,
        output_bytes: responses[0].bytes as u32,
        state_reads: 0,
        state_bytes: 0,
        state_absent: 1,
    },
    scenario_fixture {
        ceiling: scoped_authority,
        result: Some(0),
        instructions: 1690,
        line: 12,
        output_bytes: responses[1].bytes as u32,
        state_reads: 1,
        state_bytes: snapshots[0].0.bytes as u32,
        state_absent: 0,
    },
    scenario_fixture {
        ceiling: scoped_authority,
        result: Some(42),
        instructions: 200,
        line: 14,
        output_bytes: 0,
        state_reads: 1,
        state_bytes: snapshots[1].0.bytes as u32,
        state_absent: 0,
    },
    scenario_fixture {
        ceiling: scoped_authority,
        result: Some(42),
        instructions: 200,
        line: 14,
        output_bytes: 0,
        state_reads: 1,
        state_bytes: 0,
        state_absent: 0,
    },
    scenario_fixture {
        ceiling: console_authority,
        result: None,
        instructions: 0,
        line: 0,
        output_bytes: 0,
        state_reads: 0,
        state_bytes: 0,
        state_absent: 0,
    },
    scenario_fixture {
        ceiling: state_authority,
        result: None,
        instructions: 0,
        line: 0,
        output_bytes: 0,
        state_reads: 0,
        state_bytes: 0,
        state_absent: 0,
    },
];

fn fixture_directory() -> Result<PathBuf, String> {
    let path = env::var_os(fixture_variable).map(PathBuf::from).ok_or_else(|| {
        format!("set {fixture_variable} to the absolute directory of the pinned local setup state fixtures")
    })?;
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!(
            "{fixture_variable} must name an existing absolute directory"
        ));
    }
    Ok(path)
}

fn responses_from(directory: &Path) -> Result<[Vec<u8>; 2], String> {
    Ok([responses[0].read(directory)?, responses[1].read(directory)?])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The same sealed profile-55 edition and absent Linux reply used by the
/// native setup state proof. No snapshot file is sent to the bridge guest.
pub(super) fn read_bridge_fixtures() -> Result<(Vec<u8>, Vec<u8>), String> {
    let directory = fixture_directory()?;
    let source = edition.read(&directory)?;
    let mut workspace = validation_workspace::new();
    let mut image = vec![0; state::maximum_image_bytes];
    let length = state::encode(&source, &mut image, &mut workspace)
        .map_err(|error| format!("pack local setup state edition: {}", error.as_str()))?;
    image.truncate(length);
    package.verify(&image)?;
    Ok((image, responses[0].read(&directory)?))
}

fn prepare_fixtures(directory: &Path, output: &Path) -> Result<(), String> {
    let source = edition.read(directory)?;
    let payloads = snapshots
        .iter()
        .map(|(pin, staged)| Ok((*staged, pin.read(directory)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut workspace = validation_workspace::new();
    let mut image = vec![0; state::maximum_image_bytes];
    let length = state::encode(&source, &mut image, &mut workspace)
        .map_err(|error| format!("pack local setup state edition: {}", error.as_str()))?;
    image.truncate(length);
    package.verify(&image)?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(output)
        .map_err(|error| format!("create private setup state directory: {error}"))?;
    write_private_bytes(&output.join(package.file), &image)?;
    for (staged, bytes) in payloads {
        write_private_bytes(&output.join(staged), &bytes)?;
    }
    Ok(())
}

pub(super) fn build() -> Result<built_image, String> {
    let directory = fixture_directory()?;
    responses_from(&directory)?;
    prepare_fixtures(&directory, &repository_root()?.join(output_directory))?;
    let image = build_image_with_context(
        &[
            native_manifest_smoke::feature,
            native_execution_smoke::feature,
            native_setup_smoke::feature,
            feature,
        ],
        None,
    )?;
    println!(
        "native setup state image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let expected = responses_from(&fixture_directory()?)?;
    let output = repository_root()?.join(output_directory);
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let small = run_size(&image, &output, "96M", &expected)?;
    let large = run_size(&image, &output, "320M", &expected)?;
    let delta = (320u64 - 96) * 1024 * 1024 / memory_frame_size;
    if small.total_frames != memory_total_frames
        || large.total_frames != memory_total_frames
        || large.free_frames.checked_sub(small.free_frames) != Some(delta)
        || small
            .unavailable_frames
            .checked_sub(large.unavailable_frames)
            != Some(delta)
    {
        return Err("native setup state RAM evidence differs from the 224-MiB frame delta".into());
    }
    println!(
        "native setup state at 96M and 320M matched both Linux responses, rejected malformed and empty state without output, denied missing grants, and retired all six tasks (stack touched: {} / {} bytes)",
        small.stack_high_water, large.stack_high_water
    );
    Ok(())
}

fn run_size(
    image: &built_image,
    output: &Path,
    memory: &str,
    expected: &[Vec<u8>; 2],
) -> Result<evidence, String> {
    let log = output.join(format!("qemu_native_setup_state_{memory}.log"));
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
    package.read(output)?;
    for index in 0..cases.len() {
        command.arg("-fw_cfg").arg(format!(
            "name=opt/anomalous-setup-state-{index},file={}",
            output.join(package.file).display()
        ));
    }
    for (index, (snapshot, staged)) in snapshots.iter().enumerate() {
        let path = output.join(staged);
        snapshot.verify(&native_manifest_smoke::read_bounded(&path, snapshot.bytes)?)?;
        command.arg("-fw_cfg").arg(format!(
            "name=opt/anomalous-setup-state-snapshot-{},file={}",
            index + 1,
            path.display()
        ));
    }
    let mut result = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        write_private_bytes(&log, transcript.as_bytes())?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!(
                "native setup state QEMU failed: {:?}",
                status.code()
            ));
        }
        result = Some(verify_records_for_image(
            transcript,
            expected,
            table_frames,
        )?);
        Ok(())
    })?;
    result.ok_or_else(|| "native setup state run supplied no evidence".into())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for candidate in [
        feature,
        "native_setup_state_profile",
        "x86_64_native_setup_state",
        "opt/anomalous-setup-state-",
    ] {
        if symbols.contains(candidate)
            || bytes
                .windows(candidate.len())
                .any(|window| window == candidate.as_bytes())
        {
            return Err(format!(
                "normal image retains native setup state profile marker {candidate:?}"
            ));
        }
    }
    Ok(())
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let expected = responses_from(&fixture_directory()?)?;
    verify_records(transcript, &expected).map(|_| ())
}

#[derive(Debug)]
struct evidence {
    free_frames: u64,
    unavailable_frames: u64,
    total_frames: u64,
    stack_high_water: u64,
}

fn verify_records(transcript: &str, expected: &[Vec<u8>; 2]) -> Result<evidence, String> {
    verify_records_for_image(transcript, expected, user_table_frames + 1)
}

fn verify_records_for_image(
    transcript: &str,
    expected: &[Vec<u8>; 2],
    table_frames: u64,
) -> Result<evidence, String> {
    let first_line = transcript
        .split_once('\n')
        .ok_or("native setup state transcript has no complete line")?
        .0;
    let framing = if first_line.ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    };
    let lines = transcript
        .strip_suffix(framing)
        .ok_or("native setup state transcript ends before its final separator")?
        .split(framing)
        .collect::<Vec<_>>();
    let boot_records = 8;
    let ready_index = boot_records + expected.len();
    if lines.len() != ready_index + 1 + cases.len() + 1
        || lines.iter().any(|line| line.contains(['\r', '\n']))
        || !lines[boot_records..ready_index]
            .iter()
            .map(|line| line.as_bytes())
            .eq(expected.iter().map(Vec::as_slice))
    {
        return Err(
            "native setup state requires both exact response bodies and every ordered lifecycle record"
                .into(),
        );
    }
    let records = lines[..boot_records]
        .iter()
        .chain(&lines[ready_index..])
        .map(|line| {
            if line.trim() != *line {
                return Err(
                    "native setup state record includes unexpected surrounding text".into(),
                );
            }
            json_parser::new(line).parse_record()
        })
        .collect::<Result<Vec<_>, _>>()?;
    native_manifest_smoke::verify_boot(&records[..boot_records])?;
    let memory = &records[4];
    let free_frames = required_number(memory, "kernel.memory.ready", "free_frames")?;
    if free_frames < data_frames + table_frames + u64::from(edition_reads) + 1 {
        return Err("native setup state boot budget is too small".into());
    }
    verify_ready(&records[boot_records], free_frames, table_frames)?;
    let mut stack_high_water = 0;
    for (index, case) in cases.iter().copied().enumerate() {
        stack_high_water = stack_high_water.max(verify_scenario(
            &records[boot_records + 1 + index],
            index,
            case,
        )?);
    }
    verify_passed(&records[boot_records + 1 + cases.len()])?;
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
        return Err("native setup state CPU vendor is not admitted".into());
    }
    require_bool(record, ready_event, "edition_mapped", false)
}

fn verify_scenario(
    record: &structured_record,
    index: usize,
    case: scenario_fixture,
) -> Result<u64, String> {
    let reads = u64::from(edition_reads);
    let writes = u64::from(case.writes());
    let state_attempts = u64::from(case.state_attempts());
    verify_numbers(
        record,
        scenario_event,
        &[
            ("scenario", index as u64),
            ("arena_base", arena_bases[index % 2]),
            ("zeroed_bytes", arena_bytes),
            ("calls", reads + writes + state_attempts + 2),
            ("invalid", 0),
            ("exits", 1),
            ("bootstrap_services", case.bootstrap_services()),
            ("console_attempts", writes),
            ("console_writes", writes),
            ("console_rejected", 0),
            ("console_bytes", u64::from(case.output_bytes)),
            ("edition_attempts", reads),
            ("edition_reads", reads),
            ("edition_rejected", 0),
            ("edition_read_bytes", package.bytes as u64),
            ("edition_source_reads", reads),
            ("state_attempts", state_attempts),
            ("state_reads", u64::from(case.state_reads)),
            ("state_bytes", u64::from(case.state_bytes)),
            ("state_absent", u64::from(case.state_absent)),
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
            "state_source_released",
        ],
    )?;
    required_number(record, scenario_event, "timer_ticks")?;
    let touched = required_number(record, scenario_event, "stack_touched_bytes")?;
    if touched == 0 || touched > stack_bytes || !touched.is_multiple_of(8) {
        return Err("native setup state stack evidence lies outside the guarded stack".into());
    }
    if let Some(result) = case.result {
        require_string(record, scenario_event, "status", "returned")?;
        require_string(record, scenario_event, "reason", "none")?;
        require_number(record, scenario_event, "result", result)?;
    } else {
        require_string(record, scenario_event, "status", "admission_refused")?;
        require_string(record, scenario_event, "reason", "manifest_ceiling")?;
        if !matches!(record.get("result"), Some(json_scalar::null)) {
            return Err(
                "native setup state admission refusal unexpectedly reports a result".into(),
            );
        }
    }
    for field in [
        "resources_restored",
        "authority_revoked",
        "source_released",
        "state_source_released",
    ] {
        require_bool(record, scenario_event, field, true)?;
    }
    require_string(record, scenario_event, "report_hex", &expected_report(case))?;
    Ok(touched)
}

fn verify_passed(record: &structured_record) -> Result<(), String> {
    let cleanup = [
        "source_released",
        "state_source_released",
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
            ("program_tasks", 6),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("zeroed_bytes", 6 * arena_bytes),
            ("editions_executed", 4),
            ("returned", 4),
            ("execution_refused", 0),
            ("admission_refused", 2),
            ("console_writes", 2),
            ("console_bytes", 284),
            ("state_attempts", 4),
            ("state_reads", 3),
            ("state_bytes", 151),
            ("state_absent", 1),
        ],
        &fields,
    )?;
    for field in cleanup {
        require_bool(record, passed_event, field, true)?;
    }
    require_string(record, passed_event, "source_language", "rust")
}

// Independently encode the common report. State dispatch counts are separate
// kernel receipts; the common report's reserved bytes are still required zero.
fn expected_report(case: scenario_fixture) -> String {
    let mut report = [0; 128];
    report[..8].copy_from_slice(b"ANXRPT01");
    report[8..10].copy_from_slice(&1u16.to_le_bytes());
    report[10..12].copy_from_slice(&128u16.to_le_bytes());
    let (status, reason, edition_bytes, admitted) = if case.result.is_some() {
        (1u32, 0u32, edition.bytes as u32, scoped_authority)
    } else {
        (3, 13, 0, 0)
    };
    for (offset, value) in [
        (12, status),
        (16, reason),
        (20, case.instructions),
        (48, package.bytes as u32),
        (52, edition_bytes),
        (56, edition_reads),
        (60, package.bytes as u32),
        (72, case.writes()),
        (76, case.output_bytes),
        (80, case.line),
        (84, fuel),
    ] {
        report[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (offset, value) in [(24, case.ceiling), (32, admitted), (40, admitted)] {
        report[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    if let Some(result) = case.result {
        report[64..72].copy_from_slice(&result.to_le_bytes());
        for (byte, pair) in report[96..]
            .iter_mut()
            .zip(edition.sha256.as_bytes().chunks_exact(2))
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
        lines.push("w".repeat(171));
        lines.push(format!(
            r#"{{"schema":1,"event":"kernel.native_setup_state_test.ready","level":"info","vendor":"GenuineIntel","tasks":1,"scenarios":6,"code_pages":{code_pages},"descriptor_bytes":256,"arena_bytes":{arena_bytes},"stack_bytes":{stack_bytes},"mappings":4,"data_frames":{data_frames},"table_frames":10,"leases":6,"free_frames":20000,"edition_mapped":false}}"#
        ));
        for (index, case) in cases.iter().copied().enumerate() {
            let (status, reason, result) = match index {
                0 | 1 => ("returned", "none", "0"),
                2 | 3 => ("returned", "none", "42"),
                _ => ("admission_refused", "manifest_ceiling", "null"),
            };
            let base = [0xa04000u64, 0xc04000][index % 2];
            let calls = [15, 15, 14, 14, 13, 13][index];
            let service = [11, 11, 11, 11, 3, 10][index];
            let writes = u64::from(index < 2);
            let bytes = [113, 171, 0, 0, 0, 0][index];
            let attempts = u64::from(index < 4);
            let successes = u64::from((1..=3).contains(&index));
            let state_bytes = [0, 150, 1, 0, 0, 0][index];
            let absent = u64::from(index == 0);
            lines.push(format!(
                r#"{{"schema":1,"event":"kernel.native_setup_state_test.scenario","level":"info","scenario":{index},"arena_base":{base},"zeroed_bytes":{arena_bytes},"stack_touched_bytes":8192,"calls":{calls},"timer_ticks":2,"invalid":0,"exits":1,"bootstrap_services":{service},"console_attempts":{writes},"console_writes":{writes},"console_rejected":0,"console_bytes":{bytes},"edition_attempts":11,"edition_reads":11,"edition_rejected":0,"edition_read_bytes":42471,"edition_source_reads":11,"state_attempts":{attempts},"state_reads":{successes},"state_bytes":{state_bytes},"state_absent":{absent},"allocator_service_borrows":2,"allocator_nested_denials":1,"status":"{status}","reason":"{reason}","result":{result},"instructions":{},"line":{},"report_hex":"{}","resources_restored":true,"authority_revoked":true,"source_released":true,"state_source_released":true}}"#,
                case.instructions, case.line, expected_report(case)
            ));
        }
        lines.push(format!(
            r#"{{"schema":1,"event":"kernel.native_setup_state_test.passed","level":"info","program_tasks":6,"descriptor_bytes":256,"arena_bytes":{arena_bytes},"zeroed_bytes":{},"editions_executed":4,"returned":4,"execution_refused":0,"admission_refused":2,"console_writes":2,"console_bytes":284,"state_attempts":4,"state_reads":3,"state_bytes":151,"state_absent":1,"source_released":true,"state_source_released":true,"allocator_available":true,"resources_restored":true,"authority_revoked":true,"edition_frame_preserved":true,"source_language":"rust"}}"#,
            6 * arena_bytes
        ));
        lines
    }

    fn transcript(lines: &[String]) -> String {
        format!("{}\n", lines.join("\n"))
    }

    fn expected_payloads() -> [Vec<u8>; 2] {
        [vec![b'q'; 113], vec![b'w'; 171]]
    }

    #[test]
    fn report_wire_matches_independent_pins() {
        for (case, pin) in cases.into_iter().zip([
            "3244829f3003c70e388dc04d87107900beb8bd38e7f20e040b827034363cadb9",
            "b5ca60d50da29b6410246e965ee5a60bd5a5fb24c642ac285e6d0688e044bb41",
            "fab54b7a9e166b54df1a1178fae4a5cfa1e6e51471e5777191c9954b05a93002",
            "fab54b7a9e166b54df1a1178fae4a5cfa1e6e51471e5777191c9954b05a93002",
            "29e89c10c6418cc17abcaa3ecbc89123a18bc7ab6af150b8113e4af7f0ee098b",
            "fc8b298d1d1f42dd80d50000bd9d3e1804cb70ef18da1c1f183d9f54bcd7e404",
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
    fn both_exact_responses_must_precede_all_receipts() {
        let original = transcript_lines();
        let expected = expected_payloads();
        let complete = transcript(&original);
        verify_records(&complete, &expected).unwrap();
        let large = complete.replace(r#""table_frames":10"#, r#""table_frames":11"#);
        verify_records_for_image(&large, &expected, 11).unwrap();
        assert!(verify_records_for_image(&complete, &expected, 11).is_err());
        assert!(verify_records(&large, &expected).is_err());
        verify_records(&complete.replace('\n', "\r\n"), &expected).unwrap();
        assert!(verify_records(complete.trim_end_matches('\n'), &expected).is_err());
        for index in [8, 9] {
            for addition in [" ", "\n", "\r"] {
                let mut changed = original.clone();
                changed[index].push_str(addition);
                assert!(verify_records(&transcript(&changed), &expected).is_err());
            }
        }
        let mut moved = original.clone();
        moved.swap(8, 9);
        assert!(verify_records(&transcript(&moved), &expected).is_err());
        let mut duplicate = original.clone();
        duplicate.insert(9, original[8].clone());
        assert!(verify_records(&transcript(&duplicate), &expected).is_err());
    }

    #[test]
    fn rejects_mutated_grants_and_receipts() {
        let original = transcript_lines();
        let expected = expected_payloads();
        for (index, from, to) in [
            (10, r#""free_frames":20000"#, r#""free_frames":20001"#),
            (11, r#""state_absent":1"#, r#""state_absent":0"#),
            (12, r#""state_bytes":150"#, r#""state_bytes":149"#),
            (13, r#""state_reads":1"#, r#""state_reads":0"#),
            (14, r#""state_absent":0"#, r#""state_absent":1"#),
            (
                15,
                r#""bootstrap_services":3"#,
                r#""bootstrap_services":10"#,
            ),
            (16, r#""state_attempts":0"#, r#""state_attempts":1"#),
            (
                17,
                r#""state_source_released":true"#,
                r#""state_source_released":false"#,
            ),
        ] {
            let mut changed = original.clone();
            changed[index] = changed[index].replace(from, to);
            assert_ne!(changed[index], original[index]);
            assert!(verify_records(&transcript(&changed), &expected).is_err());
        }
        let mut swapped = original.clone();
        swapped.swap(15, 16);
        assert!(verify_records(&transcript(&swapped), &expected).is_err());
        for (index, case) in cases.iter().copied().enumerate() {
            let wire = expected_report(case);
            for byte in [16, 24, 32, 40, 56, 72, 84, 88, 127] {
                let mut changed = original.clone();
                let mut mutated = wire.clone();
                mutated.replace_range(byte * 2..byte * 2 + 2, "fe");
                changed[11 + index] = changed[11 + index].replace(&wire, &mutated);
                assert!(verify_records(&transcript(&changed), &expected).is_err());
            }
        }
    }
}
