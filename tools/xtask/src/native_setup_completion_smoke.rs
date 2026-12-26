//! Independent profile-56 cold-boot proof over a disposable secondary disk.
use super::*;
use anomalous_document_protocol::durable::{io_error, sector_io, setup};
use native_durable_smoke as durable;
use setup_completion_proof::{encode_pinned_edition, fixtures, setup_transition};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const feature: &str = "native_setup_completion_test";
const ready_event: &str = "kernel.native_setup_completion_test.ready";
const scenario_event: &str = "kernel.native_setup_completion_test.scenario";
const passed_event: &str = "kernel.native_setup_completion_test.passed";
const edition_fwcfg: &str = "opt/anomalous-setup-completion";
const clock_fwcfg: &str = "opt/anomalous-setup-completion-clock";

const sector_bytes: usize = 512;
const extent_lba: usize = 8;
const extent_sectors: usize = 5;
const extent_begin: usize = extent_lba * sector_bytes;
const extent_end: usize = extent_begin + extent_sectors * sector_bytes;
const media_bytes: usize = 1024 * 1024;
const payload_begin: usize = 64;
const checksum_at: usize = 508;
const edition_bytes: u32 = 52_889;
const image_bytes: u32 = 53_092;
const image_reads: u64 = image_bytes.div_ceil(4096) as u64;
const fuel: u32 = 4096;
const full_grants: u64 = 59;
const denied_grants: u64 = 43;
const full_ceiling: u64 = 393;
const denied_ceiling: u64 = 137;
const arena_bases: [u64; 2] = [0xa04000, 0xc04000];
const arena_bytes: u64 = 1_310_720;
const stack_bytes: u64 = 1_048_576;
const code_pages: u64 = 39;
const data_frames: u64 = code_pages + 2 + (arena_bytes + stack_bytes) / 4096 + 4;
const user_table_frames: u64 = 9;

fn ensure(check: bool, message: impl Into<String>) -> Result<(), String> {
    if check { Ok(()) } else { Err(message.into()) }
}

struct media(Vec<u8>);

fn sector_range(relative: u64) -> Result<std::ops::Range<usize>, io_error> {
    let relative = usize::try_from(relative).map_err(|_| io_error::failed)?;
    if relative >= extent_sectors {
        return Err(io_error::failed);
    }
    let start = extent_begin + relative * sector_bytes;
    Ok(start..start + sector_bytes)
}

impl sector_io for media {
    fn read_sector(&mut self, relative: u64, out: &mut [u8; sector_bytes]) -> Result<(), io_error> {
        out.copy_from_slice(
            self.0
                .get(sector_range(relative)?)
                .ok_or(io_error::failed)?,
        );
        Ok(())
    }

    fn write_sector(&mut self, relative: u64, source: &[u8; sector_bytes]) -> Result<(), io_error> {
        self.0
            .get_mut(sector_range(relative)?)
            .ok_or(io_error::failed)?
            .copy_from_slice(source);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), io_error> {
        // Host provisioning is in memory. The complete image is synchronized
        // before the QEMU process receives its exclusive data disk.
        Ok(())
    }
}

struct readback<'a>(&'a [u8]);

impl sector_io for readback<'_> {
    fn read_sector(&mut self, relative: u64, out: &mut [u8; sector_bytes]) -> Result<(), io_error> {
        out.copy_from_slice(
            self.0
                .get(sector_range(relative)?)
                .ok_or(io_error::failed)?,
        );
        Ok(())
    }

    fn write_sector(&mut self, _: u64, _: &[u8; sector_bytes]) -> Result<(), io_error> {
        Err(io_error::failed)
    }

    fn flush(&mut self) -> Result<(), io_error> {
        Err(io_error::failed)
    }
}

