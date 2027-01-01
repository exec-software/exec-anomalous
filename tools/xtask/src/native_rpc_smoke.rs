//! Independent serial oracle for a fixed native request/reply route.
use super::*;

pub(super) const feature: &str = "native_rpc_test";
const ready_event: &str = "kernel.native_rpc_test.ready";
const scenario_event: &str = "kernel.native_rpc_test.scenario";
const released_event: &str = "kernel.native_rpc_test.released";
const passed_event: &str = "kernel.native_rpc_test.passed";
const request: &[u8] = &[0x00, 0x51, 0x80, 0xff, 0x10, 0xa5, 0x00, 0x43];
const response: &[u8] = &[0xff, 0x52, 0x00, 0x81, 0x10, 0x5a, 0xff, 0x00];

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature) && native_application_smoke::selected(features)
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native request/reply image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let directory = repository_root()?.join("build");
    build_and_inspect_normal_image()?;
    let image = build()?;
    let small = run_size(&image.path, &directory, "96M")?;
    let large = run_size(&image.path, &directory, "320M")?;
    let frame_delta = 224 * 1024 * 1024 / memory_frame_size;
    if large.free_frames.checked_sub(small.free_frames) != Some(frame_delta)
        || small
            .unavailable_frames
            .checked_sub(large.unavailable_frames)
            != Some(frame_delta)
    {
        return Err("native request/reply memory evidence differs from the 224 MiB delta".into());
    }
    println!(
        "native request/reply verified at 96M and 320M: correlated reply, exact bytes, closed route after retirement"
    );
    Ok(())
}

fn run_size(image: &Path, directory: &Path, memory: &str) -> Result<run_evidence, String> {
    let log = directory.join(format!("qemu_native_rpc_{memory}.log"));
    remove_optional_file(&log)?;
    let mut command = qemu_command_with_memory(image, memory)?;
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
    let mut evidence = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        fs::write(&log, transcript)
            .map_err(|error| format!("retain native request/reply transcript: {error}"))?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!(
                "native request/reply QEMU failed: {:?}",
                status.code()
            ));
        }
        evidence = Some(verify_records(transcript)?);
        Ok(())
    })?;
    evidence.ok_or_else(|| "native request/reply run supplied no evidence".into())
}

#[derive(Debug)]
struct run_evidence {
    free_frames: u64,
    unavailable_frames: u64,
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    verify_records(transcript).map(|_| ())
}

fn verify_records(transcript: &str) -> Result<run_evidence, String> {
    let proof = no_device_boot::verify(transcript, true)?;
    let records = proof
        .lines()
        .map(|line| json_parser::new(line).parse_record())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "native request/reply serial record is malformed")?;
    verify_proof(&records)
}

fn verify_proof(records: &[structured_record]) -> Result<run_evidence, String> {
    let boot_records = 8;
    if records.len() != boot_records + 5 {
        return Err(
            "native request/reply proof requires exactly five ordered lifecycle records".into(),
        );
    }
    validate_scheduler_boot_records(&records[..boot_records])?;
    let memory = &records[4];
    let memory_event = "kernel.memory.ready";
    require_number(memory, memory_event, "total_frames", memory_total_frames)?;
    let free_frames = required_number(memory, memory_event, "free_frames")?;
    if free_frames < 50 {
        return Err("native request/reply boot frame budget is too small".into());
    }
    let proof = &records[boot_records..];
    validate_record(
        &proof[0],
        ready_event,
        &[
            ("tasks", 2),
            ("scenarios", 2),
            ("code_pages", 8),
            ("data_frames", 32),
            ("table_frames", 18),
            ("channels", 2),
        ],
        &[],
    )?;
    verify_scenario(&proof[1], false)?;
    verify_scenario(&proof[2], true)?;
    validate_record(
        &proof[3],
        released_event,
        &[("free_frames", free_frames)],
        &[
            "resources_restored",
            "channel_storage_cleared",
            "cpu_state_cleared",
            "kernel_cpu_restored",
            "bootstrap_restored",
            "alias_removed",
        ],
    )?;
    validate_record(
        &proof[4],
        passed_event,
        &[
            ("scenarios", 2),
            ("tasks", 4),
            ("exits", 4),
            ("replies", 1),
            ("discarded", 1),
        ],
        &[],
    )?;
    Ok(run_evidence {
        free_frames,
        unavailable_frames: required_number(memory, memory_event, "unavailable_frames")?,
    })
}

