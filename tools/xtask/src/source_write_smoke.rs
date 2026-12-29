//! Strict host oracle for four controlled retained-source write lifetimes.
//! Expected instruction sites and complete frames come from the immutable
//! fixture, independently of the kernel's success counters and diagnostic flags.
use super::*;
use source_write_artifact as artifact;

pub(super) const feature: &str = "source_mapping_write_test";
pub(super) const transcript_byte_limit: usize = 64 * 1024;
const record_byte_limit: usize = 4096;
const timeout: Duration = Duration::from_secs(180);
const boot_events: [&str; 8] = [
    "boot.kernel.enter",
    "kernel.fault_path.ready",
    "boot.omen.accepted",
    "boot.memory.map",
    "kernel.memory.ready",
    "boot.display.ready",
    "boot.ready",
    "kernel.interrupts.ready",
];
const lifetime_events: [&str; 9] = [
    "kernel.source_mapping_write_test.ready",
    "kernel.source_mapping_write_test.reply",
    "kernel.source_mapping_write_test.reply",
    "kernel.source_mapping_write_test.reply",
    "kernel.source_mapping_write_test.write",
    "kernel.source_mapping_write_test.timer",
    "kernel.source_mapping_write_test.gate",
    "kernel.source_mapping_write_test.fault",
    "kernel.source_mapping_write_test.passed",
];

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature)
        && !features.contains(&source_zero_smoke::feature)
        && !higher_priority(features)
}