fn common(magic: &[u8; 8]) -> [u8; sector_bytes] {
    let mut wire = [0; sector_bytes];
    wire[..8].copy_from_slice(magic);
    wire[8..12].copy_from_slice(&[1, 0, 0, 2]);
    wire[16..24].copy_from_slice(b"ANSETUP1");
    wire[24..32].copy_from_slice(&1u64.to_le_bytes());
    wire
}

fn seal(wire: &mut [u8; sector_bytes]) {
    let crc = durable::crc32c(&wire[..checksum_at]);
    wire[checksum_at..].copy_from_slice(&crc.to_le_bytes());
}

// Independent media oracle. Format/recover uses the guest codec API, whereas
// this byte construction spells out the wire, generation and body binding.
fn expected_pair(
    generation: u64,
    payload: Option<&[u8]>,
) -> Result<[[u8; sector_bytes]; 2], String> {
    let contents = payload.unwrap_or_default();
    ensure(
        contents.len() <= checksum_at - payload_begin,
        "setup proof payload exceeds the independently expected sector capacity",
    )?;
    let slot = (generation - 1) % 2;
    let mut body = common(b"ANSTPBOD");
    let mut commit = common(b"ANSTPCMT");
    for wire in [&mut body, &mut commit] {
        wire[32..40].copy_from_slice(&slot.to_le_bytes());
        wire[40..48].copy_from_slice(&generation.to_le_bytes());
    }
    body[48] = u8::from(payload.is_some());
    body[50..52].copy_from_slice(&(contents.len() as u16).to_le_bytes());
    body[payload_begin..payload_begin + contents.len()].copy_from_slice(contents);
    seal(&mut body);
    commit[payload_begin..payload_begin + 4].copy_from_slice(&body[checksum_at..]);
    seal(&mut commit);
    Ok([body, commit])
}

fn verify_media(
    disk: &media,
    blank: &[u8],
    initial: Option<&[u8]>,
    committed: Option<&[u8]>,
) -> Result<(), String> {
    let bytes = &disk.0;
    ensure(
        bytes.len() == media_bytes
            && blank.len() == media_bytes
            && bytes[..extent_begin] == blank[..extent_begin]
            && bytes[extent_end..] == blank[extent_end..],
        "setup completion changed the dedicated disk length or a guard sector",
    )?;
    let mut header = common(b"ANSTPHDR");
    header[12..16].copy_from_slice(&(extent_sectors as u32).to_le_bytes());
    seal(&mut header);
    let [older_body, older_commit] = expected_pair(1, initial)?;
    let [new_body, new_commit] = match committed {
        Some(bytes) => expected_pair(2, Some(bytes))?,
        None => [[0; sector_bytes]; 2],
    };
    let expected = [header, older_body, older_commit, new_body, new_commit];
    ensure(
        bytes[extent_begin..extent_end]
            .chunks_exact(sector_bytes)
            .eq(expected.iter().map(|sector| sector.as_slice())),
        "setup completion checkpoints, reserved bytes, or committed payload differed",
    )?;
    let recovered = setup::recover(&mut readback(bytes), setup::setup_identity())
        .map_err(|error| format!("recover the setup completion checkpoint: {error:?}"))?;
    let generation = if committed.is_some() { 2 } else { 1 };
    ensure(
        recovered.generation() == generation && recovered.snapshot() == committed.or(initial),
        "setup recovery disagrees with the independently checked snapshot or generation",
    )
}

/// Provision the same canonical profile-56 disk for the read-only bridge.
pub(super) fn provision_readonly_fixture(initial: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let blank = durable::fresh_media();
    let mut disk = media(blank.clone());
    setup::format_disposable(&mut disk, setup::setup_identity(), initial)
        .map_err(|error| format!("format isolated setup bridge media: {error:?}"))?;
    verify_media(&disk, &blank, initial, None)?;
    Ok(disk.0)
}

pub(super) fn write_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|error| {
        format!(
            "create private setup completion evidence {}: {error}",
            path.display()
        )
    })?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| {
            format!(
                "synchronize setup completion evidence {}: {error}",
                path.display()
            )
        })
}