fn verify_scenario(record: &structured_record, retired: bool) -> Result<(), String> {
    let ticks = required_number(record, scenario_event, "timer_ticks")?;
    if ticks > 10_000 {
        return Err("native request/reply timer budget exceeded".into());
    }
    let completed = u64::from(!retired);
    validate_record(
        record,
        scenario_event,
        &[
            ("scenario", u64::from(retired)),
            ("calls", if retired { 7 } else { 19 }),
            ("switches", 2 * completed),
            ("timer_ticks", ticks),
            ("requests", 1),
            ("requests_received", completed),
            ("replies", completed),
            ("replies_received", completed),
            ("denied", 2 * completed),
            ("copy_failures", 2 * completed),
            ("invalid", 3 * completed),
            ("unavailable", 2 * completed),
            ("closed", 2 * u64::from(retired)),
            ("discarded", u64::from(retired)),
            ("exits", 2),
            ("request_hash", fixture_hash(request)),
            (
                "reply_hash",
                if retired { 0 } else { fixture_hash(response) },
            ),
        ],
        &[],
    )
}

fn validate_record(
    record: &structured_record,
    event: &str,
    numbers: &[(&str, u64)],
    booleans: &[&str],
) -> Result<(), String> {
    let fields = numbers
        .iter()
        .map(|(field, _)| *field)
        .chain(booleans.iter().copied())
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, value) in numbers {
        require_number(record, event, field, *value)?;
    }
    for field in booleans {
        require_bool(record, event, field, true)?;
    }
    Ok(())
}

fn fixture_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records() -> Vec<structured_record> {
        let legacy = native_application_smoke::tests::valid_transcript();
        let mut rows = legacy
            .lines()
            .take(8)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        rows.extend([
            r#"{"schema":1,"event":"kernel.native_rpc_test.ready","level":"info","tasks":2,"scenarios":2,"code_pages":8,"data_frames":32,"table_frames":18,"channels":2}"#.into(),
            format!(
                r#"{{"schema":1,"event":"kernel.native_rpc_test.scenario","level":"info","scenario":0,"calls":19,"switches":2,"timer_ticks":2,"requests":1,"requests_received":1,"replies":1,"replies_received":1,"denied":2,"copy_failures":2,"invalid":3,"unavailable":2,"closed":0,"discarded":0,"exits":2,"request_hash":{},"reply_hash":{}}}"#,
                fixture_hash(request),
                fixture_hash(response)
            ),
            format!(
                r#"{{"schema":1,"event":"kernel.native_rpc_test.scenario","level":"info","scenario":1,"calls":7,"switches":0,"timer_ticks":0,"requests":1,"requests_received":0,"replies":0,"replies_received":0,"denied":0,"copy_failures":0,"invalid":0,"unavailable":0,"closed":2,"discarded":1,"exits":2,"request_hash":{},"reply_hash":0}}"#,
                fixture_hash(request)
            ),
            r#"{"schema":1,"event":"kernel.native_rpc_test.released","level":"info","free_frames":20000,"resources_restored":true,"channel_storage_cleared":true,"cpu_state_cleared":true,"kernel_cpu_restored":true,"bootstrap_restored":true,"alias_removed":true}"#.into(),
            r#"{"schema":1,"event":"kernel.native_rpc_test.passed","level":"info","scenarios":2,"tasks":4,"exits":4,"replies":1,"discarded":1}"#.into(),
        ]);
        rows.iter()
            .map(|line| json_parser::new(line).parse_record().unwrap())
            .collect()
    }

    #[test]
    fn native_rpc_oracle_requires_the_correlated_reply_and_retirement_refusals() {
        let records = records();
        verify_proof(&records).unwrap();
        for (line, field, incorrect) in [
            (9, "reply_hash", "0"),
            (9, "denied", "1"),
            (9, "copy_failures", "1"),
            (10, "requests_received", "1"),
            (10, "closed", "1"),
            (10, "discarded", "0"),
            (11, "free_frames", "19999"),
        ] {
            let mut changed = records.clone();
            changed[line].insert(field.into(), json_scalar::number(incorrect.into()));
            assert!(verify_proof(&changed).is_err(), "{field}");
        }
        let mut changed = records.clone();
        changed[11].insert(
            "channel_storage_cleared".into(),
            json_scalar::boolean(false),
        );
        assert!(verify_proof(&changed).is_err());
        let mut changed = records.clone();
        changed.swap(9, 10);
        assert!(verify_proof(&changed).is_err());
        assert!(verify_proof(&records[..12]).is_err());
    }

    #[test]
    fn native_rpc_routing_preserves_specialized_profiles() {
        let standalone = build_feature_dependencies(&[feature]);
        assert!(selected(&standalone));
        assert!(!selected(&[native_application_smoke::feature]));
        assert!(!selected(all_kernel_features));
        assert!(!selected(&build_feature_dependencies(&[
            feature,
            native_runtime_smoke::feature,
        ])));
    }
}
