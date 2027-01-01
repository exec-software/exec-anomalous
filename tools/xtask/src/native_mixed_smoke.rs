//! Independent serial oracle for a Matrix caller and a Ny callee in a native task.
use super::*;
use native_execution_smoke::{hex, offline_boot_records, verify_numbers, verify_offline_boot};
use native_mixed_fixture::{edition_bytes, edition_sha256, package_bytes, verify_package};

pub(super) const feature: &str = "native_mixed_test";
pub(super) const code_pages: u64 = 36;
pub(super) const arena_bytes: u64 = 1_310_720;
pub(super) const stack_bytes: u64 = 1_048_576;
const data_frames: u64 = code_pages + 2 + (arena_bytes + stack_bytes) / 4096 + 4;
const user_table_frames: u64 = 9;
const arena_bases: [u64; 2] = [0xa04000, 0xc04000];
const ready_event: &str = "kernel.native_mixed_test.ready";
const scenario_event: &str = "kernel.native_mixed_test.scenario";
const passed_event: &str = "kernel.native_mixed_test.passed";

struct scenario {
    result: Option<i64>,
    fuel: u32,
    instructions: u32,
    line: u32,
}

const cases: [scenario; 2] = [
    scenario {
        result: Some(42),
        fuel: 64,
        instructions: 14,
        line: 24,
    },
    scenario {
        result: None,
        fuel: 2,
        instructions: 2,
        line: 6,
    },
];

fn prepare_image(root: &Path) -> Result<(built_image, PathBuf), String> {
    let package = native_mixed_fixture::package_fixture(root, &root.join("build"))?;
    let image = build_image_with_context(&[feature], None)?;
    println!("native mixed image inspected: {}", image.path.display());
    Ok((image, package))
}

pub(super) fn build() -> Result<built_image, String> {
    prepare_image(&repository_root()?).map(|(image, _)| image)
}

pub(super) fn smoke() -> Result<(), String> {
    let root = repository_root()?;
    build_and_inspect_normal_image()?;
    let (image, package) = prepare_image(&root)?;
    let output = root.join("build");
    let small = run_size(
        &image,
        &package,
        "96M",
        &output.join("qemu_native_mixed_96M.log"),
    )?;
    let large = run_size(
        &image,
        &package,
        "320M",
        &output.join("qemu_native_mixed_320M.log"),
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
        return Err("native mixed RAM evidence differs from the 224-MiB frame delta".into());
    }
    println!(
        "native mixed execution at 96M and 320M verified Matrix/Ny return 42, fuel refusal, zero workload authority, and complete task retirement (stack touched: {} / {} bytes)",
        small.stack_high_water, large.stack_high_water
    );
    Ok(())
}