fn evidence_directory() -> Result<PathBuf, String> {
    let base = repository_root()?.join("build/native-setup-completion");
    fs::create_dir_all(&base)
        .map_err(|error| format!("create setup completion evidence parent: {error}"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("name setup completion evidence: {error}"))?
        .as_nanos();
    let path = base.join(format!("cold-proof-{nonce}-{}", std::process::id()));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&path)
        .map_err(|error| format!("create fresh private setup completion evidence: {error}"))?;
    Ok(path)
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native setup completion image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    build_and_inspect_normal_image()?;
    let image = build()?;
    let inputs = fixtures::read()?;
    let package = encode_pinned_edition(&inputs.edition)?;
    let edition_sha = anomalous_program_manifest::sha256(&inputs.edition);
    let directory = evidence_directory()?;
    let package_path = directory.join("edition.re");
    write_artifact(&package_path, &package)?;
    let table_frames = user_table_frames + native_resident_table_frames(&image)?;
    let boot_hash = durable::sha256(&image.path)?;
    let boot = directory.join("boot.img");
    write_artifact(
        &boot,
        &fs::read(&image.path)
            .map_err(|error| format!("copy inspected setup completion boot image: {error}"))?,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "setup completion boot copy changed bytes",
    )?;

    let mut observed = Vec::new();
    for memory in ["96M", "320M"] {
        let mut current_memory = None;
        for (label, input, instructions) in [
            ("absent", &inputs.first_run, 3063),
            ("pending", &inputs.saved_pending, 3062),
        ] {
            let pair = pair {
                table_frames,
                boot: &boot,
                package: &package_path,
                directory: &directory,
                edition_sha,
                input,
                instructions,
            };
            let outcome = pair.run(label, memory)?;
            ensure(
                current_memory.is_none_or(|previous| previous == outcome),
                "same-size setup completion memory receipts changed by input case",
            )?;
            current_memory = Some(outcome);
        }
        observed.push(current_memory.expect("both setup inputs tested"));
    }
    ensure(
        observed[0].total == memory_total_frames
            && observed[1].total == memory_total_frames
            && observed[1].free.checked_sub(observed[0].free) == Some(57344)
            && observed[0].unavailable.checked_sub(observed[1].unavailable) == Some(57344),
        "native setup completion cold boots changed the 224-MiB memory delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash,
        "native setup completion altered the inspected boot image",
    )?;
    println!(
        "native setup completion matched both Linux responses and committed files at 96M and 320M; cold reopen preserved every sector; private evidence retained at {}",
        directory.display()
    );
    Ok(())
}

struct pair<'a> {
    table_frames: u64,
    boot: &'a Path,
    package: &'a Path,
    directory: &'a Path,
    edition_sha: [u8; 32],
    input: &'a setup_transition,
    instructions: u32,
}

