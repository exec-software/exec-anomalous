//! Strict host oracle for four controlled retained-source execute lifetimes.
//! Expected instruction sites and complete frames come from the immutable
//! fixture, independently of the kernel's success counters and diagnostic flags.
use super::*;
use source_execute_artifact as artifact;

pub(super) const feature: &str = "source_mapping_execute_test";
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
const lifetime_events: [&str; 7] = [
    "kernel.source_mapping_execute_test.ready",
    "kernel.source_mapping_execute_test.reply",
    "kernel.source_mapping_execute_test.reply",
    "kernel.source_mapping_execute_test.execute",
    "kernel.source_mapping_execute_test.gate",
    "kernel.source_mapping_execute_test.fault",
    "kernel.source_mapping_execute_test.passed",
];

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature)
        && !features.contains(&source_write_smoke::feature)
        && !features.contains(&source_zero_smoke::feature)
        && !features.iter().any(|value| {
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
        "Controlled source execute image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let root = repository_root()?;
    let build = root.join("build");
    let logs = [
        build.join("qemu_source_mapping_execute_96M.log"),
        build.join("qemu_source_mapping_execute_320M.log"),
    ];
    for log in &logs {
        remove_optional_file(log)?;
    }
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let fixture = artifact::retained(&root)?;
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
            "name=opt/anomalous/source-mapping-execute,file={}",
            build
                .join("source-mapping-execute/source.bin")
                .display()
                .to_string()
                .replace(',', ",,")
        ));
        let mut observed = None;
        println!("Controlled source execute QEMU RAM: {memory}");
        run_qemu_with_transcript(command, timeout, |status, transcript| {
            // Preserve failed attempted output as evidence too. A retained log
            // does not become accepted until this strict oracle has succeeded.
            fs::write(&log, transcript).map_err(|e| e.to_string())?;
            if status.code() != Some(qemu_success_status) {
                return Err(format!(
                    "source execute QEMU status was {:?}",
                    status.code()
                ));
            }
            observed = Some(verify_records(transcript, &fixture)?);
            Ok(())
        })?;
        evidence.push(observed.ok_or("source execute emitted no verified evidence")?);
    }
    verify_size_evidence(evidence[0], evidence[1])?;
    println!(
        "Controlled source RX gate return, UD2, write protection and both NX neighbours verified with exact cleanup at 96/320 MiB"
    );
    Ok(())
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let fixture = artifact::retained(&repository_root()?)?;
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