fn run_size(
    image: &built_image,
    package: &Path,
    memory: &str,
    log: &Path,
) -> Result<run_evidence, String> {
    remove_optional_file(log)?;
    verify_package(&native_manifest_smoke::read_bounded(
        package,
        package_bytes,
    )?)?;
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
    for index in 0..cases.len() {
        native_durable_smoke::firmware_file(
            &mut command,
            &format!("opt/anomalous-mixed-{index}"),
            package,
        )?;
    }
    let mut evidence = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        fs::write(log, transcript)
            .map_err(|error| format!("retain mixed NIL transcript: {error}"))?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!("native mixed QEMU failed: {:?}", status.code()));
        }
        evidence = Some(verify_records(transcript, table_frames)?);
        Ok(())
    })?;
    evidence.ok_or_else(|| "native mixed run supplied no evidence".into())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for candidate in [
        feature,
        "kernel.native_mixed_test",
        "x86_64_native_mixed",
        "opt/anomalous-mixed-",
    ] {
        if symbols.contains(candidate)
            || bytes
                .windows(candidate.len())
                .any(|chunk| chunk == candidate.as_bytes())
        {
            return Err(format!(
                "normal image retains native mixed profile marker {candidate:?}"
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

fn verify_records(transcript: &str, table_frames: u64) -> Result<run_evidence, String> {
    let lines = transcript.lines().collect::<Vec<_>>();
    if lines.len() != offline_boot_records + 1 + cases.len() + 1
        || lines.iter().any(|line| line.trim() != *line)
    {
        return Err(
            "native mixed transcript requires every ordered proof record and no console output"
                .into(),
        );
    }
    let boot = verify_offline_boot(&lines[..offline_boot_records])?;
    let memory = &boot[4];
    let free_frames = required_number(memory, "kernel.memory.ready", "free_frames")?;
    if free_frames < data_frames + table_frames + 1 {
        return Err("native mixed boot budget is too small".into());
    }
    let records = lines[offline_boot_records..]
        .iter()
        .map(|line| json_parser::new(line).parse_record())
        .collect::<Result<Vec<_>, _>>()?;
    verify_ready(&records[0], free_frames, table_frames)?;
    let mut stack_high_water = 0;
    for (index, case) in cases.iter().enumerate() {
        stack_high_water = stack_high_water.max(verify_scenario(&records[1 + index], index, case)?);
    }
    verify_passed(&records[1 + cases.len()])?;
    Ok(run_evidence {
        free_frames,
        unavailable_frames: required_number(memory, "kernel.memory.ready", "unavailable_frames")?,
        total_frames: required_number(memory, "kernel.memory.ready", "total_frames")?,
        stack_high_water,
    })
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
        return Err("native mixed CPU vendor is not admitted".into());
    }
    require_bool(record, ready_event, "edition_mapped", false)
}

fn verify_scenario(
    record: &structured_record,
    index: usize,
    case: &scenario,
) -> Result<u64, String> {
    verify_numbers(
        record,
        scenario_event,
        &[
            ("scenario", index as u64),
            ("arena_base", arena_bases[index]),
            ("zeroed_bytes", arena_bytes),
            ("calls", 3),
            ("invalid", 0),
            ("exits", 1),
            ("bootstrap_services", 2),
            ("console_attempts", 0),
            ("console_writes", 0),
            ("console_rejected", 0),
            ("console_bytes", 0),
            ("edition_attempts", 1),
            ("edition_reads", 1),
            ("edition_rejected", 0),
            ("edition_read_bytes", package_bytes as u64),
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
        return Err("native mixed stack evidence escaped its guarded stack".into());
    }
    let (status, reason) = if let Some(result) = case.result {
        match record.get("result") {
            Some(json_scalar::number(value)) if value == &result.to_string() => {}
            _ => return Err("native mixed execution did not return the expected value".into()),
        }
        ("returned", "none")
    } else {
        if !matches!(record.get("result"), Some(json_scalar::null)) {
            return Err("native mixed fuel refusal reported a result".into());
        }
        ("execution_refused", "instruction_limit")
    };
    require_string(record, scenario_event, "status", status)?;
    require_string(record, scenario_event, "reason", reason)?;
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
    let mut flags = cleanup.to_vec();
    flags.push("source_language");
    verify_numbers(
        record,
        passed_event,
        &[
            ("program_tasks", cases.len() as u64),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("zeroed_bytes", cases.len() as u64 * arena_bytes),
            ("editions_executed", cases.len() as u64),
            ("returned", 1),
            ("execution_refused", 1),
            ("admission_refused", 0),
            ("console_writes", 0),
            ("console_bytes", 0),
        ],
        &flags,
    )?;
    for field in cleanup {
        require_bool(record, passed_event, field, true)?;
    }
    require_string(record, passed_event, "source_language", "rust")
}

// Construct the independent expected record instead of using the guest codec.
// All grant, console and reserved fields must be zero for both scenarios.
fn expected_report(case: &scenario) -> String {
    let mut bytes = [0; 96];
    bytes[..8].copy_from_slice(b"ANXRPT01");
    bytes[8..10].copy_from_slice(&1u16.to_le_bytes());
    bytes[10..12].copy_from_slice(&128u16.to_le_bytes());
    let (status, reason) = if case.result.is_some() {
        (1, 0)
    } else {
        (2, 0x101)
    };
    for (at, value) in [
        (12, status),
        (16, reason),
        (20, case.instructions),
        (48, package_bytes as u32),
        (52, edition_bytes as u32),
        (56, 1),
        (60, package_bytes as u32),
        (80, case.line),
        (84, case.fuel),
    ] {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    if let Some(result) = case.result {
        bytes[64..72].copy_from_slice(&result.to_le_bytes());
    }
    hex(&bytes) + edition_sha256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_inherits_setup_precedence_before_dependency_expansion() {
        let setup = native_setup_smoke::feature;
        assert!(build_feature_dependencies(&[feature]).contains(&setup));
        assert!(native_manifest_smoke::selected(&[feature]));
        assert!(!native_application_smoke::selected(&[
            feature,
            native_application_smoke::feature
        ]));
        assert!(!native_program_smoke::selected(&[
            feature,
            native_program_smoke::feature
        ]));
        assert!(!desktop_dev::selected(&[feature, desktop_dev::feature]));
        // These higher profiles filter out the complete setup family before
        // asking whether their underlying native application may run.
        for (other, selected) in [
            (
                elf_application_smoke::feature,
                elf_application_smoke::selected as fn(&[&str]) -> bool,
            ),
            (elf_document_smoke::feature, elf_document_smoke::selected),
            (
                native_document_smoke::feature,
                native_document_smoke::selected,
            ),
            (
                native_relaunch_smoke::feature,
                native_relaunch_smoke::selected,
            ),
        ] {
            assert!(selected(&[other, setup]), "{other}");
            assert!(selected(&[other, feature]), "{other}");
        }
    }

    #[test]
    fn mixed_refusal_checks_exact_receipt_and_cleared_authority() {
        let refusal = &cases[1];
        let report = expected_report(refusal);
        let line = format!(
            r#"{{"schema":1,"event":"{scenario_event}","level":"info","scenario":1,"arena_base":{},"zeroed_bytes":{arena_bytes},"calls":3,"invalid":0,"exits":1,"bootstrap_services":2,"console_attempts":0,"console_writes":0,"console_rejected":0,"console_bytes":0,"edition_attempts":1,"edition_reads":1,"edition_rejected":0,"edition_read_bytes":{package_bytes},"edition_source_reads":1,"allocator_service_borrows":2,"allocator_nested_denials":1,"instructions":2,"line":6,"timer_ticks":1,"stack_touched_bytes":8192,"status":"execution_refused","reason":"instruction_limit","result":null,"report_hex":"{report}","resources_restored":true,"authority_revoked":true,"source_released":true}}"#,
            arena_bases[1]
        );
        let record = json_parser::new(&line).parse_record().unwrap();
        assert_eq!(verify_scenario(&record, 1, refusal).unwrap(), 8192);
        for offset in [24, 32, 40, 64, 72, 88, 96] {
            let mut changed = report.clone();
            let index = offset * 2;
            let replacement = if &report[index..index + 2] == "01" {
                "02"
            } else {
                "01"
            };
            changed.replace_range(index..index + 2, replacement);
            let line = line.replace(&report, &changed);
            let record = json_parser::new(&line).parse_record().unwrap();
            assert!(
                verify_scenario(&record, 1, refusal).is_err(),
                "offset {offset}"
            );
        }
    }
}