impl pair<'_> {
    fn run(&self, label: &str, memory: &str) -> Result<boot_memory, String> {
        let blank = durable::fresh_media();
        let mut initial = media(blank.clone());
        setup::format_disposable(
            &mut initial,
            setup::setup_identity(),
            self.input.initial.as_deref(),
        )
        .map_err(|error| format!("format the dedicated {label} setup disk: {error:?}"))?;
        verify_media(&initial, &blank, self.input.initial.as_deref(), None)?;
        let disk = self.directory.join(format!("{label}-{memory}.raw"));
        let initial_path = self.directory.join(format!("{label}-{memory}-initial.raw"));
        write_artifact(&disk, &initial.0)?;
        write_artifact(&initial_path, &initial.0)?;
        let clock = self.directory.join(format!("{label}-{memory}.clock"));
        write_artifact(&clock, &self.input.clock_ms.to_le_bytes())?;

        let first = self.run_boot(
            &disk,
            memory,
            &self
                .directory
                .join(format!("{label}-{memory}-provision.log")),
            Some(&clock),
        )?;
        let provisioned = media(durable::bounded_file(&disk, media_bytes)?);
        verify_media(
            &provisioned,
            &blank,
            self.input.initial.as_deref(),
            Some(&self.input.committed),
        )?;
        write_artifact(
            &self
                .directory
                .join(format!("{label}-{memory}-before-cold.raw")),
            &provisioned.0,
        )?;

        let cold = self.run_boot(
            &disk,
            memory,
            &self.directory.join(format!("{label}-{memory}-cold.log")),
            None,
        )?;
        ensure(
            first == cold,
            "a fresh setup completion boot changed the memory receipt",
        )?;
        ensure(
            durable::bounded_file(&disk, media_bytes)? == provisioned.0,
            "cold setup reopen modified the dedicated media",
        )?;
        Ok(cold)
    }

    fn run_boot(
        &self,
        disk: &Path,
        memory: &str,
        log: &Path,
        clock: Option<&Path>,
    ) -> Result<boot_memory, String> {
        let mut command = durable::command_with_disks(self.boot, disk, memory)?;
        durable::firmware_file(&mut command, edition_fwcfg, self.package)?;
        if let Some(path) = clock {
            durable::firmware_file(&mut command, clock_fwcfg, path)?;
        }
        let (status, transcript) = durable::run_configured_boot(self.boot, command, log)?;
        ensure(
            status.code() == Some(qemu_success_status),
            format!(
                "native setup completion QEMU failed at {memory}: {status}; see {}",
                log.display()
            ),
        )?;
        verify_transcript(
            &transcript,
            self.input,
            self.edition_sha,
            self.instructions,
            clock.is_some(),
            self.table_frames,
        )
    }
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in [
        feature,
        "native_setup_completion_profile",
        "x86_64_native_setup_completion",
        edition_fwcfg,
        "ANSTPHDR",
        "ANSTPBOD",
        "ANSTPCMT",
    ] {
        ensure(
            !symbols.contains(marker)
                && !bytes
                    .windows(marker.len())
                    .any(|part| part == marker.as_bytes()),
            format!("normal image contains native setup completion marker {marker:?}"),
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct boot_memory {
    free: u64,
    unavailable: u64,
    total: u64,
}

fn verify_transcript(
    transcript: &str,
    input: &setup_transition,
    edition_sha: [u8; 32],
    instructions: u32,
    provision: bool,
    table_frames: u64,
) -> Result<boot_memory, String> {
    let first = transcript
        .split_once('\n')
        .ok_or("setup completion transcript has no lines")?
        .0;
    let delimiter = if first.ends_with('\r') { "\r\n" } else { "\n" };
    let lines = transcript
        .strip_suffix(delimiter)
        .ok_or("setup completion transcript ended before its final separator")?
        .split(delimiter)
        .collect::<Vec<_>>();
    let boot_lines = 8;
    ensure(
        lines.len() == 13
            && lines.iter().all(|line| !line.contains(['\r', '\n']))
            && lines[boot_lines].as_bytes() == input.response,
        "setup completion requires one exact Linux response and all ordered boot and task receipts",
    )?;
    let records = lines[..boot_lines]
        .iter()
        .chain(&lines[boot_lines + 1..])
        .map(|line| {
            ensure(
                line.trim() == *line,
                "setup completion receipt contains unexpected text",
            )?;
            json_parser::new(line).parse_record()
        })
        .collect::<Result<Vec<_>, _>>()?;
    native_manifest_smoke::verify_boot(&records[..boot_lines])?;
    let memory = &records[4];
    let memory = boot_memory {
        free: required_number(memory, "kernel.memory.ready", "free_frames")?,
        unavailable: required_number(memory, "kernel.memory.ready", "unavailable_frames")?,
        total: required_number(memory, "kernel.memory.ready", "total_frames")?,
    };
    ensure(
        memory.free >= data_frames + table_frames + image_reads,
        "setup completion boot budget is too small",
    )?;
    verify_ready(&records[boot_lines], memory, provision, table_frames)?;

    let full = task_expectation {
        admitted: true,
        provision,
        instructions: if provision { instructions } else { 2204 },
        output: input.response.len() as u32,
        clock_ms: provision.then_some(input.clock_ms as u64),
    };
    let denied = task_expectation {
        admitted: false,
        provision: false,
        instructions: 0,
        output: 0,
        clock_ms: None,
    };
    verify_task(&records[boot_lines + 1], 0, denied, edition_sha)?;
    verify_task(&records[boot_lines + 2], 1, full, edition_sha)?;
    verify_passed(&records[boot_lines + 3], full)?;
    Ok(memory)
}

fn verify_ready(
    record: &structured_record,
    memory: boot_memory,
    provision: bool,
    table_frames: u64,
) -> Result<(), String> {
    native_document_smoke::verify_numbers(
        record,
        ready_event,
        &[
            ("tasks", 1),
            ("scenarios", 2),
            ("code_pages", code_pages),
            ("descriptor_bytes", 256),
            ("arena_bytes", arena_bytes),
            ("stack_bytes", stack_bytes),
            ("mappings", 4),
            ("data_frames", data_frames),
            ("table_frames", table_frames),
            ("leases", 6),
            ("free_frames", memory.free),
        ],
        &["vendor", "edition_mapped", "clock_present"],
    )?;
    ensure(
        matches!(record.get("vendor"), Some(json_scalar::string(value))
            if matches!(value.as_str(), "GenuineIntel" | "AuthenticAMD" | "HygonGenuine")),
        "native setup completion CPU vendor is not admitted",
    )?;
    require_bool(record, ready_event, "edition_mapped", false)?;
    require_bool(record, ready_event, "clock_present", provision)
}

#[derive(Clone, Copy)]
struct task_expectation {
    admitted: bool,
    provision: bool,
    instructions: u32,
    output: u32,
    clock_ms: Option<u64>,
}

impl task_expectation {
    fn storage(self) -> [(&'static str, u64); 4] {
        let reads = if self.admitted { 5 } else { 0 };
        let writes_and_flushes = if self.provision { 2 } else { 0 };
        [
            ("sector_attempts", reads + 2 * writes_and_flushes),
            ("sector_reads", reads),
            ("sector_writes", writes_and_flushes),
            ("sector_flushes", writes_and_flushes),
        ]
    }

    fn console_writes(self) -> u64 {
        u64::from(self.output != 0)
    }

    fn line(self) -> u32 {
        if self.admitted { 12 } else { 0 }
    }

    fn ceiling(self) -> u64 {
        if self.admitted {
            full_ceiling
        } else {
            denied_ceiling
        }
    }

    fn clock_reads(self) -> u64 {
        u64::from(self.clock_ms.is_some())
    }
}

fn verify_task(
    record: &structured_record,
    index: usize,
    expected: task_expectation,
    edition_sha: [u8; 32],
) -> Result<(), String> {
    let writes = expected.console_writes();
    let storage = expected.storage();
    let clock = expected.clock_reads();
    let grants = if expected.admitted {
        full_grants
    } else {
        denied_grants
    };
    let (mask, trace) = match (expected.admitted, expected.provision) {
        (true, true) => (31, 0x123459bab),
        (true, false) => (31, 0x12345),
        _ => (0, 0),
    };
    let mut numbers = vec![
        ("scenario", index as u64),
        ("arena_base", arena_bases[index]),
        ("zeroed_bytes", arena_bytes),
        ("calls", image_reads + storage[0].1 + clock + writes + 2),
        ("invalid", 0),
        ("exits", 1),
        ("bootstrap_services", grants),
        ("console_attempts", writes),
        ("console_writes", writes),
        ("console_rejected", 0),
        ("console_bytes", u64::from(expected.output)),
        ("edition_attempts", image_reads),
        ("edition_reads", image_reads),
        ("edition_rejected", 0),
        ("edition_read_bytes", u64::from(image_bytes)),
        ("edition_source_reads", image_reads),
        ("sector_read_mask", mask),
        ("sector_trace", trace),
        ("clock_attempts", clock),
        ("clock_reads", clock),
        ("allocator_service_borrows", 2),
        ("allocator_nested_denials", 1),
        ("instructions", u64::from(expected.instructions)),
        ("line", u64::from(expected.line())),
    ];
    numbers.extend(storage);
    native_document_smoke::verify_numbers(
        record,
        scenario_event,
        &numbers,
        &[
            "timer_ticks",
            "stack_touched_bytes",
            "clock_ms",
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
    ensure(
        touched != 0 && touched <= stack_bytes && touched.is_multiple_of(8),
        "setup completion stack evidence lies outside the guarded stack",
    )?;
    if let Some(ms) = expected.clock_ms {
        require_number(record, scenario_event, "clock_ms", ms)?;
    } else {
        ensure(
            matches!(record.get("clock_ms"), Some(json_scalar::null)),
            "unread setup clock has a value",
        )?;
    }
    if expected.admitted {
        require_string(record, scenario_event, "status", "returned")?;
        require_string(record, scenario_event, "reason", "none")?;
        require_number(record, scenario_event, "result", 0)?;
    } else {
        require_string(record, scenario_event, "status", "admission_refused")?;
        require_string(record, scenario_event, "reason", "manifest_ceiling")?;
        ensure(
            matches!(record.get("result"), Some(json_scalar::null)),
            "denied setup completion has a result",
        )?;
    }
    for field in ["resources_restored", "authority_revoked", "source_released"] {
        require_bool(record, scenario_event, field, true)?;
    }
    require_string(
        record,
        scenario_event,
        "report_hex",
        &expected_report(expected, edition_sha),
    )
}

fn verify_passed(record: &structured_record, expected: task_expectation) -> Result<(), String> {
    let cleanup = [
        "device_healthy",
        "source_released",
        "allocator_available",
        "resources_restored",
        "authority_revoked",
        "edition_frame_preserved",
    ];
    let mut fields = cleanup.to_vec();
    fields.extend(["clock_present", "source_language"]);
    let mut numbers = vec![
        ("program_tasks", 2),
        ("descriptor_bytes", 256),
        ("arena_bytes", arena_bytes),
        ("zeroed_bytes", 2 * arena_bytes),
        ("editions_executed", 1),
        ("returned", 1),
        ("execution_refused", 0),
        ("admission_refused", 1),
        ("console_writes", expected.console_writes()),
        ("console_bytes", u64::from(expected.output)),
        ("clock_attempts", expected.clock_reads()),
        ("clock_reads", expected.clock_reads()),
    ];
    numbers.extend(expected.storage());
    native_document_smoke::verify_numbers(record, passed_event, &numbers, &fields)?;
    for field in cleanup {
        require_bool(record, passed_event, field, true)?;
    }
    require_bool(record, passed_event, "clock_present", expected.provision)?;
    require_string(record, passed_event, "source_language", "rust")
}

fn expected_report(expected: task_expectation, edition_sha: [u8; 32]) -> String {
    let mut report = [0; 128];
    report[..8].copy_from_slice(b"ANXRPT01");
    report[8..10].copy_from_slice(&1u16.to_le_bytes());
    report[10..12].copy_from_slice(&128u16.to_le_bytes());
    let (status, reason, edition_size, admitted) = if expected.admitted {
        (1u32, 0u32, edition_bytes, full_ceiling)
    } else {
        (3, 13, 0, 0)
    };
    for (offset, value) in [
        (12, status),
        (16, reason),
        (20, expected.instructions),
        (48, image_bytes),
        (52, edition_size),
        (56, image_reads as u32),
        (60, image_bytes),
        (72, expected.console_writes() as u32),
        (76, expected.output),
        (80, expected.line()),
        (84, fuel),
    ] {
        report[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (offset, value) in [(24, expected.ceiling()), (32, admitted), (40, admitted)] {
        report[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    if expected.admitted {
        report[96..].copy_from_slice(&edition_sha);
    }
    report.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_requires_the_image_specific_table_count() {
        let memory = boot_memory {
            free: 20000,
            unavailable: 1028576,
            total: memory_total_frames,
        };
        for tables in [10, 11] {
            let line = format!(
                r#"{{"schema":1,"event":"{ready_event}","level":"info","vendor":"GenuineIntel","tasks":1,"scenarios":2,"code_pages":39,"descriptor_bytes":256,"arena_bytes":1310720,"stack_bytes":1048576,"mappings":4,"data_frames":621,"table_frames":{tables},"leases":6,"free_frames":20000,"edition_mapped":false,"clock_present":true}}"#
            );
            let record = json_parser::new(&line).parse_record().unwrap();
            verify_ready(&record, memory, true, tables).unwrap();
            let other = if tables == 10 { 11 } else { 10 };
            assert!(verify_ready(&record, memory, true, other).is_err());
        }
    }

    #[test]
    fn oracle_binds_guards_presence_generations_and_commit_crc() {
        let blank = durable::fresh_media();
        for seed in [
            None,
            Some(b"".as_slice()),
            Some(b"pending settings".as_slice()),
        ] {
            let mut disk = media(blank.clone());
            setup::format_disposable(&mut disk, setup::setup_identity(), seed).unwrap();
            verify_media(&disk, &blank, seed, None).unwrap();
            let completion = b"completed settings".as_slice();
            let [body, commit] = expected_pair(2, Some(completion)).unwrap();
            disk.write_sector(3, &body).unwrap();
            disk.write_sector(4, &commit).unwrap();
            verify_media(&disk, &blank, seed, Some(completion)).unwrap();
            for position in [
                0,
                extent_begin + 16,
                extent_begin + sector_bytes + 48,
                extent_begin + 3 * sector_bytes + 40,
                extent_begin + 3 * sector_bytes + payload_begin,
                extent_begin + 4 * sector_bytes + payload_begin,
                extent_end,
            ] {
                disk.0[position] ^= 1;
                assert!(verify_media(&disk, &blank, seed, Some(completion)).is_err());
                disk.0[position] ^= 1;
            }
        }
    }

    #[test]
    fn report_wires_match_independently_packed_receipts() {
        let identity: [u8; 32] =
            decode_hex("b458457c9b50f4f23e35c253c27b0b46aafbf8021855cbf7268b1eff035430db")
                .try_into()
                .unwrap();
        for (admitted, instructions, output, sha) in [
            (
                false,
                0,
                0,
                "641b28116ddd3346fc3f79bb5160ba1d4d79775520698d34a749c0f8343cd523",
            ),
            (
                true,
                3063,
                123,
                "7d016c225adb6959cf0cd635fdb15ca7e733218747cdad4cbd29411ac19233fa",
            ),
            (
                true,
                2204,
                123,
                "d146f8d6147c195733234c1056d93abbdc3bd73d0b9fcb1b4a45e66da013658e",
            ),
            (
                true,
                3062,
                171,
                "144d047d0d48ebd4070c753cd7a0a737bfb81b19ad4d61e3c3b31bc2c525311d",
            ),
            (
                true,
                2204,
                171,
                "a1380b16df8967abea2fd42090fa20601eac47d849401b26dbf53000afa023e2",
            ),
        ] {
            let expected = task_expectation {
                admitted,
                provision: false,
                instructions,
                output,
                clock_ms: None,
            };
            let wire = decode_hex(&expected_report(expected, identity));
            assert_eq!(
                anomalous_program_manifest::sha256(&wire).as_slice(),
                decode_hex(sha)
            );
        }
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
}