fn words<const N: usize>(
    record: &structured_record,
    event: &str,
    field: &str,
) -> Result<[u64; N], String> {
    let text = required_string(record, event, field)?;
    check(
        text.len() == N * 16,
        "source execute word witness has wrong length",
    )?;
    let nibble = |byte| match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err("source execute witness is not canonical lowercase hex".to_string()),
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

fn physical(address: u64) -> bool {
    address != 0 && address < memory_address_limit && address.is_multiple_of(memory_frame_size)
}

fn verify_paths(
    ready: [u64; 12],
    terminal: [u64; 12],
    caller: u64,
    candidate: u64,
) -> Result<(), String> {
    const accessed: u64 = 1 << 5;
    const nx: u64 = 1 << 63;
    const address_mask: u64 = 0x000f_ffff_ffff_f000;
    let mut frames = vec![caller, candidate];
    for page in 0..3 {
        for level in 0..4 {
            let index = page * 4 + level;
            let expected = (1 << 9)
                | if level < 3 {
                    7
                } else {
                    5 | if page == 1 { 0 } else { nx }
                };
            let address = ready[index] & address_mask;
            check(
                physical(address),
                "source execute path points outside physical frame bounds",
            )?;
            check(
                ready[index] & !address_mask & !accessed == expected,
                "source execute ready path has unexpected rights or flags",
            )?;
            check(
                terminal[index] & !accessed == ready[index] & !accessed
                    && terminal[index] & ready[index] & accessed == ready[index] & accessed,
                "source execute path changed beyond monotonic hardware Accessed",
            )?;
            if page == 1 {
                check(
                    terminal[index] & accessed != 0,
                    "executed RX path lacks hardware Accessed",
                )?;
            }
            if level < 3 {
                check(
                    ready[index] == ready[level] && terminal[index] == terminal[level],
                    "adjacent source pages have inconsistent shared ancestry",
                )?;
            }
            if page == 0 || level == 3 {
                frames.push(address);
            }
        }
    }
    check(
        (ready[7] & address_mask) == (ready[3] & address_mask) + memory_frame_size
            && (ready[11] & address_mask) == (ready[7] & address_mask) + memory_frame_size,
        "source execute initialized prefix is not physically contiguous",
    )?;
    frames.sort_unstable();
    check(
        frames.windows(2).all(|pair| pair[0] != pair[1]),
        "source execute roots, tables and leaf frames alias",
    )
}

fn verify_records(transcript: &str, fixture: &artifact::fixture) -> Result<run_evidence, String> {
    check(
        transcript.len() <= transcript_byte_limit,
        "source execute transcript exceeds byte budget",
    )?;
    let mut records = Vec::new();
    for line in transcript.lines() {
        check(
            line.len() <= record_byte_limit,
            "source execute record exceeds byte budget",
        )?;
        if line.trim().is_empty() {
            continue;
        }
        check(
            records.len() < 36,
            "source execute transcript has extra records",
        )?;
        let event = if records.len() < 8 {
            boot_events[records.len()]
        } else {
            lifetime_events[(records.len() - 8) % 7]
        };
        let record = json_parser::new(line.trim()).parse_record()?;
        require_string(&record, event, "event", event)?;
        records.push(record);
    }
    check(
        records.len() == 36,
        "source execute transcript requires four complete lifetimes",
    )?;
    validate_scheduler_boot_records(&records[..8])?;
    let evidence = run_evidence {
        total_frames: required_number(&records[4], boot_events[4], "total_frames")?,
        free_frames: required_number(&records[4], boot_events[4], "free_frames")?,
        unavailable_frames: required_number(&records[4], boot_events[4], "unavailable_frames")?,
    };
    let hash = linux_loader_entry_artifact::fnv64(&fixture.source);
    check(
        fixture.source.len() as u64 == artifact::source_length,
        "source fixture length changed",
    )?;
    for scenario in 0..4 {
        let block = &records[8 + scenario * 7..8 + (scenario + 1) * 7];
        let scenario = scenario as u64;
        for (record, event) in block.iter().zip(lifetime_events) {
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
            ("incarnation", scenario + 1),
            ("caller_task", 1),
            ("caller_generation", 1),
            ("veil_task", 3),
            ("veil_generation", 1),
            ("source_grant", artifact::source_grant),
            ("source_bytes", artifact::source_length),
            ("source_fnv64", hash),
            ("base", artifact::mapping_base),
        ] {
            require_number(&block[0], event, field, value)?;
        }
        let caller = required_number(&block[0], event, "caller_root")?;
        check(
            physical(caller),
            "source execute caller root is not a physical frame",
        )?;
        let correlations = [[scenario + 1, 0, 1, 2], [scenario + 1, 0, 3, 4]];
        for index in 0..2 {
            let event = lifetime_events[index + 1];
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
            let result = if index == 0 {
                artifact::mapping_base
            } else {
                artifact::rx_base
            };
            require_number(record, event, "sequence", sequence)?;
            require_number(record, event, "result", result)?;
            check(
                words::<4>(record, event, "correlation_hex")? == correlations[index],
                "source execute reply correlation is stale or unrelated",
            )?;
            let expected = artifact::expected_reply_frame(scenario, sequence, fixture);
            let before = words::<22>(record, event, "frame_before_hex")?;
            let after = words::<22>(record, event, "frame_after_hex")?;
            check(
                before == expected,
                "source execute original syscall frame differs from fixture",
            )?;
            let mut returned = before;
            returned[0] = result;
            check(
                after == returned,
                "source execute reply changed more than RAX",
            )?;
        }
        let event = lifetime_events[3];
        let record = &block[3];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "creation_sequence",
                "sequence",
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
                "source_fnv64",
                "destination_fnv64",
                "creation_correlation_hex",
                "correlation_hex",
                "addresses_hex",
                "paths_ready_hex",
                "paths_terminal_hex",
            ],
        )?;
        for (field, value) in [
            ("creation_sequence", 1),
            ("sequence", 2),
            ("epoch", scenario + 1),
            ("caller_root", caller),
            ("base", artifact::rx_base),
            ("byte_length", 4096),
            ("source_offset", 4096),
            ("confirmed_pages", 1),
            ("invalidations", 2),
            ("verified_bytes", artifact::source_length),
            ("source_fnv64", hash),
            ("destination_fnv64", hash),
        ] {
            require_number(record, event, field, value)?;
        }
        require_bool(record, event, "committed", true)?;
        let candidate = required_number(record, event, "candidate_root")?;
        check(
            physical(candidate) && candidate != caller,
            "source execute candidate root is invalid",
        )?;
        check(
            words::<4>(record, event, "creation_correlation_hex")? == correlations[0]
                && words::<4>(record, event, "correlation_hex")? == correlations[1],
            "source execute mutation is not bound to the two sealed replies",
        )?;
        check(
            words::<3>(record, event, "addresses_hex")?
                == [
                    artifact::mapping_base,
                    artifact::rx_base,
                    artifact::rx_base + 4096,
                ],
            "source execute neighbour witnesses identify the wrong pages",
        )?;
        verify_paths(
            words::<12>(record, event, "paths_ready_hex")?,
            words::<12>(record, event, "paths_terminal_hex")?,
            caller,
            candidate,
        )?;
        let event = lifetime_events[4];
        let record = &block[4];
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
        let nonce = artifact::nonce_base ^ scenario;
        let offset = fixture.gate_offsets[scenario as usize] as usize;
        check(
            fixture.source.get(offset - 2..offset) == Some(&[0xcd, 0xf4]),
            "source gate fixture does not contain INT F4",
        )?;
        require_number(record, event, "nonce", nonce)?;
        require_number(
            record,
            event,
            "site",
            artifact::mapping_base + offset as u64 - 2,
        )?;
        require_number(
            record,
            event,
            "instruction_pointer",
            artifact::mapping_base + offset as u64,
        )?;
        let before = words::<22>(record, event, "frame_before_hex")?;
        check(
            before == artifact::expected_gate_frame(scenario, fixture),
            "source RX gate frame differs from fixture",
        )?;
        let mut after = before;
        after[0] = nonce;
        check(
            words::<22>(record, event, "frame_after_hex")? == after,
            "source RX gate reply changed more than RAX",
        )?;
        let event = lifetime_events[5];
        let record = &block[5];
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
        for (field, value) in [
            ("vector", expected[15]),
            ("error_code", expected[16]),
            ("instruction_pointer", expected[17]),
            (
                "cr2",
                match scenario {
                    0 => 0,
                    1 => artifact::mapping_base + 0x1f80,
                    2 => artifact::mapping_base + 0x80,
                    _ => artifact::mapping_base + 0x2080,
                },
            ),
        ] {
            require_number(record, event, field, value)?;
        }
        let mut observed = words::<22>(record, event, "frame_hex")?;
        // Fault delivery may report RF set; this single architectural flag is
        // the only tolerated difference from the complete immutable fixture.
        observed[19] |= 1 << 16;
        check(
            observed == expected && observed[13] == nonce ^ artifact::post_return_mask,
            "source execute fault frame or post-return continuation differs from fixture",
        )?;
        let event = lifetime_events[6];
        let record = &block[6];
        require_control_header(
            record,
            event,
            &[
                "scenario",
                "gate_returns",
                "caller_returns",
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
            ("caller_returns", 2),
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
        "source execute 96/320 MiB frame delta changed",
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
        for scenario in 0..4 {
            let correlations = [[scenario + 1, 0, 1, 2], [scenario + 1, 0, 3, 4]];
            records.push(record(
                lifetime_events[0],
                scenario,
                &[
                    ("incarnation", scenario + 1),
                    ("caller_task", 1),
                    ("caller_generation", 1),
                    ("veil_task", 3),
                    ("veil_generation", 1),
                    ("source_grant", artifact::source_grant),
                    ("source_bytes", artifact::source_length),
                    ("source_fnv64", hash),
                    ("caller_root", 0x300000),
                    ("base", artifact::mapping_base),
                ],
                &[],
                &[],
            ));
            for index in 0..2 {
                let sequence = index as u64 + 1;
                let before = artifact::expected_reply_frame(scenario, sequence, fixture);
                let mut after = before;
                after[0] = if index == 0 {
                    artifact::mapping_base
                } else {
                    artifact::rx_base
                };
                records.push(record(
                    lifetime_events[index + 1],
                    scenario,
                    &[("sequence", sequence), ("result", after[0])],
                    &[
                        ("correlation_hex", hex_words(&correlations[index])),
                        ("frame_before_hex", hex_words(&before)),
                        ("frame_after_hex", hex_words(&after)),
                    ],
                    &[],
                ));
            }
            let mut ready = [0; 12];
            let mut terminal = [0; 12];
            for page in 0..3 {
                ready[page * 4..page * 4 + 3].copy_from_slice(&[0x500227, 0x600207, 0x700207]);
                ready[page * 4 + 3] =
                    (0x800205 + page as u64 * 4096) | if page == 1 { 0 } else { 1 << 63 };
                for level in 0..4 {
                    terminal[page * 4 + level] =
                        ready[page * 4 + level] | if level < 3 || page == 1 { 0x20 } else { 0 };
                }
            }
            records.push(record(
                lifetime_events[3],
                scenario,
                &[
                    ("creation_sequence", 1),
                    ("sequence", 2),
                    ("epoch", scenario + 1),
                    ("caller_root", 0x300000),
                    ("candidate_root", 0x400000),
                    ("base", artifact::rx_base),
                    ("byte_length", 4096),
                    ("source_offset", 4096),
                    ("confirmed_pages", 1),
                    ("invalidations", 2),
                    ("verified_bytes", artifact::source_length),
                    ("source_fnv64", hash),
                    ("destination_fnv64", hash),
                ],
                &[
                    ("creation_correlation_hex", hex_words(&correlations[0])),
                    ("correlation_hex", hex_words(&correlations[1])),
                    (
                        "addresses_hex",
                        hex_words(&[
                            artifact::mapping_base,
                            artifact::rx_base,
                            artifact::rx_base + 4096,
                        ]),
                    ),
                    ("paths_ready_hex", hex_words(&ready)),
                    ("paths_terminal_hex", hex_words(&terminal)),
                ],
                &["committed"],
            ));
            let before = artifact::expected_gate_frame(scenario, fixture);
            let mut after = before;
            after[0] = artifact::nonce_base ^ scenario;
            records.push(record(
                lifetime_events[4],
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
            records.push(record(
                lifetime_events[5],
                scenario,
                &[
                    ("vector", fault[15]),
                    ("error_code", fault[16]),
                    ("instruction_pointer", fault[17]),
                    (
                        "cr2",
                        match scenario {
                            0 => 0,
                            1 => artifact::mapping_base + 0x1f80,
                            2 => artifact::mapping_base + 0x80,
                            _ => artifact::mapping_base + 0x2080,
                        },
                    ),
                ],
                &[("frame_hex", hex_words(&fault))],
                &[],
            ));
            records.push(record(
                lifetime_events[6],
                scenario,
                &[
                    ("gate_returns", 1),
                    ("caller_returns", 2),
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
            let index = 8 + scenario * 7 + 5;
            let mut frame = words::<22>(&records[index], lifetime_events[5], "frame_hex").unwrap();
            frame[19] &= !(1 << 16);
            put_words(&mut records[index], "frame_hex", &frame);
        }
        assert!(verify_records(&transcript(&records), &fixture).is_ok());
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
                (4, &["frame_before_hex", "frame_after_hex"][..]),
                (5, &["frame_hex"][..]),
            ] {
                let index = 8 + scenario * 7 + offset;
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
                    json_scalar::number(value) => Some(json_scalar::number(
                        (value.parse::<u64>().unwrap() ^ 1).to_string(),
                    )),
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
            let index = 8 + scenario * 7 + 3;
            for (field, count) in [
                ("creation_correlation_hex", 4),
                ("correlation_hex", 4),
                ("addresses_hex", 3),
            ] {
                let original = required_string(&records[index], lifetime_events[3], field).unwrap();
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
                let original = words::<12>(&records[index], lifetime_events[3], field).unwrap();
                for slot in 0..12 {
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
            // neighbours, dirty leaves, huge pages, aliases or lost RX Accessed.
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
                    let mut path = words::<12>(&records[index], lifetime_events[3], field).unwrap();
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
                let mut path = words::<12>(&records[index], lifetime_events[3], field).unwrap();
                path[11] = path[3];
                put_words(&mut changed[index], field, &path);
            }
            assert!(verify_records(&transcript(&changed), &fixture).is_err());
            // Distinct but permuted neighbour frames also violate the retained
            // source-prefix correspondence, even with matching snapshots.
            let mut changed = records.clone();
            for field in ["paths_ready_hex", "paths_terminal_hex"] {
                let mut path = words::<12>(&records[index], lifetime_events[3], field).unwrap();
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