pub(super) fn higher_priority(features: &[&str]) -> bool {
    features.iter().any(|value| {
        matches!(
            *value,
            "fault_test"
                | darwin_application_smoke::feature
                | darwin_application_smoke::runtime_feature
                | darwin_application_smoke::c_feature
                | darwin_application_smoke::dynamic_feature
                | darwin_application_smoke::startup_feature
                | darwin_application_smoke::discovery_feature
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
        "Controlled source write image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    smoke_variant(false)
}

pub(super) fn smoke_zero() -> Result<(), String> {
    smoke_variant(true)
}

fn smoke_variant(zero: bool) -> Result<(), String> {
    let root = repository_root()?;
    let build = root.join("build");
    let variant = if zero { "zero" } else { "write" };
    let memories = ["96M", "320M"];
    let logs = memories.map(|ram| build.join(format!("qemu_source_mapping_{variant}_{ram}.log")));
    for log in &logs {
        remove_optional_file(log)?;
    }
    build_and_inspect_normal_image()?;
    let (image, fixture) = if zero {
        (source_zero_smoke::build()?, artifact::retained_zero(&root)?)
    } else {
        (self::build()?, artifact::retained(&root)?)
    };
    let mut evidence = Vec::new();
    for (memory, log) in memories.into_iter().zip(logs) {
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
            "name=opt/anomalous/source-mapping-{variant},file={}",
            build
                .join(format!("source-mapping-{variant}/source.bin"))
                .display()
                .to_string()
                .replace(',', ",,")
        ));
        let mut observed = None;
        println!("Controlled source {variant} QEMU RAM: {memory}");
        run_qemu_with_transcript(command, timeout, |status, transcript| {
            // Preserve failed attempted output as evidence too. A retained log
            // does not become accepted until this strict oracle has succeeded.
            fs::write(&log, transcript).map_err(|e| e.to_string())?;
            if status.code() != Some(qemu_success_status) {
                return Err(format!(
                    "source {variant} QEMU status was {:?}",
                    status.code()
                ));
            }
            observed = Some(verify_records(transcript, &fixture)?);
            Ok(())
        })?;
        evidence.push(observed.ok_or("source write emitted no verified evidence")?);
    }
    verify_size_evidence(evidence[0], evidence[1])?;
    if zero {
        println!(
            "Controlled anonymous RW/NX replacement, rounded tail, seam copies and exact cleanup verified at 96/320 MiB"
        );
    } else {
        println!(
            "Controlled source RW writes, RX syscall/gate/timer returns, NX and RX/RO write faults verified with exact cleanup at 96/320 MiB"
        );
    }
    Ok(())
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let fixture = artifact::retained(&repository_root()?)?;
    verify_records(transcript, &fixture).map(|_| ())
}

pub(super) fn verify_zero_transcript(transcript: &str) -> Result<(), String> {
    let fixture = artifact::retained_zero(&repository_root()?)?;
    verify_records(transcript, &fixture).map(|_| ())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct run_evidence {
    total_frames: u64,
    free_frames: u64,
    unavailable_frames: u64,
}

fn check(condition: bool, reason: &str) -> Result<(), String> {
    condition.then_some(()).ok_or_else(|| reason.into())
}

pub(super) fn words<const N: usize>(
    record: &structured_record,
    event: &str,
    field: &str,
) -> Result<[u64; N], String> {
    let text = required_string(record, event, field)?;
    check(
        text.len() == N * 16,
        "source write word witness has wrong length",
    )?;
    let nibble = |byte| match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err("source write witness is not canonical lowercase hex".to_string()),
    };
    let mut result = [0; N];
    for (word, digits) in result.iter_mut().zip(text.as_bytes().chunks_exact(16)) {
        let mut bytes = [0; 8];
        for (byte, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
            *byte = nibble(pair[0])? * 16 + nibble(pair[1])?;
        }
        *word = u64::from_le_bytes(bytes);
    }
    Ok(result)
}

pub(super) fn physical(address: u64) -> bool {
    address != 0 && address < memory_address_limit && address.is_multiple_of(memory_frame_size)
}

fn verify_paths(
    ready: [u64; 20],
    terminal: [u64; 20],
    caller: u64,
    candidate: u64,
    fresh: Option<u64>,
) -> Result<(), String> {
    const accessed: u64 = 1 << 5;
    const dirty: u64 = 1 << 6;
    const nx: u64 = 1 << 63;
    const address_mask: u64 = 0x000f_ffff_ffff_f000;
    let mut frames = vec![caller, candidate];
    for page in 0..5 {
        let writable = matches!(page, 2 | 3);
        for level in 0..4 {
            let index = page * 4 + level;
            let expected = (1 << 9)
                | if level < 3 {
                    7
                } else {
                    (if writable { 7 } else { 5 }) | if page == 1 { 0 } else { nx }
                };
            let allowed = accessed | if level == 3 && writable { dirty } else { 0 };
            let address = ready[index] & address_mask;
            check(physical(address), "write path has invalid physical address")?;
            check(
                ready[index] & !address_mask & !accessed == expected,
                "write ready path has unexpected rights or Dirty",
            )?;
            if let Some(fresh) = fresh.filter(|_| page == 4 && level == 3) {
                check(
                    terminal[index] == fresh | nx | 0x207 | accessed | dirty,
                    "first zero leaf lacks fresh RW/NX backing and CPL3 Accessed/Dirty",
                )?;
            } else {
                check(
                    terminal[index] & !address_mask & !allowed == expected,
                    "write terminal path has unexpected rights or Dirty placement",
                )?;
                check(
                    terminal[index] & address_mask == address
                        && (fresh.is_some() && level == 1
                            || terminal[index] & ready[index] & accessed
                                == ready[index] & accessed),
                    "write path changed identity or lost Accessed",
                )?;
            }
            if level == 3 && writable {
                check(
                    terminal[index] & (accessed | dirty) == accessed | dirty,
                    "actual CPL3 writes did not set both boundary leaves Accessed/Dirty",
                )?;
            }
            if page == 1 {
                check(
                    terminal[index] & accessed != 0,
                    "retained RX path lacks Accessed",
                )?;
            }
            if level < 3 {
                check(
                    ready[index] == ready[level] && terminal[index] == terminal[level],
                    "write source pages disagree on shared ancestry",
                )?;
            }
            if page == 0 || level == 3 {
                frames.push(address);
            }
        }
        check(
            ready[page * 4 + 3] & address_mask == (ready[3] & address_mask) + page as u64 * 4096,
            "write source-prefix physical correspondence changed",
        )?;
    }
    frames.sort_unstable();
    check(
        frames.windows(2).all(|p| p[0] != p[1]),
        "write roots/tables/data alias",
    )
}

fn verify_records(transcript: &str, fixture: &artifact::fixture) -> Result<run_evidence, String> {
    let zero = fixture.zero_syscall_offset.is_some();
    let scenarios: &[u64] = if zero { &[2] } else { &[0, 1, 2, 3] };
    let mut events = lifetime_events.to_vec();
    let reply_count = if zero { 4 } else { 3 };
    if zero {
        events.insert(4, lifetime_events[1]);
        events.insert(6, source_zero_smoke::mapping_event);
    }
    let write_index = reply_count + 1;
    let timer_index = write_index + if zero { 2 } else { 1 };
    let boot_count = boot_events.len();
    let record_count = boot_count + scenarios.len() * events.len();
    check(
        transcript.len() <= transcript_byte_limit,
        "write transcript exceeds bound",
    )?;
    let mut records = Vec::new();
    for line in transcript.lines() {
        check(
            line.len() <= record_byte_limit,
            "write record exceeds bound",
        )?;
        if line.trim().is_empty() {
            continue;
        }
        check(
            records.len() < record_count,
            "write transcript has extra records",
        )?;
        let event = if records.len() < boot_count {
            boot_events[records.len()]
        } else {
            events[(records.len() - boot_count) % events.len()]
        };
        let record = json_parser::new(line.trim()).parse_record()?;
        require_string(&record, event, "event", event)?;
        records.push(record);
    }
    check(
        records.len() == record_count,
        "write transcript lacks all complete lifetimes",
    )?;
    validate_scheduler_boot_records(&records[..boot_count])?;
    let evidence = run_evidence {
        total_frames: required_number(&records[4], boot_events[4], "total_frames")?,
        free_frames: required_number(&records[4], boot_events[4], "free_frames")?,
        unavailable_frames: required_number(&records[4], boot_events[4], "unavailable_frames")?,
    };
    let source_bytes = if zero {
        artifact::zero_source_length
    } else {
        artifact::source_length
    };
    check(
        fixture.source.len() as u64 == source_bytes,
        "write fixture length changed",
    )?;
    let hash = linux_loader_entry_artifact::fnv64(&fixture.source);
    let destination_hash =
        linux_loader_entry_artifact::fnv64(&artifact::expected_destination(fixture));
    for (block, &scenario) in records[boot_count..]
        .chunks_exact(events.len())
        .zip(scenarios)
    {
        let incarnation = if zero { 1 } else { scenario + 1 };
        for (record, event) in block.iter().zip(&events) {
            require_number(record, event, "scenario", scenario)?;
        }
        let event = lifetime_events[0];
        require_control_header(
            &block[0],
            event,
            &[
                "scenario",
                "incarnation",
                "caller_task",
                "caller_generation",
                "veil_task",
                "veil_generation",
                "source_grant",
                "source_bytes",
                "source_fnv64",
                "caller_root",
                "base",
            ],
        )?;
        for (field, value) in [
            ("incarnation", incarnation),
            ("caller_task", 1),
            ("caller_generation", 1),
            ("veil_task", 3),
            ("veil_generation", 1),
            ("source_grant", artifact::source_grant),
            ("source_bytes", source_bytes),
            ("source_fnv64", hash),
            ("base", artifact::mapping_base),
        ] {
            require_number(&block[0], event, field, value)?;
        }
        let caller = required_number(&block[0], event, "caller_root")?;
        check(physical(caller), "write caller root invalid")?;
        let correlations = [
            [incarnation, 0, 1, 2],
            [incarnation, 0, 3, 4],
            [incarnation, 0, 5, 6],
            [incarnation, 0, 7, 8],
        ];
        for (index, correlation) in correlations[..reply_count].iter().enumerate() {
            let event = lifetime_events[1];
            let record = &block[index + 1];
            require_control_header(
                record,
                event,
                &[
                    "scenario",
                    "sequence",
                    "result",
                    "correlation_hex",
                    "frame_before_hex",
                    "frame_after_hex",
                ],
            )?;
            let sequence = index as u64 + 1;
            let result = match index {
                0 => artifact::mapping_base,
                1 => artifact::rx_base,
                2 => artifact::rw_base,
                _ => artifact::zero_base,
            };
            require_number(record, event, "sequence", sequence)?;
            require_number(record, event, "result", result)?;
            check(
                words::<4>(record, event, "correlation_hex")? == *correlation,
                "write reply correlation changed",
            )?;
            let before = artifact::expected_reply_frame(scenario, sequence, fixture);
            check(
                words::<22>(record, event, "frame_before_hex")? == before,
                "write syscall hardware frame differs from fixture",
            )?;
            let mut after = before;
            after[0] = result;
            check(
                words::<22>(record, event, "frame_after_hex")? == after,
                "write reply changed more than RAX",
            )?;
            if index >= 2 {
                check(
                    before[17] >= artifact::rx_base && before[17] < artifact::rw_base,
                    "write request did not suspend inside retained RX",
                )?;
            }
            if let Some(offset) = fixture.zero_syscall_offset.filter(|_| sequence == 4) {
                let offset = offset as usize;
                check(
                    fixture.source.get(offset - 2..offset) == Some(&[0x0f, 0x05]),
                    "anonymous request does not return from a retained SYSCALL",
                )?;
            }
        }
        let event = lifetime_events[4];
        let record = &block[write_index];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "creation_sequence",
                "execute_sequence",
                "sequence",
                "execute_epoch",
                "epoch",
                "caller_root",
                "candidate_root",
                "base",
                "byte_length",
                "source_offset",
                "confirmed_pages",
                "invalidations",
                "committed",
                "verified_bytes",
                "immutable_bytes",
                "mutable_bytes",
                "source_fnv64",
                "ready_destination_fnv64",
                "destination_fnv64",
                "creation_correlation_hex",
                "execute_correlation_hex",
                "correlation_hex",
                "addresses_hex",
                "paths_ready_hex",
                "paths_terminal_hex",
            ],
        )?;
        for (field, value) in [
            ("creation_sequence", 1),
            ("execute_sequence", 2),
            ("sequence", 3),
            ("execute_epoch", (incarnation - 1) * 2 + 1),
            ("epoch", (incarnation - 1) * 2 + 2),
            ("caller_root", caller),
            ("base", artifact::rw_base),
            ("byte_length", artifact::rw_length),
            ("source_offset", 8192),
            ("confirmed_pages", 2),
            ("invalidations", 2),
            ("verified_bytes", source_bytes),
            ("immutable_bytes", source_bytes - artifact::rw_length),
            ("mutable_bytes", artifact::rw_length),
            ("source_fnv64", hash),
            ("ready_destination_fnv64", hash),
            ("destination_fnv64", destination_hash),
        ] {
            require_number(record, event, field, value)?;
        }
        require_bool(record, event, "committed", true)?;
        let candidate = required_number(record, event, "candidate_root")?;
        check(
            physical(candidate) && candidate != caller,
            "write candidate root invalid",
        )?;
        for (field, expected) in [
            ("creation_correlation_hex", correlations[0]),
            ("execute_correlation_hex", correlations[1]),
            ("correlation_hex", correlations[2]),
        ] {
            check(
                words::<4>(record, event, field)? == expected,
                "write mutation lost prior sealed correlation",
            )?;
        }
        check(
            words::<5>(record, event, "addresses_hex")?
                == [
                    artifact::mapping_base,
                    artifact::rx_base,
                    artifact::rw_base,
                    artifact::rw_base + 4096,
                    artifact::rw_base + artifact::rw_length,
                ],
            "write sampled ranges changed",
        )?;
        let ready = words::<20>(record, event, "paths_ready_hex")?;
        let terminal = words::<20>(record, event, "paths_terminal_hex")?;
        let fresh = if zero {
            Some(source_zero_smoke::verify_mapping(
                &block[write_index + 1],
                &ready,
                &terminal,
                caller,
                candidate,
                hash,
                destination_hash,
            )?)
        } else {
            None
        };
        verify_paths(ready, terminal, caller, candidate, fresh)?;
        let event = lifetime_events[5];
        let record = &block[timer_index];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "returns",
                "queries",
                "instruction_pointer",
                "frame_before_hex",
                "frame_after_hex",
            ],
        )?;
        require_number(record, event, "returns", 1)?;
        let queries = required_number(record, event, "queries")?;
        check(
            (1..=4096).contains(&queries),
            "write timer query budget invalid",
        )?;
        let ip = required_number(record, event, "instruction_pointer")?;
        let offset = ip
            .checked_sub(artifact::mapping_base)
            .ok_or("write timer address below source")?;
        check(
            offset >= fixture.timer_offsets[0]
                && offset < fixture.timer_offsets[1]
                && (offset - fixture.timer_offsets[0]).is_multiple_of(2)
                && fixture.source.get(offset as usize..offset as usize + 2) == Some(&[0xf3, 0x90]),
            "write timer did not interrupt the exact retained RX wait instructions",
        )?;
        let before = words::<22>(record, event, "frame_before_hex")?;
        let after = words::<22>(record, event, "frame_after_hex")?;
        check(
            before == after,
            "write timer changed the complete saved frame",
        )?;
        check(
            (1..=artifact::timer_wait_passes).contains(&before[2]),
            "write timer countdown is outside the bounded userspace wait",
        )?;
        let expected = artifact::expected_timer_frame(scenario, ip, before[2]);
        // Backends can supply different incoming RF values at these exact
        // PAUSE sites. Preserve that raw bit, and every other word, above;
        // allow only this input variance when comparing against the fixture.
        let mut observed = before;
        observed[19] &= !(1 << 16);
        check(
            observed == expected,
            "write timer hardware frame differs from fixture",
        )?;
        let event = lifetime_events[6];
        let record = &block[timer_index + 1];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "nonce",
                "site",
                "instruction_pointer",
                "frame_before_hex",
                "frame_after_hex",
            ],
        )?;
        let before = artifact::expected_gate_frame(scenario, fixture);
        let nonce = artifact::nonce_base ^ scenario;
        require_number(record, event, "nonce", nonce)?;
        require_number(record, event, "site", before[17] - 2)?;
        require_number(record, event, "instruction_pointer", before[17])?;
        let offset = fixture.gate_offsets[scenario as usize] as usize;
        check(
            fixture.source.get(offset - 2..offset) == Some(&[0xcd, 0xf4]),
            "write gate source instruction changed",
        )?;
        let mut after = before;
        after[0] = nonce;
        check(
            words::<22>(record, event, "frame_before_hex")? == before
                && words::<22>(record, event, "frame_after_hex")? == after,
            "write RX gate changed non-RAX state",
        )?;
        let event = lifetime_events[7];
        let record = &block[timer_index + 2];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "vector",
                "error_code",
                "instruction_pointer",
                "cr2",
                "frame_hex",
            ],
        )?;
        let expected = artifact::expected_fault_frame(scenario, fixture);
        let cr2 = match scenario {
            0 => 0,
            1 => artifact::mapping_base + 0x1f80,
            2 => expected[17],
            _ => artifact::mapping_base + 0x4080,
        };
        for (field, value) in [
            ("vector", expected[15]),
            ("error_code", expected[16]),
            ("instruction_pointer", expected[17]),
            ("cr2", cr2),
        ] {
            require_number(record, event, field, value)?;
        }
        let mut observed = words::<22>(record, event, "frame_hex")?;
        observed[19] |= 1 << 16;
        check(
            observed == expected,
            "write fault hardware frame differs from immutable fixture",
        )?;
        let event = lifetime_events[8];
        let record = &block[timer_index + 3];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "gate_returns",
                "caller_returns",
                "write_rejections",
                "copy_rejections",
                "first_byte",
                "last_byte",
                "peer_survived",
                "source_bytes_preserved",
                "source_cleared",
                "cpu_restored",
                "tls_cleared",
                "resources_restored",
                "initial_free",
                "final_free",
            ],
        )?;
        for (field, value) in [
            ("gate_returns", 1),
            ("caller_returns", reply_count as u64),
            ("write_rejections", 6),
            ("copy_rejections", 2),
            ("first_byte", 0xa5),
            ("last_byte", 0x5a),
            ("initial_free", evidence.free_frames),
            ("final_free", evidence.free_frames),
        ] {
            require_number(record, event, field, value)?;
        }
        for field in [
            "peer_survived",
            "source_bytes_preserved",
            "source_cleared",
            "cpu_restored",
            "tls_cleared",
            "resources_restored",
        ] {
            require_bool(record, event, field, true)?;
        }
    }
    Ok(evidence)
}

fn verify_size_evidence(small: run_evidence, large: run_evidence) -> Result<(), String> {
    let delta = (320u64 - 96) * 1024 * 1024 / memory_frame_size;
    check(
        small.total_frames == memory_total_frames
            && large.total_frames == memory_total_frames
            && large.free_frames.checked_sub(small.free_frames) == Some(delta)
            && small
                .unavailable_frames
                .checked_sub(large.unavailable_frames)
                == Some(delta),
        "source write 96/320 MiB frame delta changed",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_words(words: &[u64]) -> String {
        words
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn render(record: &structured_record) -> String {
        let fields = record
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    json_scalar::string(value) => format!("{value:?}"),
                    json_scalar::number(value) => value.clone(),
                    json_scalar::boolean(value) => value.to_string(),
                    json_scalar::null => "null".into(),
                };
                format!("{key:?}:{value}")
            })
            .collect::<Vec<_>>();
        format!("{{{}}}", fields.join(","))
    }

    fn transcript(records: &[structured_record]) -> String {
        records.iter().map(render).collect::<Vec<_>>().join("\n")
    }

    fn record(
        event: &str,
        scenario: u64,
        numbers: &[(&str, u64)],
        strings: &[(&str, String)],
        booleans: &[&str],
    ) -> structured_record {
        let mut result = structured_record::new();
        result.insert("schema".into(), json_scalar::number("1".into()));
        result.insert("event".into(), json_scalar::string(event.into()));
        result.insert("level".into(), json_scalar::string("info".into()));
        result.insert("scenario".into(), json_scalar::number(scenario.to_string()));
        for (key, value) in numbers {
            result.insert((*key).into(), json_scalar::number(value.to_string()));
        }
        for (key, value) in strings {
            result.insert((*key).into(), json_scalar::string(value.clone()));
        }
        for key in booleans {
            result.insert((*key).into(), json_scalar::boolean(true));
        }
        result
    }

    fn valid_records(fixture: &artifact::fixture) -> Vec<structured_record> {
        let mut records = [
            r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
            r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
            r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
            r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":81920000}"#,
            r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":20000,"unavailable_frames":1028576,"data_owned_frames":0,"table_owned_frames":0}"#,
            r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
            r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
            r#"{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":32,"vector_count":16,"pit_input_hz":1193182,"pit_divisor":11932,"timebase_generation":1,"initial_master_mask":255,"initial_slave_mask":255,"master_mask":252,"slave_mask":255,"input_available":true,"input_source_generation":1,"input_queue_capacity":64,"nmi_masked":true,"if_enabled":true}"#,
        ].into_iter().map(|line| json_parser::new(line).parse_record().unwrap()).collect::<Vec<_>>();
        let hash = linux_loader_entry_artifact::fnv64(&fixture.source);
        let destination_hash =
            linux_loader_entry_artifact::fnv64(&artifact::expected_destination(fixture));
        let zero = fixture.zero_syscall_offset.is_some();
        let scenarios: &[u64] = if zero { &[2] } else { &[0, 1, 2, 3] };
        let source_bytes = fixture.source.len() as u64;
        for &scenario in scenarios {
            let incarnation = if zero { 1 } else { scenario + 1 };
            let replies = if zero { 4 } else { 3 };
            let correlations = [
                [incarnation, 0, 1, 2],
                [incarnation, 0, 3, 4],
                [incarnation, 0, 5, 6],
                [incarnation, 0, 7, 8],
            ];
            records.push(record(
                lifetime_events[0],
                scenario,
                &[
                    ("incarnation", incarnation),
                    ("caller_task", 1),
                    ("caller_generation", 1),
                    ("veil_task", 3),
                    ("veil_generation", 1),
                    ("source_grant", artifact::source_grant),
                    ("source_bytes", source_bytes),
                    ("source_fnv64", hash),
                    ("caller_root", 0x300000),
                    ("base", artifact::mapping_base),
                ],
                &[],
                &[],
            ));
            for (index, correlation) in correlations[..replies].iter().enumerate() {
                let sequence = index as u64 + 1;
                let before = artifact::expected_reply_frame(scenario, sequence, fixture);
                let mut after = before;
                after[0] = match index {
                    0 => artifact::mapping_base,
                    1 => artifact::rx_base,
                    2 => artifact::rw_base,
                    _ => artifact::zero_base,
                };
                records.push(record(
                    lifetime_events[1],
                    scenario,
                    &[("sequence", sequence), ("result", after[0])],
                    &[
                        ("correlation_hex", hex_words(correlation)),
                        ("frame_before_hex", hex_words(&before)),
                        ("frame_after_hex", hex_words(&after)),
                    ],
                    &[],
                ));
            }
            let mut ready = [0; 20];
            let mut terminal = [0; 20];
            for page in 0..5 {
                ready[page * 4..page * 4 + 3].copy_from_slice(&[0x500227, 0x600207, 0x700207]);
                ready[page * 4 + 3] = (0x800205 + page as u64 * 4096)
                    | if matches!(page, 2 | 3) { 2 } else { 0 }
                    | if page == 1 { 0 } else { 1 << 63 };
                for level in 0..4 {
                    terminal[page * 4 + level] = ready[page * 4 + level]
                        | 0x20
                        | if level == 3 && matches!(page, 2 | 3) {
                            0x40
                        } else {
                            0
                        };
                }
            }
            if zero {
                terminal[19] = 0xa00267 | (1 << 63);
            }
            records.push(record(
                lifetime_events[4],
                scenario,
                &[
                    ("creation_sequence", 1),
                    ("execute_sequence", 2),
                    ("sequence", 3),
                    ("execute_epoch", (incarnation - 1) * 2 + 1),
                    ("epoch", (incarnation - 1) * 2 + 2),
                    ("caller_root", 0x300000),
                    ("candidate_root", 0x400000),
                    ("base", artifact::rw_base),
                    ("byte_length", artifact::rw_length),
                    ("source_offset", 8192),
                    ("confirmed_pages", 2),
                    ("invalidations", 2),
                    ("verified_bytes", source_bytes),
                    ("immutable_bytes", source_bytes - artifact::rw_length),
                    ("mutable_bytes", artifact::rw_length),
                    ("source_fnv64", hash),
                    ("ready_destination_fnv64", hash),
                    ("destination_fnv64", destination_hash),
                ],
                &[
                    ("creation_correlation_hex", hex_words(&correlations[0])),
                    ("execute_correlation_hex", hex_words(&correlations[1])),
                    ("correlation_hex", hex_words(&correlations[2])),
                    (
                        "addresses_hex",
                        hex_words(&[
                            artifact::mapping_base,
                            artifact::rx_base,
                            artifact::rw_base,
                            artifact::rw_base + 4096,
                            artifact::rw_base + artifact::rw_length,
                        ]),
                    ),
                    ("paths_ready_hex", hex_words(&ready)),
                    ("paths_terminal_hex", hex_words(&terminal)),
                ],
                &["committed"],
            ));
            if zero {
                records.push(valid_zero_mapping(&ready, hash, destination_hash));
            }
            let timer_ip = artifact::mapping_base + fixture.timer_offsets[0];
            let timer =
                artifact::expected_timer_frame(scenario, timer_ip, artifact::timer_wait_passes);
            records.push(record(
                lifetime_events[5],
                scenario,
                &[
                    ("returns", 1),
                    ("queries", 2),
                    ("instruction_pointer", timer_ip),
                ],
                &[
                    ("frame_before_hex", hex_words(&timer)),
                    ("frame_after_hex", hex_words(&timer)),
                ],
                &[],
            ));
            let before = artifact::expected_gate_frame(scenario, fixture);
            let mut after = before;
            after[0] = artifact::nonce_base ^ scenario;
            records.push(record(
                lifetime_events[6],
                scenario,
                &[
                    ("nonce", after[0]),
                    ("site", before[17] - 2),
                    ("instruction_pointer", before[17]),
                ],
                &[
                    ("frame_before_hex", hex_words(&before)),
                    ("frame_after_hex", hex_words(&after)),
                ],
                &[],
            ));
            let fault = artifact::expected_fault_frame(scenario, fixture);
            let cr2 = match scenario {
                0 => 0,
                1 => artifact::mapping_base + 0x1f80,
                2 => fault[17],
                _ => artifact::mapping_base + 0x4080,
            };
            records.push(record(
                lifetime_events[7],
                scenario,
                &[
                    ("vector", fault[15]),
                    ("error_code", fault[16]),
                    ("instruction_pointer", fault[17]),
                    ("cr2", cr2),
                ],
                &[("frame_hex", hex_words(&fault))],
                &[],
            ));
            records.push(record(
                lifetime_events[8],
                scenario,
                &[
                    ("gate_returns", 1),
                    ("caller_returns", replies as u64),
                    ("write_rejections", 6),
                    ("copy_rejections", 2),
                    ("first_byte", 0xa5),
                    ("last_byte", 0x5a),
                    ("initial_free", 20000),
                    ("final_free", 20000),
                ],
                &[],
                &[
                    "peer_survived",
                    "source_bytes_preserved",
                    "source_cleared",
                    "cpu_restored",
                    "tls_cleared",
                    "resources_restored",
                ],
            ));
        }
        records
    }

    fn valid_zero_mapping(earlier: &[u64; 20], source: u64, destination: u64) -> structured_record {
        let fresh = 0xa00000;
        let mut paths = [0u64; 24];
        for path in paths.chunks_exact_mut(4) {
            path[..3].copy_from_slice(&earlier[..3]);
        }
        paths[3] = earlier[7] | 0x20;
        paths[7] = earlier[11] | 0x60;
        for (index, offset) in [0, 0x1000, 0x2000, 0xc000].into_iter().enumerate() {
            paths[11 + index * 4] = (fresh + offset) | 0x207 | (1 << 63);
        }
        record(
            source_zero_smoke::mapping_event,
            2,
            &[
                ("sequence", 4),
                ("write_epoch", 2),
                ("epoch", 3),
                ("caller_root", 0x300000),
                ("candidate_root", 0x400000),
                ("base", 0x100004000),
                ("byte_length", 0xcd90),
                ("rounded_byte_length", 0xd000),
                ("confirmed_pages", 13),
                ("replaced_pages", 2),
                ("newly_populated_pages", 11),
                ("fresh_physical_base", fresh),
                ("snapshot_physical_base", 0xb00000),
                ("verified_zero_bytes", 53248),
                ("verified_snapshot_bytes", 8192),
                ("verified_source_bytes", 24576),
                ("source_fnv64", source),
                ("original_destination_fnv64", destination),
                ("invalidations", 2),
                ("first_byte", 0x3c),
                ("last_byte", 0xc3),
            ],
            &[
                ("correlation_hex", hex_words(&[1, 0, 7, 8])),
                (
                    "addresses_hex",
                    hex_words(&[
                        0x100001000,
                        0x100002000,
                        0x100004000,
                        0x100005000,
                        0x100006000,
                        0x100010000,
                    ]),
                ),
                ("paths_ready_hex", hex_words(&paths)),
            ],
            &["committed", "copy_roundtrip"],
        )
    }

    #[test]
    fn zero_mapping_checks_exact_lifetime_and_refuses_forged_evidence() {
        let fixture = artifact::zero_fixture();
        let records = valid_records(&fixture);
        assert_eq!(records.len(), 19);
        verify_records(&transcript(&records), &fixture).unwrap();

        for (field, wrong) in [
            ("verified_zero_bytes", 52624),
            ("replaced_pages", 3),
            ("newly_populated_pages", 10),
            ("epoch", 2),
            ("snapshot_physical_base", 0x800000),
            ("fresh_physical_base", 0xb00000),
            ("last_byte", 0x5a),
        ] {
            let mut mutated = records.clone();
            mutated[14].insert(field.into(), json_scalar::number(wrong.to_string()));
            assert!(
                verify_records(&transcript(&mutated), &fixture).is_err(),
                "{field}"
            );
        }
        let mut mutated = records.clone();
        let zero = &mut mutated[14];
        let mut paths =
            words::<24>(zero, source_zero_smoke::mapping_event, "paths_ready_hex").unwrap();
        paths[19] &= !(1 << 63);
        put_words(zero, "paths_ready_hex", &paths);
        assert!(verify_records(&transcript(&mutated), &fixture).is_err());

        let mut mutated = records.clone();
        let after = &mut mutated[12];
        let mut frame = words::<22>(after, lifetime_events[1], "frame_after_hex").unwrap();
        frame[1] ^= 1;
        put_words(after, "frame_after_hex", &frame);
        assert!(verify_records(&transcript(&mutated), &fixture).is_err());
    }

    fn put_words(record: &mut structured_record, field: &str, value: &[u64]) {
        record.insert(field.into(), json_scalar::string(hex_words(value)));
    }

    #[test]
    fn accepts_four_exact_lifetimes_and_only_the_optional_fault_rf_bit() {
        let fixture = artifact::fixture();
        let mut records = valid_records(&fixture);
        let valid = transcript(&records);
        assert!(verify_records(&valid, &fixture).is_ok());
        assert!(
            verify_records(
                &format!("\r\n{}\r\n", valid.replace('\n', "\r\n")),
                &fixture
            )
            .is_ok()
        );
        for scenario in 0..4 {
            let index = 8 + scenario * 9 + 7;
            let mut frame = words::<22>(&records[index], lifetime_events[7], "frame_hex").unwrap();
            frame[19] &= !(1 << 16);
            put_words(&mut records[index], "frame_hex", &frame);
        }
        assert!(verify_records(&transcript(&records), &fixture).is_ok());
    }

    #[test]
    fn accepts_timer_rf_input_variance_but_rejects_one_sided_changes() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for scenario in 0..4 {
            let index = 8 + scenario * 9 + 5;
            let original =
                words::<22>(&records[index], lifetime_events[5], "frame_before_hex").unwrap();
            for resume_flag in [0, 1 << 16] {
                let mut changed = records.clone();
                let mut frame = original;
                frame[19] |= resume_flag;
                for field in ["frame_before_hex", "frame_after_hex"] {
                    put_words(&mut changed[index], field, &frame);
                }
                assert!(verify_records(&transcript(&changed), &fixture).is_ok());
                for field in ["frame_before_hex", "frame_after_hex"] {
                    let mut unequal = changed.clone();
                    let mut toggled = frame;
                    toggled[19] ^= 1 << 16;
                    put_words(&mut unequal[index], field, &toggled);
                    assert!(
                        verify_records(&transcript(&unequal), &fixture).is_err(),
                        "timer RF change {scenario} {resume_flag} {field}"
                    );
                }
            }
        }
    }

    #[test]
    fn accepts_only_bounded_preserved_timer_countdowns() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for scenario in 0..4 {
            let index = 8 + scenario as usize * 9 + 5;
            for remaining in [
                1,
                artifact::timer_wait_passes / 2,
                artifact::timer_wait_passes,
            ] {
                for offset in [fixture.timer_offsets[0], fixture.timer_offsets[1] - 2] {
                    for resume_flag in [0, 1 << 16] {
                        let mut changed = records.clone();
                        let ip = artifact::mapping_base + offset;
                        let mut frame = artifact::expected_timer_frame(scenario, ip, remaining);
                        frame[19] |= resume_flag;
                        changed[index].insert(
                            "instruction_pointer".into(),
                            json_scalar::number(ip.to_string()),
                        );
                        for field in ["frame_before_hex", "frame_after_hex"] {
                            put_words(&mut changed[index], field, &frame);
                        }
                        assert!(verify_records(&transcript(&changed), &fixture).is_ok());
                        for field in ["frame_before_hex", "frame_after_hex"] {
                            let mut unequal = changed.clone();
                            let mut other = frame;
                            other[2] = if remaining == 1 { 2 } else { remaining - 1 };
                            put_words(&mut unequal[index], field, &other);
                            assert!(verify_records(&transcript(&unequal), &fixture).is_err());
                        }
                    }
                }
            }
            let original =
                words::<22>(&records[index], lifetime_events[5], "frame_before_hex").unwrap();
            for remaining in [0, artifact::timer_wait_passes + 1, (1 << 32) | 1, u64::MAX] {
                let mut changed = records.clone();
                let mut frame = original;
                frame[2] = remaining;
                for field in ["frame_before_hex", "frame_after_hex"] {
                    put_words(&mut changed[index], field, &frame);
                }
                assert!(verify_records(&transcript(&changed), &fixture).is_err());
            }
            // Matching snapshots still reject changes to every other saved
            // word. Only a bounded countdown and the documented input RF vary.
            for slot in (0..22).filter(|slot| *slot != 2) {
                let mut changed = records.clone();
                let mut frame = original;
                frame[slot] ^= 1;
                for field in ["frame_before_hex", "frame_after_hex"] {
                    put_words(&mut changed[index], field, &frame);
                }
                assert!(verify_records(&transcript(&changed), &fixture).is_err());
            }
        }
    }

    #[test]
    fn rejects_preserved_other_timer_flags_and_rf_outside_exact_pause_sites() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for scenario in 0..4 {
            let index = 8 + scenario * 9 + 5;
            let original =
                words::<22>(&records[index], lifetime_events[5], "frame_before_hex").unwrap();
            for bit in (0..64).filter(|bit| *bit != 16) {
                let mut changed = records.clone();
                let mut frame = original;
                frame[19] |= 1 << 16;
                frame[19] ^= 1u64 << bit;
                for field in ["frame_before_hex", "frame_after_hex"] {
                    put_words(&mut changed[index], field, &frame);
                }
                assert!(
                    verify_records(&transcript(&changed), &fixture).is_err(),
                    "timer flags {scenario} {bit}"
                );
            }
            for offset in [
                fixture.timer_offsets[2],
                fixture.timer_offsets[0] - 10,
                fixture.timer_offsets[0] - 2,
                fixture.timer_offsets[0] + 1,
                fixture.timer_offsets[1],
                fixture.timer_offsets[1] + 2,
                fixture.timer_offsets[1] + 12,
            ] {
                let mut changed = records.clone();
                let mut frame = original;
                frame[17] = artifact::mapping_base + offset;
                frame[19] |= 1 << 16;
                changed[index].insert(
                    "instruction_pointer".into(),
                    json_scalar::number(frame[17].to_string()),
                );
                for field in ["frame_before_hex", "frame_after_hex"] {
                    put_words(&mut changed[index], field, &frame);
                }
                assert!(
                    verify_records(&transcript(&changed), &fixture).is_err(),
                    "timer site {scenario} {offset}"
                );
            }
        }
    }

    #[test]
    fn rejects_missing_duplicate_reordered_and_foreign_records() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for index in 0..records.len() {
            let mut changed = records.clone();
            changed.remove(index);
            assert!(
                verify_records(&transcript(&changed), &fixture).is_err(),
                "missing {index}"
            );
            let mut changed = records.clone();
            changed.insert(index, records[index].clone());
            assert!(
                verify_records(&transcript(&changed), &fixture).is_err(),
                "duplicate {index}"
            );
            if index + 1 < records.len() {
                let mut changed = records.clone();
                changed.swap(index, index + 1);
                assert!(
                    verify_records(&transcript(&changed), &fixture).is_err(),
                    "order {index}"
                );
            }
            let mut changed = records.clone();
            changed[index].insert(
                "event".into(),
                json_scalar::string("kernel.foreign.passed".into()),
            );
            assert!(
                verify_records(&transcript(&changed), &fixture).is_err(),
                "foreign {index}"
            );
        }
    }

    #[test]
    fn rejects_missing_unknown_duplicate_fields_and_wrong_scalar_types() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for index in 8..records.len() {
            for field in records[index].keys() {
                let mut changed = records.clone();
                changed[index].remove(field);
                assert!(
                    verify_records(&transcript(&changed), &fixture).is_err(),
                    "missing {index} {field}"
                );
                let mut changed = records.clone();
                changed[index].insert(field.clone(), json_scalar::null);
                assert!(
                    verify_records(&transcript(&changed), &fixture).is_err(),
                    "type {index} {field}"
                );
            }
            let mut changed = records.clone();
            changed[index].insert("unknown".into(), json_scalar::boolean(true));
            assert!(verify_records(&transcript(&changed), &fixture).is_err());
            let mut lines = records.iter().map(render).collect::<Vec<_>>();
            lines[index].insert_str(1, "\"scenario\":0,");
            assert!(verify_records(&lines.join("\n"), &fixture).is_err());
        }
    }

    #[test]
    fn rejects_every_changed_frame_word_nonce_and_noncanonical_witness() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for scenario in 0..4 {
            for (offset, fields) in [
                (1, &["frame_before_hex", "frame_after_hex"][..]),
                (2, &["frame_before_hex", "frame_after_hex"][..]),
                (3, &["frame_before_hex", "frame_after_hex"][..]),
                (5, &["frame_before_hex", "frame_after_hex"][..]),
                (6, &["frame_before_hex", "frame_after_hex"][..]),
                (7, &["frame_hex"][..]),
            ] {
                let index = 8 + scenario * 9 + offset;
                for field in fields {
                    let original =
                        words::<22>(&records[index], lifetime_events[offset], field).unwrap();
                    for slot in 0..22 {
                        let mut changed = records.clone();
                        let mut frame = original;
                        frame[slot] ^= 1;
                        put_words(&mut changed[index], field, &frame);
                        assert!(
                            verify_records(&transcript(&changed), &fixture).is_err(),
                            "frame {scenario} {offset} {field} {slot}"
                        );
                    }
                    for value in [
                        "0".repeat(351),
                        "0".repeat(353),
                        "G".repeat(352),
                        hex_words(&original).to_uppercase(),
                    ] {
                        let mut changed = records.clone();
                        changed[index].insert((*field).into(), json_scalar::string(value));
                        assert!(verify_records(&transcript(&changed), &fixture).is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn rejects_changed_identity_resource_claims_faults_and_source_binding() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for index in 8..records.len() {
            for (field, value) in &records[index] {
                let replacement = match value {
                    json_scalar::number(value) => {
                        Some(json_scalar::number(if field == "queries" {
                            "0".to_string()
                        } else {
                            (value.parse::<u64>().unwrap() ^ 1).to_string()
                        }))
                    }
                    json_scalar::boolean(_) => Some(json_scalar::boolean(false)),
                    _ => None,
                };
                if let Some(replacement) = replacement {
                    let mut changed = records.clone();
                    changed[index].insert(field.clone(), replacement);
                    assert!(
                        verify_records(&transcript(&changed), &fixture).is_err(),
                        "scalar {index} {field}"
                    );
                }
            }
        }
        let mut changed_fixture = artifact::fixture();
        changed_fixture.source[0x1f80] ^= 1;
        assert!(verify_records(&transcript(&records), &changed_fixture).is_err());
    }

    #[test]
    fn rejects_stale_correlations_wrong_neighbours_and_permission_or_frame_changes() {
        let fixture = artifact::fixture();
        let records = valid_records(&fixture);
        for scenario in 0..4 {
            let index = 8 + scenario * 9 + 4;
            for (field, count) in [
                ("creation_correlation_hex", 4),
                ("correlation_hex", 4),
                ("addresses_hex", 5),
                ("execute_correlation_hex", 4),
            ] {
                let original = required_string(&records[index], lifetime_events[4], field).unwrap();
                for slot in 0..count {
                    let mut changed = records.clone();
                    let mut text = original.as_bytes().to_vec();
                    text[slot * 16] = if text[slot * 16] == b'0' { b'1' } else { b'0' };
                    changed[index].insert(
                        field.into(),
                        json_scalar::string(String::from_utf8(text).unwrap()),
                    );
                    assert!(verify_records(&transcript(&changed), &fixture).is_err());
                }
            }
            for field in ["paths_ready_hex", "paths_terminal_hex"] {
                let original = words::<20>(&records[index], lifetime_events[4], field).unwrap();
                for slot in 0..20 {
                    for bit in [0, 1, 2, 6, 7, 8, 9, 12, 63] {
                        let mut changed = records.clone();
                        let mut path = original;
                        path[slot] ^= 1 << bit;
                        put_words(&mut changed[index], field, &path);
                        assert!(
                            verify_records(&transcript(&changed), &fixture).is_err(),
                            "path {scenario} {field} {slot} {bit}"
                        );
                    }
                }
            }
            // Matching snapshots still cannot authorize writable RX, executable
            // neighbours, Dirty outside RW, huge pages, aliases or lost RX Accessed.
            for (slot, bit) in [
                (7, 1),
                (3, 63),
                (11, 63),
                (7, 6),
                (2, 7),
                (7, 5),
                (0, 9),
                (7, 9),
            ] {
                let mut changed = records.clone();
                for field in ["paths_ready_hex", "paths_terminal_hex"] {
                    let mut path = words::<20>(&records[index], lifetime_events[4], field).unwrap();
                    if bit == 5 {
                        path[slot] &= !(1 << bit);
                    } else {
                        path[slot] ^= 1 << bit;
                    }
                    put_words(&mut changed[index], field, &path);
                }
                assert!(verify_records(&transcript(&changed), &fixture).is_err());
            }
            let mut changed = records.clone();
            for field in ["paths_ready_hex", "paths_terminal_hex"] {
                let mut path = words::<20>(&records[index], lifetime_events[4], field).unwrap();
                path[11] = path[3];
                put_words(&mut changed[index], field, &path);
            }
            assert!(verify_records(&transcript(&changed), &fixture).is_err());
            // Distinct but permuted neighbour frames also violate the retained
            // source-prefix correspondence, even with matching snapshots.
            let mut changed = records.clone();
            for field in ["paths_ready_hex", "paths_terminal_hex"] {
                let mut path = words::<20>(&records[index], lifetime_events[4], field).unwrap();
                path.swap(3, 11);
                put_words(&mut changed[index], field, &path);
            }
            assert!(verify_records(&transcript(&changed), &fixture).is_err());
        }
    }

    #[test]
    fn rejects_unbounded_malformed_input_and_wrong_ram_deltas() {
        let fixture = artifact::fixture();
        let valid = transcript(&valid_records(&fixture));
        for invalid in [
            " ".repeat(transcript_byte_limit + 1),
            format!("{}\n{valid}", " ".repeat(record_byte_limit + 1)),
            valid[..valid.len() - 1].into(),
            format!("{valid}\nnot json"),
        ] {
            assert!(verify_records(&invalid, &fixture).is_err());
        }
        let small = run_evidence {
            total_frames: memory_total_frames,
            free_frames: 20000,
            unavailable_frames: memory_total_frames - 20000,
        };
        let delta = (320 - 96) * 1024 * 1024 / memory_frame_size;
        let large = run_evidence {
            free_frames: small.free_frames + delta,
            unavailable_frames: small.unavailable_frames - delta,
            ..small
        };
        assert!(verify_size_evidence(small, large).is_ok());
        assert!(verify_size_evidence(small, small).is_err());
        assert!(
            verify_size_evidence(
                small,
                run_evidence {
                    free_frames: large.free_frames + 1,
                    ..large
                }
            )
            .is_err()
        );
        assert!(
            verify_size_evidence(
                small,
                run_evidence {
                    unavailable_frames: large.unavailable_frames + 1,
                    ..large
                }
            )
            .is_err()
        );
        assert!(
            verify_size_evidence(
                small,
                run_evidence {
                    total_frames: large.total_frames - 1,
                    ..large
                }
            )
            .is_err()
        );
    }
}
